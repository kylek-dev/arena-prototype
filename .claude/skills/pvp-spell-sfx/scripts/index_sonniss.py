#!/usr/bin/env python3
"""Measures every recording of the licensed library once (pvp-spell-sfx skill).

    RUN="uv run --no-project --with numpy==2.2.6 --with soundfile==0.14.0 python"
    $RUN index_sonniss.py FOLDER_OR_ZIP...           # writes the index
    $RUN index_sonniss.py --find bone --soft         # softest moments first
    $RUN index_sonniss.py --fetch NAME=PART_OF_PATH  # unpacks one for the mixer

The index is `sonniss_index.json` beside the private assets, with a row for
each recording and its single `moments`. The index, and every recording, stay
outside the repository, and none may go to a generator: the licence forbids
it. `--fetch` writes NAME.wav (44.1 kHz) into `$PITBORN_LIBRARY`, which a
recipe names `sonniss/NAME.wav`.
"""
import argparse
import io
import json
import re
import sys
import zipfile
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
import soundfile as sf

import analyze_sfx as sfx

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / 'scripts/audio'))
from compose_sounds import LIBRARY  # noqa: E402
from pack_sounds import private_folder  # noqa: E402

INDEX = private_folder() / 'sonniss_index.json'
SECONDS = 60  # of a long recording; its overall numbers are of the first 15
WORKERS = 6


def outside_git(path):
    if any((folder / '.git').exists() for folder in [path, *path.parents]):
        raise SystemExit(f'{path} is inside a Git checkout: the library must stay outside')
    return path


def recordings(places):
    """(place, member or None) for every WAV, a name found twice only once."""
    seen = set()
    for place in map(Path, places):
        if place.suffix == '.zip':
            with zipfile.ZipFile(place) as file:
                names = [(name, name) for name in file.namelist()]
        else:
            names = [(str(path), None) for path in sorted(place.rglob('*'))]
        for name, member in names:
            leaf = Path(name).name
            if leaf.lower().endswith('.wav') and not leaf.startswith('._') and leaf not in seen:
                seen.add(leaf)
                yield (str(place), member) if member else (name, None)


def opened(place, member):
    if member is None:
        return place
    with zipfile.ZipFile(place) as file:
        return io.BytesIO(file.read(member))


def moments(x, most=10):
    """The loudest single events: where, how long, and how hard on the ear."""
    level = sfx.envelope(x)
    rise = level - np.r_[np.zeros(3), level[:-3]]
    found = []
    for i in np.argsort(rise)[::-1]:
        if len(found) == most or rise[i] < 0.1 * level.max():
            break
        if all(abs(i - j) > 60 for j in found):
            found.append(int(i))
    rows = []
    for i in sorted(found):
        start = max(0, i - 4)
        piece = level[start:start + 240]
        after = np.where(piece[piece.argmax():] < 0.06 * piece.max())[0]
        end = start + (piece.argmax() + after[0] if len(after) else len(piece))
        cut = x[start * sfx.STEP:end * sfx.STEP]
        if len(cut) < 1500:
            continue
        told = sfx.analyze(cut / np.abs(cut).max())
        rows.append({'at_s': round(start * sfx.STEP / sfx.RATE, 2), 'ms': told['duration_ms'],
                     'onset': told['onset_strength'], 'centroid': told['spectral_centroid_hz'],
                     'low': told['band_energy']['low'], **told['abrasion']})
    return rows


def row(job):
    place, member = job
    name = member or place
    try:
        x = sfx.load(opened(place, member), SECONDS)
    except Exception as wrong:  # one broken file must not end the run
        return {'path': name, 'error': str(wrong)[:80]}
    if np.abs(x).max() < 1e-4:
        return {'path': name, 'error': 'silent'}
    told = sfx.analyze(x[:15 * sfx.RATE])
    length = round(sf.info(opened(place, member)).duration * 1000)
    words = re.findall(r'[A-Za-z]{3,}', f'{Path(name).parent.name} {Path(name).stem}')
    return {
        'path': name, 'in': place if member else None, 'duration_ms': length,
        'peak_dbfs': told['peak_dbfs'], 'onset_strength': told['onset_strength'],
        'spectral_centroid_hz': told['spectral_centroid_hz'], 'low_pct': told['band_energy']['low'],
        'band_energy': told['band_energy'], 'abrasion': told['abrasion'],
        'tags': sorted({word.lower() for word in words}), 'moments': moments(x),
    }


def find(rows, words, soft):
    """Moments of the recordings whose path has every word."""
    hits = [(m, r) for r in rows if all(w.lower() in r['path'].lower() for w in words) for m in r.get('moments', ())]
    return sorted(hits, key=lambda hit: hit[0]['roughness'] * 4 + hit[0]['sharpness'] if soft else -hit[0]['onset'])


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    parser.add_argument('places', nargs='*')
    parser.add_argument('--find', nargs='+')
    parser.add_argument('--soft', action='store_true', help='the least abrasive first, else the sharpest attack')
    parser.add_argument('--fetch', nargs='+', metavar='NAME=PART')
    args = parser.parse_args()
    if args.places:
        outside_git(INDEX.parent)
        jobs = list(recordings(args.places))
        with ProcessPoolExecutor(WORKERS) as pool:
            rows = list(pool.map(row, jobs, chunksize=2))
        INDEX.write_text(json.dumps(rows, indent=1) + '\n')
        print(f'{INDEX}: {len(rows)} recordings, {sum("error" in r for r in rows)} unreadable')
        return
    rows = json.loads(INDEX.read_text())
    for moment, found in find(rows, args.find, args.soft)[:40] if args.find else ():
        print(json.dumps(moment), found['path'][-90:])
    for wanted in args.fetch or ():
        name, part = wanted.split('=', 1)
        match = [r for r in rows if part.lower() in r['path'].lower()]
        if len(match) != 1:
            raise SystemExit(f'{part}: {len(match)} recordings')
        x = sfx.load(opened(match[0]['in'] or match[0]['path'], match[0]['in'] and match[0]['path']), SECONDS)
        sf.write(outside_git(LIBRARY) / f'{name}.wav', x / max(1, np.abs(x).max()), sfx.RATE)
        print(f'sonniss/{name}.wav: {match[0]["path"]}')


if __name__ == '__main__':
    main()
