#!/usr/bin/env python3
"""Ship the finished weapons, each checked for the part that glows."""

import json
from pathlib import Path
import struct


# Finished weapons (built offline by scripts/finished_kit/weapon_build.py, tracked under assets/weapons/<id>/)
# ship as built: assets/weapons/<id>/<id>.glb -> web/public/assets/weapons/<id>.glb.
FINISHED = Path('assets/weapons')
TARGET = Path('web/public/assets/weapons')


def is_glow(name):
    """Whether a node named `name` is (part of) a weapon's glowing part."""
    return name == 'Glow' or name.startswith('Glow.')


def glow_parts(glb):
    """The names of a weapon GLB's glowing mesh nodes, reachable from its scene."""
    json_size = struct.unpack_from('<I', glb, 12)[0]
    document = json.loads(glb[20:20 + json_size])
    nodes = document['nodes']
    scene = document['scenes'][document.get('scene', 0)]
    found, todo = [], list(scene['nodes'])
    while todo:
        node = nodes[todo.pop()]
        if is_glow(node.get('name', '')) and 'mesh' in node:
            found.append(node['name'])
        todo.extend(node.get('children', []))
    return sorted(found)


def check_glow(name, glb):
    """Refuses a weapon without a marked glow part (ADR 0150)."""
    if not glow_parts(glb):
        raise ValueError(f'{name}: no Glow part: every weapon marks the part that glows '
                         '(scripts/weapons/mark_glow.py, docs/ART-PRODUCTION.md)')
    return glb


def finished_weapons(source=FINISHED, target=TARGET):
    """Copy every finished weapon GLB, and drop any other left by an older build; return the ids copied."""
    target.mkdir(parents=True, exist_ok=True)
    ids = []
    for folder in sorted(p for p in source.glob('*') if p.is_dir()):
        glb = folder / f'{folder.name}.glb'
        if not glb.is_file():
            raise ValueError(f'{folder}: {glb.name} is missing')
        data = glb.read_bytes()
        if data[:4] != b'glTF':
            raise ValueError(f'{glb}: not a GLB')
        check_glow(glb, data)
        (target / glb.name).write_bytes(data)
        ids.append(folder.name)
    for stale in target.glob('*.glb'):
        if stale.stem not in ids:
            stale.unlink()
    return ids


def main():
    for identifier in finished_weapons():
        print(f'Weapon asset: {TARGET / identifier}.glb (finished weapon, as built)')


if __name__ == '__main__':
    main()
