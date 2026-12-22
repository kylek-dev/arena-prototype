"""Fit captured moves onto the finished kits' own skeletons, as weapon clips (ADR 0139, ADR 0144).

    blender -b --factory-startup -P scripts/blender/motion_clips.py -- [--check] [--only female] [--poses DIR]

The moves are Meshy's animation library, put on the human female there and downloaded; the downloads stay
outside the repository (`$PITBORN_MOTION`, by default ~/dev/pitborn-gen/nightblade). Writes two libraries a kit,
assets/animations/weapons/<kit id>.glb and pairs/<kit id>.glb, which the web build adds to the kit
(scripts/character_kits.py); the male has no pair yet.

Nothing is keyed by hand. A move's bones turn from their bind pose as the source's do, the hips travel as they
do, and the fingers keep the kit's loose fist (the game closes them on the weapon: ADR 0140). Then:

- **a body that stands like a person** (`posed`): the captured stance leans 45 degrees, and the same turns on our
  longer collarbones and neck dragged the shoulders 8 cm down and threw the head forward. `STANCE` says how much of
  each is kept, how far an upper arm may go behind the chest, across it, up and about itself, how far a wrist
  bends, and where the neck sits. The user set these in Blender, watching it, 2026-12-19.
- **straight back to the guard** (`homeward`): after the cut the capture threw the elbow up and let the hand hang from
  it; the arm goes the shortest way from the end of the cut to where the guard is taken up again instead.

- **time** (`speed`): the cut runs as it was captured; only the way back to the stance is quicker, so the clip
  lasts one swing and its end is its beginning. A few hundredths of the stance follow, for a late next swing.
- **an upper clip** (`<name>_Upper`) without hips and legs, for a body that runs or flies: the chest keeps its
  direction in the world, over the three spine bones, and the legs stay the gait's.
- **clear of the body** (`ease_off`): where a blade comes nearer than `CLEAR`, the elbow opens by
  the smallest angle that frees it, rising and falling smoothly.

The female's slash is another capture, made heavier by `power_slash.py`; what is said above of posture, the way back
and time is the male's. `dagger_pair.py` adds her left hand to it.
"""
import math
import os
import sys
import tomllib

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import cast_clips as cast  # noqa: E402
from cast_clips import ROOT, SIDES, accessor, axis, local_matrix, mat_to_quat, parents, power, quat_to_mat, read_glb  # noqa: E402

SOURCE = os.path.expanduser(os.environ.get('PITBORN_MOTION', '~/dev/pitborn-gen/nightblade'))
FPS = 60
# `length`: one swing (s), then `tail` more of the stance, for a late next one; `strike`: the blow. arena-client's
# swing_clip.rs has the same for both bodies. The male's: seconds of the source where the clip begins, the blow, where
# the way back begins, where it ends, and where the arm that struck has its guard again.
MOVES = {'Dagger_Slash_Right': {
    'male': {'source': 'meshy-slash/slash.glb', 'begin': 5 / 30, 'strike': 16 / 30, 'back': 20 / 30, 'end': 43 / 30,
             'guard': 33 / 30, 'length': 1.0, 'tail': 0.12, 'arm': 'r'},
    'female': {'source': 'meshy-slash2/combo.glb', 'begin': 0.0, 'strike': 11 / 30, 'length': 1.0, 'tail': 0.12,
               'arm': 'r', 'made_by': 'power_slash'}}}
# The cuts of a fight that goes on, right and left in turn, and the left one's way home (ADR 0145).
_PAIRED = {**MOVES['Dagger_Slash_Right']['female'], 'made_by': 'dagger_pair'}
PAIR = {'Dagger_Pair_Right': {'female': _PAIRED}, 'Dagger_Pair_Left': {'female': {**_PAIRED, 'arm': 'l'}},
        'Dagger_Slash_Left': {'female': {**_PAIRED, 'arm': 'l'}}}
# Each a folder of assets/animations.
LIBRARIES = {'weapons': MOVES, 'pairs': PAIR}
MAP = {'pelvis': 'Hips', 'spine_01': 'Spine02', 'spine_02': 'Spine01', 'spine_03': 'Spine',
       'neck_01': 'neck', 'Head': 'Head'}
for _s, _side in (('l', 'Left'), ('r', 'Right')):
    MAP |= {f'{ours}_{_s}': _side + theirs for ours, theirs in (
        ('clavicle', 'Shoulder'), ('upperarm', 'Arm'), ('lowerarm', 'ForeArm'), ('hand', 'Hand'),
        ('thigh', 'UpLeg'), ('calf', 'Leg'), ('foot', 'Foot'), ('ball', 'ToeBase'))}
SPINE = (('spine_01', 0.22), ('spine_02', 0.33), ('spine_03', 0.45))
LEGS = ('root', 'pelvis', *(f'{j}_{s}' for j in ('thigh', 'calf', 'foot', 'ball') for s in SIDES))
# Lines along the blade in the hand socket's frame (up the grip, toward the edge), past the guard.
BLADE = tuple(tuple((y, z + lean) for y, z in ((0.12, 0.0), (0.20, 0.0), (0.28, 0.0), (0.35, -0.004), (0.43, -0.02)))
              for lean in (-0.022, 0.0, 0.022))
CLEAR = 0.012
WEAPON = 'moonlit-voidblade'
# Shares of the captured movement that stay: the chest's lean, the hips', the shoulders' drop and their slide forward
# and back, the head's tilt; `neck`: how far from the chest's way to the head's it faces. `behind` and `across` are
# how far an upper arm may point behind the chest, and how far it must stay from crossing it (0 to 1), `raised` how
# high (0 level with the shoulder), and `carry` how much of that turn the forearm and the blade follow. `rolled`:
# degrees an upper arm may roll inward and outward about itself. `bent` and `cocked`: how far a wrist goes to the palm
# or its back, and to the thumb or the little finger (sines); `shared`: how much of the hand's roll the forearm takes.
STANCE = {'lean': 0.42, 'hips': 0.6, 'drop': 0.15, 'rise': 0.8, 'slide': 0.9, 'neck': 0.5, 'head': 0.6,
          'behind': 0.34, 'across': 0.12, 'raised': -0.3, 'carry': 0.5, 'rolled': (-28, 90),
          'bent': 0.34, 'cocked': 0.22, 'shared': 0.5}


def rotation(m):
    u, _, v = np.linalg.svd(m[:3, :3])
    return u @ v


def between(a, b, u):
    """A local matrix `u` of the way from `a` to `b`."""
    m = np.eye(4)
    m[:3, 3] = a[:3, 3] * (1 - u) + b[:3, 3] * u
    ra, rb = rotation(a), rotation(b)
    m[:3, :3] = ra @ power(ra.T @ rb, u)
    return m


class Source:
    """A downloaded move: its skeleton's world matrices at any time, and at its bind pose."""

    def __init__(self, path):
        self.doc, blob = read_glb(path)
        nodes = self.doc['nodes']
        self.parent = parents(self.doc)
        self.index = {n['name']: i for i, n in enumerate(nodes) if 'name' in n}
        self.rest = {i: local_matrix(n) for i, n in enumerate(nodes)}
        skin = self.doc['skins'][0]
        inverse = accessor(self.doc, blob, skin['inverseBindMatrices']).reshape(-1, 4, 4).transpose(0, 2, 1)
        self.bind = {nodes[j]['name']: np.linalg.inv(inverse[k].astype(float)) for k, j in enumerate(skin['joints'])}
        clip = self.doc['animations'][0]
        self.tracks = {}
        for c in clip['channels']:
            s = clip['samplers'][c['sampler']]
            self.tracks[c['target']['node'], c['target']['path']] = (
                accessor(self.doc, blob, s['input']).ravel().astype(float),
                accessor(self.doc, blob, s['output']).astype(float))

    def world(self, at):
        local = dict(self.rest)
        for (i, path), (t, v) in self.tracks.items():
            if path == 'scale':
                continue
            n = int(np.clip(np.searchsorted(t, at + 1e-6) - 1, 0, len(t) - 1))
            after = min(n + 1, len(t) - 1)
            u = 0.0 if after == n else float(np.clip((at - t[n]) / (t[after] - t[n]), 0, 1))
            a, b = v[n], v[after]
            m = local[i].copy()
            if path == 'rotation':
                q = a * (1 - u) + (b if a @ b > 0 else -b) * u
                m[:3, :3] = quat_to_mat(q / np.linalg.norm(q))
            else:
                m[:3, 3] = a * (1 - u) + b * u
            local[i] = m
        memo = {}

        def world(i):
            if i not in memo:
                memo[i] = (world(self.parent[i]) if i in self.parent else np.eye(4)) @ local[i]
            return memo[i]
        return {n: world(i) for n, i in self.index.items()}


def fitted(kit, source, at):
    """The kit's world matrices for the source's pose at `at` seconds."""
    theirs, rest, world = source.world(at), kit.rest_world, {}
    scale = kit.at(rest, 'pelvis')[1] / source.bind['Hips'][1, 3]
    for i in kit.order:
        name, parent = kit.name[i], kit.parent.get(i)
        if parent is None:
            world[i] = rest[i].copy()
            continue
        fist = name.split('_')[0] in (*cast.FINGERS, 'thumb')
        m = world[parent] @ (kit.idle if fist else kit.rest)[i]
        if name in MAP:
            turned = rotation(theirs[MAP[name]]) @ rotation(source.bind[MAP[name]]).T
            m[:3, :3] = turned @ rest[i][:3, :3]
        if name == 'pelvis':
            m[:3, 3] = rest[i][:3, 3] + (theirs['Hips'][:3, 3] - source.bind['Hips'][:3, 3]) * scale
        world[i] = m
    return world


def about(a, b):
    """The shortest turn from direction `a` to `b`."""
    a, b = a / np.linalg.norm(a), b / np.linalg.norm(b)
    way = np.cross(a, b)
    n = np.linalg.norm(way)
    return np.eye(3) if n < 1e-7 else axis(way / n, math.degrees(math.atan2(n, a @ b)))


def rolled(turned, about_):
    """Degrees `turned` rolls about the direction `about_`."""
    r = about(about_, turned @ about_).T @ turned
    way = np.array([r[2, 1] - r[1, 2], r[0, 2] - r[2, 0], r[1, 0] - r[0, 1]]) / 2
    return math.degrees(math.atan2(way @ about_, (np.trace(r) - 1) / 2))


def upright(turned, keep):
    """`turned` with `keep` of its lean, and all of its turn about the vertical."""
    lean = about(np.array([0, 1.0, 0]), turned @ [0, 1.0, 0])
    return power(lean, keep) @ lean.T @ turned


def soft(x, limit, give=0.12):
    """`x` up to `limit`, then easing to at most `limit + give`."""
    return x if x <= limit else limit + give * (1 - math.exp(-(x - limit) / give))


def posed(kit, world, changed=None):
    """`world`, a captured pose, on a body that stands like a person (`STANCE`, and what is `changed` of it)."""
    stance = STANCE | (changed or {})
    rest, at = kit.rest_world, kit.index
    was = {n: rotation(world[i]) @ rotation(rest[i]).T for n, i in at.items()}
    now = {n: was[n] for n in MAP}
    now['pelvis'] = upright(was['pelvis'], stance['hips'])
    chest = upright(was['spine_03'], stance['lean'])
    for joint, share in (('spine_01', 0.3), ('spine_02', 0.65), ('spine_03', 1.0)):
        now[joint] = now['pelvis'] @ power(now['pelvis'].T @ chest, share)
    now['Head'] = upright(was['Head'], stance['head'])
    now['neck_01'] = chest @ power(chest.T @ now['Head'], stance['neck'])
    for s, out in (('l', 1), ('r', -1)):
        collar, upper_, lower, hand = (f'{j}_{s}' for j in ('clavicle', 'upperarm', 'lowerarm', 'hand'))
        bone = rest[at[upper_]][:3, 3] - rest[at[collar]][:3, 3]
        went = was['spine_03'].T @ was[collar] @ bone - bone
        went = went * [0, stance['drop' if went[1] < 0 else 'rise'], stance['slide']]
        now[collar] = chest @ about(bone, bone + went)
        place = lambda n: rest[at[f'{n}_{s}']][:3, 3]
        bone, fore = cast.unit(place('lowerarm') - place('upperarm')), cast.unit(place('hand') - place('lowerarm'))
        points = chest.T @ was[upper_] @ bone
        kept = np.array([-out * soft(-out * points[0], -stance['across']), soft(points[1], stance['raised']),
                         -soft(-points[2], stance['behind'])])
        freed = about(points, kept)
        follow = chest @ power(freed, stance['carry']) @ chest.T
        # The upper arm: where it points, then how far it rolls (inward is negative).
        arm = freed @ chest.T @ was[upper_]
        hang = about(bone, arm @ bone)
        roll, (low, high) = -out * rolled(hang.T @ arm, bone), stance['rolled']
        roll = low - soft(low - roll, 0, 14) if roll < low else soft(roll, high, 14)
        now[upper_] = chest @ hang @ axis(bone, -out * roll)
        # The wrist stays firm, and the forearm shares the hand's roll.
        main = cast.unit(place('middle_01') - place('hand'))
        thumb = place('index_01') - place('pinky_01')
        thumb = cast.unit(thumb - main * (thumb @ main))
        palm = np.cross(main, thumb)
        way, held = follow @ was[lower] @ fore, follow @ was[hand]
        side, bend = (held.T @ way) @ thumb, (held.T @ way) @ palm
        side = math.copysign(soft(abs(side), stance['cocked'], 0.08), side)
        bend = math.copysign(soft(abs(bend), stance['bent'], 0.1), bend)
        along = math.sqrt(max(1 - side ** 2 - bend ** 2, 0.05))
        now[hand] = about(held @ (main * along + thumb * side + palm * bend), way) @ held
        straight = about(now[upper_] @ fore, way) @ now[upper_]
        now[lower] = axis(way, rolled(straight.T @ now[hand], fore) * stance['shared']) @ straight
    out = {}
    for i in kit.order:
        name, parent = kit.name[i], kit.parent.get(i)
        if parent is None:
            out[i] = world[i].copy()
            continue
        out[i] = out[parent] @ np.linalg.inv(world[parent]) @ world[i]
        if name in now:
            out[i][:3, :3] = now[name] @ rotation(rest[i])
        if name == 'pelvis':
            out[i][:3, 3] = world[i][:3, 3]
    return out


def smooth(x):
    x = min(max(x, 0.0), 1.0)
    return x * x * (3 - 2 * x)


def homeward(kit, move, at, world, spent, guard):
    """`world`, the source's pose at `at`: between the end of the cut (`spent`) and the `guard`, the arm that struck
    goes the shortest way from the one pose to the other."""
    if not move['back'] < at < move['guard']:
        return world
    u = smooth((at - move['back']) / (move['guard'] - move['back']))
    much = smooth((at - move['back']) * 12) * smooth((move['guard'] - at) * 10)
    chain = [kit.index[n] for n in ('spine_03', *(f'{j}_{move["arm"]}' for j in ('upperarm', 'lowerarm', 'hand')))]
    above, out = dict(zip(chain[1:], chain)), {}
    for i in kit.order:
        parent = kit.parent.get(i)
        out[i] = world[i].copy() if parent is None else out[parent] @ np.linalg.inv(world[parent]) @ world[i]
        if i in above:
            first, last, now = (rotation(w[above[i]]).T @ rotation(w[i]) for w in (spent, guard, world))
            straight = first @ power(first.T @ last, u)
            out[i][:3, :3] = rotation(out[above[i]]) @ now @ power(now.T @ straight, much)
    return out


def speed(move, t):
    """The source's time at `t` seconds of the clip."""
    cut, ramp = move['back'] - move['begin'], 0.1
    if t <= cut:
        return move['begin'] + t
    left = move['length'] - cut
    quick = (move['end'] - move['back'] - ramp / 2) / (left - ramp / 2)
    x = min(t, move['length']) - cut
    if x <= ramp:
        return move['back'] + x + (quick - 1) * x * x / (2 * ramp)
    return move['back'] + ramp * (1 + quick) / 2 + quick * (x - ramp)


def locals_of(kit, world):
    return {i: world[i] if kit.parent.get(i) not in world else np.linalg.inv(world[kit.parent[i]]) @ world[i]
            for i in kit.order}


def upper(kit, world):
    """`world` from the waist up on Idle's hips: the chest faces where it did."""
    out, w0 = {}, kit.idle_world
    local = locals_of(kit, world)
    chest = world[kit.index['spine_03']][:3, :3] @ w0[kit.index['spine_03']][:3, :3].T
    shared, turn = {}, np.eye(3)
    for joint, share in SPINE:
        turn = turn @ power(chest, share)
        shared[joint] = turn
    for i in kit.order:
        name, parent = kit.name[i], kit.parent.get(i)
        if name in LEGS:
            out[i] = w0[i]
            continue
        out[i] = out[parent] @ local[i]
        if name in shared:
            out[i] = out[i].copy()
            out[i][:3, :3] = shared[name] @ w0[i][:3, :3]
    return out


class Flesh:
    """A kit's own body, skinned in numpy, to cast the blades at."""

    def __init__(self, kit):
        self.kit, self.parts, self.faces, count = kit, [], [], 0
        doc = kit.doc
        self.socket = {n['name'][-1]: local_matrix(n) for n in doc['nodes']
                       if n.get('name', '').startswith('socket_weapon_')}
        with open(os.path.join(ROOT, 'assets/data/weapon_holds.toml'), 'rb') as f:
            holds = tomllib.load(f)[WEAPON][kit.id]
        self.turn = {}
        for s, hold in holds.items():
            self.turn[s] = quat_to_mat(hold['hand'])
            seat = np.eye(4)
            seat[:3, :3], seat[:3, 3] = quat_to_mat(hold['rotation']), hold['translation']
            self.socket[s] = self.socket[s] @ seat
        for node in doc['nodes']:
            if 'mesh' not in node or not node.get('name', '').startswith(('Body_', 'Trunks')):
                continue
            skin = doc['skins'][node['skin']]
            inverse = accessor(doc, kit.bin, skin['inverseBindMatrices']).reshape(-1, 4, 4).transpose(0, 2, 1)
            for p in doc['meshes'][node['mesh']]['primitives']:
                at = p['attributes']
                position = accessor(doc, kit.bin, at['POSITION']).astype(float)
                weights = accessor(doc, kit.bin, at['WEIGHTS_0']).astype(float)
                self.parts.append((np.c_[position, np.ones(len(position))],
                                   accessor(doc, kit.bin, at['JOINTS_0']).astype(int),
                                   weights / weights.sum(1, keepdims=True), skin['joints'], inverse.astype(float)))
                self.faces.append(accessor(doc, kit.bin, p['indices']).astype(int).reshape(-1, 3) + count)
                count += len(position)
        self.faces = np.concatenate(self.faces).tolist()

    def clearance(self, world, sides=SIDES):
        """For each side, how far its blade is from the body (m); negative where it passes through."""
        out, world = [], self.kit.with_helpers(world)
        for position, joints, weights, skin, inverse in self.parts:
            bones = np.stack([world[j] @ inverse[n] for n, j in enumerate(skin)])
            out.append(np.einsum('vk,vkij,vj->vi', weights, bones[joints], position)[:, :3])
        tree, found = BVHTree.FromPolygons(np.concatenate(out).tolist(), self.faces), {}
        for s in sides:
            m = world[self.kit.index[f'hand_{s}']] @ self.socket[s]
            near, through = 9.0, False
            for line in BLADE:
                points = [Vector((m @ (0, y, z, 1))[:3]) for y, z in line]
                for a, b in zip(points, points[1:]):
                    through |= tree.ray_cast(a, (b - a).normalized(), (b - a).length)[0] is not None
                near = min(near, *(tree.find_nearest(p)[3] for p in points[2:]))
            found[s] = -0.01 if through else near
        return found


def unturned(kit, flesh, world):
    """`world` with the hands turned back by what the game turns a hand that holds the weapon, over every clip."""
    local = locals_of(kit, world)
    for s, turn in flesh.turn.items():
        i = kit.index[f'hand_{s}']
        local[i] = local[i].copy()
        local[i][:3, :3] = local[i][:3, :3] @ turn.T
    return kit.world(local)


def open_arm(kit, world, s, about, degrees):
    """`world` with the forearm turned at the elbow, about an axis of the chest."""
    top, out = kit.index[f'lowerarm_{s}'], dict(world)
    chest = world[kit.index['spine_03']][:3, :3] @ kit.idle_world[kit.index['spine_03']][:3, :3].T
    m = np.eye(4)
    m[:3, :3] = axis(chest @ np.array(about, float), degrees)
    pivot = world[top][:3, 3]
    m[:3, 3] = pivot - m[:3, :3] @ pivot
    moved = {top}
    for i in kit.order:
        if i in moved or kit.parent.get(i) in moved:
            moved.add(i)
            out[i] = m @ world[i]
    return out


def ease_off(kit, flesh, s, poses, uppers):
    """Frees the blade of `s` wherever it nears the body, in both sets of poses alike."""
    def near(n, about=(0, 1, 0), degrees=0.0):
        return min(flesh.clearance(open_arm(kit, w[n], s, about, degrees), (s,))[s] for w in (poses, uppers))
    close = [n for n in range(len(poses)) if near(n) < CLEAR]
    if not close:
        return 'no blade near the body'
    first, last, soft = close[0], close[-1], round(0.12 * FPS)

    def share(n):
        away = max(first - n, n - last, 0) / soft
        return 0.5 + 0.5 * math.cos(math.pi * min(away, 1.0))
    window = [n for n in range(len(poses)) if share(n) > 0]
    for degrees in range(2, 26, 2):
        for about in ((0, 1, 0), (0, -1, 0), (1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1)):
            if all(near(n, about, degrees * share(n)) >= CLEAR for n in (*close, *window)):
                for n in window:
                    for w in (poses, uppers):
                        w[n] = open_arm(kit, w[n], s, about, degrees * share(n))
                return f'{s} elbow opened {degrees} deg about {about}, {first / FPS:.2f}-{last / FPS:.2f} s'
    raise SystemExit(f'{kit.id}: no small turn frees the {s} blade at {first / FPS:.2f}-{last / FPS:.2f} s')


def over(kit, strike, gait):
    """An upper clip's pose as the game plays it over a gait."""
    world, local, below = {}, locals_of(kit, strike), locals_of(kit, gait)
    for i in kit.order:
        mine = (below if kit.name[i] in LEGS else local)[i]
        parent = kit.parent.get(i)
        world[i] = mine if parent is None else world[parent] @ mine
    return world


def gait(kit, name, step=4):
    """Every `step`th pose of one of the kit's own clips."""
    clip = next(a for a in kit.doc['animations'] if a['name'] == name)
    tracks = [(c['target'], accessor(kit.doc, kit.bin, clip['samplers'][c['sampler']]['input']).ravel(),
               accessor(kit.doc, kit.bin, clip['samplers'][c['sampler']]['output']).astype(float))
              for c in clip['channels']]
    end, out = max(t[-1] for _, t, _ in tracks), []
    for at in np.arange(0, end, step / 30):
        local = dict(kit.rest)
        for target, t, v in tracks:
            if target['path'] == 'scale':
                continue
            value, m = v[int(np.argmin(abs(t - at)))], local[target['node']].copy()
            if target['path'] == 'rotation':
                m[:3, :3] = quat_to_mat(value / np.linalg.norm(value))
            else:
                m[:3, 3] = value
            local[target['node']] = m
        out.append(kit.world(local))
    return out


def straight_back(kit, source, move, times):
    """World poses at `times` of the clip: the cut as it was captured, and the shortest way back to its beginning."""
    pose = lambda at: posed(kit, fitted(kit, source, at))
    spent, guard = pose(move['back']), pose(move['guard'])
    poses = [homeward(kit, move, at, pose(at), spent, guard) for at in (speed(move, t) for t in times)]
    # The last fifth comes home to the first pose exactly, and stays there.
    first, home = locals_of(kit, poses[0]), move['length'] - 0.2
    for n, t in enumerate(times):
        if t > home:
            u = min((t - home) / 0.2, 1.0)
            u = u * u * (3 - 2 * u)
            local = locals_of(kit, poses[n])
            poses[n] = kit.world({i: between(local[i], first[i], u) for i in kit.order})
    return poses


def built(kit, flesh, name, move):
    source = Source(os.path.join(SOURCE, move['source']))
    count = round((move['length'] + move['tail']) * FPS)
    times = [n / FPS for n in range(count + 1)]
    if move.get('made_by') == 'power_slash':
        import power_slash
        poses = power_slash.poses(kit, flesh, source, times)
    elif move.get('made_by') == 'dagger_pair':
        import dagger_pair
        poses = dagger_pair.poses(kit, flesh, source, times, name)
    else:
        poses = straight_back(kit, source, move, times)
    uppers = [upper(kit, w) for w in poses]
    print(f'  {name}: {ease_off(kit, flesh, move["arm"], poses, uppers)}')
    strike = round((move['strike'] - move['begin']) * FPS)
    for label, w in (('standing', poses), ('upper', uppers)):
        reach = [kit.at(p, f'hand_{move["arm"]}')[2] - kit.at(p, 'spine_03')[2] for p in w]
        low = {s: min((flesh.clearance(p)[s], round(times[2 * n], 2)) for n, p in enumerate(w[::2])) for s in SIDES}
        print(f'    {label}: hand farthest forward at {np.argmax(reach) / FPS:.2f} s, blow at {strike / FPS:.2f};'
              f' blades clear by {low}')
    slip = {s: max(np.linalg.norm((kit.at(a, f'ball_{s}') - kit.at(b, f'ball_{s}'))[[0, 2]])
                   for a, b in zip(poses, poses[1:])) * FPS for s in SIDES}
    floor = min(kit.at(p, f'ball_{s}')[1] - kit.at(kit.idle_world, f'ball_{s}')[1] for p in poses for s in SIDES)
    print(f'    feet: fastest {slip["l"]:.2f} and {slip["r"]:.2f} m/s, lowest {floor * 1000:.0f} mm from the floor')
    for run in ('Move_Forward', 'Move_Backward', 'Strafe_Left', 'Strafe_Right', 'Jump'):
        steps, worst = gait(kit, run), []
        for n in range(0, len(uppers), 5):
            for k in (0, len(steps) // 2):
                found = flesh.clearance(over(kit, uppers[n], steps[(n // 5 + k) % len(steps)]))
                worst += [(d, s, round(times[n], 2)) for s, d in found.items()]
        cuts = sum(d < 0 for d, _, _ in worst)
        print(f'    over {run}: nearest {min(worst)}, {cuts} of {len(worst)} through the body')
    return times, poses, uppers


def main():
    argv = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []

    def option(flag):
        return argv[argv.index(flag) + 1] if flag in argv else None
    for body in [option('--only')] if option('--only') else ['male', 'female']:
        kit = cast.Kit(body)
        flesh = Flesh(kit)
        print(kit.id)
        for folder, moves in LIBRARIES.items():
            library(kit, flesh, folder, {name: bodies[body] for name, bodies in moves.items() if body in bodies},
                    body, option, '--check' not in argv)


def library(kit, flesh, folder, moves, body, option, write):
    """One file of `moves`."""
    if moves:
        clips, only = {}, {}
        for name, move in moves.items():
            times, poses, uppers = built(kit, flesh, name, move)
            for label, w in ((name, poses), (f'{name}_Upper', uppers)):
                clips[label] = times, [unturned(kit, flesh, p) for p in w]
            only[f'{name}_Upper'] = {n for n in kit.index if n not in LEGS}
            if option('--poses'):
                os.makedirs(option('--poses'), exist_ok=True)
                for part, w in (('whole', poses), ('upper', uppers)):
                    np.save(os.path.join(option('--poses'), f'{body}-{name}-{part}.npy'),
                            np.array([[p[i] for i in kit.order] for p in w]))
        if write:
            path = os.path.join(ROOT, 'assets/animations', folder, f'{kit.id}.glb')
            os.makedirs(os.path.dirname(path), exist_ok=True)
            size = cast.write(kit, clips, path, only, 'motion_clips.py',
                              'Motion: Meshy animation library, see README.md. Joint names and rest pose of the kit.')
            print(f'  wrote {path}: {size:,} bytes')


if __name__ == '__main__':
    main()
