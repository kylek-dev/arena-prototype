#!/usr/bin/env python3
"""Prepare the original Blender export for the game without modifying its source."""

import json
from pathlib import Path
import struct


SOURCE = Path('assets/Verdant Eclipse.glb')
TARGET = Path('web/public/assets/weapons/verdant-eclipse.glb')
SCENE = 'VERDANT ECLIPSE | Legendary Warglaive'

# Every weapon marks the part a weapon glow draws (ADR 0150): mesh nodes named `Glow` or `Glow.<name>`.
# Finished weapons are marked in their own GLB (scripts/weapons/mark_glow.py). These two exports
# already model their glowing parts as separate nodes, so the adapters rename those `Glow.<name>`,
# leaving the sources untouched. Verdant Eclipse: both blades whole, with the jade faces, emerald
# channels, energy filaments and sigils laid on them (not the armoured roots or socket emeralds at
# the grip). Aetherthorn: its head, the six-sided power crystal.
GLOW_PARTS = {
    'verdant-eclipse': [
        f'{side} {part}{copy}'
        for side in ('Dawn', 'Dusk')
        for part in ('swept blade', 'jade face', 'emerald channel', 'energy filament',
                     'sigil 0', 'sigil 1', 'sigil 2', 'sigil 3')
        for copy in ('', '.001')
        if part != 'swept blade' or not copy
    ],
    'aetherthorn': ['Primary six sided power crystal'],
}


def is_glow(name):
    """Whether a node named `name` is (part of) a weapon's glowing part."""
    return name == 'Glow' or name.startswith('Glow.')


def mark_glow(nodes, parts):
    """Renames the nodes named in `parts` to `Glow.<name>`; every one must be there."""
    found = {node.get('name'): node for node in nodes}
    missing = [name for name in parts if name not in found]
    if missing:
        raise ValueError(f'Glow parts missing from the export: {missing}')
    for name in parts:
        found[name]['name'] = f'Glow.{name}'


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


def weapon_glb(source):
    magic, version, size = struct.unpack_from('<III', source)
    if magic != 0x46546C67 or version != 2 or size != len(source):
        raise ValueError('Expected a complete GLB 2.0 export')
    json_size, kind = struct.unpack_from('<II', source, 12)
    if kind != 0x4E4F534A:
        raise ValueError('Expected the first GLB chunk to contain JSON')
    document = json.loads(source[20:20 + json_size])
    scenes = [scene for scene in document['scenes'] if scene.get('name') == SCENE]
    if len(scenes) != 1:
        raise ValueError('Expected exactly one named Verdant Eclipse scene')
    nodes = document['nodes']
    # This export has flat mesh roots. Reject hierarchy changes rather than
    # accidentally copying a studio collection into the arena.
    roots = []
    for index in scenes[0]['nodes']:
        node = nodes[index]
        if node.get('name') == 'Backdrop' or 'camera' in node or 'KHR_lights_punctual' in node.get('extensions', {}):
            continue
        if 'children' in node or 'mesh' not in node:
            raise ValueError('Weapon export must contain flat mesh roots')
        roots.append(index)
    if not roots or not any(nodes[i].get('name') == 'Central handgrip' for i in roots):
        raise ValueError('Weapon export is missing its handgrip/geometry')
    # Keep mesh/accessor/buffer indices stable; unused mesh data is harmless.
    # Only the reachable weapon nodes enter the game scene.
    document['nodes'] = [dict(nodes[i]) for i in roots]
    mark_glow(document['nodes'], GLOW_PARTS['verdant-eclipse'])
    document['scenes'] = [{'name': 'Verdant Eclipse | Weapon only', 'nodes': list(range(len(roots)))}]
    document['scene'] = 0
    payload = json.dumps(document, separators=(',', ':')).encode()
    payload += b' ' * (-len(payload) % 4)
    tail = source[20 + json_size:]
    return struct.pack('<III', magic, version, 20 + len(payload) + len(tail)) + struct.pack('<II', len(payload), kind) + payload + tail


# Finished weapons (built offline by scripts/finished_kit/weapon_build.py, tracked under assets/weapons/<id>/)
# ship as built: assets/weapons/<id>/<id>.glb -> web/public/assets/weapons/<id>.glb.
FINISHED = Path('assets/weapons')


def finished_weapons(source=FINISHED, target=TARGET.parent):
    """Copy every finished weapon GLB; return the ids copied."""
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
    return ids


def main():
    TARGET.parent.mkdir(parents=True, exist_ok=True)
    for identifier in finished_weapons():
        print(f'Weapon asset: {TARGET.parent / identifier}.glb (finished weapon, as built)')
    TARGET.write_bytes(check_glow(TARGET.name, weapon_glb(SOURCE.read_bytes())))
    print(f'Weapon asset: {TARGET} (weapon-only scene; source unchanged)')
    target = TARGET.with_name('aetherthorn.glb')
    target.write_bytes(check_glow(target.name, staff_glb(Path('assets/Aetherthorn.glb').read_bytes())))
    print(f'Weapon asset: {target} (staff hierarchy only; source unchanged)')


def staff_glb(source):
    magic, version, size = struct.unpack_from('<III', source)
    if magic != 0x46546C67 or version != 2 or size != len(source):
        raise ValueError('Expected a complete GLB 2.0 export')
    json_size, kind = struct.unpack_from('<II', source, 12)
    if kind != 0x4E4F534A:
        raise ValueError('Expected a JSON first chunk')
    document = json.loads(source[20:20 + json_size])
    nodes = document['nodes']
    roots = [i for i, node in enumerate(nodes) if node.get('name') == 'Crystal Staff']
    if len(roots) != 1:
        raise ValueError('Expected exactly one Crystal Staff root')
    keep = []
    def visit(index):
        if index in keep:
            raise ValueError('Staff must be a tree')
        node = nodes[index]
        if 'camera' in node or 'KHR_lights_punctual' in node.get('extensions', {}):
            raise ValueError('Staff hierarchy must not contain studio lights/cameras')
        if any(word in node.get('name', '').lower() for word in ('plinth', 'backdrop', 'cube')):
            raise ValueError('Staff hierarchy contains presentation geometry')
        keep.append(index)
        for child in node.get('children', []):
            visit(child)
    visit(roots[0])
    names = {nodes[i].get('name') for i in keep}
    if not {'Primary six sided power crystal', 'Tapered lacquer shaft', 'Long wrapped handgrip'} <= names:
        raise ValueError('Staff is missing crystal, shaft or handgrip')
    remap = {old: new for new, old in enumerate(keep)}
    filtered = []
    for index in keep:
        node = dict(nodes[index])
        if 'children' in node:
            node['children'] = [remap[i] for i in node['children']]
        filtered.append(node)
    mark_glow(filtered, GLOW_PARTS['aetherthorn'])
    document['nodes'] = filtered
    document['scenes'] = [{'name': 'Aetherthorn | Weapon only', 'nodes': [0]}]
    document['scene'] = 0
    payload = json.dumps(document, separators=(',', ':')).encode()
    payload += b' ' * (-len(payload) % 4)
    tail = source[20 + json_size:]
    return struct.pack('<III', magic, version, 20 + len(payload) + len(tail)) + struct.pack('<II', len(payload), kind) + payload + tail


if __name__ == '__main__':
    main()
