"""Gives the finished female her selectable faces, in place: Chiseled as she is, and new women beside her (ADR 0184).

    python female_faces.py [--kit DIR]      # DIR: a folder with the GLB and kit.json to change, by default the installed kit

Her head is the scaffold's mesh, vertex for vertex, so the scaffold's own faces (MakeHuman's CC0 shapes, `SHAPES`) fit it.
A face is a mix (`FACES`): what turns the scaffold's man into its woman, one people's features into another's, young into
old, with the skulls laid on each other, and single features on top. Nothing moves at neck, ears, scalp and skull.

What has to stay together moves together. The lids' edge takes one smooth shape, which eyeball and lids take too, so the
lids shut on every face; the skin between it and the face is passed over evenly. The lips stay one line. The brows ride on
the skin's own vertices. Hair goes with the skin it lies on. Normals of head and brows turn along.

Run it last, after face.py, slim.py, bends.py and whatever is done to the hair; muscle.py may come before or after. Every
piece named `Hair_*` gets the faces. The first three take the places of Broad, Lean and Rugged, the others come after a
piece's other targets; `faceTargets` in kit.json says where. All else stays to the bit. A kit that has them is refused."""
import glob
import gzip
import json
import os
import sys

import numpy as np
from scipy.interpolate import RBFInterpolator
from scipy.sparse.csgraph import dijkstra
from scipy.spatial import cKDTree

from bodies import ART
from face import Kit
from gltfkit import accessor, read_glb
from mend import write
from muscle import FIT, Places, upright
from slim import KIT as INSTALLED, ROOT

SHAPES = os.path.join(ART, 'faces-work/src')
LOOPS = os.path.join(ART, 'human-male-kit/work/eye_loops_l.npy')      # rings of vertices round the left eye, skin to lid
WHITE, OLD, CHILD = 'caucasian-female-young', 'caucasian-female-old', 'caucasian-female-child'
WOMAN, ASIA, AFRICA = f'caucasian-male-young>{WHITE}', f'{WHITE}>asian-female-young', f'{WHITE}>african-female-young'
AGE, YOUTH = f'{WHITE}>{OLD}', f'{WHITE}>{CHILD}'
# id: label, how much of which shape, and by hand: `eye` (wider, taller, outer corner up; the last two in mm), `brow` (its
# inner end, middle and outer end up, mm). The first three take the places of Broad, Lean and Rugged.
FACES = {
    'gentle': ('Gentle', {WOMAN: .55, YOUTH: .5, 'head-oval': .3, 'chin-width-decr': .3, 'chin-bones-decr': .5, 'mouth-lowerlip-volume-incr': .4,
                          'mouth-upperlip-volume-incr': .4, 'nose-point-up': .3}, {'eye': (1.07, 1.1, 0), 'brow': (2.6, .4, -.4)}),
    'delicate': ('Delicate', {WOMAN: .65, 'lr-cheek-bones-incr': .5, 'chin-triangle': .4, 'chin-width-decr': .5, 'mouth-scale-horiz-incr': .3,
                              'mouth-cupidsbow-incr': .5, 'nose-scale-horiz-decr': .3}, {'eye': (1.08, .9, 1.2), 'brow': (2.6, 1.7, .6)}),
    'radiant': ('Radiant', {AFRICA: 1., WOMAN: .5, 'nose-width3-incr': .2, 'chin-width-decr': .3, 'chin-bones-decr': .3},
                {'eye': (1.06, .9, .6), 'brow': (3., 1.6, 0)}),
    'noble': ('Noble', {WOMAN: .35, 'head-oval': .5, 'nose-hump-incr': .65, 'nose-scale-horiz-decr': .6, 'nose-point-down': .3, 'lr-cheek-volume-decr': .5,
                        'chin-width-decr': .5, 'chin-height-incr': .3}, {'eye': (1.03, .2, .3), 'brow': (2.4, 2.2, 0.)}),
    'serene': ('Serene', {ASIA: .7, WOMAN: .25, YOUTH: .2, 'mouth-scale-horiz-incr': .3, 'mouth-philtrum-volume-incr': .7, 'mouth-trans-backward': .2,
                          'chin-width-decr': .3}, {'eye': (1.08, .3, .9), 'brow': (3.6, .4, -.8)}),
    'seasoned': ('Seasoned', {AGE: 1.1, 'head-age-incr': .3, WOMAN: .6, 'chin-width-decr': .4, 'chin-bones-decr': .3, 'lr-cheek-volume-decr': .7,
                              'lr-cheek-bones-incr': .4, 'mouth-laugh-lines-in': .8, 'mouth-angles-down': .1}, {'eye': (1.02, .1, -.6), 'brow': (2.6, .3, -1.4)}),
}
SEAM, SCALP, EARS = .024, .046, .028                          # how far from these a face is whole (m); at them nothing moves,
LINE = .010                                                  # nor this near the scalp, so hair drawn back lies still (m)
NEAR, FAR = .004, .035                                       # hair this near the skin moves with it, this far off not at all (m)
QUIET = .00020                                               # hair that moves less than this stays (m)
MINE = 'Broad', 'Lean', 'Rugged'
BROWS = 'Brows_Natural', 'Brows_Bold', 'Brows_Fine'


def smooth(x):
    x = np.clip(x, 0, 1)
    return x * x * (3 - 2 * x)


class Scaffold:
    """The scaffold's body, hers in the same vertices, and the CC0 shapes carried from one to the other."""
    def __init__(self):
        base, self.fit = np.load(os.path.join(FIT, 'mh_base.npz')), np.load(os.path.join(FIT, 'fit_rest.npz'))
        self.X, self.Q = upright(self.fit['V']), self.fit['Q']
        n = self.n = len(self.X)
        self.P = upright(base['V'][:n])
        names = [str(x) for x in base['group_names']]
        self.group = lambda g: np.isin(np.arange(n), base['g_vert'][base['g_group'] == names.index(g)])
        self.places = Places(self.X, np.concatenate([self.Q[:, [0, 1, 2]], self.Q[:, [0, 2, 3]]]))
        self.tri = np.concatenate([self.Q[:, [0, 1, 2]], self.Q[:, [0, 2, 3]]])
        self.mirror = cKDTree(self.P).query(self.P * [-1, 1, 1])[1]
        front = (self.X[:, 1] > 1.58) & (self.X[:, 2] > 0)
        p, x = self.P[front] - self.P[front].mean(0), self.X[front] - self.X[front].mean(0)
        u, _, v = np.linalg.svd(x.T @ p)
        self.turn, self.size = u @ v, np.sqrt((x ** 2).sum() / (p ** 2).sum())
        self.skull = self.group('scalp') | self.group('ears')
        self.files = {os.path.basename(f)[:-10]: f for f in glob.glob(os.path.join(SHAPES, '*/*.target.gz'))}

    def raw(self, name):
        d = np.zeros((self.n, 3))
        with gzip.open(self.files[name], 'rt') as f:
            for line in f:
                v = line.split()
                if len(v) == 4 and v[0].isdigit() and int(v[0]) < self.n:
                    d[int(v[0])] = [float(c) / 10 for c in v[1:]]           # decimetres
        return d

    def shape(self, name):
        """`a>b`: what turns the scaffold's person a into b, their skulls laid on each other. `lr-`: both sides."""
        if '>' in name:
            a, b = (self.P + self.raw(x) for x in name.split('>'))
            s = self.skull
            p, x = b[s] - b[s].mean(0), a[s] - a[s].mean(0)
            u, w, v = np.linalg.svd(x.T @ p)
            size = w.sum() / (p ** 2).sum()
            d = (b - b[s].mean(0)) @ (size * u @ v).T + a[s].mean(0) - a
        elif name.startswith('lr-'):
            d = self.raw('l-' + name[3:]) + self.raw('r-' + name[3:])
        else:
            d = self.raw(name)
        d = (d + d[self.mirror] * [-1, 1, 1]) / 2
        return self.size * d @ self.turn.T


def closest(P, V, F):
    """The points of the triangles nearest to `P`."""
    a, b, c = (V[F[:, k]] for k in range(3))
    ab, ac = b - a, c - a
    n = np.cross(ab, ac)
    nn = np.maximum((n * n).sum(1), 1e-20)
    out = np.zeros_like(P)
    for i, p in enumerate(P):
        w = (np.cross(ab, p - a) * n).sum(1) / nn
        v = (np.cross(p - a, ac) * n).sum(1) / nn
        within = ((v >= 0) & (w >= 0) & (v + w <= 1))[:, None]
        tries = [np.where(within, a + v[:, None] * ab + w[:, None] * ac, a)]
        for x, y in ((a, b), (b, c), (c, a)):
            t = np.clip(((p - x) * (y - x)).sum(1) / np.maximum(((y - x) ** 2).sum(1), 1e-20), 0, 1)
            tries.append(x + t[:, None] * (y - x))
        q = np.concatenate(tries)
        out[i] = q[((q - p) ** 2).sum(1).argmin()]
    return out


class Head:
    """Where on the scaffold her head's pieces lie, and how a face moves each."""
    def __init__(self, doc, blob):
        self.s = s = Scaffold()
        self.doc, self.blob = doc, blob
        self.nodes = {n['name']: doc['meshes'][n['mesh']] for n in doc['nodes'] if 'mesh' in n}
        tree = cKDTree(s.X)
        spots = lambda name: np.unique(np.concatenate([tree.query(p)[1] for p in self.places_of(name)]))
        assert max(tree.query(p)[0].max() for p in self.places_of('Body_Head')[:2]) < 1e-6, 'not the head that was fitted'
        self.head = np.zeros(s.n, bool)
        self.head[spots('Body_Head')] = True
        neck = np.zeros(s.n, bool)
        neck[spots('Body_Neck')] = True
        self.free = np.ones(s.n) * self.head
        for held, over in (((neck | ~self.head), SEAM), (s.group('scalp') & self.head, SCALP), (s.group('ears') & self.head, EARS)):
            far = dijkstra(s.places.far, indices=np.unique(s.places.same[held]), min_only=True, limit=over)
            still = LINE if over == SCALP else 0
            self.free *= smooth((far[s.places.same] - still) / (over - still))
        self.seam = neck & self.head
        loops = np.load(LOOPS)[:12]
        self.rings = loops, s.mirror[loops]
        self.tri = s.tri[self.head[s.tri].all(1)]
        middle = s.X[self.tri].mean(1)
        self.forehead = self.tri[(np.abs(middle[:, 1] - 1.69) < .06) & (middle[:, 2] > 0)]
        self.N0 = s.places.normals(s.X, self.tri)[s.places.same]
        self.skin = np.where(self.head & self.N0.any(1))[0]
        brow = np.concatenate(self.places_of(BROWS[0]))
        x = np.linspace(.008, .064, 15)                                       # the height of the brow's middle by its distance from the nose
        self.arch = x, np.array([np.ptp(q := brow[np.abs(np.abs(brow[:, 0]) - a) < .005][:, 1]) / 2 + q.min() for a in x])
        self.skin_tree = cKDTree(s.X[self.skin])

    def places_of(self, name):
        return [accessor(self.doc, self.blob, p['attributes']['POSITION']).astype(float) for p in self.nodes[name]['primitives']]

    def face(self, mix, eye=(1, 0, 0), brow=(0, 0, 0)):
        """The moves of the scaffold's vertices, of the eyes and of the brows for one face."""
        s = self.s
        d = sum(s.shape(name) * much for name, much in mix.items()) * self.free[:, None]
        self.eyes(d, *eye)
        self.lips(d)
        self.raise_brows(d, *brow)
        self.d = d
        self.dN = (s.places.normals(s.X + d, self.tri) - s.places.normals(s.X, self.tri))[s.places.same]
        self.dN[self.seam | (self.free == 0)] = 0
        return self

    def eyes(self, d, wide, tall, up):
        """The lids' edge moves as one smooth shape that eyeball, lids and lashes can follow: `self.W(points, side)`."""
        X = self.s.X
        left, right = self.rings
        rim = X[left[10]]
        lo, hi = rim[:, 0].min(), rim[:, 0].max()
        mid = np.array([(lo + hi) / 2, (rim[:, 1].min() + rim[:, 1].max()) / 2])
        half = (hi - lo) / 2
        terms = lambda p: np.stack([np.ones(len(p)), u := (p[:, 0] - mid[0]) / half, v := (p[:, 1] - mid[1]) / half, u * u, u * v], 1)
        held = X[left[9:12].ravel()]
        fit = np.linalg.lstsq(terms(held), d[left[9:12].ravel()], rcond=None)[0]
        fit[1:, 2] *= .3                                                     # flat: an iris that looks aside stays before the white

        def W(p):
            t = terms(p)
            u, v = t[:, 1], t[:, 2]
            out = t @ fit
            out[:, 0] += (wide - 1) * half * u
            out[:, 1] += 1e-3 * (tall * v / .35 / 2 * (1 - .6 * np.clip(u * u, 0, 1)) + up * u * np.abs(u))
            return out
        self.W = lambda p, side: W(p * [side, 1, 1]) * [side, 1, 1]
        # Between the skin round the eye and the lids' edge the moves pass over evenly: the scaffold's own make creases there.
        d[left[9:]] = W(X[left[9:]].reshape(-1, 3)).reshape(-1, 28, 3)
        ring = np.unique(left)
        hops = dijkstra(self.s.places.far, indices=self.s.places.same[ring], min_only=True, limit=.012)[self.s.places.same]
        round_it = np.where((hops > .0015) & np.isfinite(hops) & self.head & ~np.isin(np.arange(self.s.n), ring))[0]
        held = np.concatenate([left[10], round_it])
        held = held[np.unique(np.round(X[held], 5), axis=0, return_index=True)[1]]
        d[left[:9]] = RBFInterpolator(X[held], d[held], kernel='thin_plate_spline', smoothing=1e-9)(X[left[:9]].reshape(-1, 3)).reshape(9, 28, 3)
        d[right] = d[left] * [-1, 1, 1]

    def raise_brows(self, d, inner, middle, outer):
        """The skin under the brows slides along the face, and the brows with it, so they never sink into it."""
        X, side = self.s.X, np.abs(self.s.X[:, 0])
        x = np.clip((side - .012) / .046, 0, 1)
        lift = inner * (1 - x) * (1 - 2 * x) + middle * 4 * x * (1 - x) + outer * x * (2 * x - 1)
        far = X[:, 1] - np.interp(side, *self.arch)
        lift *= smooth(1 - (np.abs(far) - .006) / np.where(far > 0, .030, .010)) * self.free * (X[:, 2] > 0) * smooth((.082 - side) / .015)
        lift[self.rings[0][5:].ravel()] = lift[self.rings[1][5:].ravel()] = 0
        lift = self.s.places.smooth(self.s.places.one(lift[:, None]), 3)[self.s.places.same][:, 0]
        i = np.where(np.abs(lift) > .02)[0]
        up = np.array([0, 1., 0]) - self.N0[i] * self.N0[i][:, 1:2]
        Y = X + d
        to = closest(Y[i] + up / np.linalg.norm(up, axis=1)[:, None] * lift[i, None] * 1e-3, Y, self.forehead)
        d[i] = to - X[i]

    def lips(self, d):
        """The closed lips move as one line."""
        lower, upper, seg, t = (self.s.fit['mouth_' + k] for k in ('lower', 'upper', 'seg', 't'))
        d[upper] = d[lower][seg] * (1 - t[:, None]) + d[lower][np.minimum(seg + 1, len(lower) - 1)] * t[:, None]

    def on_head(self, V, N):
        i = cKDTree(self.s.X).query(V)[1]
        turn = N + self.dN[i]
        turn = turn / np.linalg.norm(turn, axis=1)[:, None] - N
        turn[np.linalg.norm(self.dN[i], axis=1) < 1e-5] = 0
        return self.d[i], turn

    def on_brow(self, V, N, up):
        """The brow keeps to its vertices of the skin, as far off it as before, and further where `up`, the brow raised,
        would sink it into the new forehead."""
        i = self.skin[self.skin_tree.query(V)[1]]
        off = np.linalg.norm(V - self.s.X[i], axis=1)[:, None]
        n = self.N0[i] + self.dN[i]
        n /= np.linalg.norm(n, axis=1)[:, None]
        turn = N + n - self.N0[i]
        d = self.d[i] + (n - self.N0[i]) * off
        X = self.s.X
        height = lambda P, Y, n: ((P - closest(P, Y, self.forehead)) * n).sum(1)       # noqa: E731
        lost = height(V + up, X, self.N0[i]) - height(V + d + up, X + self.d, n)
        return d + n * np.clip(lost, 0, .0012)[:, None], turn / np.linalg.norm(turn, axis=1)[:, None] - N

    def on_hair(self, V):
        r, k = self.skin_tree.query(V, k=12)
        w = np.exp(-((r - r[:, :1]) / (.004 + r[:, :1])) ** 2 * 2) / (1e-4 + r)
        d = (self.d[self.skin[k]] * w[..., None]).sum(1) / w.sum(1)[:, None]
        on = r[:, 0] < .001                                                   # the layer on the scalp is the skin's own vertices
        d[on] = self.d[self.skin[k[on, 0]]]
        return d * smooth((FAR - r[:, 0]) / (FAR - NEAR))[:, None]

    def on_eye(self, V, iris):
        side = np.sign(V[:, 0].mean())
        d = self.W(V, side)
        if iris:                                                              # it stays round
            centre = np.array([[side * .03174, 1.6636, .061]])
            d[:, :2] = self.W(centre, side)[:, :2]
        return d

    def on_lids(self, V, shut):
        """Shut, they meet the new lower lid."""
        side = np.where(V[:, 0] > 0, 1, -1)
        out = np.zeros_like(V)
        for x in (1, -1):
            out[side == x] = self.W((V + shut)[side == x], x)
        return out


def main():
    folder = sys.argv[sys.argv.index('--kit') + 1] if '--kit' in sys.argv else os.path.join(ROOT, os.path.dirname(INSTALLED))
    path, manifest = os.path.join(folder, os.path.basename(INSTALLED)), os.path.join(folder, 'kit.json')
    doc, blob = read_glb(path)
    if 'faces' in doc['asset'].get('extras', {}):
        raise SystemExit(f'{path} has the faces already: start from the kit before them')
    head = Head(doc, blob)
    get = lambda i: accessor(doc, blob, i).astype(float)
    still = {}

    def add(values, bounds=True):
        values = np.asarray(values, '<f4')
        if not values.any() and (len(values), bounds) in still:
            return still[len(values), bounds]
        blob.extend(b'\0' * (-len(blob) % 4))
        doc['bufferViews'].append({'buffer': 0, 'byteOffset': len(blob), 'byteLength': values.nbytes})
        blob.extend(values.tobytes())
        entry = {'bufferView': len(doc['bufferViews']) - 1, 'componentType': 5126, 'count': len(values), 'type': 'VEC3'}
        doc['accessors'].append(entry | ({'min': values.min(0).tolist(), 'max': values.max(0).tolist()} if bounds else {}))
        if not values.any():
            still[len(values), bounds] = len(doc['accessors']) - 1
        return len(doc['accessors']) - 1

    hair = [n for n in head.nodes if n.startswith('Hair_')]
    made = {n: [[] for _ in head.nodes[n]['primitives']] for n in ('Body_Head', *BROWS, *hair, 'Eyes', 'Eyelids')}
    for label, mix, hand in FACES.values():
        head.face(mix, **hand)
        most = 0
        for name, to in made.items():
            for p, out in zip(head.nodes[name]['primitives'], to):
                V, N = get(p['attributes']['POSITION']), get(p['attributes']['NORMAL'])
                n = None
                if name == 'Body_Head':
                    d, n = head.on_head(V, N)
                elif name in BROWS:
                    raised = p['targets'][head.nodes[name]['extras']['targetNames'].index('BrowUp')]
                    d, n = head.on_brow(V, N, get(raised['POSITION']))
                elif name == 'Eyes':
                    d = head.on_eye(V, len(V) != 85)
                elif name == 'Eyelids':
                    names = head.nodes[name]['extras']['targetNames']
                    d = head.on_lids(V, get(p['targets'][names.index('Shut')]['POSITION']))
                else:
                    d = head.on_hair(V)
                    most = max(most, np.linalg.norm(d, axis=1).max())
                    if np.linalg.norm(d, axis=1).max() < QUIET:
                        d = np.zeros_like(d)
                out.append({'POSITION': add(d)} | ({'NORMAL': add(n, False)} if n is not None else {}))
        print(f'{label}: skin moves up to {1000 * np.linalg.norm(head.d, axis=1).max():.1f} mm, hair up to {1000 * most:.1f}')
    where = {}
    for name, to in made.items():
        mesh = head.nodes[name]
        names = mesh.setdefault('extras', {}).setdefault('targetNames', [])
        labels = [f[0] for f in FACES.values()]
        old = tuple(names[:3]) == MINE
        for p, new in zip(mesh['primitives'], to):
            have = p.get('targets', [])
            p['targets'] = new[:3] + have[3:] + new[3:] if old else have + new
        mesh['extras']['targetNames'] = names = labels[:3] + names[3:] + labels[3:] if old else names + labels
        if mesh.get('weights'):
            mesh['weights'] = [0.0] * len(names)
        where[name] = [names.index(x) for x in labels]
    doc['asset'].setdefault('extras', {})['faces'] = 1
    kit = Kit.__new__(Kit)
    kit.doc, kit.bin = doc, blob
    kit.tidy()
    print(f'{path}: {write(path, kit.doc, kit.bin, {}):,} bytes')
    with open(manifest) as f:
        entry = json.load(f)
    one = lambda i: [float(i == k) for k in range(len(FACES))]
    entry['groups']['face'] = [{'id': 'chiseled', 'label': 'Chiseled', 'nodes': [], 'weights': one(-1)}] + [
        {'id': key, 'label': f[0], 'nodes': [], 'weights': one(k)} for k, (key, f) in enumerate(FACES.items())]
    entry['morphNodes'] = list(where)
    entry['faceTargets'] = where
    with open(manifest, 'w') as f:
        json.dump(entry, f, indent=1)


if __name__ == '__main__':
    main()
