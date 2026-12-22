"""Place an already reduced and textured weapon GLB in the kit's grip-socket frame and write it as a game weapon
(one unskinned mesh, base colour and normal map as JPEG, like weapon_build.py). For a low-poly mesh whose normal map
was baked against its own vertex normals: they are carried over, never recomputed.
The model hangs point down (glTF -Y) with its cutting edge towards -X. Socket axes (ADR 0053): +Y along the grip
towards the blade, +Z the cutting edge, +X = Y x Z; both hands' sockets share them, so one model fits either hand.
python weapon_place.py LOW.glb NAME OUT.glb --length M --grip A,B [--grip-width F] [--hand F]
  --grip        where the grip starts and ends, as fractions of the length from the pommel's end
  --grip-width  thins the grip around its axis (a generated grip is thicker than a fist closes around)
  --hand        where the hand's centre holds, as a fraction of the grip from its pommel end (default 0.5)"""
import argparse
import io
import os
import sys
import tempfile
import numpy as np
from PIL import Image
from glbwriter import GLB
from gltfkit import read_glb, accessor


def image_bytes(j, buf, texture):
    v = j['bufferViews'][j['images'][j['textures'][texture]['source']]['bufferView']]; at = v.get('byteOffset', 0)
    return bytes(buf[at:at + v['byteLength']])


def place(P, N, length, grip, grip_width=1.0, hand=0.5):
    """Positions and normals from the hanging pose into the socket frame, in metres."""
    P = np.asarray(P, np.float64); N = np.asarray(N, np.float64); P = P * (length / np.ptp(P[:, 1]))
    top = P[:, 1].max(); along = (top - P[:, 1]) / length; a, b = grip
    inside = (along > a) & (along < b); axis = (P[inside][:, [0, 2]].min(0) + P[inside][:, [0, 2]].max(0)) / 2
    t = np.clip(np.minimum(along - a, b - along) / 0.02, 0, 1); f = 1 - (1 - grip_width) * t * t * (3 - 2 * t)  # eased in and out
    P = P.copy(); N = N.copy()
    P[:, [0, 2]] = axis + (P[:, [0, 2]] - axis) * f[:, None]; N[:, [0, 2]] /= f[:, None]
    N /= np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-20)
    P -= [axis[0], top - length * (a + (b - a) * hand), axis[1]]
    turn = lambda v: np.stack([-v[:, 2], -v[:, 1], -v[:, 0]], 1)
    return turn(P), turn(N)


def main():
    ap = argparse.ArgumentParser(); ap.add_argument('low'); ap.add_argument('name'); ap.add_argument('out')
    ap.add_argument('--length', type=float, required=True); ap.add_argument('--grip', required=True)
    ap.add_argument('--grip-width', type=float, default=1.0); ap.add_argument('--hand', type=float, default=0.5)
    o = ap.parse_args()
    j, buf = read_glb(o.low); pr = j['meshes'][0]['primitives'][0]; at = pr['attributes']
    P, N, UV = (accessor(j, buf, at[k]) for k in ('POSITION', 'NORMAL', 'TEXCOORD_0')); F = accessor(j, buf, pr['indices']).reshape(-1, 3)
    V, N = place(P, N, o.length, [float(x) for x in o.grip.split(',')], o.grip_width, o.hand)
    mat = j['materials'][pr['material']]; glb = GLB(f'pitborn weapon_place.py {o.name}')
    with tempfile.TemporaryDirectory() as tmp:
        def texture(index, suffix, jpeg):
            path = os.path.join(tmp, suffix + '.png'); Image.open(io.BytesIO(image_bytes(j, buf, index))).convert('RGB').save(path)
            return glb.texture(path, f'{o.name}_{suffix}', jpeg)
        base = texture(mat['pbrMetallicRoughness']['baseColorTexture']['index'], 'BaseColor', (90, 2))
        normal = texture(mat['normalTexture']['index'], 'Normal', (95, 0))
    m = glb.material(o.name, base, normal)
    glb.j['meshes'].append(dict(name=o.name, primitives=[glb.static_primitive(V, N, UV, F, m)]))
    glb.j['scenes'][0]['nodes'] = [glb.node(name=o.name, mesh=0)]; size = glb.write(o.out)
    fist = np.abs(V[:, 1]) < 0.035
    print('wrote %s: %.2f MB, %d triangles, %d vertices; Y %.3f..%.3f m, %.3f wide; in the fist %.1f x %.1f mm'
          % (o.out, size / 1e6, len(F), len(V), V[:, 1].min(), V[:, 1].max(), np.ptp(V[:, 2]), np.ptp(V[fist, 0]) * 1e3, np.ptp(V[fist, 2]) * 1e3))


if __name__ == '__main__':
    sys.exit(main())
