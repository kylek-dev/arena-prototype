"""Make an undead kit from a finished human kit (runs in Blender 5.3's Python).

    blender -b --factory-startup --python make_undead.py -- BODY VARIANT OUT_DIR
    blender -b --factory-startup --python make_undead.py -- install BODY KIT_DIR

BODY is `male` or `female`; VARIANT a key of `VARIANTS`. Writes
`OUT_DIR/meshy-undead-BODY.glb`. The skeleton, clips, regions, sockets, morph
targets and UVs are the human kit's: the mesh is only drawn in (never out, so
every armour piece fitted to the human still covers it), and the skin, head,
underclothes and eyes are repainted. Everything is painted in 3D (each texel
knows where on the body it lies), so nothing breaks at a UV seam.
"""
import json
import os
import sys
import tempfile

import bpy
import numpy as np
from mathutils import kdtree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import undeadlib as U  # noqa: E402
import bake_ao  # noqa: E402

REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..'))


def hexrgb(h):
    return np.array([int(h[i:i + 2], 16) / 255 for i in (1, 3, 5)], np.float32)


# Every palette swatch (docs/palette.json); every painted colour blends these.
with open(os.path.join(REPO, 'docs', 'palette.json')) as _f:
    P = {s['id']: hexrgb(s['hex']) for f in json.load(_f)['families'] for s in f.get('swatches', [])}


def col(swatch):
    """A swatch by id, or an already blended colour."""
    return P[swatch] if isinstance(swatch, str) else swatch


def mix(*stops):
    """(weight, swatch) pairs averaged: a blend whose anchors are swatches."""
    total = sum(w for w, _ in stops)
    return sum(w * col(s) for w, s in stops) / total


# Each prototype: a skin ramp (shadow → light), how gaunt, which wounds,
# the eye glow and the cloth.

# ---------------------------------------------------------------- noise

def _hash(ix, iy, iz, seed):
    h = (ix * 73856093) ^ (iy * 19349663) ^ (iz * 83492791) ^ (seed * 2654435761)
    h = (h ^ (h >> 13)) * 1274126177
    h = h ^ (h >> 16)
    return (h & 0xFFFF).astype(np.float32) / 65535.0


def value_noise(p, scale, seed=0):
    q = p * scale
    i = np.floor(q).astype(np.int64)
    f = q - i
    f = f * f * (3 - 2 * f)
    out = 0
    for dx in (0, 1):
        for dy in (0, 1):
            for dz in (0, 1):
                w = ((f[..., 0] if dx else 1 - f[..., 0]) * (f[..., 1] if dy else 1 - f[..., 1])
                     * (f[..., 2] if dz else 1 - f[..., 2]))
                out = out + w * _hash(i[..., 0] + dx, i[..., 1] + dy, i[..., 2] + dz, seed)
    return out


def fbm(p, scale, octaves=4, seed=0):
    total, amp, norm = 0, 1.0, 0
    for o in range(octaves):
        total = total + amp * value_noise(p, scale * 2 ** o, seed + o * 17)
        norm += amp
        amp *= 0.5
    return total / norm


def smooth(e0, e1, x):
    t = np.clip((x - e0) / (e1 - e0), 0, 1)
    return t * t * (3 - 2 * t)


def ramp(t, stops):
    """Piecewise blend through palette swatches at even steps."""
    cols = np.stack([P[s] if isinstance(s, str) else s for s in stops])
    t = np.clip(t, 0, 1) * (len(cols) - 1)
    i = np.minimum(np.floor(t).astype(int), len(cols) - 2)
    f = (t - i)[..., None]
    return cols[i] * (1 - f) + cols[i + 1] * f


def lay(img, color, alpha):
    a = np.clip(alpha, 0, 1)[..., None]
    return img * (1 - a) + np.asarray(color, np.float32) * a


# ---------------------------------------------------------------- images

def decode(data):
    with tempfile.NamedTemporaryFile(suffix='.img', delete=False) as f:
        f.write(data)
        name = f.name
    image = bpy.data.images.load(name)
    w, h = image.size
    px = np.empty(w * h * 4, np.float32)
    image.pixels.foreach_get(px)
    bpy.data.images.remove(image)
    os.unlink(name)
    return px.reshape(h, w, 4)[::-1].copy()  # top row first, as UVs run


def encode(rgba, fmt):
    h, w = rgba.shape[:2]
    image = bpy.data.images.new('out', w, h, alpha=fmt == 'PNG')
    image.pixels.foreach_set(np.ascontiguousarray(rgba[::-1]).ravel().astype(np.float32))
    suffix = '.png' if fmt == 'PNG' else '.jpg'
    name = tempfile.mktemp(suffix=suffix)
    # A plain save: no view transform is applied to the texels.
    image.file_format = fmt
    image.filepath_raw = name
    image.save(filepath=name, quality=90)
    data = open(name, 'rb').read()
    os.unlink(name)
    bpy.data.images.remove(image)
    return data


# ---------------------------------------------------------------- body frame

class Frame:
    """Where the parts of this body are, measured on its own mesh."""

    def __init__(self, glb):
        self.names, self.at, self.kids = U.joints(glb)
        eyes = [glb.accessor(p['attributes']['POSITION']) for m, p, mat in U.primitives(glb) if mat == 'Eye_Iris']
        self.eye = [e.mean(0) for e in eyes]
        self.eye.sort(key=lambda e: -e[0])  # left (+x) first
        head = np.concatenate([glb.accessor(p['attributes']['POSITION'])
                               for m, p, mat in U.primitives(glb) if m == 'Body_Head' and mat == 'Skin_Head'])
        self.head = head
        ey = self.eye[0][1]
        # The mouth: the deepest point of the face's midline below the nose.
        mid = head[(np.abs(head[:, 0]) < 0.006) & (head[:, 2] > 0.02)]
        band = mid[(mid[:, 1] < ey - 0.05) & (mid[:, 1] > ey - 0.10)]
        order = np.argsort(band[:, 1])
        ys, zs = band[order, 1], band[order, 2]
        best = None
        for k in range(1, len(ys) - 1):
            lo, hi = zs[max(0, k - 6):k].max(initial=-1), zs[k + 1:k + 7].max(initial=-1)
            depth = min(lo, hi) - zs[k]
            if best is None or depth > best[0]:
                best = (depth, ys[k], zs[k])
        self.mouth = np.array([0.0, best[1], best[2]])
        self.chin = mid[:, 1].min()
        print('frame: eyes', np.round(self.eye, 3), 'mouth', np.round(self.mouth, 3))

    def segment(self, joint):
        """The bone of `joint` as a segment (start, end), or None."""
        base = joint.replace('_twist_01', '').replace('_twist_02', '').replace('_twistCor_01', '')
        chain = {'upperarm': 'lowerarm', 'lowerarm': 'hand', 'thigh': 'calf', 'calf': 'foot'}
        for a, b in chain.items():
            for side in ('_l', '_r'):
                if base == a + side:
                    return self.at[base], self.at[b + side]
        spine = {'spine_01': 'spine_02', 'spine_02': 'spine_03', 'spine_03': 'neck_01',
                 'neck_01': 'Head', 'pelvis': 'spine_01'}
        if base in spine:
            return self.at[base], self.at[spine[base]]
        return None


# How far each bone's flesh is drawn in toward it (1 = unchanged), at gaunt 1.
SHRINK = {'upperarm': 0.76, 'lowerarm': 0.78, 'thigh': 0.84, 'calf': 0.78,
          'spine_01': 0.8, 'spine_02': 0.9, 'spine_03': 0.97, 'neck_01': 0.78, 'pelvis': 0.93}


def shrink_of(joint, gaunt):
    base = joint.replace('_twist_01', '').replace('_twist_02', '').replace('_twistCor_01', '')
    key = base[:-2] if base.endswith(('_l', '_r')) else base
    s = SHRINK.get(key)
    if s is None:
        return 1.0
    return max(0.6, 1 - (1 - s) * gaunt)


def closest_on(a, b, p):
    d = b - a
    t = np.clip(((p - a) @ d) / max(d @ d, 1e-9), 0, 1)
    return a + t[:, None] * d


def wither(glb, frame, gaunt):
    """Draw the flesh in toward the bones (limbs, waist, neck) and hollow the
    cheeks. Vertices at one place move together whatever mesh they are in."""
    body = {'Body_Neck', 'Body_Chest', 'Body_Abdomen', 'Body_Shoulders', 'Body_UpperArms',
            'Body_Forearms', 'Body_Hands', 'Body_Knees', 'Body_Calves', 'Body_Shins', 'Body_Feet',
            'Body_Head', 'Trunks'}
    entries = []
    for mesh, prim, mat in U.primitives(glb):
        if mesh not in body:
            continue
        p = glb.accessor(prim['attributes']['POSITION']).astype(np.float64)
        j = glb.accessor(prim['attributes']['JOINTS_0']).astype(int)
        w = glb.accessor(prim['attributes']['WEIGHTS_0']).astype(np.float64)
        w = w / np.maximum(w.sum(1, keepdims=True), 1e-9)
        moved = np.zeros_like(p)
        for k in range(4):
            target = p.copy()
            for jid in np.unique(j[:, k]):
                name = frame.names[jid]
                seg = frame.segment(name)
                s = shrink_of(name, gaunt)
                if seg is None or s >= 1:
                    continue
                sel = j[:, k] == jid
                c = closest_on(np.asarray(seg[0], float), np.asarray(seg[1], float), p[sel])
                target[sel] = c + (p[sel] - c) * s
            moved += w[:, k:k + 1] * target
        # Hollow cheeks: under the cheekbone, beside the mouth.
        ey, my = frame.eye[0][1], frame.mouth[1]
        n = glb.accessor(prim['attributes']['NORMAL']).astype(np.float64)
        ax = np.abs(p[:, 0])
        cheek = (smooth(ey - 0.012, ey - 0.032, p[:, 1]) * smooth(my - 0.02, my + 0.0, p[:, 1])
                 * smooth(0.022, 0.04, ax) * smooth(0.078, 0.058, ax) * smooth(0.0, 0.03, p[:, 2] - frame.head[:, 2].min()))
        if mesh == 'Body_Head':
            moved -= n * (0.0055 * gaunt * cheek)[:, None]
        entries.append((prim, p, moved - p))
    # Average the move of every vertex sharing a place (region seams).
    allp = np.concatenate([e[1] for e in entries])
    alld = np.concatenate([e[2] for e in entries])
    key = np.round(allp * 20000).astype(np.int64)
    _, inv = np.unique(key, axis=0, return_inverse=True)
    inv = inv.ravel()
    acc = np.zeros((inv.max() + 1, 3))
    cnt = np.zeros(inv.max() + 1)
    np.add.at(acc, inv, alld)
    np.add.at(cnt, inv, 1)
    alld = acc[inv] / cnt[inv, None]
    at = 0
    head_moves = []
    for prim, p, _ in entries:
        d = alld[at:at + len(p)]
        at += len(p)
        glb.set_positions(prim['attributes']['POSITION'], p + d)
        head_moves.append((p, d))
    # Brows, beards and stubble ride the face they lie on.
    tree_pts = np.concatenate([p for p, _ in head_moves])
    tree_d = np.concatenate([d for _, d in head_moves])
    face = tree_pts[:, 1] > frame.chin - 0.06
    pts, ds = tree_pts[face], tree_d[face]
    tree = kdtree.KDTree(len(pts))
    for i, q in enumerate(pts):
        tree.insert(q, i)
    tree.balance()
    for mesh, prim, mat in U.primitives(glb):
        if not mesh.startswith(('Brows_', 'Beard_')):
            continue
        p = glb.accessor(prim['attributes']['POSITION']).astype(np.float64)
        d = np.array([ds[tree.find(q)[1]] for q in p])
        glb.set_positions(prim['attributes']['POSITION'], p + d)


# ---------------------------------------------------------------- paint

# ---------------------------------------------------------------- recipes

# Each prototype: a skin ramp from shadow to light (cool shadows, warmer
# lights, as hand-painted fantasy skin is), where the blood settled, how
# gaunt, which wounds, the eye glow and the cloth.
VARIANTS = {
    'gravebound': dict(
        label='Gravebound',
        ramp=[mix((2, 'arcane-1'), (1, 'night-2')), mix((2, 'night-6'), (1, 'leaf-1')),
              mix((3, 'stone-3'), (2, 'leaf-2'), (1, 'sand-3')), mix((3, 'stone-6'), (2, 'leaf-6'), (1, 'sand-5')),
              mix((3, 'sand-6'), (1, 'leaf-7'))],
        bruise=mix((2, 'arcane-1'), (1, 'ember-1')), veins=mix((1, 'arcane-1'), (1, 'night-4')),
        gaunt=1.1, wounds=['ribs_l', 'cheek_l'],
        eye=('gold-6', 'leaf-5'), sclera='obsidian-1',
        cloth=[mix((1, 'sand-1'), (1, 'wood-1')), 'wood-2', mix((2, 'wood-2'), (1, 'sand-4')), 'sand-5'],
        patch=['night-4', 'night-7', 'night-9']),
    'hollow': dict(
        label='Hollow',
        ramp=[mix((2, 'night-1'), (1, 'arcane-1')), mix((2, 'night-5'), (1, 'arcane-2')),
              mix((2, 'stone-2'), (1, 'night-9')), mix((2, 'stone-6'), (1, 'night-10')),
              mix((3, 'stone-7'), (1, 'sky-7'))],
        bruise=mix((1, 'arcane-2'), (1, 'night-4')), veins='arcane-2',
        gaunt=1.35, wounds=['cheek_l', 'ribs_r', 'forearm_r', 'shin_l'],
        eye=('sky-7', 'teal-4'), sclera='obsidian-1',
        cloth=['obsidian-3', 'night-4', 'night-7', 'night-9'],
        patch=[mix((1, 'ember-1'), (1, 'obsidian-3')), 'ember-1', 'ember-2']),
    'wight': dict(
        label='Pale wight',
        ramp=[mix((2, 'arcane-1'), (1, 'obsidian-3')), mix((1, 'obsidian-7'), (1, 'arcane-2')),
              mix((3, 'obsidian-11'), (1, 'stone-3')), mix((3, 'stone-7'), (1, 'obsidian-11')),
              mix((3, 'sand-8'), (1, 'stone-7'))],
        bruise=mix((1, 'arcane-2'), (1, 'ember-1')), veins='arcane-2',
        gaunt=0.9, wounds=['stitches', 'cheek_l_small'],
        eye=('ember-5', 'ember-4'), sclera='obsidian-1',
        cloth=['ember-1', mix((2, 'ember-1'), (1, 'ember-2')), 'ember-2', mix((2, 'ember-3'), (1, 'sand-4'))],
        patch=['sand-2', 'sand-3', 'sand-4']),
}


# ---------------------------------------------------------------- painting tools

def box_blur(img, mask, r):
    """Blur of a texture over its covered texels only (two box passes)."""
    def once(a, r):
        c = np.cumsum(np.pad(a, ((r + 1, r), (0, 0)) + ((0, 0),) * (a.ndim - 2), mode='edge'), 0)
        a = (c[2 * r + 1:] - c[:-2 * r - 1]) / (2 * r + 1)
        c = np.cumsum(np.pad(a, ((0, 0), (r + 1, r)) + ((0, 0),) * (a.ndim - 2), mode='edge'), 1)
        return (c[:, 2 * r + 1:] - c[:, :-2 * r - 1]) / (2 * r + 1)
    m = mask.astype(np.float32)
    w = m if img.ndim == 2 else m[..., None]
    num, den = img * w, m
    for _ in range(2):
        num, den = once(num, r), once(den, r)
    den = den if img.ndim == 2 else den[..., None]
    return num / np.maximum(den, 1e-4)


def mesh_curvature(glb, prim):
    """Per vertex: how convex (+) or hollow (-) the surface is there."""
    p = glb.accessor(prim['attributes']['POSITION']).astype(np.float64)
    n = glb.accessor(prim['attributes']['NORMAL']).astype(np.float64)
    f = glb.accessor(prim['indices']).reshape(-1, 3).astype(np.int64)
    e = np.concatenate([f[:, [0, 1]], f[:, [1, 2]], f[:, [2, 0]]])
    e = np.concatenate([e, e[:, ::-1]])
    d = p[e[:, 0]] - p[e[:, 1]]
    k = ((n[e[:, 0]] - n[e[:, 1]]) * d).sum(1) / np.maximum((d * d).sum(1), 1e-10)
    acc = np.zeros(len(p))
    cnt = np.zeros(len(p))
    np.add.at(acc, e[:, 0], k)
    np.add.at(cnt, e[:, 0], 1)
    curv = acc / np.maximum(cnt, 1)
    for _ in range(2):  # a little smoothing over neighbours
        acc = np.zeros(len(p))
        np.add.at(acc, e[:, 0], curv[e[:, 1]])
        curv = 0.5 * curv + 0.5 * acc / np.maximum(cnt, 1)
    return curv[:, None]


def texel_frame(glb, material, size):
    def values(prim):
        p = glb.accessor(prim['attributes']['POSITION'])
        n = glb.accessor(prim['attributes']['NORMAL'])
        return np.concatenate([p, n, mesh_curvature(glb, prim)], 1)
    mask, val = U.bake(glb, material, size, values)
    pos, nrm, curv = val[..., :3], val[..., 3:6], val[..., 6]
    nrm = nrm / np.maximum(np.linalg.norm(nrm, axis=-1, keepdims=True), 1e-6)
    return mask, pos, nrm, curv


def ellipse(pos, centre, radii):
    d = (pos - np.asarray(centre)) / np.asarray(radii)
    return np.sqrt((d * d).sum(-1))


def tri(x):
    """A triangle wave, 0..1."""
    return np.abs((x % 1.0) * 2 - 1)


def torn(dist, angle, teeth=7, depth=0.16, seed_pos=None):
    """A tear's edge: bold zigzags (painted, not noise) around an opening."""
    wobble = 0 if seed_pos is None else (fbm(seed_pos, 30, 2, 77) - 0.5) * 0.3
    return dist + depth * (tri(angle * teeth / (2 * np.pi) + wobble) - 0.5)


def opening(img, d, v, inside):
    """Paint a torn opening the hand-painted way: a dark outline, a lit lip
    of skin around it, a raw rim, and `inside` within."""
    inner = smooth(1.0, 0.97, d)
    rim = smooth(1.0, 0.97, d - 0.09) * (1 - inner)
    outline = smooth(1.08, 1.05, d) * (1 - smooth(1.0, 0.97, d - 0.09))
    lip = smooth(1.22, 1.12, d) * (1 - smooth(1.08, 1.05, d))
    img = lay(img, col(v['ramp'][-1]), lip * 0.55)
    img = lay(img, P['obsidian-1'], outline * 0.95)
    img = lay(img, mix((2, 'ember-2'), (1, 'ember-3')), rim)
    painted = inside(img)
    return img * (1 - inner[..., None]) + painted * inner[..., None]


def hollow(base, depth):
    """The dark inside of an opening: deepest at its middle."""
    return ramp(np.clip(depth, 0, 1), [mix((2, 'ember-1'), (1, 'ember-2')), 'ember-1', 'obsidian-3', 'obsidian-1'])


def bones(img, coord, spacing, width, light_side=1):
    """Bold painted bones across `coord`: outlined bars, lit on one edge."""
    t = (coord / spacing) % 1.0 - 0.5
    a = np.abs(t)
    bar = smooth(width, width - 0.04, a)
    line = smooth(width + 0.09, width + 0.05, a) * (1 - bar)
    lit = np.clip(0.5 + light_side * t / width * 0.5, 0, 1)
    bone = ramp(0.2 + 0.75 * lit, ['sand-3', 'sand-4', 'sand-5', 'sand-6', 'sand-8'])
    img = lay(img, P['obsidian-1'], line * 0.9)
    return img * (1 - bar[..., None]) + bone * bar[..., None]


def teeth(img, pos, frame, x_from, x_to):
    """Two rows of big, uneven painted teeth, outlined, along the mouth line."""
    my = frame.mouth[1]
    ang = np.arctan2(pos[..., 0], pos[..., 2] - (frame.mouth[2] - 0.07))
    k = ang / 0.12
    each = _hash(np.floor(k).astype(np.int64), np.zeros_like(k, np.int64), np.zeros_like(k, np.int64), 5)
    t = np.abs(k % 1.0 - 0.5)
    span = smooth(x_from, x_from + 0.003, np.abs(pos[..., 0])) * smooth(x_to, x_to - 0.003, np.abs(pos[..., 0]))
    out = img
    for upper in (True, False):
        length = 0.0055 + 0.002 * each
        y = (pos[..., 1] - my) if upper else (my - pos[..., 1])
        along = y / length
        body = smooth(0.46, 0.4, t) * smooth(-0.15, 0.0, along) * smooth(1.0, 0.85, along) * span * (each > 0.1)
        edge = smooth(0.5, 0.46, t) * smooth(-0.3, -0.15, along) * smooth(1.15, 1.0, along) * span * (each > 0.1)
        out = lay(out, P['obsidian-1'], edge * 0.9)
        lit = np.clip(along * 0.9 + 0.1, 0, 1) if upper else np.clip(1 - along, 0, 1) * 0.6
        out = lay(out, ramp(0.3 + 0.65 * lit, ['sand-4', 'sand-5', 'sand-6', 'sand-8']), body)
    return out


# ---------------------------------------------------------------- the skin

def skin_value(src, mask, nrm, curv, ao, pos):
    """The painted light of the skin, 0..1: broad forms from the human's own
    paint, light from above, baked occlusion, lit edges and dark creases,
    and brush strokes. No pores, no fine detail."""
    lum = src[..., :3] @ np.array([0.3, 0.55, 0.15], np.float32)
    size = src.shape[0]
    broad = box_blur(lum, mask, max(2, size // 220))
    lo, hi = np.percentile(broad[mask], 3), np.percentile(broad[mask], 97)
    form = np.clip((broad - lo) / max(hi - lo, 1e-3), 0, 1)
    top = np.clip(0.5 + 0.5 * nrm[..., 1], 0, 1)
    front = np.clip(0.5 + 0.5 * nrm[..., 2], 0, 1)
    value = 0.28 * form + 0.42 * top + 0.12 * front + 0.12
    value = value * (0.5 + 0.5 * np.clip(ao, 0, 1) ** 1.2)
    k = curv / max(np.percentile(np.abs(curv[mask]), 95), 1e-6)
    value += 0.18 * smooth(0.25, 0.9, k) - 0.22 * smooth(-0.25, -0.9, k)
    # Strokes, longer than they are wide, roughly along the limbs.
    strokes = fbm(pos * np.array([1.0, 0.25, 1.0]), 34, 3, 91) - 0.5
    value += 0.1 * strokes
    return np.clip(value, 0, 1)


def paint_skin(src, mask, pos, nrm, curv, ao, frame, v, material):
    value = skin_value(src, mask, nrm, curv, ao, pos)
    img = ramp(value, v['ramp'])
    y = pos[..., 1]
    ax = np.abs(pos[..., 0])
    # Where the blood settled: hands, feet, knees, elbows, ears, nose.
    ext = np.clip(smooth(0.37, 0.43, ax) + smooth(0.2, 0.08, y)
                  + smooth(1.0, 0.4, ellipse(np.stack([ax, y, pos[..., 2]], -1),
                                             [0.13, frame.at['calf_l'][1] + 0.01, 0.06], [0.05, 0.05, 0.04])), 0, 1)
    if material == 'Skin_Head':
        ext = np.maximum(ext, smooth(0.064, 0.075, ax))
    img = lay(img, col(v['bruise']), ext * 0.4 * (1 - value))
    # Big veins, painted as a few bold lines, on forearms, neck and temples.
    ridge = 1 - np.abs(2 * fbm(pos, 18, 2, 9) - 1)
    zone = np.clip(smooth(0.2, 0.3, ax) * smooth(0.42, 0.36, ax)
                   + smooth(0.06, 0.0, np.abs(y - frame.at['neck_01'][1] - 0.05)) * smooth(0.02, 0.05, ax)
                   + (material == 'Skin_Head') * smooth(0.06, 0.075, ax) * 0.7, 0, 1)
    img = lay(img, col(v['veins']), smooth(0.955, 0.985, ridge) * zone * 0.55)
    if material == 'Skin':
        img = paint_body_bones(img, pos, nrm, frame, v)
    if material == 'Skin_Head':
        img = paint_face(img, pos, nrm, frame, v)
    for name in v['wounds']:
        img = WOUNDS[name](img, pos, nrm, frame, v, material)
    # A body whose painted underclothes share the skin texture (her top):
    # those texels are cloth, told from skin by having no skin's warmth.
    warmth = src[..., 0] - src[..., 2]
    cloth = smooth(0.1, 0.05, warmth) * mask
    if material == 'Skin' and cloth[mask].mean() > 0.02:
        top = paint_cloth(src, mask & (cloth > 0.5), pos, nrm, curv, ao, v, top=True)
        img = img * (1 - cloth[..., None]) + top * cloth[..., None]
    return img


def paint_body_bones(img, pos, nrm, frame, v):
    """A starved body: collarbones, ribs, hip bones and kneecaps painted
    standing out, lit above and shadowed below."""
    y = pos[..., 1]
    ax = np.abs(pos[..., 0])
    front = smooth(0.05, 0.35, nrm[..., 2])
    light, dark = col(v['ramp'][-1]), col(v['ramp'][0])
    for side in (1, -1):
        a = frame.at['clavicle_l'] * np.array([side, 1, 1]) + np.array([0, -0.01, 0.11])
        b = frame.at['upperarm_l'] * np.array([side, 1, 1]) + np.array([-side * 0.04, 0.0, 0.08])
        seg = closest_on(a.astype(float), b.astype(float), pos.reshape(-1, 3).astype(float)).reshape(pos.shape)
        d = np.linalg.norm(pos - seg, axis=-1)
        below = pos[..., 1] < seg[..., 1]
        img = lay(img, light, smooth(0.013, 0.006, d) * front * ~below * 0.6)
        img = lay(img, dark, smooth(0.026, 0.01, d) * front * below * 0.55)
    # Ribs under the skin, across the front and sides.
    # Only on the trunk's sides below the chest muscle, never the arms.
    trunk = np.abs(pos[..., 0]) < 0.16 + 0 * y
    chest = (smooth(0.08, 0.11, ax) * smooth(0.17, 0.15, ax) * trunk
             * smooth(frame.at['spine_01'][1] + 0.03, frame.at['spine_02'][1] + 0.0, y)
             * smooth(frame.at['spine_02'][1] + 0.06, frame.at['spine_02'][1] + 0.02, y) * smooth(-0.3, 0.2, nrm[..., 2]))
    curve = y - (ax - 0.05) ** 2 * 2.2
    t = (curve / 0.036) % 1.0 - 0.5
    img = lay(img, dark, chest * smooth(0.1, 0.3, np.abs(t)) * 0.5)
    img = lay(img, light, chest * smooth(0.12, 0.02, np.abs(t + 0.12)) * 0.35)
    # Sunken belly under the ribs, hip bones above the cloth.
    belly = ellipse(pos, [0, frame.at['spine_01'][1] + 0.04, 0.12], (0.1, 0.06, 0.1))
    img = lay(img, dark, smooth(1.0, 0.2, belly) * front * 0.45)
    for side in (1, -1):
        hip = ellipse(pos, [side * 0.12, frame.at['pelvis'][1] + 0.03, 0.08], (0.025, 0.04, 0.04))
        img = lay(img, light, smooth(1.0, 0.4, hip) * 0.4)
        knee = ellipse(pos, frame.at['calf_l'] * np.array([side, 1, 1]) + np.array([0, 0.02, 0.07]), (0.04, 0.045, 0.03))
        img = lay(img, light, smooth(1.0, 0.45, knee) * 0.4)
        img = lay(img, dark, smooth(1.45, 1.05, knee) * (1 - smooth(1.05, 0.85, knee)) * 0.45)
    return img


def paint_face(img, pos, nrm, frame, v):
    ey, my = frame.eye[0][1], frame.mouth[1]
    ax = np.abs(pos[..., 0])
    light, dark = col(v['ramp'][-1]), col(v['ramp'][0])
    for e in frame.eye:
        d = ellipse(pos, e + np.array([0, -0.003, -0.004]), (0.03, 0.024, 0.03))
        img = lay(img, P['obsidian-1'], smooth(1.2, 0.5, d) * 0.95)
        if v.get('lid_glow', True):
            img = lay(img, P[v['eye'][1]] if isinstance(v['eye'][1], str) else v['eye'][1], smooth(0.7, 0.3, d) * 0.18)
    # Brow ridge and cheekbones lit, hollows below them dark.
    brow = smooth(ey + 0.008, ey + 0.016, pos[..., 1]) * smooth(ey + 0.03, ey + 0.02, pos[..., 1]) * smooth(0.06, 0.04, ax)
    img = lay(img, light, brow * smooth(0.0, 0.4, nrm[..., 2]) * 0.4)
    cheekbone = (smooth(ey - 0.035, ey - 0.022, pos[..., 1]) * smooth(ey - 0.006, ey - 0.016, pos[..., 1])
                 * smooth(0.03, 0.05, ax) * smooth(0.075, 0.062, ax))
    img = lay(img, light, cheekbone * 0.55)
    hollow_cheek = (smooth(ey - 0.024, ey - 0.04, pos[..., 1]) * smooth(my - 0.025, my + 0.003, pos[..., 1])
                    * smooth(0.025, 0.042, ax) * smooth(0.08, 0.062, ax) * smooth(0.0, 0.3, nrm[..., 2]))
    img = lay(img, dark, hollow_cheek * 0.7)
    temple = smooth(0.058, 0.072, ax) * smooth(ey - 0.01, ey + 0.01, pos[..., 1]) * smooth(ey + 0.05, ey + 0.03, pos[..., 1])
    img = lay(img, dark, temple * 0.5)
    # Thin dark lips, a lit chin, a shadowed jawline.
    lips = ellipse(pos, frame.mouth + np.array([0, 0, 0.004]), (0.026, 0.008, 0.02))
    img = lay(img, mix((2, 'obsidian-3'), (1, 'arcane-1')), smooth(1.1, 0.6, lips) * 0.85)
    chin = ellipse(pos, [0, frame.chin + 0.022, frame.mouth[2] - 0.004], (0.022, 0.016, 0.02))
    img = lay(img, light, smooth(1.0, 0.3, chin) * 0.3)
    jaw = smooth(frame.chin + 0.03, frame.chin + 0.01, pos[..., 1]) * smooth(0.02, 0.05, ax)
    img = lay(img, dark, jaw * 0.45)
    return img


# ---------------------------------------------------------------- wounds

def w_cheek(scale):
    def paint(img, pos, nrm, frame, v, material):
        if material != 'Skin_Head':
            return img
        my = frame.mouth[1]
        c = np.array([0.04, my + 0.001, frame.mouth[2] - 0.02])
        rel = pos - c
        d = ellipse(pos, c, (0.024 * scale, 0.014 * scale, 0.035))
        d = torn(d, np.arctan2(rel[..., 1], rel[..., 0]), 6, 0.2)
        d = np.where(pos[..., 0] > 0.012, d, 9)
        def inside(base):
            out = hollow(base, 0.5 + 0.5 * (1 - smooth(0.0, 0.9, d)))
            return teeth(out, pos, frame, 0.016, 0.07)
        return opening(img, d, v, inside)
    return paint


def w_jaw_l(img, pos, nrm, frame, v, material):
    """The left cheek and jaw torn away: teeth, and the jawbone below them."""
    if material != 'Skin_Head':
        return img
    my = frame.mouth[1]
    c = np.array([0.045, my - 0.005, frame.mouth[2] - 0.028])
    rel = pos - c
    d = ellipse(pos, c, (0.026, 0.021, 0.04))
    d = torn(d, np.arctan2(rel[..., 1], rel[..., 2]), 7, 0.22)
    d = np.where(pos[..., 0] > 0.014, d, 9)
    def inside(base):
        out = hollow(base, 0.6 + 0.4 * (1 - smooth(0.0, 0.9, d)))
        out = teeth(out, pos, frame, 0.02, 0.066)
        # The jawbone: one bold outlined bar under the lower teeth.
        jy = my - 0.016
        coord = pos[..., 1] - jy + (pos[..., 2] - frame.mouth[2]) * 0.35
        a = np.abs(coord)
        bar = smooth(0.0065, 0.0055, a)
        line = smooth(0.0085, 0.0072, a) * (1 - bar)
        out = lay(out, P['obsidian-1'], line)
        bone = ramp(np.clip(0.5 + coord / 0.0065 * 0.45, 0, 1), ['sand-3', 'sand-5', 'sand-6', 'sand-8'])
        return out * (1 - bar[..., None]) + bone * bar[..., None]
    return opening(img, d, v, inside)


def w_ribs(side, scale=1.0):
    def paint(img, pos, nrm, frame, v, material):
        if material != 'Skin':
            return img
        y0 = (frame.at['spine_01'][1] + frame.at['spine_02'][1]) / 2 + 0.035
        c = np.array([side * 0.135, y0, 0.05])
        rel = pos - c
        d = ellipse(pos, c, (0.08 * scale, 0.085 * scale, 0.13))
        d = torn(d, np.arctan2(rel[..., 1], rel[..., 2] * side), 8, 0.18)
        d = np.where(pos[..., 0] * side > 0.03, d, 9)
        def inside(base):
            out = hollow(base, 0.55 + 0.45 * (1 - smooth(0.0, 0.9, d)))
            coord = pos[..., 1] - (np.abs(pos[..., 0]) - 0.1) ** 2 * 3.0 - np.abs(pos[..., 0]) * 0.2
            return bones(out, coord, 0.04, 0.26)
        return opening(img, d, v, inside)
    return paint


def limb_bone(joint_a, joint_b, side, along, length, around):
    """A strip of flesh gone from a limb's front, the bone showing."""
    def paint(img, pos, nrm, frame, v, material):
        if material != 'Skin':
            return img
        a, b = np.asarray(frame.at[joint_a], float), np.asarray(frame.at[joint_b], float)
        axis = (b - a) / np.linalg.norm(b - a)
        c = a + (b - a) * along
        rel = pos - c
        t = rel @ axis
        radial = rel - t[..., None] * axis
        side_dir = np.cross(axis, [0, 0, 1.0])
        side_dir /= np.linalg.norm(side_dir)
        # Radians round the limb from its front.
        ang = np.arctan2(radial @ side_dir, radial @ np.array([0, 0, 1.0]))
        d = np.sqrt((t / length) ** 2 + (ang / around) ** 2)
        d = torn(d, np.arctan2(ang / around, t / length), 6, 0.2)
        d = np.where(pos[..., 0] * side > 0, d, 9)
        def inside(base):
            out = hollow(base, 0.6 + 0.4 * (1 - smooth(0.0, 0.9, d)))
            # Two bones lying along the limb.
            return bones(out, ang + around * 0.25, around * 0.5, 0.2, light_side=-1)
        return opening(img, d, v, inside)
    return paint


def w_spine(img, pos, nrm, frame, v, material):
    """Knobs of the spine standing out down the back."""
    if material != 'Skin':
        return img
    back = smooth(0.0, -0.4, nrm[..., 2]) * smooth(0.03, 0.012, np.abs(pos[..., 0]))
    span = (smooth(frame.at['spine_02'][1] - 0.02, frame.at['spine_02'][1] + 0.04, pos[..., 1])
            * smooth(frame.at['neck_01'][1] + 0.03, frame.at['spine_03'][1] + 0.01, pos[..., 1]))
    t = (pos[..., 1] / 0.04) % 1.0 - 0.5
    knob = smooth(0.3, 0.12, np.abs(t + 0.05)) * back * span
    img = lay(img, col(v['ramp'][0]), smooth(0.45, 0.3, np.abs(t - 0.15)) * back * span * 0.35)
    return lay(img, col(v['ramp'][-1]), knob * 0.5)


def w_stitches(img, pos, nrm, frame, v, material):
    """A sewn seam down the chest and across to the shoulders: bold dark
    thread over a raw line."""
    if material != 'Skin':
        return img
    front = smooth(0.1, 0.4, nrm[..., 2])
    y = pos[..., 1]
    ax = np.abs(pos[..., 0])
    top, bottom = frame.at['spine_03'][1] + 0.03, frame.at['spine_01'][1] - 0.02
    along_v = smooth(bottom, bottom + 0.01, y) * smooth(top, top - 0.01, y)
    seam_d = np.where(along_v > 0, ax, 9.0)
    diag = np.abs((y - top) + ax * 0.9)
    seam_d = np.minimum(seam_d, np.where(ax < 0.15, diag, 9.0))
    seam = smooth(0.006, 0.003, seam_d) * front
    img = lay(img, col(v['ramp'][-1]), smooth(0.011, 0.006, seam_d) * front * 0.5)
    img = lay(img, P['ember-2'], seam)
    img = lay(img, P['obsidian-1'], smooth(0.0022, 0.001, seam_d) * front)
    # Thread crossing the seam every 1.4 cm.
    ticks = smooth(0.2, 0.08, np.abs((y / 0.014) % 1.0 - 0.5)) * smooth(0.013, 0.009, ax) * along_v * front
    return lay(img, P['obsidian-1'], ticks)


WOUNDS = {
    'cheek_l': w_cheek(1.0),
    'cheek_l_small': w_cheek(0.7),
    'jaw_l': w_jaw_l,
    'ribs_l': w_ribs(1),
    'ribs_r': w_ribs(-1, 0.8),
    'forearm_r': limb_bone('lowerarm_r', 'hand_r', -1, 0.5, 0.06, 0.8),
    'shin_l': limb_bone('calf_l', 'foot_l', 1, 0.45, 0.08, 0.6),
    'spine': w_spine,
    'stitches': w_stitches,
}


# ---------------------------------------------------------------- cloth

def paint_cloth(src, mask, pos, nrm, curv, ao, v, top=False):
    """Worn, filthy cloth in broad painted folds, a patch sewn on, a ragged hem."""
    value = skin_value(src, mask, nrm, curv, ao, pos)
    img = ramp(value, v['cloth'])
    grime = fbm(pos, 10, 3, 41)
    img = lay(img, P['sand-1'], smooth(0.55, 0.75, grime) * 0.45)
    y = pos[..., 1]
    low = y[mask].min() if mask.any() else 0
    if not top:
        # A ragged hem: dark zigzag band at the leg openings.
        hem = low + 0.035 + 0.02 * tri(np.arctan2(pos[..., 2], pos[..., 0]) * 5) + 0.01 * fbm(pos, 40, 2, 47)
        img = lay(img, P['obsidian-1'], smooth(hem + 0.004, hem - 0.002, y) * 0.85)
        img = lay(img, col(v['cloth'][-1]), smooth(hem + 0.012, hem + 0.004, y) * (1 - smooth(hem + 0.004, hem, y)) * 0.6)
    # A sewn-on patch with bold stitches.
    c = np.array([0.09, low + 0.2, 0.1]) if not top else np.array([-0.08, low + 0.12, 0.12])
    d = np.maximum(np.abs(pos[..., 0] - c[0]) / 0.045, np.abs(pos[..., 1] - c[1]) / 0.035)
    d = np.where(pos[..., 2] > 0, d, 9)
    patch = smooth(1.0, 0.95, d)
    img = img * (1 - patch[..., None]) + ramp(value, v['patch']) * patch[..., None]
    edge = smooth(1.08, 1.0, d) * (1 - smooth(1.0, 0.95, d))
    img = lay(img, P['obsidian-1'], edge * 0.8)
    stitch = smooth(0.25, 0.1, np.abs(((pos[..., 0] + pos[..., 1]) / 0.008) % 1.0 - 0.5))
    ring = smooth(1.2, 1.12, d) * (1 - smooth(1.12, 1.08, d))
    img = lay(img, P['sand-6'], ring * stitch * 0.9)
    return img


def paint_material(glb, material, image_name, fn, ao):
    src = decode(glb.image_bytes(image_name))
    size = src.shape[0]
    mask, pos, nrm, curv = texel_frame(glb, material, size)
    a = ao[material]
    if a.shape != mask.shape:
        a = np.ones(mask.shape, np.float32)
    out = fn(src, mask, pos, nrm, curv, a)
    out = np.where(mask[..., None], out, src[..., :3])
    out = U.dilate(out, mask, 6)
    rgba = np.concatenate([np.clip(out, 0, 1), np.ones(out.shape[:2] + (1,), np.float32)], -1)
    glb.set_image(image_name, encode(rgba, 'JPEG'), 'image/jpeg')


def eyes(glb, v):
    """Dark eyes with a cold glow (emissive, so it reads in the dark)."""
    iris = decode(glb.image_bytes('Eye_Iris_BaseColor'))
    lum = iris[..., :3] @ np.array([0.3, 0.55, 0.15], np.float32)
    h, w = lum.shape
    yy, xx = np.mgrid[0:h, 0:w]
    r = np.hypot((xx + 0.5) / w - 0.5, (yy + 0.5) / h - 0.5) / 0.5
    # The core keeps the glow's colour (a white core read as white eyes whatever the glow).
    glow = ramp(np.clip(1.15 - r * 0.9 + 0.2 * lum, 0, 1),
                [v['sclera'], v['eye'][1], v['eye'][0], mix((3, v['eye'][0]), (1, 'sand-8'))])
    rgba = np.concatenate([glow, iris[..., 3:4]], -1)
    glb.set_image('Eye_Iris_BaseColor', encode(rgba, 'PNG'), 'image/png')
    mat = glb.material('Eye_Iris')
    mat['emissiveTexture'] = dict(mat['pbrMetallicRoughness']['baseColorTexture'])
    mat['emissiveFactor'] = [1.0, 1.0, 1.0]
    mat.setdefault('extensions', {})['KHR_materials_emissive_strength'] = {'emissiveStrength': 1.6}
    glb.g.setdefault('extensionsUsed', [])
    if 'KHR_materials_emissive_strength' not in glb.g['extensionsUsed']:
        glb.g['extensionsUsed'].append('KHR_materials_emissive_strength')
    white = decode(glb.image_bytes('Eye_White_BaseColor'))
    wl = white[..., :3] @ np.array([0.3, 0.55, 0.15], np.float32)
    dark = ramp(np.clip(wl, 0, 1) * 0.6, ['obsidian-1', v['sclera'], 'obsidian-7'])
    glb.set_image('Eye_White_BaseColor', encode(np.concatenate([dark, white[..., 3:4]], -1), 'PNG'), 'image/png')

def make(body, variant, out_dir):
    v = VARIANTS[variant]
    src = os.path.join(REPO, 'assets', 'characters', 'kits', f'meshy-human-{body}', f'meshy-human-{body}.glb')
    sizes = {}
    glb = U.Glb(src)
    for material, image in (('Skin', 'Skin_BaseColor'), ('Skin_Head', 'Skin_Head_BaseColor'), ('Trunks', 'Trunks_BaseColor')):
        sizes[material] = decode(glb.image_bytes(image)).shape[0]
    # Occlusion is baked on the human body, before anything else of this run.
    ao = bake_ao.bake(src, list(sizes), sizes)
    frame = Frame(glb)
    paint_material(glb, 'Skin', 'Skin_BaseColor',
                   lambda s, m, p, n, c, a: paint_skin(s, m, p, n, c, a, frame, v, 'Skin'), ao)
    paint_material(glb, 'Skin_Head', 'Skin_Head_BaseColor',
                   lambda s, m, p, n, c, a: paint_skin(s, m, p, n, c, a, frame, v, 'Skin_Head'), ao)
    paint_material(glb, 'Trunks', 'Trunks_BaseColor', lambda s, m, p, n, c, a: paint_cloth(s, m, p, n, c, a, v), ao)
    eyes(glb, v)
    # The shape last: the paint is laid where the human's flesh was, and the
    # gaunt mesh carries it in with it.
    wither(glb, frame, v['gaunt'])
    os.makedirs(out_dir, exist_ok=True)
    path = os.path.join(out_dir, f'meshy-undead-{body}.glb')
    glb.save(path)
    print('wrote', path)


# ---------------------------------------------------------------- the shipped kit

# The undead the user chose (2026-12-19) is Gravebound: its wounds, build and
# rags on every undead body. A player picks its complexion (the skin's colours,
# Skin and Skin_Head textures) and the colour its eyes glow, as a human picks
# skin tone and eye colour; hair, brows, beards and face shapes are the human's.
COMPLEXIONS = {
    'grave': ('Grave green', VARIANTS['gravebound']),
    'ashen': ('Ashen', VARIANTS['wight']),
    'frost': ('Frostbitten', VARIANTS['hollow']),
    'sallow': ('Sallow', dict(
        ramp=[mix((2, 'arcane-1'), (1, 'wood-1')), mix((2, 'stone-2'), (1, 'wood-3')),
              mix((2, 'stone-4'), (1, 'sand-3')), mix((2, 'sand-5'), (1, 'stone-6')),
              mix((3, 'sand-7'), (1, 'gold-6'))],
        bruise=mix((2, 'arcane-1'), (1, 'wood-2')), veins=mix((1, 'arcane-2'), (1, 'wood-2')))),
}
GLOWS = {
    'grave': ('Grave light', ('gold-6', 'leaf-5')),
    'frost': ('Frost', ('sky-7', 'teal-4')),
    'ember': ('Ember', ('ember-5', 'ember-4')),
    'void': ('Void', ('arcane-6', 'arcane-4')),
}


def install(body, kit_dir):
    """Write the undead kit for `body` into `kit_dir`: <id>.glb, kit.json and
    textures/, its complexions and eye glows other than the first."""
    base = VARIANTS['gravebound']
    kit_id = f'meshy-undead-{body}'
    human_id = f'meshy-human-{body}'
    src = os.path.join(REPO, 'assets', 'characters', 'kits', human_id, f'{human_id}.glb')
    glb = U.Glb(src)
    skins = (('Skin', 'Skin_BaseColor'), ('Skin_Head', 'Skin_Head_BaseColor'))
    original = {image: glb.image_bytes(image) for _, image in skins + (('Eye_Iris', 'Eye_Iris_BaseColor'), ('Eye_White', 'Eye_White_BaseColor'))}
    sizes = {material: decode(original[image]).shape[0] for material, image in skins}
    sizes['Trunks'] = decode(glb.image_bytes('Trunks_BaseColor')).shape[0]
    ao = bake_ao.bake(src, list(sizes), sizes)
    frame = Frame(glb)
    textures = os.path.join(kit_dir, 'textures')
    os.makedirs(textures, exist_ok=True)
    for stale in os.listdir(textures):
        os.unlink(os.path.join(textures, stale))
    url = 'characters/kits/textures/'

    def paint(v):
        for material, image in skins:
            glb.set_image(image, original[image], 'image/jpeg')
            paint_material(glb, material, image,
                           lambda s_, m, p, n, c, a, material=material: paint_skin(s_, m, p, n, c, a, frame, v, material), ao)

    skin_variants = {'Skin': [], 'Skin_Head': []}
    for key, (label, colours) in reversed(list(COMPLEXIONS.items())):
        # No glow on the lids: the eyes' colour is chosen apart from the skin.
        paint({**base, **{k: colours[k] for k in ('ramp', 'bruise', 'veins')}, 'lid_glow': False})
        for material, image in skins:
            texture = None
            if key != next(iter(COMPLEXIONS)):          # the first is the GLB's own
                name = f'{kit_id}-{material.lower().replace("_", "-")}-{key}.jpg'
                open(os.path.join(textures, name), 'wb').write(glb.image_bytes(image))
                texture = url + name
            skin_variants[material].insert(0, dict(id=key, label=label, texture=texture))
    eye_variants = []
    for key, (label, glow) in reversed(list(GLOWS.items())):
        glb.set_image('Eye_Iris_BaseColor', original['Eye_Iris_BaseColor'], 'image/png')
        glb.set_image('Eye_White_BaseColor', original['Eye_White_BaseColor'], 'image/png')
        eyes(glb, {**base, 'eye': glow})
        texture = None
        if key != next(iter(GLOWS)):
            name = f'{kit_id}-eyes-{key}.png'
            open(os.path.join(textures, name), 'wb').write(glb.image_bytes('Eye_Iris_BaseColor'))
            texture = url + name
        eye_variants.insert(0, dict(id=key, label=label, texture=texture))
    # The iris is the kit's "Eyes" material: the customizer's eye choice is that material's variants.
    glb.material('Eye_Iris')['name'] = 'Eyes'
    paint_material(glb, 'Trunks', 'Trunks_BaseColor', lambda s_, m, p, n, c, a: paint_cloth(s_, m, p, n, c, a, base), ao)
    wither(glb, frame, base['gaunt'])
    glb.save(os.path.join(kit_dir, f'{kit_id}.glb'))

    manifest = json.load(open(os.path.join(REPO, 'assets', 'characters', 'kits', human_id, 'kit.json')))
    manifest.pop('build', None)                      # the muscle is the human female's (ADR 0181)
    materials = {}
    for name, material in manifest['materials'].items():
        if name in ('Skin', 'Skin_Head'):
            materials[name] = {'variants': skin_variants[name]}
            if name == 'Skin_Head':
                materials[name]['follows'] = 'Skin'
        elif name == 'Eye_Iris':
            materials['Eyes'] = {'variants': eye_variants}
        else:
            # Their brows stay in their hair colour (ADR 0181).
            materials[name] = {**material, 'tint': 'hair'} if material.get('tint') == 'brows' else material
    manifest.update(id=kit_id, ancestry='undead', path=f'characters/kits/{kit_id}.glb',
                    materials=materials, eyes=next(iter(GLOWS)), clips=human_id)
    with open(os.path.join(kit_dir, 'kit.json'), 'w') as out:
        json.dump(manifest, out, indent=2)
        out.write('\n')
    print('installed', kit_dir)


if __name__ == '__main__':
    argv = sys.argv[sys.argv.index('--') + 1:]
    if argv[0] == 'install':
        install(argv[1], argv[2])
    else:
        make(argv[0], argv[1], argv[2])
