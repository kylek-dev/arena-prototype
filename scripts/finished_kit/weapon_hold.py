"""Closes both kits' hands on a weapon's grip, by the skin itself (ADR 0140).

    python weapon_hold.py            # writes assets/data/weapon_holds.toml
    python weapon_hold.py --check    # only measures

The kits' own fist is a loose one beside whatever the hand socket holds: the socket lies in the middle of the palm,
too far from the knuckles for a finger to reach round. Here the grip is seated at the base of the fingers (`SEAT`,
the same on both bodies), leaning forward as a hand holds a knife, and every finger is bent joint by joint until the
inside of it lies on the handle: the least gap over its three bones, with no more than 3 mm of skin pressed in. The
thumb then closes over the handle beside the index finger. Solved on one hand and mirrored.

The game writes these rotations over the clips' fingers while the weapon is in the hand, and turns the hand by `TURN`
(crates/arena-client/src/weapon_hold.rs). The weapon clips are made for that turned hand: run
scripts/blender/motion_clips.py after this."""
import os
import sys

import numpy as np
from scipy.optimize import minimize

from gltfkit import accessor, local_matrix, mat_to_quat, read_glb
from mend import KITS, Body

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../..')
OUT = os.path.join(ROOT, 'assets/data/weapon_holds.toml')
WEAPON = 'moonlit-voidblade'
# On a grip thicker than the dagger's: the hand sits further off it by `OFF` of that.
STAVES = ('necromancer-scythe', 'tidesinger-bell-staff', 'wildkeeper-crook', 'plaguedoctor-vial-cane', 'bloodbinder-needle',
          'riftcaller-split-staff')
OFF = .8
# Degrees a weapon is turned about its own length in the hand: the split staff's two blades lie side by side for the
# camera behind its bearer, not one behind the other.
ROLL = {'riftcaller-split-staff': 100}
FINGERS = ('index', 'middle', 'ring', 'pinky')
# From the wrist along the palm and off its bones (m), and how far the blade leans towards the knuckles (degrees).
SEAT = dict(along=.108, off=.045, lean=12)
# Degrees the hand turns about its own length, thumb outward, while it holds the weapon: the clips' hands were posed
# empty, and their blades would pass through the legs. 10 clears the male standing, 18 both bodies in every gait.
TURN = 18
# How far a knuckle, a middle and an end joint bend, from straight (degrees).
BEND = np.array([88, 108, 78])


def unit(v):
    return v / np.linalg.norm(v)


def turn(axis, angle):
    x, y, z = axis
    k = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]])
    return np.eye(3) + np.sin(angle) * k + (1 - np.cos(angle)) * k @ k


class Grip:
    """The handle as a round bar of changing thickness along its length."""

    def __init__(self, weapon):
        doc, blob = read_glb(os.path.join(ROOT, f'assets/weapons/{weapon}/{weapon}.glb'))
        P = np.concatenate([accessor(doc, blob, p['attributes']['POSITION'])
                            for m in doc['meshes'] for p in m['primitives']]).astype(float)
        self.y = np.arange(-.135, .12, .005)
        self.r = np.array([np.quantile(np.hypot(*P[np.abs(P[:, 1] - y) < .006][:, [0, 2]].T), .9) for y in self.y])

    @classmethod
    def bar(cls, weapon, y):
        """One bar as thick as the weapon where the hand is: a staff's few points leave some slices empty."""
        doc, blob = read_glb(os.path.join(ROOT, f'assets/weapons/{weapon}/{weapon}.glb'))
        P = np.concatenate([accessor(doc, blob, p['attributes']['POSITION'])
                            for m in doc['meshes'] for p in m['primitives']]).astype(float)
        self = cls.__new__(cls)
        self.y, self.r = y, np.full(len(y), np.quantile(np.hypot(*P[np.abs(P[:, 1]) < .045][:, [0, 2]].T), .6))
        return self

    def gap(self, seat, X):
        """Metres from the handle's surface, and the points in its frame."""
        L = (X - seat[:3, 3]) @ seat[:3, :3]
        return np.hypot(L[:, 0], L[:, 2]) - np.interp(L[:, 1], self.y, self.r), L


class Hand:
    def __init__(self, kit, side):
        body = Body(os.path.join(KITS, kit, kit + '.glb'))
        doc, names = body.doc, body.names
        inverse = accessor(doc, body.bin, doc['skins'][0]['inverseBindMatrices']).reshape(-1, 4, 4)
        self.inverse = inverse.transpose(0, 2, 1).astype(float)
        self.rest, self.side = np.linalg.inv(self.inverse), side
        self.index = {n: i for i, n in enumerate(names)}
        self.socket = next(local_matrix(n) for n in doc['nodes'] if n.get('name') == f'socket_weapon_{side}')
        ours = [i for i, n in enumerate(names) if n.endswith('_' + side) and n.split('_')[0] in (*FINGERS, 'thumb', 'hand')]
        k = body.W[:, ours].sum(1) > .5
        self.V, self.W = body.V[k], body.W[k]
        new = np.full(len(body.V), -1)
        new[k] = np.arange(k.sum())
        T = new[body.T[k[body.T].all(1)]]
        face = np.cross(self.V[T[:, 1]] - self.V[T[:, 0]], self.V[T[:, 2]] - self.V[T[:, 0]])
        N = np.zeros_like(self.V)
        for c in range(3):
            np.add.at(N, T[:, c], face)
        self.N = N / np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-12)
        at = lambda n: self.rest[self.index[f'{n}_{side}']][:3, 3]
        self.at, self.wrist = at, at('hand')
        self.main = unit(at('middle_01') - self.wrist)
        across = at('index_01') - at('pinky_01')
        self.radial = unit(across - self.main * (across @ self.main))
        palm = np.cross(self.main, self.radial)
        self.palm = palm if palm[0] * self.wrist[0] < 0 else -palm                    # palms face the body at rest
        self.chain = {f: [f'{f}_0{i}_{side}' for i in (1, 2, 3)] + [f'{f}_04_leaf_{side}'] for f in (*FINGERS, 'thumb')}
        self.part = {f: [np.where(self.W[:, [self.index[n] for n in (c[k:k + 1] if k < 2 else c[2:])]].sum(1) > .55)[0]
                         for k in range(3)] for f, c in self.chain.items()}
        self.hinge = {f: unit(np.cross(unit(at(f + '_02') - at(f + '_01')), self.palm)) for f in FINGERS}
        # A thumb bends towards its pad: across the flat of its tip, from the nail to the palm.
        self.d1, self.d3 = unit(at('thumb_02') - at('thumb_01')), unit(at('thumb_03') - at('thumb_02'))
        q = self.V[self.part['thumb'][2]]
        t = (q - at('thumb_03')) @ self.d3
        q = q[(t > .006) & (t < .026)]
        q = q - q.mean(0)
        q = q - np.outer(q @ self.d3, self.d3)
        flat = np.linalg.svd(q, full_matrices=False)[2]
        inward = unit(self.palm - .6 * self.radial)
        pad = flat[1] if abs(flat[1] @ inward) > .35 else flat[0]
        self.pad = pad * np.sign(pad @ inward)
        self.hinge['thumb'] = unit(np.cross(self.d3, self.pad))

    def seat(self):
        """The grip's frame: X, Y up the shaft to the thumb's side, Z to the knuckles."""
        lean = np.radians(SEAT['lean'])
        y = self.radial * np.cos(lean) + self.main * np.sin(lean)
        z = self.main * np.cos(lean) - self.radial * np.sin(lean)
        m = np.eye(4)
        m[:3, :3] = np.stack([np.cross(y, z), y, z], 1)
        m[:3, 3] = self.wrist + self.main * SEAT['along'] + self.palm * SEAT['off']
        return m

    def bones(self, angles):
        """World matrices with the fingers of `angles` bent (radians): spread and three joints, or the thumb's five."""
        out = self.rest.copy()
        for f, a in angles.items():
            h = self.hinge[f]
            if f == 'thumb':
                n = np.cross(h, self.d1)
                turns = [turn(n, a[1]) @ turn(h, a[0]) @ turn(self.d1, a[2]), turn(h, a[3]), turn(h, a[4])]
            else:
                turns = [turn(self.palm, a[0]) @ turn(h, a[1]), turn(h, a[2]), turn(h, a[3])]
            moved = np.eye(4)
            for n, r in zip(self.chain[f], turns):
                o, step = self.at(n[:-2]), np.eye(4)
                step[:3, :3], step[:3, 3] = r, o - r @ o
                moved = moved @ step
                out[self.index[n]] = moved @ self.rest[self.index[n]]
            out[self.index[self.chain[f][3]]] = moved @ self.rest[self.index[self.chain[f][3]]]
        return out

    def skin(self, bones, some=slice(None)):
        V = np.c_[self.V[some], np.ones(len(self.V[some]))]
        return np.einsum('vj,jab,vb->va', self.W[some], (bones @ self.inverse)[:, :3], V, optimize=True)

    def straight(self, f):
        """How far each joint of a finger is already bent at rest."""
        p = [self.at(f'{f}_0{i}') for i in (1, 2, 3)]
        d = unit(p[2] - p[1])
        q = self.V[self.part[f][2]]
        p.append(q[np.argsort(-(q - p[2]) @ d)[:6]].mean(0))
        way = [self.main] + [unit(b - a) for a, b in zip(p, p[1:])]
        return np.array([np.degrees(np.arctan2(np.cross(a, b) @ self.hinge[f], a @ b)) for a, b in zip(way, way[1:])])


def least(cost, starts, steps):
    return min((minimize(cost, np.array(s, float), method='Nelder-Mead',
                         options=dict(maxiter=steps, xatol=.05, fatol=1e-3)) for s in starts), key=lambda r: r.fun).x


def fingers(hand, grip, seat):
    """Degrees from rest for each finger, and how it lies."""
    out, notes = {}, {}
    for f, beside in (('middle', None), ('ring', 'middle'), ('pinky', 'ring'), ('index', 'middle')):
        some = np.unique(np.concatenate(hand.part[f]))
        part = [np.searchsorted(some, p) for p in hand.part[f]]
        way = [unit(hand.at(f + '_02') - hand.at(f + '_01')), hand.at(f + '_03') - hand.at(f + '_02')]
        way = [way[0], unit(way[1]), unit(way[1])]
        inside = [q[(hand.N[p] @ np.cross(hand.hinge[f], d)) > .55] for q, p, d in zip(part, hand.part[f], way)]
        rest = hand.straight(f)
        low, high, near = np.array([-9, *-rest]), np.array([9, *(BEND - rest)]), out.get(beside)

        def lie(a):
            return grip.gap(seat, hand.skin(hand.bones({f: np.radians(a)}), some))[0] * 1e3

        def cost(a):
            b = np.clip(a, low, high)
            mm = lie(b)
            e = sum(w * np.mean(np.clip(mm[i] + .8, 0, 14)) for w, i in zip((.4, 1, 1.2), inside))
            e += .12 * (np.clip(-mm - 2, 0, None) ** 2).sum() + 3 * max(0, -mm.min() - 3) ** 2
            e += .002 * (b[3] + rest[2] - .6 * (b[2] + rest[1])) ** 2 + .02 * b[0] ** 2 + .5 * ((a - b) ** 2).sum()
            return e if near is None else e + .0012 * ((b[1:] - near[1:]) ** 2).sum()
        starts = [np.array(s) - [0, *rest] for s in ([0, 60, 60, 35], [0, 40, 75, 45], [0, 75, 45, 30])]
        out[f] = np.clip(least(cost, starts + ([near] if near is not None else []), 700), low, high)
        mm = lie(out[f])
        notes[f] = (out[f][1:] + rest).round().astype(int).tolist(), [round(float(mm[i].mean()), 1) for i in inside], mm.min()
    return out, notes


def thumb(hand, grip, seat, closed):
    """The thumb's five angles (degrees) over the handle and the closed fingers, and the cost."""
    bones = hand.bones({f: np.radians(a) for f, a in closed.items()})
    skin, bars = hand.skin(bones), []
    for f in ('index', 'middle', 'ring'):
        p = [bones[hand.index[n]][:3, 3] for n in hand.chain[f][:3]]
        end = hand.index[hand.chain[f][2]]
        d = bones[end][:3, :3] @ hand.rest[end][:3, :3].T @ unit(hand.at(f + '_03') - hand.at(f + '_02'))
        p.append(p[2] + d * (((skin[hand.part[f][2]] - p[2]) @ d).max() - .008))
        for k in range(3):
            q, a, b = skin[hand.part[f][k]], p[k], p[k + 1]
            t = np.clip((q - a) @ (b - a) / ((b - a) @ (b - a)), 0, 1)[:, None]
            bars.append((a, b, np.median(np.linalg.norm(q - a - t * (b - a), axis=1))))
    some = np.unique(np.concatenate(hand.part['thumb']))
    pad, middle = (np.searchsorted(some, p)[(hand.N[p] @ hand.pad) > .5] for p in hand.part['thumb'][:0:-1])
    mirror = 1 if hand.side == 'r' else -1                                            # its side turns, hand to hand
    low, high = np.array([-35, -50, -40, 0, 12.]), np.array([55, 50, 40, 60, 70.])

    def cost(a):
        b = np.clip(a, low, high)
        X = hand.skin(hand.bones({'thumb': np.radians(b)}), some)
        mm, L = grip.gap(seat, X)
        for p, q, r in bars:
            t = np.clip((X - p) @ (q - p) / ((q - p) @ (q - p)), 0, 1)[:, None]
            mm = np.minimum(mm, np.linalg.norm(X - p - t * (q - p), axis=1) - r)
        mm = mm * 1e3
        return (2.2 * np.mean(np.clip(mm[pad] + .5, 0, 25)) + .5 * np.mean(np.clip(mm[middle] + .5, 0, 25))
                + .12 * (np.clip(-mm - 1.5, 0, None) ** 2).sum() + .004 * ((L[pad, 1].mean() - .012) * 1e3) ** 2
                + .0006 * ((b - [15, 0, 0, 22, 32]) ** 2 * [.5, .5, 1.5, 1, 1]).sum() + .5 * ((a - b) ** 2).sum())
    starts = [(x, y * mirror, z * mirror, 30, 30) for x in (0, 20, 40) for y in (-20, 10) for z in (-25, 0, 25)]
    a = np.clip(least(cost, starts, 1500), low, high)
    return a, cost(a)


def solved(kit, grip):
    """Both hands: {side: {joint: its matrix under its parent joint}}."""
    hands = {s: Hand(kit, s) for s in 'rl'}
    best = None
    for s, hand in hands.items():
        closed, notes = fingers(hand, grip, hand.seat())
        a, cost = thumb(hand, grip, hand.seat(), closed)
        if best is None or cost < best[0]:
            best = cost, s, {**closed, 'thumb': a}, notes
    _, solved_on, angles, notes = best
    print(kit, '| bend of knuckle, middle, end; gap on each (mm):',
          '; '.join(f'{f} {n[0]} {n[1]}, at most {-n[2]:.1f} pressed in' for f, n in notes.items()),
          '| thumb', angles['thumb'].round().astype(int).tolist())
    out = {}
    for s, hand in hands.items():
        flip = 1 if s == solved_on else -1
        own = {f: np.radians(a * ([1, flip, flip, 1, 1] if f == 'thumb' else [flip, 1, 1, 1])) for f, a in angles.items()}
        bones, out[s] = hand.bones(own), {}
        for f, chain in hand.chain.items():
            for n, parent in zip(chain, [f'hand_{s}'] + chain):
                out[s][n] = np.linalg.inv(bones[hand.index[parent]]) @ bones[hand.index[n]]
    return hands, out


def main():
    dagger, off = Grip(WEAPON), SEAT['off']
    lines = ['# Generated by scripts/finished_kit/weapon_hold.py (ADR 0140): do not edit.',
             '# How a hand holds a weapon, a kit and a hand: where its grip sits in the hand',
             '# socket, how the hand turns from where a clip has it, and the rotation of every',
             '# finger joint under its parent (x, y, z, w).', '']
    for weapon in (WEAPON, *STAVES):
        grip = dagger if weapon == WEAPON else Grip.bar(weapon, dagger.y)
        SEAT['off'] = off if weapon == WEAPON else off + OFF * (grip.r[0] - np.interp(0, dagger.y, dagger.r))
        for kit in ('meshy-human-male', 'meshy-human-female'):
            print(weapon, f'{2e3 * np.interp(0, grip.y, grip.r):.0f} mm')
            hands, held = solved(kit, grip)
            for s, hand in hands.items():
                place = np.linalg.inv(hand.socket) @ np.linalg.inv(hand.rest[hand.index[f'hand_{s}']]) @ hand.seat()
                roll = turn(np.array([0., 1, 0]), np.radians(ROLL.get(weapon, 0) * (1 if s == 'r' else -1)))
                length = hand.rest[hand.index[f'hand_{s}']][:3, :3].T @ hand.main
                wrist = turn(unit(length), np.radians(TURN if s == 'r' else -TURN))
                number = lambda v: '[' + ', '.join(f'{x + 0:.5f}' for x in v) + ']'
                lines += [f'["{weapon}"."{kit}".{s}]', f'translation = {number(place[:3, 3])}',
                          f'rotation = {number(mat_to_quat(place[:3, :3] @ roll))}', f'hand = {number(mat_to_quat(wrist))}',
                          f'["{weapon}"."{kit}".{s}.fingers]']
                lines += [f'{n} = {number(mat_to_quat(m[:3, :3]))}' for n, m in held[s].items()] + ['']
    if '--check' not in sys.argv:
        with open(OUT, 'w') as f:
            f.write('\n'.join(lines).rstrip() + '\n')
        print('wrote', os.path.relpath(OUT))


if __name__ == '__main__':
    main()
