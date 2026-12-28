"""How a weapon in the hand, or on the back, passes the ground and the body through a kit's clips (metres; numpy, scipy).

  python scripts/weapons/weapon_clear.py WEAPON [--back] [--kit KIT] [--clips A,B]
As the game places it: the hold of assets/data/weapon_holds.toml in the hand socket with the hand turned, or the `back` of
assets/data/visuals/weapons.toml in the back socket. For each clip: the way up the grip points at the start, the lowest point
of the weapon over the sole, and the deepest it goes into the skin away from the hand (and when).
"""
import json
import re
import sys
import tomllib
from pathlib import Path

import numpy as np
from scipy.spatial import cKDTree

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts/finished_kit'))
from gltfkit import accessor, local_matrix, parents, quat_to_mat, read_glb  # noqa: E402

CLEAR = 0.04          # the foot of a carried weapon over the floor
KITS = ('meshy-human-male', 'meshy-human-female')


class Kit:
    def __init__(self, name):
        source = ROOT / f'assets/characters/kits/{name}/{name}.glb'
        path = ROOT / f'web/public/assets/characters/kits/{name}.glb'                 # as served: every clip
        path = path if path.exists() else source
        self.name, (self.doc, self.bin) = name, read_glb(path)
        doc = self.doc
        self.nodes = {n.get('name'): i for i, n in enumerate(doc['nodes'])}
        self.parent = parents(doc)
        self.rest = [local_matrix(n) for n in doc['nodes']]
        skin = doc['skins'][0]
        self.joints = skin['joints']
        self.inverse = accessor(doc, self.bin, skin['inverseBindMatrices']).reshape(-1, 4, 4).transpose(0, 2, 1).astype(float)
        V, N, W = [], [], []
        for n in doc['nodes']:
            if 'mesh' not in n or not n.get('name', '').startswith('Body_'):
                continue
            for p in doc['meshes'][n['mesh']]['primitives']:
                at = {k: accessor(doc, self.bin, p['attributes'][k]) for k in ('POSITION', 'NORMAL', 'JOINTS_0', 'WEIGHTS_0')}
                w = np.zeros((len(at['POSITION']), len(self.joints)))
                for k in range(4):
                    np.add.at(w, (np.arange(len(w)), at['JOINTS_0'][:, k].astype(int)), at['WEIGHTS_0'][:, k])
                V.append(at['POSITION']); N.append(at['NORMAL']); W.append(w / w.sum(1, keepdims=True))
        self.V, self.N, self.W = np.concatenate(V).astype(float), np.concatenate(N).astype(float), np.concatenate(W)
        order = sorted(range(len(self.rest)), key=self.depth)
        self.order = order
        names = [doc['nodes'][j]['name'] for j in self.joints]
        self.near_hand = self.W[:, [i for i, n in enumerate(names) if n.endswith('_r') and n.split('_')[0] in
                                    ('hand', 'index', 'middle', 'ring', 'pinky', 'thumb', 'lowerarm')]].sum(1) > .3
        self.clips = {a['name'].split('_Armature')[0]: a for a in doc['animations']}
        self.sole = json.loads((source.parent / 'kit.json').read_text()).get('sole', self.V[:, 1].min())

    def depth(self, i):
        d = 0
        while i in self.parent:
            i = self.parent[i]; d += 1
        return d

    def tracks(self, clip):
        a = self.clips[clip]
        return [(c['target']['node'], c['target']['path'], accessor(self.doc, self.bin, a['samplers'][c['sampler']]['input']).ravel(),
                 accessor(self.doc, self.bin, a['samplers'][c['sampler']]['output']).astype(float)) for c in a['channels'] if 'node' in c['target']]

    def pose(self, tracks, time, turn=None):
        """World matrices of all nodes at `time`, the right hand turned by `turn` over the clip as the game does."""
        local = [m.copy() for m in self.rest]
        for node, path, t, v in tracks:
            k = np.clip(np.searchsorted(t, time) - 1, 0, max(len(t) - 2, 0)); j = min(k + 1, len(t) - 1)
            s = 0 if t[j] == t[k] else np.clip((time - t[k]) / (t[j] - t[k]), 0, 1)
            a, b = v[k], v[j]
            if path == 'rotation':
                b = -b if a @ b < 0 else b
                q = a + (b - a) * s
                local[node][:3, :3] = quat_to_mat(q / np.linalg.norm(q))
            elif path == 'translation':
                local[node][:3, 3] = a + (b - a) * s
        if turn is not None:
            local[self.nodes['hand_r']][:3, :3] = local[self.nodes['hand_r']][:3, :3] @ turn
        world = [None] * len(local)
        for i in self.order:
            world[i] = world[self.parent[i]] @ local[i] if i in self.parent else local[i]
        return world

    def skin(self, world, some=slice(None)):
        m = np.stack([world[j] for j in self.joints]) @ self.inverse
        mixed = np.einsum('vj,jab->vab', self.W[some], m[:, :3])
        return np.einsum('vab,vb->va', mixed[..., :3], self.V[some]) + mixed[..., 3], np.einsum('vab,vb->va', mixed[..., :3], self.N[some])


def weapon_points(name, spacing=0.012):
    doc, blob = read_glb(ROOT / f'assets/weapons/{name}/{name}.glb')
    out = []
    for m in doc['meshes']:
        for p in m['primitives']:
            v = accessor(doc, blob, p['attributes']['POSITION']).astype(float)
            t = accessor(doc, blob, p['indices']).astype(int).reshape(-1, 3)
            out.append(v)
            for a, b in ((0, 1), (1, 2), (2, 0)):
                out.append((v[t[:, a]] + v[t[:, b]]) / 2)
            out.append(v[t].mean(1))
    v = np.concatenate(out)
    return v[np.unique(np.round(v / spacing).astype(int), axis=0, return_index=True)[1]]


def quat(q):
    q = np.array(q, float)
    return quat_to_mat(q / np.linalg.norm(q))


def frame(rotation, at):
    m = np.eye(4); m[:3, :3], m[:3, 3] = rotation, at
    return m


def back_seat(pose):
    """held_weapon.rs's `back_transform` for a weapon alone."""
    s, c = np.sin(np.radians(pose['tilt'])), np.cos(np.radians(pose['tilt']))
    ls, lc = np.sin(np.radians(pose['lean'])), np.cos(np.radians(pose['lean']))
    tip = np.array([s * lc, -c * lc, ls])
    flat = np.array([0, 0, -1.]) - tip * -tip[2]
    flat /= np.linalg.norm(flat)
    r = np.radians(-pose.get('roll', 0))
    roll = np.array([[np.cos(r), 0, np.sin(r)], [0, 1, 0], [-np.sin(r), 0, np.cos(r)]])
    x, y, z = pose['grip']
    return frame(np.stack([flat, tip, np.cross(flat, tip)], 1) @ roll, (-x, y, z))


def about(axis, angle):
    x, y, z = axis; k = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]])
    return np.eye(3) + np.sin(angle) * k + (1 - np.cos(angle)) * k @ k


def steady(up, carry):
    """The world turn that staff_carry.rs gives the hand: the way up the grip towards the `carry`'s own, no further than the
    wrist goes."""
    rise, out = np.radians(carry['rise']), np.radians(carry['out'])
    want = np.array([-np.cos(rise) * np.sin(out), np.sin(rise), np.cos(rise) * np.cos(out)])
    axis = np.cross(up, want); size = np.linalg.norm(axis)
    if size < 1e-6:
        return np.eye(3)
    return about(axis / size, min(np.arctan2(size, up @ want), np.radians(carry['wrist'])))


def level(up, grip, below, floor):
    """And then its foot, `below` the grip, off the floor however far that takes."""
    most = np.clip((grip[1] - floor - CLEAR) / below, -1, 1)
    if up[1] <= most:
        return np.eye(3)
    flat = np.array([up[0], 0, up[2]]); size = np.linalg.norm(flat)
    flat = flat / size if size > 1e-3 else np.array([0, 0, 1.])
    axis = np.cross(up, flat)
    return about(axis / np.linalg.norm(axis), np.arcsin(np.clip(up[1], -1, 1)) - np.arcsin(most))


def measure(kit, clip, points, seat, socket, turn=None, frames=16, leave=0.13, carry=None):
    """Over a clip's frames: (up the grip in the first, lowest point over the sole, deepest in the skin, gap, when and where)."""
    tracks = kit.tracks(clip); length = max(t[-1] for _, _, t, _ in tracks)
    far = np.abs(points[:, 1]) > leave if socket == 'socket_weapon_r' else np.ones(len(points), bool)
    some = ~kit.near_hand if socket == 'socket_weapon_r' else np.ones(len(kit.V), bool)
    low, deep, when, up, gap, rises, where = 9, 0, 0, None, 9, [], '-'
    names = [kit.doc['nodes'][j]['name'] for j in kit.joints]
    for time in np.linspace(0, length, frames):
        world = kit.pose(tracks, time, turn)
        m = world[kit.nodes[socket]] @ seat
        # The jump's clips crouch below their own floor while the rules already lift the body: the feet are on it.
        v, n = kit.skin(world, some)
        floor = min(kit.sole, v[:, 1].min())
        if carry:
            wrist = world[kit.nodes['hand_r']][:3, 3]
            t = steady(m[:3, 1], carry)
            m = frame(t @ m[:3, :3], wrist + t @ (m[:3, 3] - wrist))
            for _ in range(3):                                      # turned about the wrist, the grip has moved: once more
                t = level(m[:3, 1], m[:3, 3], -points[:, 1].min(), floor)
                m = frame(t @ m[:3, :3], wrist + t @ (m[:3, 3] - wrist))
        p = points @ m[:3, :3].T + m[:3, 3]
        up = m[:3, 1] if up is None else up; rises.append(np.degrees(np.arcsin(np.clip(m[1, 1], -1, 1))))
        low = min(low, p[:, 1].min() - floor)
        d, i = cKDTree(v).query(p[far], distance_upper_bound=0.25)
        ok = np.isfinite(d)
        if ok.any():
            q = p[far][ok]; k = i[ok]
            off = ((q - v[k]) * n[k]).sum(1) / np.maximum(np.linalg.norm(n[k], axis=1), 1e-9)
            off = np.where(np.abs(off) > .55 * d[ok], off, np.abs(d[ok]))          # beside an edge, not in it
            gap = min(gap, off.min())
            if -off.min() > deep:
                deep, when, where = -off.min(), time, names[kit.W[some][k[off.argmin()]].argmax()]
    return up, low, deep, gap, (when, where), (min(rises), max(rises))


def main():
    args = sys.argv[1:]
    option = lambda k, d: args[args.index(k) + 1] if k in args else d
    name, back = args[0], '--back' in args
    holds = tomllib.loads((ROOT / 'assets/data/weapon_holds.toml').read_text())
    visuals = tomllib.loads((ROOT / 'assets/data/visuals/weapons.toml').read_text())
    points = weapon_points(name)
    for kit in map(Kit, option('--kit', ','.join(KITS)).split(',')):
        if back:
            seat, socket, turn = back_seat(visuals['weapons'][name]['back']), 'socket_back', None
        else:
            hold = holds[name][kit.name]['r']
            seat, socket, turn = frame(quat(hold['rotation']), hold['translation']), 'socket_weapon_r', quat(hold['hand'])
        for clip in (option('--clips', '').split(',') if '--clips' in args else [c for c in kit.clips if not re.search('dagger|slash|pair', c, re.I)]):
            if clip not in kit.clips:
                print(kit.name, 'has no', clip); continue
            up, low, deep, gap, when, rise = measure(kit, clip, points, seat, socket, turn, carry=None if back else visuals['weapons'][name].get('carry'))
            print(f'{kit.name[12:]:7}{clip:14} up {np.round(up, 2)}  lowest {low:+.3f}  gap {gap:+.3f}  in the body {deep:.3f} at {when[0]:.2f} s ({when[1]})  rises {rise[0]:.0f}..{rise[1]:.0f}')


if __name__ == '__main__':
    main()
