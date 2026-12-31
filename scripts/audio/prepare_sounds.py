#!/usr/bin/env python3
"""Make the game-ready sounds from the generated takes (ADR 0135).

Run by hand when a sound is added or changed, never by a build:

    uv run --no-project --with numpy==2.2.6 --with soundfile==0.14.0 \\
        python scripts/audio/prepare_sounds.py --from TAKES_FOLDER [NAME...]

Follows scripts/audio/recipes.toml and writes Ogg Vorbis files to
`$PITBORN_PRIVATE_ASSETS/audio/` (by default ../pitborn-assets/audio beside
the repository), with a provenance.json there (take, hashes, length). The
terms the sounds were made under forbid publishing them as files, so this
refuses to write inside a Git checkout. The takes are only read.
"""
import argparse
import hashlib
import json
import sys
import tomllib
from pathlib import Path

import numpy as np
import soundfile as sf

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts/audio'))
from pack_sounds import private_folder  # noqa: E402

RATE = 44100
FADE = int(0.010 * RATE)
LEAD = int(0.005 * RATE)
# libsndfile's 0 (best) to 1 (smallest): about 250 kbit/s stereo.
COMPRESSION = 0.2


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def read(take):
    samples, rate = sf.read(take, always_2d=True)
    if rate != RATE:
        raise SystemExit(f'{take}: {rate} Hz, not {RATE}')
    return np.repeat(samples, 2, axis=1) if samples.shape[1] == 1 else samples


def blend(takes, parts):
    """Several takes laid over each other as one sound, strike on strike."""
    laid = []
    for part in parts:
        samples = read(takes / part['take'])
        level = np.abs(samples).max(axis=1)
        strike = int(np.argmax(level > 0.5 * level.max()))
        start = max(0, strike - int(part['lead_ms'] / 1000 * RATE))
        samples = samples[start:] / level.max() * part['gain']
        samples[:LEAD] *= np.linspace(0, 1, LEAD)[:, None]
        laid.append((int(part.get('at_ms', 0) / 1000 * RATE), samples))
    whole = np.zeros((max(at + len(x) for at, x in laid), 2))
    for at, samples in laid:
        whole[at:at + len(samples)] += samples
    whole /= np.abs(whole).max()
    whole[-FADE:] *= np.linspace(1, 0, FADE)[:, None]
    return whole


def composed(name):
    """The mix of compositions/NAME.recipe.json, and its sources' files."""
    sys.path.insert(0, str(ROOT / '.claude/skills/pvp-spell-sfx/scripts'))
    import mix_spell
    recipe = json.loads((ROOT / f'scripts/audio/compositions/{name}.recipe.json').read_text())
    samples, _, missed, _ = mix_spell.mix(recipe)
    failed = [f'{where}: {gate}' for where, gate, why in missed if not why]
    if failed:
        raise SystemExit(f'{name}: {", ".join(failed)}')
    return samples, [layer['path'] for layer in recipe['layers']], mix_spell.source


def make(take, recipe):
    samples = read(take)
    if 'keep_ms' in recipe:
        samples = samples[:recipe['keep_ms'] * RATE // 1000]
    samples = samples / np.abs(samples).max()
    if recipe.get('onset'):
        level = np.abs(samples).max(axis=1)
        start = max(0, int(np.argmax(level > 0.1)) - LEAD)
        samples = samples[start:].copy()
        if start:
            samples[:LEAD] *= np.linspace(0, 1, LEAD)[:, None]
    if 'skip_ms' in recipe:
        samples = samples[recipe['skip_ms'] * RATE // 1000:].copy()
        samples[:LEAD] *= np.linspace(0, 1, LEAD)[:, None]
    samples = samples.copy()
    samples[-FADE:] *= np.linspace(1, 0, FADE)[:, None]
    if 'swell' in recipe:
        samples *= np.linspace(*recipe['swell'], len(samples))[:, None]
    # Beside others that take turns in one cue: made as loud as they are.
    return samples * recipe.get('level', 1.0)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    parser.add_argument('--from', dest='takes', required=True, type=Path)
    parser.add_argument('names', nargs='*', help='only these sounds')
    args = parser.parse_args()
    recipes = tomllib.loads((ROOT / 'scripts/audio/recipes.toml').read_text())['sounds']
    out = private_folder() / 'audio'
    if any((folder / '.git').exists() for folder in [out, *out.parents]):
        raise SystemExit(f'{out} is inside a Git checkout: these sounds must stay private')
    out.mkdir(parents=True, exist_ok=True)
    record_path = out / 'provenance.json'
    record = json.loads(record_path.read_text()) if record_path.exists() else {}
    for name, recipe in recipes.items():
        if args.names and name not in args.names:
            continue
        parts, find = recipe.get('blend'), args.takes.joinpath
        if 'composition' in recipe:
            samples, takes, find = composed(recipe['composition'])
            samples = samples * recipe.get('level', 1.0)
        else:
            takes = [part['take'] for part in parts] if parts else [recipe['take']]
            samples = blend(args.takes, parts) if parts else make(args.takes / takes[0], recipe)
        path = out / f'{name}.ogg'
        path.parent.mkdir(parents=True, exist_ok=True)
        with sf.SoundFile(path, 'w', RATE, 2, format='OGG', subtype='VORBIS',
                          compression_level=COMPRESSION) as file:
            # libsndfile overflows its stack on one long Vorbis write.
            for start in range(0, len(samples), 4096):
                file.write(samples[start:start + 4096])
        record[name] = {
            'take': ' + '.join(takes),
            'take_sha256': ' + '.join(digest(find(take)) for take in takes),
            'sha256': digest(path), 'bytes': path.stat().st_size,
            'length_ms': round(len(samples) / RATE * 1000),
        }
        print(f"{name}: {record[name]['length_ms']} ms, {path.stat().st_size:,} bytes")
    record_path.write_text(json.dumps(dict(sorted(record.items())), indent=2) + '\n')


if __name__ == '__main__':
    main()
