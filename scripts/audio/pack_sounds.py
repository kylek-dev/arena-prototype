#!/usr/bin/env python3
"""Pack the private game sounds into one bundle for the browser (ADR 0135).

scripts/build-web.sh runs this. It writes `web/public/assets/audio/` (ignored
by Git): `index.json`, and beside it one binary file of every sound that
assets/data/sounds.toml names, end to end, which the index cuts up; and the
same in `ui/` for the interface's, from assets/data/ui-sounds.json, and in
`ambience/` for the hub's, from assets/data/ambience.toml. The sounds come from
`$PITBORN_PRIVATE_ASSETS/audio/` (by default ../pitborn-assets beside the
repository). Without that folder, and always on a CI runner, whose build is
published as an artifact, the index names no bundle and the game is silent.
"""
import hashlib
import json
import os
import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
NAME = re.compile(r'[a-z0-9]+(-[a-z0-9]+)*(/[a-z0-9]+(-[a-z0-9]+)*)*')
# How far a sound may be from the length sounds.toml gives it.
TOLERANCE_MS = 5


def private_folder(environ=os.environ, root=ROOT):
    """The private assets' folder, whether or not it is there."""
    named = environ.get('PITBORN_PRIVATE_ASSETS')
    return Path(named).expanduser() if named else root.parent / 'pitborn-assets'


def ogg_length_ms(data):
    """The length of an Ogg Vorbis file, or None for anything else."""
    head = data.find(b'\x01vorbis', 0, 4096)
    last = data.rfind(b'OggS')
    if not data.startswith(b'OggS') or head < 0 or last + 14 > len(data):
        return None
    rate = int.from_bytes(data[head + 12:head + 16], 'little')
    samples = int.from_bytes(data[last + 6:last + 14], 'little')
    return samples * 1000 / rate if rate else None


def pack(sounds, source, out):
    """Write the index of `sounds` (name: its table) and the bundle of those
    found in `source` (None for none) to `out`; return the lines to print."""
    out.mkdir(parents=True, exist_ok=True)
    for old in out.glob('*.bin'):
        old.unlink()
    notes, parts, index, offset = [], [], {}, 0
    for name, sound in sorted(sounds.items()) if source else ():
        if not NAME.fullmatch(name):
            raise SystemExit(f'pack_sounds: bad sound name {name!r}')
        path = source / f'{name}.ogg'
        if not path.is_file():
            notes.append(f'Sounds: {path} is missing; that sound will be silent')
            continue
        data = path.read_bytes()
        length = ogg_length_ms(data)
        if length is None:
            notes.append(f'Sounds: {path} is not Ogg Vorbis; that sound will be silent')
            continue
        if abs(length - sound['length_ms']) > TOLERANCE_MS:
            notes.append(f"Sounds: {name} is {length:.0f} ms long, but the data "
                         f"says {sound['length_ms']}")
        index[name] = [offset, len(data)]
        parts.append(data)
        offset += len(data)
    bundle = None
    if parts:
        data = b''.join(parts)
        # Named by its content, so a browser never keeps an old one.
        bundle = f'sounds-{hashlib.sha256(data).hexdigest()[:12]}.bin'
        (out / bundle).write_bytes(data)
        notes.append(f'Sounds: packed {len(parts)} into {bundle} ({offset:,} bytes)')
    (out / 'index.json').write_text(
        json.dumps({'version': 1, 'bundle': bundle, 'bytes': offset, 'sounds': index}) + '\n')
    return notes


def main(environ=os.environ, root=ROOT):
    sounds = tomllib.loads((root / 'assets/data/sounds.toml').read_text())['sounds']
    source = private_folder(environ, root) / 'audio'
    if environ.get('CI') or environ.get('GITHUB_ACTIONS'):
        print('Sounds: none packed on a CI runner, so the game will be silent (ADR 0135)')
        source = None
    elif not source.is_dir():
        print(f'Sounds: no private folder at {source}, so the game will be silent (ADR 0135)')
        source = None
    out = root / 'web/public/assets/audio'
    notes = pack(sounds, source, out)
    # The interface's sounds (ADR 0197) are a bundle of their own: the pages
    # before the game need them, without the spells' megabytes.
    interface = root / 'assets/data/ui-sounds.json'
    if interface.is_file():
        table = json.loads(interface.read_text())['sounds']
        notes += pack({f'ui/{name}': sound for name, sound in table.items()}, source, out / 'ui')
    # The hub's (ADR 0199) too: only the hub fetches them.
    ambience = root / 'assets/data/ambience.toml'
    if ambience.is_file():
        table = tomllib.loads(ambience.read_text())['sounds']
        notes += pack(table, source, out / 'ambience')
    for note in notes:
        print(note)


if __name__ == '__main__':
    sys.exit(main())
