"""Puts a face that moves into a finished kit, in place, after mend.py (ADR 0143).

    python face.py [human-female]

The face was made with the user in a live Blender, 2026-12-19, and is kept in the art workspace
(`$PITBORN_STANCES`, by default ~/dev/pitborn-gen/nightblade/stances-live): face-<body>.npz, the shapes and
textures as accepted, with the scripts that made them. This carries them over:

- **Eyes**: a clean white (the old one had the skin's and the iris' colours at its edges), its outer corner tucked
  under the skin, and shapes that look left, right, down and up and go back as the lids shut.
- **Eyelids**: a new piece, the lids' own skin, open at rest; `Shut` closes them and `LidMid` keeps them on the
  eyeball half way.
- **Head**: the painted brows taken off the skin; shapes for the cheeks of a blink and for the mouth, whose inner
  strip is dark.
- **Brows**: strokes in place of flat bands, tinted by the hair as before. Bold and Fine are Natural's strokes on a
  wider and a narrower band. `BrowUp` raises them.
- **Nodes** under the head that a clip moves (`CONTROLS`), which the client turns into the shapes' weights
  (`crates/arena-client/src/face.rs`, which has the same orders).

The shapes of the face presets and the ear fold stay first and as they were. Running it twice changes nothing."""
import io
import json
import os
import sys

import cv2
import numpy as np
from PIL import Image

from bodies import BODIES
from gltfkit import read_glb, write_glb
from mend import KITS

SOURCE = os.path.expanduser(os.environ.get('PITBORN_STANCES', '~/dev/pitborn-gen/nightblade/stances-live'))
CONTROLS = ('face_eyes', 'face_mouth', 'face_brow')
HEAD = ('Blink', 'MouthOpen', 'MouthPress', 'SmirkL', 'SmirkR')
EYES = ('LookLeft', 'LookRight', 'LookDown', 'LookUp', 'Forward', 'Tuck', 'Dim')
LIDS = ('Shut', 'LidMid')
BROWS = ('Brows_Natural', 'Brows_Bold', 'Brows_Fine')
WIDER = {'Brows_Natural': 1.0, 'Brows_Bold': 1.35, 'Brows_Fine': 0.68}
FLOAT, SHORT = 5126, 5123


def gltf_axes(v):
    return np.stack([v[..., 0], v[..., 2], -v[..., 1]], -1)


class Kit:
    def __init__(self, path):
        self.doc, self.bin = read_glb(path)

    def node(self, name):
        return next((n for n in self.doc['nodes'] if n.get('name') == name), None)

    def view(self, data):
        self.bin.extend(b'\0' * (-len(self.bin) % 4))
        self.doc['bufferViews'].append({'buffer': 0, 'byteOffset': len(self.bin), 'byteLength': len(data)})
        self.bin.extend(data)
        return len(self.doc['bufferViews']) - 1

    def add(self, values, kind=FLOAT, bounds=False):
        values = np.asarray(values, {FLOAT: '<f4', SHORT: '<u2'}[kind])
        shape = {1: 'SCALAR', 2: 'VEC2', 3: 'VEC3', 4: 'VEC4'}[1 if values.ndim == 1 else values.shape[1]]
        entry = {'bufferView': self.view(values.tobytes()), 'componentType': kind, 'count': len(values), 'type': shape}
        if bounds:
            entry |= {'min': values.min(0).tolist(), 'max': values.max(0).tolist()}
        self.doc['accessors'].append(entry)
        return len(self.doc['accessors']) - 1

    def image(self, name, pixels, quality=None):
        """The image `name` (made if new): a JPEG of that quality, or a PNG."""
        out = io.BytesIO()
        picture = Image.fromarray((np.clip(pixels, 0, 1) * 255 + .5).astype(np.uint8))
        picture.save(out, *(('JPEG',) if quality else ('PNG',)), **({'quality': quality} if quality else {'optimize': True}))
        found = next((i for i in self.doc['images'] if i['name'] == name), None)
        if found is None:
            found = {'name': name}
            self.doc['images'].append(found)
            self.doc['textures'].append({'sampler': 0, 'source': len(self.doc['images']) - 1})
        found |= {'bufferView': self.view(out.getvalue()), 'mimeType': 'image/jpeg' if quality else 'image/png'}
        return next(i for i, t in enumerate(self.doc['textures']) if self.doc['images'][t['source']]['name'] == name)

    def material(self, name, value):
        names = [m['name'] for m in self.doc['materials']]
        if name not in names:
            self.doc['materials'].append({})
            names.append(name)
        self.doc['materials'][names.index(name)] = {'name': name, **value}
        return names.index(name)

    def tidy(self):
        """Drops what nothing refers to any more."""
        doc, data = self.doc, self.bin
        used = {}
        take = lambda i: used.setdefault(i, len(used))
        for mesh in doc['meshes']:
            for p in mesh['primitives']:
                p['indices'] = take(p['indices'])
                for table in (p['attributes'], *p.get('targets', ())):
                    for key in table:
                        table[key] = take(table[key])
        for skin in doc['skins']:
            skin['inverseBindMatrices'] = take(skin['inverseBindMatrices'])
        for animation in doc['animations']:
            for s in animation['samplers']:
                s['input'], s['output'] = take(s['input']), take(s['output'])
        doc['accessors'] = [doc['accessors'][i] for i in used]
        views, seen, out = [], {}, bytearray()
        for owner in (*doc['accessors'], *doc['images']):
            old = owner['bufferView']
            if old not in seen:
                v = dict(doc['bufferViews'][old])
                start = v.get('byteOffset', 0)
                out.extend(b'\0' * (-len(out) % 4))
                v['byteOffset'] = len(out)
                out.extend(data[start:start + v['byteLength']])
                seen[old] = len(views)
                views.append(v)
            owner['bufferView'] = seen[old]
        doc['bufferViews'], self.bin = views, out


def targets(kit, part, d, keys, deltas, normals=False, keep=0):
    """Gives every primitive of the mesh `part` the shapes `keys` after its first `keep`."""
    mesh, start = kit.doc['meshes'][kit.node(part)['mesh']], 0
    for p in mesh['primitives']:
        n = kit.doc['accessors'][p['attributes']['POSITION']]['count']
        p['targets'] = p.get('targets', [])[:keep]
        for key in keys:
            position, normal = deltas(key)
            target = {'POSITION': kit.add(gltf_axes(position[start:start + n]), bounds=True)}
            if normals:
                target['NORMAL'] = kit.add(gltf_axes(normal[start:start + n]))
            p['targets'].append(target)
        start += n
    assert start == len(d[f'{part}/co']), part
    names = mesh.get('extras', {}).get('targetNames', [])[:keep]
    mesh['extras'] = {'targetNames': [*names, *keys]}
    mesh.pop('weights', None)


def band(strokes, wider):
    """The strokes on a band `wider` times as high round the middle of each column."""
    if wider == 1:
        return strokes
    alpha = strokes[..., 3]
    rows = np.arange(alpha.shape[0], dtype=np.float32)[:, None]
    weight = alpha.sum(0)
    on = np.where(weight > .5)[0]
    middle = (alpha * rows).sum(0)[on] / weight[on]
    fit = np.polyval(np.polyfit(on, middle, 4), np.arange(alpha.shape[1])).astype(np.float32)
    fit = np.interp(np.arange(alpha.shape[1]), on, fit[on]).astype(np.float32)
    y = fit[None] + (rows - fit[None]) / wider
    x = np.broadcast_to(np.arange(alpha.shape[1], dtype=np.float32)[None], y.shape)
    return cv2.remap(strokes.astype(np.float32), x.copy(), y.astype(np.float32), cv2.INTER_LINEAR,
                     borderMode=cv2.BORDER_CONSTANT)


def give(name):
    spec = BODIES[name]
    folder = os.path.join(KITS, spec['kit_id'])
    path = os.path.join(folder, spec['kit_id'] + '.glb')
    kit, d = Kit(path), np.load(os.path.join(SOURCE, f"face-{name.split('-')[-1]}.npz"))
    doc = kit.doc
    plain = lambda texture, **more: {'pbrMetallicRoughness': {
        'metallicFactor': 0.0, 'roughnessFactor': 0.9, 'baseColorFactor': [1, 1, 1, 1],
        'baseColorTexture': {'index': texture}}, **more}
    shape = lambda part: lambda key: (d[f'{part}/key/{key}'] - d[f'{part}/co'],
                                      d[f'{part}/normal/{key}'] - d[f'{part}/normal/Basis']
                                      if f'{part}/normal/{key}' in d else None)

    # The head. Its last strip of faces is the mouth's inside.
    kit.image('Skin_Head_BaseColor', d['image/Skin_Head_Clean'][..., :3], 92)
    inner = kit.material('Mouth_Dark', {'pbrMetallicRoughness': {
        'metallicFactor': 0.0, 'roughnessFactor': 0.9, 'baseColorFactor': [0.018, 0.004, 0.004, 1]}})
    doc['meshes'][kit.node('Body_Head')['mesh']]['primitives'][-1]['material'] = inner
    targets(kit, 'Body_Head', d, HEAD, shape('Body_Head'), keep=4)

    # The brows: one geometry, three bands of strokes.
    for part in BROWS:
        kit.image(f'{part}_BaseColor', band(d['image/Brows_Strokes'], WIDER[part]))
        targets(kit, part, d, ('BrowUp',), shape('Brows_Natural'), keep=3)

    # The eyes, flush with their lids.
    kit.image('Eye_White_BaseColor', d['image/Eye_White_Clean'][..., :3], 92)
    flush, start = shape('Eyes')('Flush'), 0
    for p in doc['meshes'][kit.node('Eyes')['mesh']]['primitives']:
        n = doc['accessors'][p['attributes']['POSITION']]['count']
        p['attributes']['POSITION'] = kit.add(gltf_axes((d['Eyes/co'] + flush[0])[start:start + n]), bounds=True)
        start += n
    targets(kit, 'Eyes', d, EYES, shape('Eyes'), normals=True)

    # The lids, open at rest, on the head's joint.
    lids, opened = shape('Eyelids'), d['Eyelids/key/Open']
    skin = kit.material('Eyelid', plain(kit.image('Eyelid_BaseColor', d['image/Eyelid_Skin'][..., :3], 92)))
    uv = np.zeros((len(opened), 2))
    uv[d['Eyelids/tri'].ravel()] = d['Eyelids/triuv'].reshape(-1, 2)
    joints = [doc['nodes'][j]['name'] for j in doc['skins'][0]['joints']]
    held = np.zeros((len(opened), 4))
    weight = held.copy()
    held[:, 0], weight[:, 0] = joints.index('Head'), 1
    mesh = {'name': 'Eyelids', 'primitives': [{
        'attributes': {'POSITION': kit.add(gltf_axes(opened), bounds=True),
                       'NORMAL': kit.add(gltf_axes(d['Eyelids/normal/Open'])),
                       'TEXCOORD_0': kit.add(np.stack([uv[:, 0], 1 - uv[:, 1]], 1)),
                       'JOINTS_0': kit.add(held, SHORT), 'WEIGHTS_0': kit.add(weight)},
        'indices': kit.add(d['Eyelids/tri'].ravel(), SHORT), 'material': skin}]}
    if kit.node('Eyelids'):
        doc['meshes'][kit.node('Eyelids')['mesh']] = mesh
    else:
        doc['meshes'].append(mesh)
        doc['nodes'].append({'name': 'Eyelids', 'mesh': len(doc['meshes']) - 1, 'skin': 0})
        eyes = doc['nodes'].index(kit.node('Eyes'))
        for owner in (*doc['nodes'], *doc['scenes']):
            for key in ('children', 'nodes'):
                if eyes in owner.get(key, ()):
                    owner[key].append(len(doc['nodes']) - 1)
    targets(kit, 'Eyelids', d, LIDS, lambda key: tuple(
        -v for v in lids('Open')) if key == 'Shut' else lids(key), normals=True)

    for control in CONTROLS:
        if not kit.node(control):
            doc['nodes'].append({'name': control, 'translation': [0.0, 0.0, 0.0]})
            kit.node('Head')['children'].append(len(doc['nodes']) - 1)
    kit.tidy()
    write_glb(path, doc, kit.bin)

    manifest = os.path.join(folder, 'kit.json')
    with open(manifest) as f:
        entry = json.load(f)
    entry['materials']['Eyelid'] = {'tint': 'skin'}
    entry['triangles']['Eyelids'] = len(d['Eyelids/tri'])
    with open(manifest, 'w') as f:
        json.dump(entry, f, indent=1)
    print(f"{spec['kit_id']}: {os.path.getsize(path):,} bytes")


if __name__ == '__main__':
    for each in sys.argv[1:] or ['human-female']:
        give(each)
