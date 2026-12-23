"""Makes the finished female less muscular, in place: slimmer limbs, and softer muscles in her skin's pictures.

    python slim.py [--out DIR]      # DIR: only a look: the mesh's moves and the four pictures, nothing written to the kit

Each limb is drawn in towards its bones by `LIMBS`, by nothing at the shoulder and the hip, so chest, hands and feet
stay as they are; joints, weights, texture coordinates and the number of vertices too, so every clip, morph and hold
still fits. The pictures lose part of what is as wide as a muscle and keep what is as fine as a seam.

A kit that has been slimmed says so (`asset.extras.slimmed`) and is refused: start from the kit as it was. Run it after
mend.py, hips.py, shoulders.py and braid.py, which know the skin by where its vertices were (ADR 0178)."""
import io
import os
import sys

import numpy as np
from PIL import Image, ImageDraw
from scipy.ndimage import gaussian_filter

from gltfkit import accessor, read_glb
from mend import write

KIT = 'assets/characters/kits/meshy-human-female/meshy-human-female.glb'
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
# Bones of a limb, and how much of its width goes: (how far down the limb, share), the limb's bones each 1 long.
LIMBS = {('upperarm', 'lowerarm', 'hand'): ((0, 0), (.12, .02), (.40, .10), (.80, .08), (1, .06), (1.30, .07), (1.75, .03), (2, 0)),
         ('thigh', 'calf', 'foot'): ((0, .0), (.10, .03), (.35, .09), (.75, .08), (1, .04), (1.35, .06), (1.75, .03), (2, 0))}
MUCH = 1.8            # times those: the user's choice of 2026-12-22
# What is left of a muscle in the relief and in the colour, by the part of the body.
SOFT = {'Body_Chest': (.45, .6), 'Body_Abdomen': (.35, .5), 'Body_Shoulders': (.45, .5), 'Body_UpperArms': (.40, .45), 'Body_Forearms': (.45, .5),
        'Body_Knees': (.65, .6), 'Body_Calves': (.55, .5), 'Body_Shins': (.55, .5), 'Trunks': (.45, .6)}
# Her abs, in the skin's pictures (left, top, right, bottom): what is left of relief, of colour, and of lines as fine as a seam.
ABS, FLAT = (.185, .335, .575, .447), (.06, .10, .12)
SEAM = .012, .045     # of a picture's width: relief finer than the first is a seam and stays; colour wider than the second is her skin


def slimmed(V, W, names, world):
    """Where the vertices `V` go."""
    V = V.copy()
    for bones, keys in LIMBS.items():
        for s in 'lr':
            at = [world[names.index(f'{b}_{s}')][:3, 3] for b in bones]
            mine = sum(W[:, k] for k, n in enumerate(names) if n.endswith(f'_{s}') and n[:-2] in (*bones, 'ball', 'shoulder'))
            down, axis = np.full(len(V), np.inf), np.zeros_like(V)
            best = np.full(len(V), np.inf)
            for k, (a, b) in enumerate(zip(at, at[1:])):
                u = (V - a) @ (b - a) / ((b - a) @ (b - a))
                on = a + np.clip(u, 0, 1)[:, None] * (b - a)
                far = np.linalg.norm(V - on, axis=1)
                near = far < best
                best[near], down[near], axis[near] = far[near], k + np.clip(u[near], 0, 1), on[near]
            t, v = zip(*keys)
            share = MUCH * np.interp(down, t, v) * np.clip(mine, 0, 1)
            V -= (V - axis) * share[:, None]
    return V


def normals(V, faces):
    """Of the vertices, those at one place together, so that a seam between pieces stays smooth."""
    _, same = np.unique(np.round(V, 6), axis=0, return_inverse=True)
    same, total = same.ravel(), np.zeros((len(V), 3))
    face = np.cross(V[faces[:, 1]] - V[faces[:, 0]], V[faces[:, 2]] - V[faces[:, 0]])
    for k in range(3):
        np.add.at(total, same[faces[:, k]], face)
    total = total[same]
    return total / np.maximum(np.linalg.norm(total, axis=1), 1e-12)[:, None]


def covered(doc, blob, primitive, size):
    """The part of a picture that a piece of the body uses."""
    uv = accessor(doc, blob, primitive['attributes']['TEXCOORD_0']).astype(float) * size
    mask = Image.new('L', (size, size))
    draw = ImageDraw.Draw(mask)
    for t in accessor(doc, blob, primitive['indices']).astype(int).reshape(-1, 3):
        draw.polygon([tuple(uv[k]) for k in t], fill=255)
    return np.asarray(mask) > 0


def wide(x, mask, sigma):
    """`x` blurred within `mask` alone."""
    w = gaussian_filter(mask.astype(np.float32), sigma) + 1e-4
    return np.stack([gaussian_filter(x[..., k] * mask, sigma) / w for k in range(x.shape[2])], -1)


def softened(doc, blob, image, kind, pieces):
    """The picture with softer muscles where `pieces` use it."""
    view = doc['bufferViews'][doc['images'][image]['bufferView']]
    start = view.get('byteOffset', 0)
    x = np.asarray(Image.open(io.BytesIO(bytes(blob[start:start + view['byteLength']]))).convert('RGB')).astype(np.float32) / 255
    size = x.shape[0]
    total, keep = np.zeros((size, size), np.float32), np.zeros((size, size), np.float32)
    for name, primitive in pieces:
        m = covered(doc, blob, primitive, size)
        total += m
        keep += m * SOFT[name][kind]
    here = total > 0
    # from part to part, and to hands, feet and face, without an edge
    left = gaussian_filter(np.where(here, keep / np.maximum(total, 1), 1), size * .006)
    flat = np.zeros((size, size), np.float32)
    if doc['images'][image]['name'].startswith('Skin_'):
        a, b, c, d = (round(v * size) for v in ABS)
        flat[b:d, a:c] = 1
        flat = gaussian_filter(flat, size * .008)
    left = left * (1 - flat) + FLAT[kind] * flat
    if kind == 0:
        n = x * 2 - 1
        fine = n - gaussian_filter(n, (size * SEAM[0], size * SEAM[0], 0))
        n[..., :2] = (n[..., :2] - fine[..., :2]) * left[..., None] + fine[..., :2] * ((.35 + .65 * left) * (1 - flat) + FLAT[2] * flat)[..., None]
        n[..., 2] = np.sqrt(np.maximum(1 - (n[..., :2] ** 2).sum(-1), 0))
        return n * .5 + .5
    cloth = x.max(-1) < .36
    y = x.copy()
    for mask in (here & cloth, here & ~cloth):
        base = wide(x, mask, size * SEAM[1])
        y[mask] = (base + (x - base) * left[..., None])[mask]
    return y


def main():
    path = os.path.join(ROOT, KIT)
    doc, blob = read_glb(path)
    if 'slimmed' in doc['asset'].get('extras', {}):
        raise SystemExit(f'{KIT} is slimmed already: start from the one before it')
    skin, = doc['skins']
    names = [doc['nodes'][j]['name'] for j in skin['joints']]
    world = np.linalg.inv(accessor(doc, blob, skin['inverseBindMatrices']).reshape(-1, 4, 4).transpose(0, 2, 1).astype(float))
    moves, pieces = {}, {}
    for node in doc['nodes']:
        if 'mesh' in node and node['name'].startswith(('Body_', 'Trunks')):
            for n, p in enumerate(doc['meshes'][node['mesh']]['primitives']):
                get = lambda key: accessor(doc, blob, p['attributes'][key])  # noqa: B023, E731
                V, joints, weights = get('POSITION').astype(float), get('JOINTS_0').astype(int), get('WEIGHTS_0').astype(float)
                W = np.zeros((len(V), len(names)))
                for k in range(4):
                    np.add.at(W, (np.arange(len(V)), joints[:, k]), weights[:, k])
                moves[node['name'], n] = V, slimmed(V, W, names, world)
                if node['name'] in SOFT:
                    pieces.setdefault(p['material'], []).append((node['name'], p))
    pictures = {}
    for material, used in pieces.items():
        m = doc['materials'][material]
        for kind, texture in ((0, m['normalTexture']), (1, m['pbrMetallicRoughness']['baseColorTexture'])):
            image = doc['textures'][texture['index']]['source']
            pictures[image] = softened(doc, blob, image, kind, used)
    for name, (a, b) in moves.items():
        d = np.linalg.norm(a - b, axis=1)
        print(f'{name[0]} {name[1]}: moved up to {1000 * d.max():.1f} mm')
    if '--out' in sys.argv:
        out = sys.argv[sys.argv.index('--out') + 1]
        os.makedirs(out, exist_ok=True)
        np.savez(os.path.join(out, 'moves.npz'), before=np.concatenate([a for a, _ in moves.values()]), after=np.concatenate([b for _, b in moves.values()]))
        for image, y in pictures.items():
            Image.fromarray((np.clip(y, 0, 1) * 255 + .5).astype(np.uint8)).save(os.path.join(out, doc['images'][image]['name'] + '.png'))
        return
    views = {}
    for node in doc['nodes']:
        for n, p in enumerate(doc['meshes'][node['mesh']]['primitives'] if 'mesh' in node else ()):
            if (node['name'], n) not in moves:
                continue
            a, b = moves[node['name'], n]
            faces = accessor(doc, blob, p['indices']).astype(int).reshape(-1, 3)
            normal = accessor(doc, blob, p['attributes']['NORMAL']).astype(float)
            normal = normal + (normals(b, faces) - normals(a, faces))   # the shading it had, turned as the skin turned
            normal /= np.linalg.norm(normal, axis=1)[:, None]
            for key, value in (('POSITION', b), ('NORMAL', normal)):
                at = doc['accessors'][p['attributes'][key]]
                view = doc['bufferViews'][at['bufferView']]
                assert at['componentType'] == 5126 and not at.get('byteOffset') and not view.get('byteStride') and view['byteLength'] == 12 * len(b)
                views[at['bufferView']] = value.astype(np.float32).tobytes()
                if 'min' in at:
                    at['min'], at['max'] = (f(value.astype(np.float32), 0).tolist() for f in (np.min, np.max))
    for image, y in pictures.items():
        packed = io.BytesIO()
        Image.fromarray((np.clip(y, 0, 1) * 255 + .5).astype(np.uint8)).save(packed, 'JPEG', quality=92, subsampling=0, optimize=True)
        views[doc['images'][image]['bufferView']] = packed.getvalue()
    doc['asset'].setdefault('extras', {})['slimmed'] = MUCH
    print(f'{KIT}: {write(path, doc, blob, views):,} bytes')


if __name__ == '__main__':
    main()
