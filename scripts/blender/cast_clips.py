"""Author the Riftcaller's casting clips on a finished kit's own skeleton (ADR 0134).

    blender -b --factory-startup -P scripts/blender/cast_clips.py -- [--kit male|female] [--check]
        [--strips DIR [--views game,front,side,close] [--clips throw,heavy,crush]] [--blend FILE]

Writes assets/animations/casting/<kit id>.glb: the kit's 65 joints and six clips, no mesh. The web build
adds the clips to the kit's GLB (scripts/character_kits.py); the kit files are only read here.

How a clip is made: the performance is keyed on a few controls (hips, chest, head, shoulders, hands, elbows,
fingers, feet) as Blender F-curves, in KEYS below; every frame is then solved onto the skeleton (analytic
two-bone IK for arms and legs, the spine shared over three bones) relative to the first frame of the kit's
own Idle, so a clip that starts and ends on 'idle' keys meets Idle exactly. Nothing is hand-baked: edit a key
and run it again.

Units: milliseconds; metres and degrees in the caster's own axes (right, up, forward), for the male kit. A
smaller body's hand targets scale with its shoulder height, and its feet stay on its own floor.
"""
import json
import math
import os
import struct
import sys

import bpy
import numpy as np
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(ROOT, 'scripts', 'finished_kit'))
from cast_clip_keys import CLIPS, SCALE  # noqa: E402
from gltfkit import accessor, local_matrix, parents, quat_to_mat, read_glb, mat_to_quat  # noqa: E402

SIDES = ('r', 'l')
FINGERS = ('index', 'middle', 'ring', 'pinky')
HELPERS = {f'shoulder_{s}': f'upperarm_{s}' for s in SIDES}
# The male's shoulder height at rest: the body the keys are written for.
REFERENCE_SHOULDER = 1.470


# ---- small maths, in glTF axes (x = the caster's left, y up, z forward) ----

def gl(v):
    """(right, up, forward) -> glTF."""
    return np.array([-v[0], v[1], v[2]], float)


def ruf(v):
    """glTF -> (right, up, forward)."""
    return np.array([-v[0], v[1], v[2]], float)


def unit(v):
    return v / max(np.linalg.norm(v), 1e-9)


def axis(a, degrees):
    t = math.radians(degrees)
    a = unit(np.asarray(a, float))
    k = np.array([[0, -a[2], a[1]], [a[2], 0, -a[0]], [-a[1], a[0], 0]])
    return np.eye(3) + math.sin(t) * k + (1 - math.cos(t)) * k @ k


def turn(yaw, pitch, roll):
    """Yaw to the caster's right, pitch forward, roll to the right, in degrees."""
    return axis((0, 1, 0), -yaw) @ axis((1, 0, 0), pitch) @ axis((0, 0, 1), roll)


def power(r, share):
    """`share` of the rotation `r`."""
    q = mat_to_quat(r)
    if q[3] < 0:
        q = -q
    angle = 2 * math.acos(min(1.0, q[3]))
    if angle < 1e-7:
        return np.eye(3)
    return axis(q[:3], math.degrees(angle) * share)


def frame(primary, secondary):
    """An orthonormal frame: `primary`, and `secondary` squared to it."""
    a = unit(primary)
    b = unit(secondary - a * np.dot(a, secondary))
    return np.stack([a, b, np.cross(a, b)], 1)


# ---- the kit ----

class Kit:
    def __init__(self, body):
        self.id = f'meshy-human-{body}'
        self.path = os.path.join(ROOT, 'assets/characters/kits', self.id, f'{self.id}.glb')
        self.doc, self.bin = read_glb(self.path)
        nodes = self.doc['nodes']
        # The shoulders' helpers (ADR 0145) belong to no clip: the game turns them by the arms.
        self.joints = [i for i in self.doc['skins'][0]['joints'] if nodes[i]['name'] not in HELPERS]
        self.helpers = {i: (HELPERS[nodes[i]['name']], local_matrix(nodes[i]))
                        for i in self.doc['skins'][0]['joints'] if i not in self.joints}
        self.name = {i: nodes[i]['name'] for i in self.joints}
        self.index = {n: i for i, n in self.name.items()}
        self.parent = {i: p for i, p in parents(self.doc).items() if i in self.name and p in self.name}
        self.rest = {i: local_matrix(nodes[i]) for i in self.joints}
        self.idle = dict(self.rest)
        clip = next(a for a in self.doc['animations'] if a['name'] == 'Idle')
        for c in clip['channels']:
            i, path = c['target']['node'], c['target']['path']
            v = accessor(self.doc, self.bin, clip['samplers'][c['sampler']]['output'])[0].astype(float)
            m = self.idle[i].copy()
            if path == 'rotation':
                m[:3, :3] = quat_to_mat(v / np.linalg.norm(v))
            else:
                m[:3, 3] = v
            self.idle[i] = m
        # parents before children
        self.order = []
        while len(self.order) < len(self.joints):
            for i in self.joints:
                if i not in self.order and self.parent.get(i) in (*self.order, None):
                    self.order.append(i)
        self.rest_world = self.world(self.rest)
        self.idle_world = self.world(self.idle)
        self.ratio = self.at(self.rest_world, 'upperarm_r')[1] / REFERENCE_SHOULDER

    def world(self, local):
        w = {}
        for i in self.order:
            p = self.parent.get(i)
            w[i] = (w[p] if p in w else np.eye(4)) @ local[i]
        return w

    def with_helpers(self, world):
        """`world` and the helper joints where the game puts them: at half of their arm's turn from rest."""
        out = dict(world)
        for i, (arm, rest) in self.helpers.items():
            arm = self.index[arm]
            collar = world[self.parent[arm]]
            m = np.linalg.inv(collar) @ world[arm]
            m[:3, :3] = rest[:3, :3] @ power(rest[:3, :3].T @ m[:3, :3], 0.5)
            out[i] = collar @ m
        return out

    def at(self, world, joint):
        return world[self.index[joint]][:3, 3]

    def hand_axes(self, world, s):
        """The way the fingers point and the way the palm faces."""
        wrist = self.at(world, f'hand_{s}')
        along = unit(self.at(world, f'middle_01_{s}') - wrist)
        thumb = self.at(world, f'index_01_{s}') - self.at(world, f'pinky_01_{s}')
        palm = np.cross(thumb, along) if s == 'r' else np.cross(along, thumb)
        return along, unit(palm - along * np.dot(along, palm))

    def grip(self, world, s):
        """Where an effect held in the hand sits: off the palm, at the knuckles."""
        along, palm = self.hand_axes(world, s)
        return self.at(world, f'hand_{s}') + along * 0.09 + palm * 0.06

    # -- controls at the first Idle frame

    def defaults(self):
        w, d = self.idle_world, {}
        for s in SIDES:
            d[f'hand_{s}'] = ruf(self.at(w, f'hand_{s}'))
            along, palm = self.hand_axes(w, s)
            d[f'point_{s}'], d[f'palm_{s}'] = ruf(along), ruf(palm)
            shoulder, elbow, wrist = (self.at(w, f'{j}_{s}') for j in ('upperarm', 'lowerarm', 'hand'))
            d[f'elbow_{s}'] = ruf(unit(self.bend(shoulder, elbow, wrist)))
            d[f'fingers_{s}'] = np.array([1.0, 1.0, 1.0])
            d[f'shoulder_{s}'] = np.zeros(2)
            d[f'foot_{s}'] = np.zeros(3)
            d[f'step_{s}'] = np.zeros(2)
            d[f'knee_{s}'] = np.zeros(1)
        for c in ('hips', 'hips_turn', 'chest_turn', 'head_turn'):
            d[c] = np.zeros(3)
        d['tremor'] = np.zeros(2)
        return d

    @staticmethod
    def bend(a, b, c):
        line = unit(c - a)
        return (b - a) - line * np.dot(b - a, line)

    # -- solving

    def limb(self, world, upper, lower, tip, start, goal, pole, soft, limit):
        """Two-bone IK: orient `upper` and `lower` so `tip` reaches `goal`, bending toward `pole`. The bend
        axis stays the joint's own (its Idle hinge), so an elbow or knee never breaks sideways."""
        w0 = self.idle_world
        a0, b0, c0 = (self.at(w0, j) for j in (upper, lower, tip))
        la, lb = np.linalg.norm(b0 - a0), np.linalg.norm(c0 - b0)
        reach = goal - start
        far, limit = np.linalg.norm(reach), (la + lb) * limit
        soft = max((la + lb) * soft, np.linalg.norm(c0 - a0))   # Idle's own reach is never shortened
        if far > soft:                                     # ease into full stretch: no elbow pop
            far = soft + (limit - soft) * (1 - math.exp(-(far - soft) / (limit - soft)))
        line = unit(reach)
        side = unit(pole - line * np.dot(pole, line))
        x = (far * far + la * la - lb * lb) / (2 * far)
        h = math.sqrt(max(la * la - x * x, 0.0))
        elbow, end = start + line * x + side * h, start + line * far
        hinge0 = np.cross(b0 - a0, c0 - b0)
        hinge = np.cross(elbow - start, end - elbow)
        for joint, d0, d in ((upper, b0 - a0, elbow - start), (lower, c0 - b0, end - elbow)):
            i = self.index[joint]
            world[i] = np.eye(4)
            world[i][:3, :3] = frame(d, hinge) @ frame(d0, hinge0).T @ w0[i][:3, :3]
            world[i][:3, 3] = start if joint == upper else elbow
        return end

    def solve(self, c):
        """The skeleton's world matrices for one frame of control values `c`."""
        w0, world, delta = self.idle_world, {}, {}
        local = dict(self.idle)
        k = self.ratio

        def place(joint, d):
            """Turn `joint` by `d` from its Idle world orientation, hanging from its parent."""
            i = self.index[joint]
            p = world[self.parent[i]]
            m = np.eye(4)
            m[:3, :3] = d @ w0[i][:3, :3]
            m[:3, 3] = (p @ np.append(local[i][:3, 3], 1.0))[:3]
            world[i], delta[joint] = m, d

        world[self.index['root']] = w0[self.index['root']]
        hips = turn(*c['hips_turn'])
        place('pelvis', hips)
        world[self.index['pelvis']][:3, 3] = self.at(w0, 'pelvis') + gl(c['hips']) * k
        chest = turn(*c['chest_turn'])
        # the low spine bends least, the chest most; each bone turns in the frame of the one below it
        spine = hips
        for joint, share in (('spine_01', 0.22), ('spine_02', 0.33), ('spine_03', 0.45)):
            spine = spine @ power(chest, share)
            place(joint, spine)
        head = turn(*c['head_turn'])
        place('neck_01', spine @ power(spine.T @ head, 0.45))
        place('Head', head)
        for s in SIDES:
            mirror = 1 if s == 'r' else -1
            forward, lift = c[f'shoulder_{s}']
            place(f'clavicle_{s}', spine @ axis((0, 1, 0), forward * mirror) @ axis((0, 0, 1), -lift * mirror))
            i = self.index[f'upperarm_{s}']
            start = (world[self.parent[i]] @ np.append(local[i][:3, 3], 1.0))[:3]
            self.limb(world, f'upperarm_{s}', f'lowerarm_{s}', f'hand_{s}', start,
                      gl(c[f'hand_{s}']), gl(c[f'elbow_{s}']), 0.93, 0.985)
            # the hand, and most of its twist taken by the forearm so the wrist skin does not wring
            along0, palm0 = self.hand_axes(w0, s)
            turned = frame(gl(c[f'point_{s}']), gl(c[f'palm_{s}'])) @ frame(along0, palm0).T
            h, f = self.index[f'hand_{s}'], self.index[f'lowerarm_{s}']
            goal = turned @ w0[h][:3, :3]
            fore = world[f][:3, :3]
            length = fore @ unit(local[h][:3, 3])
            carried = fore @ local[h][:3, :3]
            q = mat_to_quat(goal @ carried.T)
            twist = math.degrees(2 * math.atan2(float(np.dot(q[:3], length)), q[3]))
            twist = (twist + 180) % 360 - 180
            world[f][:3, :3] = axis(length, twist * 0.6) @ fore
            m = np.eye(4)
            m[:3, :3] = goal
            m[:3, 3] = (world[f] @ np.append(local[h][:3, 3], 1.0))[:3]
            world[h] = m
            self.wrist[s] = (twist, math.degrees(math.acos(np.clip(np.dot(
                length, unit(goal @ unit(local[self.index[f'middle_01_{s}']][:3, 3]))), -1, 1))))
            # fingers: shares of the rest (straight) -> Idle (a loose fist) rotation
            near, rest, thumb = c[f'fingers_{s}']
            for finger in (*FINGERS, 'thumb'):
                for n in (1, 2, 3):
                    share = thumb if finger == 'thumb' else near if n == 1 else rest
                    # away from Idle the outer fingers close a little ahead of the inner ones
                    ahead = {'index': -0.06, 'ring': 0.03, 'pinky': 0.08}.get(finger, 0.0)
                    share += share * ahead * min(1.0, abs(share - 1.0) * 4)
                    i = self.index[f'{finger}_0{n}_{s}']
                    a, b = self.rest[i][:3, :3], self.idle[i][:3, :3]
                    m = self.idle[i].copy()
                    m[:3, :3] = a @ power(a.T @ b, share)
                    local[i] = m
            # the foot turns about its ball, toes flat: (right, up, forward) of the ball, (yaw, heel lift)
            foot, ball = self.index[f'foot_{s}'], self.index[f'ball_{s}']
            yaw, heel = c[f'step_{s}']
            flat = axis((0, 1, 0), -yaw)
            b0, a0 = self.at(w0, f'ball_{s}'), self.at(w0, f'foot_{s}')
            out = flat @ unit((b0 - a0) * [1, 0, 1])
            lifted = axis(np.cross((0, 1, 0), out), heel) @ flat
            b = b0 + gl(c[f'foot_{s}'])
            ankle = b + lifted @ (a0 - b0)
            i = self.index[f'thigh_{s}']
            start = (world[self.parent[i]] @ np.append(local[i][:3, 3], 1.0))[:3]
            hip0, knee0 = self.at(w0, f'thigh_{s}'), self.at(w0, f'calf_{s}')
            pole = axis((0, 1, 0), -float(c[f'knee_{s}'][0])) @ self.bend(hip0, knee0, a0)
            got = self.limb(world, f'thigh_{s}', f'calf_{s}', f'foot_{s}', start, ankle, pole, 0.985, 0.9995)
            self.off[s] = float(np.linalg.norm(got - ankle))
            m = np.eye(4)
            m[:3, :3] = lifted @ w0[foot][:3, :3]
            m[:3, 3] = got
            world[foot] = m
            place(f'ball_{s}', flat)
        for i in self.order:
            if i not in world:
                world[i] = world[self.parent[i]] @ local[i]
        return world

    wrist, off = {}, {}


# ---- keys -> F-curves -> frames ----

EASE = {
    None: ('BEZIER', 'AUTO'),                              # slow in, slow out, no overshoot
    'whip': ('EXPO', 'EASE_OUT'),                          # away at full speed, landing softly
    'heavy': ('CUBIC', 'EASE_IN_OUT'),
    'drop': ('QUAD', 'EASE_IN'),
    'settle': ('SINE', 'EASE_IN_OUT'),
    'even': ('LINEAR', 'AUTO'),
}


def curves(kit, name, spec):
    """The clip's keys as one Blender action on a controls empty; returns its F-curves by channel."""
    from bpy_extras import anim_utils
    start = kit.defaults()
    holder = bpy.data.objects.new(f'Controls_{name}', None)
    bpy.context.scene.collection.objects.link(holder)
    action = bpy.data.actions.new(f'Controls_{name}')
    slot = action.slots.new(id_type='OBJECT', name=holder.name)
    holder.animation_data_create().action = action
    holder.animation_data.action_slot = slot
    bag = anim_utils.action_ensure_channelbag_for_slot(action, slot)
    k, out = kit.ratio, {}
    for channel, base in start.items():
        keys = spec['keys'].get(channel, [(0, 'idle')])
        holder[channel] = [float(v) for v in base]
        out[channel] = []
        for n in range(len(base)):
            curve = bag.fcurves.ensure(f'["{channel}"]', index=n, group_name=channel)
            for key in keys:
                t, value = key[0], key[1]
                value = base if isinstance(value, str) else value
                v = float(value[n])
                if channel.startswith('hand_') and not isinstance(key[1], str):
                    v *= k
                p = curve.keyframe_points.insert(t * 0.06, v)     # 60 frames a second
                p.interpolation, p.easing = EASE[key[2] if len(key) > 2 else None]
                p.handle_left_type = p.handle_right_type = 'AUTO_CLAMPED'
            curve.update()
            out[channel].append(curve)
    return out


def tremble(t, hold, amount):
    """A strained shiver that closes on itself over the hold: whole numbers of waves."""
    if not amount.any():
        return np.zeros(3), 0.0
    span = hold[1] - hold[0]
    x = (t - hold[0]) / span * 2 * math.pi
    waves = span / 1000
    n = [max(1, round(f * waves)) for f in (5.3, 7.1, 8.7)]
    shiver = np.array([math.sin(n[0] * x) + 0.6 * math.sin(n[2] * x),
                       0.8 * math.sin(n[1] * x) + 0.5 * math.sin(n[0] * x),
                       0.5 * math.sin(n[2] * x)]) * amount[0] / 1000
    return shiver, math.sin(x) * amount[1]


def frames(kit, spec, fc):
    """(times in seconds, world matrices) of every sample."""
    step = 1000 / spec['fps']
    count = round(spec['length'] / step)
    times, poses, report = [], [], []
    for n in range(count + 1):
        t = min(n * step, spec['length'])
        c = {name: np.array([curve.evaluate(t * 0.06) for curve in cs]) for name, cs in fc.items()}
        if 'hold' in spec:
            # past the hold's end (a short tail the game never lingers in) the loop simply goes on
            shiver, breath = tremble(t, spec['hold'], c['tremor'])
            c['hand_r'] = c['hand_r'] + shiver
            c['hand_l'] = c['hand_l'] + shiver[[1, 0, 2]] * [-1, 1, 1]
            c['hips'] = c['hips'] + np.array([0, breath * 0.004, 0])
            c['chest_turn'] = c['chest_turn'] + np.array([shiver[0] * 60, -breath * 1.0, 0])
            c['shoulder_r'] = c['shoulder_r'] + [0, breath * 1.4]
            c['shoulder_l'] = c['shoulder_l'] + [0, breath * 1.4]
        elif c['tremor'].any():
            shiver, _ = tremble(t, (0, 1000), c['tremor'])
            c['hand_r'] = c['hand_r'] + shiver
            c['hand_l'] = c['hand_l'] + shiver * [-1, 1, 1]
        poses.append(kit.solve(c))
        times.append(t / 1000)
        report.append((dict(kit.wrist), dict(kit.off)))
    return times, poses, report


# ---- the library file ----

def reduce(times, q, tolerance):
    """Indices of the keys that keep every dropped one within `tolerance` degrees of a slerp."""
    times, q = np.asarray(times, float), np.asarray(q, float)
    keep, a = [0], 0
    while a < len(q) - 1:
        b = a + 1
        while b + 1 < len(q):
            trial = b + 1
            f = ((times[a + 1:trial] - times[a]) / (times[trial] - times[a]))[:, None]
            mid = q[a] * (1 - f) + q[trial] * f
            near = np.abs((mid * q[a + 1:trial]).sum(1)) / np.linalg.norm(mid, axis=1)
            if 2 * math.degrees(math.acos(min(1.0, float(near.min())))) > tolerance:
                break
            b = trial
        keep.append(b)
        a = b
    return keep


def write(kit, clips, path, only=None, generator='cast_clips.py',
          copyright='Casting clips: MIT, see LICENSE.txt. Joint names and rest pose of the kit.', props=None):
    """Writes `clips` as a library without a mesh. `only` names, for a clip, the joints it moves (else all).
    `props` moves nodes that are no joints: for a clip, {(node, path): (times, values)}, rotations as x, y, z, w."""
    nodes, views, accessors, blob = [], [], [], bytearray()
    where = {i: n for n, i in enumerate(kit.order)}
    for i in kit.order:
        node = {'name': kit.name[i]}
        source = kit.doc['nodes'][i]
        for key in ('translation', 'rotation', 'scale'):
            if key in source:
                node[key] = source[key]
        children = [where[c] for c in kit.order if kit.parent.get(c) == i]
        if children:
            node['children'] = children
        nodes.append(node)
    for prop in sorted({node for tracks in (props or {}).values() for node, _ in tracks}):
        where[prop] = len(nodes)
        nodes.append({'name': prop})
    shared = {}

    def put(array, kind, component, **extra):
        data = array.tobytes()
        key = (data, kind, component)
        if key not in shared:
            blob.extend(b'\0' * (-len(blob) % 4))
            views.append({'buffer': 0, 'byteOffset': len(blob), 'byteLength': len(data)})
            blob.extend(data)
            accessors.append({'bufferView': len(views) - 1, 'componentType': component,
                              'count': len(array), 'type': kind, **extra})
            shared[key] = len(accessors) - 1
        return shared[key]

    animations = []
    for name, (times, poses) in clips.items():
        channels, samplers = [], []

        def track(node, target, at, values, component, **extra):
            t = np.array(at, np.float32)
            samplers.append({'input': put(t, 'SCALAR', 5126, min=[float(t[0])], max=[float(t[-1])]),
                             'output': put(values, 'VEC4' if target == 'rotation' else 'VEC3', component, **extra),
                             'interpolation': 'LINEAR'})
            channels.append({'sampler': len(samplers) - 1, 'target': {'node': node, 'path': target}})

        for i in kit.order:
            if only and name in only and kit.name[i] not in only[name]:
                continue
            p = kit.parent.get(i)
            local = [w[i] if p not in w else np.linalg.inv(w[p]) @ w[i] for w in poses]
            q = np.array([mat_to_quat(m[:3, :3]) for m in local])
            for n in range(1, len(q)):
                if np.dot(q[n], q[n - 1]) < 0:
                    q[n] = -q[n]
            fine = not kit.name[i].startswith((*FINGERS, 'thumb', 'ball'))
            keep = reduce(times, q, 0.03 if fine else 0.15)
            packed = np.clip(np.round(q[keep] * 32767), -32767, 32767).astype('<i2')
            track(where[i], 'rotation', [times[n] for n in keep], packed, 5122, normalized=True)
            if kit.name[i] == 'pelvis':
                track(where[i], 'translation', times, np.array([m[:3, 3] for m in local], np.float32), 5126)
        for (node, target), (at, values) in (props or {}).get(name, {}).items():
            if target == 'rotation':
                packed = np.clip(np.round(np.array(values) * 32767), -32767, 32767).astype('<i2')
                track(where[node], target, at, packed, 5122, normalized=True)
            else:
                track(where[node], target, at, np.array(values, np.float32), 5126)
        animations.append({'name': name, 'channels': channels, 'samplers': samplers})
    doc = {'asset': {'version': '2.0', 'generator': f'Pitborn scripts/blender/{generator}',
                     'copyright': copyright},
           'scene': 0, 'scenes': [{'name': kit.id, 'nodes': [where[kit.order[0]], *range(len(kit.order), len(nodes))]}], 'nodes': nodes,
           'animations': animations, 'accessors': accessors, 'bufferViews': views,
           'buffers': [{'byteLength': len(blob) + (-len(blob) % 4)}]}
    text = json.dumps(doc, separators=(',', ':')).encode()
    text += b' ' * (-len(text) % 4)
    blob.extend(b'\0' * (-len(blob) % 4))
    data = (struct.pack('<III', 0x46546C67, 2, 28 + len(text) + len(blob)) +
            struct.pack('<II', len(text), 0x4E4F534A) + text +
            struct.pack('<II', len(blob), 0x004E4942) + bytes(blob))
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, 'wb') as f:
        f.write(data)
    return len(data)


# ---- what the poses measure ----

def measure(kit, name, spec, times, poses, report):
    def show(v):
        return '(' + ', '.join(f'{x:+.2f}' for x in ruf(v) * SCALE) + ')'
    marks = [('hold', spec['hold'][0])] if 'hold' in spec else [('strike', spec['strike'])]
    for label, at in marks:
        n = min(range(len(times)), key=lambda i: abs(times[i] * 1000 - at))
        r, l = kit.grip(poses[n], 'r'), kit.grip(poses[n], 'l')
        print(f'  {name} {label} @{at} ms, in game metres (right, up, forward): '
              f'right {show(r)} left {show(l)} between {show((r + l) / 2)} apart '
              f'{np.linalg.norm(r - l) * SCALE:.2f}; wrists (twist, bend) '
              + ' '.join(f'{s} {report[n][0][s][0]:+.0f} {report[n][0][s][1]:.0f}' for s in SIDES))
    bend = max(r[0][s][1] for r in report for s in SIDES)
    twist = max(abs(r[0][s][0]) for r in report for s in SIDES)
    slip = max(r[1][s] for r in report for s in SIDES)
    # planted: while a ball is on the floor it must not travel
    slide = 0.0
    for s in SIDES:
        b = np.array([kit.at(w, f'ball_{s}') for w in poses])
        floor = b[:, 1] < kit.at(kit.idle_world, f'ball_{s}')[1] + 0.004
        both = floor[1:] & floor[:-1]
        if both.any():
            slide = max(slide, float(np.linalg.norm(np.diff(b[:, [0, 2]], axis=0)[both], axis=1).max()))
    low = min(kit.at(w, j)[1] for w in poses for j in ('ball_l', 'ball_r', 'foot_l', 'foot_r'))
    ends = [max(np.linalg.norm(kit.at(poses[e], j) - kit.at(kit.idle_world, j)) for j in kit.index)
            for e in (0, -1)]
    print(f'  {name}: {len(times)} samples to {times[-1]:.3f} s; worst wrist twist {twist:.0f} bend {bend:.0f}; '
          f'ankle short of its goal {slip * 1000:.1f} mm; planted slide {slide * 1000:.1f} mm a sample; '
          f'lowest foot joint {low * 1000:.1f} mm; from Idle at start {ends[0] * 1000:.1f} mm, end {ends[1] * 1000:.1f} mm')


# ---- previews ----

def preview(kit, baked, directory, views, only):
    """Frame strips of the kit's own meshes, from where the game's camera stands and closer."""
    scene = bpy.context.scene
    bpy.ops.import_scene.gltf(filepath=kit.path)
    arm = next(o for o in scene.objects if o.type == 'ARMATURE')
    arm.animation_data_clear()
    hair = 'Hair_SweptBack' if kit.id.endswith('-male') else None
    for o in list(scene.objects):
        if o.type != 'MESH':
            continue
        if o.name.startswith(('Brows_', 'Icosphere', 'Beard_')):
            o.hide_render = True
        if o.name.startswith('Hair_'):
            hair = hair or o.name
            o.hide_render = o.name != hair
    scene.render.engine = 'BLENDER_WORKBENCH'
    shade = scene.display.shading
    shade.light, shade.color_type = 'STUDIO', 'TEXTURE'
    shade.show_shadows = shade.show_cavity = True
    shade.show_specular_highlight = False
    scene.display.shadow_focus = 0.2
    scene.display.light_direction = (-0.35, 0.45, 0.82)
    scene.view_settings.view_transform = 'Standard'
    scene.world = bpy.data.worlds.new('w')
    scene.world.color = (0.16, 0.17, 0.19)
    bpy.ops.mesh.primitive_plane_add(size=8)
    floor = bpy.context.object
    bpy.ops.object.mode_set(mode='EDIT')
    bpy.ops.mesh.subdivide(number_cuts=15)
    bpy.ops.object.mode_set(mode='OBJECT')
    slab = []
    for n, tone in enumerate((0.30, 0.36)):
        m = bpy.data.materials.new(f'floor{n}')
        m.diffuse_color = (tone, tone, tone, 1)
        m.use_nodes = True
        b = next(x for x in m.node_tree.nodes if x.type == 'BSDF_PRINCIPLED')
        b.inputs['Base Color'].default_value = (tone, tone, tone, 1)
        floor.data.materials.append(m)
        slab.append(m)
    for p in floor.data.polygons:
        p.material_index = int(math.floor(p.center.x * 2) + math.floor(p.center.y * 2)) % 2
    camera = bpy.data.objects.new('cam', bpy.data.cameras.new('cam'))
    scene.collection.objects.link(camera)
    scene.camera = camera
    # (eye, focus, vertical field of view) in Blender axes: the caster faces -Y, its right is -X
    shots = {
        'game': ((0.0, 10.8, 5.6), (0, -0.1, 0.92), 10.2),
        'shoulder': ((-1.9, 4.6, 2.9), (-0.1, -0.25, 0.95), 22),
        'front': ((-1.6, -7, 1.7), (0, 0, 0.92), 16),
        'side': ((-7.5, -0.6, 1.5), (0, -0.2, 0.92), 15.5),
        'hands': None,                                     # follows the hands
    }
    c = Matrix(((1, 0, 0), (0, 0, -1), (0, 1, 0))).to_4x4()      # glTF -> Blender axes
    ci = c.inverted()
    bind = {i: Matrix(kit.rest_world[i].tolist()).inverted() for i in kit.joints}
    bones = {i: arm.data.bones[kit.name[i]] for i in kit.joints}
    for name, (times, poses, spec) in baked.items():
        if only and not any(o in name.lower() for o in only):
            continue
        for view in views:
            scene.render.resolution_x, scene.render.resolution_y = 400, 460
            shown = []
            for at in spec['shots']:
                n = min(range(len(times)), key=lambda i: abs(times[i] * 1000 - at))
                for i in kit.order:
                    m = c @ Matrix(poses[n][i].tolist()) @ bind[i] @ ci @ bones[i].matrix_local
                    p = kit.parent.get(i)
                    if p is None:
                        arm.pose.bones[kit.name[i]].matrix_basis = bones[i].matrix_local.inverted() @ m
                    else:
                        up = c @ Matrix(poses[n][p].tolist()) @ bind[p] @ ci @ bones[p].matrix_local
                        link = bones[p].matrix_local.inverted() @ bones[i].matrix_local
                        arm.pose.bones[kit.name[i]].matrix_basis = link.inverted() @ up.inverted() @ m
                bpy.context.view_layer.update()
                if shots[view]:
                    eye, focus, fov = shots[view]
                else:
                    at_hand = kit.grip(poses[n], 'r')
                    if 'Throw' not in name:
                        at_hand = (at_hand + kit.grip(poses[n], 'l')) / 2
                    focus = (c.to_3x3() @ Vector(at_hand)).to_tuple()
                    eye, fov = tuple(Vector(focus) + Vector((-1.3, -2.6, 0.9))), 9 if 'Throw' in name else 17
                camera.location = eye
                camera.rotation_euler = (Vector(focus) - Vector(eye)).to_track_quat('-Z', 'Y').to_euler()
                camera.data.sensor_fit, camera.data.angle = 'VERTICAL', math.radians(fov)
                file = os.path.join(directory, 'frames', f'{kit.id}_{name}_{view}_{at:04d}.png')
                scene.render.filepath = file
                bpy.ops.render.render(write_still=True)
                shown.append(file)
            cells = []
            for file in shown:
                image = bpy.data.images.load(file)
                w, h = image.size
                px = np.empty(w * h * 4, np.float32)
                image.pixels.foreach_get(px)
                px = px.reshape(h, w, 4)
                px[:, :2] = (0.05, 0.05, 0.05, 1)
                cells.append(px)
                bpy.data.images.remove(image)
            wide = (len(cells) + 1) // 2                   # two rows, left to right, the top one first
            cells += [np.zeros_like(cells[0])] * (2 * wide - len(cells))
            sheet = np.concatenate([np.concatenate(cells[wide:], 1), np.concatenate(cells[:wide], 1)], 0)
            h, w = sheet.shape[:2]
            strip = bpy.data.images.new('strip', w, h)
            strip.pixels.foreach_set(sheet.ravel())
            strip.filepath_raw = os.path.join(directory, f'{kit.id.split("-")[-1]}_{name}_{view}.png')
            strip.file_format = 'PNG'
            strip.save()
            bpy.data.images.remove(strip)


def main():
    argv = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []

    def option(flag, default=None):
        return argv[argv.index(flag) + 1] if flag in argv else default
    bodies = [option('--kit')] if '--kit' in argv else ['male', 'female']
    only = option('--clips', '')
    only = only.split(',') if only else []
    for body in bodies:
        bpy.ops.wm.read_factory_settings(use_empty=True)
        kit = Kit(body)
        print(f'{kit.id}: hand targets x{kit.ratio:.3f}')
        baked = {}
        for name, spec in CLIPS.items():
            fc = curves(kit, name, spec)
            times, poses, report = frames(kit, spec, fc)
            measure(kit, name, spec, times, poses, report)
            baked[name] = (times, poses, spec)
        path = os.path.join(ROOT, 'assets/animations/casting', f'{kit.id}.glb')
        if '--check' in argv:
            path = os.path.join(bpy.app.tempdir, 'check.glb')
        size = write(kit, {n: (t, p) for n, (t, p, _) in baked.items()}, path)
        print(f'  wrote {path}: {size:,} bytes')
        if option('--blend'):
            bpy.ops.wm.save_as_mainfile(filepath=os.path.abspath(option('--blend')))
        if option('--strips'):
            preview(kit, baked, os.path.abspath(option('--strips')),
                    option('--views', 'game,shoulder,front,side').split(','), only)


if __name__ == '__main__':
    main()
