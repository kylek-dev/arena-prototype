"""Author the dagger clips on a finished kit's own skeleton (ADR 0138): the stances, gaits, jump and strikes of
a fighter with a curved dagger in each hand.

    blender -b --factory-startup -P scripts/blender/dagger_clips.py -- [--kit male|female] [--check]
        [--strips DIR [--views game,front,side,close] [--clips slash,reel]] [--shared]

Writes assets/animations/daggers/<kit id>.glb, the kit's joints and these clips without a mesh, as
cast_clips.py does (its solver, curves and file format are used here). The keys are in dagger_clip_keys.py.

Every run also measures the blades against the kit's own skinned body, frame by frame: a blade may never pass
through it. `--shared` measures the kit's shared clips instead, to show what this library replaces.
"""
import math
import os
import sys

import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import cast_clips as cast  # noqa: E402
from cast_clips import ROOT, SIDES, accessor, axis, frame, gl, local_matrix, parents, quat_to_mat, read_glb, ruf, turn, unit  # noqa: E402
from dagger_clip_keys import CLIPS, GAITS, ORDER, POSES, left, pose  # noqa: E402

DAGGER = os.path.join(ROOT, 'assets/weapons/moonlit-voidblade/moonlit-voidblade.glb')
# How the pair lies sheathed, from the kit's back socket: (tilt, lean, roll, grip) of the right and the left.
# The game's own are `BACK_PAIR` in crates/arena-client/src/held_weapon.rs; a test compares them.
BACK = {'r': (24.8, 6.5, -15.0, (0.098, 0.182, -0.0297)), 'l': (23.9, -3.1, 1.3, (0.139, 0.183, -0.008))}
# Lines along the blade in the hand socket's frame (up the grip, toward the edge), past the guard.
BLADE = tuple(tuple((y, z + lean) for y, z in ((0.12, 0.0), (0.20, 0.0), (0.28, 0.0), (0.35, -0.004), (0.43, -0.02)))
              for lean in (-0.022, 0.0, 0.022))


class Armed(cast.Kit):
    """A kit whose hands are turned by the daggers in them, and whose 'idle' is a clip's own standing pose."""

    standing = 'ready'

    def __init__(self, body):
        super().__init__(body)
        self.socket = {}
        for node in self.doc['nodes']:
            if node.get('name', '').startswith('socket_weapon_'):
                self.socket[node['name'][-1]] = local_matrix(node)
        back = next(i for i, node in enumerate(self.doc['nodes']) if node.get('name') == 'socket_back')
        self.back = local_matrix(self.doc['nodes'][back]), parents(self.doc)[back]

    def defaults(self):
        d = super().defaults()
        for s in SIDES:
            for name in ('point', 'palm'):
                del d[f'{name}_{s}']
            for name in ('blade', 'edge'):
                d[f'{name}_{s}'] = np.zeros(3)
        d['spin'] = np.zeros(1)
        for channel, value in self.pose(self.standing).items():
            d[channel] = np.array(value, float) * (self.ratio if channel.startswith('hand_') else 1.0)
        return d

    def pose(self, name):
        return pose(name, self.id.split('-')[-1])

    def turned(self, s, blade, edge):
        """The hand's (fingers, palm) frame that holds its dagger along `blade`, its edge toward `edge`."""
        y = unit(blade)
        z = unit(edge - y * np.dot(edge, y))
        hand = np.stack([np.cross(y, z), y, z], 1) @ self.socket[s][:3, :3].T
        w0 = self.idle_world
        return hand @ w0[self.index[f'hand_{s}']][:3, :3].T @ frame(*self.hand_axes(w0, s))

    def solve(self, c):
        c = dict(c)
        for s in SIDES:
            f = self.turned(s, gl(c[f'blade_{s}']), gl(c[f'edge_{s}']))
            c[f'point_{s}'], c[f'palm_{s}'] = ruf(f[:, 0]), ruf(f[:, 1])
        world = super().solve(c)
        spin = np.eye(4)
        spin[:3, :3] = axis((0, 1, 0), float(c['spin'][0]))
        for i in self.order:
            if self.name[i] != 'root':
                world[i] = spin @ world[i]
        return world

    def dagger(self, world, s):
        return world[self.index[f'hand_{s}']] @ self.socket[s]

    def stowed(self, world, s):
        """The dagger as it lies on the back; `back_transform` in held_weapon.rs."""
        tilt, lean, roll, grip = BACK[s]
        out = -1.0 if s == 'r' else 1.0
        t, n = math.radians(tilt), math.radians(lean)
        tip = np.array([-out * math.sin(t), -math.cos(t), 0.0]) * math.cos(n) + [0, 0, math.sin(n)]
        flat = unit(np.array([0, 0, -1.0]) + tip * tip[2])
        m = np.eye(4)
        m[:3, :3] = np.stack([flat, tip, np.cross(flat, tip)], 1) @ axis((0, 1, 0), out * roll)
        m[:3, 3] = np.array(grip) * [out, 1, 1]
        local, joint = self.back
        return world[joint] @ local @ m

    def reach(self, world, s):
        """(wrist, blade, edge) of the hand that takes its dagger from the back. The pair lies with its edges
        out, where no wrist can follow: the hand closes the other way round and the blade turns half about
        its own length as it changes owner, its line and its grip where they were."""
        m = self.stowed(world, s) @ np.diag([-1.0, 1.0, -1.0, 1.0])
        return (m @ np.linalg.inv(self.socket[s]))[:3, 3], m[:3, 1], m[:3, 2]

    # -- the kit's own clips

    def clip(self, name):
        """(times, local matrices a joint) of one of the kit's clips, at its own keys."""
        animation = next(a for a in self.doc['animations'] if a['name'] == name)
        tracks, times = {}, None
        for c in animation['channels']:
            sampler = animation['samplers'][c['sampler']]
            t = accessor(self.doc, self.bin, sampler['input']).ravel().astype(float)
            times = t if times is None or len(t) > len(times) else times
            tracks[c['target']['node'], c['target']['path']] = (
                t, accessor(self.doc, self.bin, sampler['output']).astype(float))
        poses = []
        for at in times:
            local = dict(self.rest)
            for (i, path), (t, v) in tracks.items():
                n = int(np.clip(np.searchsorted(t, at + 1e-6) - 1, 0, len(t) - 1))
                after = min(n + 1, len(t) - 1)
                u = 0.0 if after == n else float(np.clip((at - t[n]) / (t[after] - t[n]), 0, 1))
                a, b = v[n], v[after]
                m = local[i].copy()
                if path == 'rotation':
                    m[:3, :3] = quat_to_mat(unit(a * (1 - u) + (b if a @ b > 0 else -b) * u))
                elif path == 'translation':
                    m[:3, 3] = a * (1 - u) + b * u
                local[i] = m
            poses.append(local)
        return times, poses


def sway(spec, t, c):
    for channel, (amount, waves, phase) in spec.get('sway', {}).items():
        turns = 2 * math.pi * phase
        c[channel.strip()] = c[channel.strip()] + np.array(amount) * (
            math.sin(turns + 2 * math.pi * waves * t / spec['length']) - math.sin(turns))


def authored(kit, name, spec):
    """(times, poses, report) of a keyed clip; `cast.frames`, from its own standing pose and with its sway. A
    key of 'back' is found on the body as it is turned at that moment (`Armed.reach`)."""
    kit.standing = spec.get('base', 'ready')
    spec = {**spec, 'keys': {channel: [
        (k[0], kit.pose(k[1])[channel] if k[1] in POSES else k[1], *k[2:]) if isinstance(k[1], str) else k
        for k in row] for channel, row in spec['keys'].items()}}
    if 'takes' in spec:
        first = {c: [k for k in row if k[1] != 'back'] for c, row in spec['keys'].items()}
        body = cast.curves(kit, f'{name}_body', {**spec, 'keys': first})
        held = {}
        for s, at in zip(SIDES, spec['takes']):
            found = kit.reach(kit.solve({c: np.array([f.evaluate(at * 0.06) for f in fs]) for c, fs in body.items()}), s)
            for channel, v, scale in zip(('hand', 'blade', 'edge'), found, (kit.ratio, 1, 1)):
                held[f'{channel}_{s}'] = tuple(ruf(v) / scale)
        spec['keys'] = {c: [(k[0], held[c], *k[2:]) if k[1] == 'back' else k for k in row] for c, row in spec['keys'].items()}
    fc = cast.curves(kit, name, spec)
    solve = kit.solve
    count = {'n': 0}

    def swayed(c):
        sway(spec, count['n'] * 1000 / spec['fps'], c)
        count['n'] += 1
        return solve(c)
    if 'sway' in spec:
        kit.solve = swayed
    try:
        return cast.frames(kit, spec, fc)
    finally:
        kit.__dict__.pop('solve', None)


def bend(kit, local, world, turns):
    """Turns the spine (yaw, pitch, roll) over its three bones, the head kept as level as it was."""
    face = world[kit.index['Head']][:3, :3].copy()
    for n, joint in enumerate(('spine_01', 'spine_02', 'spine_03'), 1):
        world[kit.index[joint]][:3, :3] = turn(*(turns * n / 3)) @ world[kit.index[joint]][:3, :3]
    neck = kit.index['neck_01']
    world[neck][:3, :3] = turn(*(turns / 2)) @ world[neck][:3, :3]
    world[kit.index['Head']][:3, :3] = face
    bent = [kit.index[j] for j in ('spine_01', 'spine_02', 'spine_03', 'neck_01', 'Head')]
    above = set(bent)
    for i in kit.order:
        parent = kit.parent.get(i)
        if parent not in above:
            continue
        above.add(i)
        at = (world[parent] @ np.append(local[i][:3, 3], 1.0))[:3]
        if i in bent:
            world[i][:3, 3] = at
        else:
            world[i] = world[parent] @ local[i]


def stride(gait, share):
    """A gait's arms and spine at `share` of its loop."""
    swings = math.cos(2 * math.pi * (share - gait['beat']))
    out = {'turn': np.array(gait['lean'], float) + (
        -swings * gait['twist'], -math.cos(4 * math.pi * (share - gait['beat'])) * gait['bob'], 0)}
    for s, u in (('r', swings), ('l', -swings)):
        back, by, fore = ({k: np.array(v, float) for k, v in gait[s][end].items()} for end in ('back', 'by', 'fore'))
        out[s] = {k: by[k] + (fore[k] - back[k]) / 2 * u + ((fore[k] + back[k]) / 2 - by[k]) * u * u for k in by}
    return out


def carried(kit, name):
    """The kit's clip `name`, its own legs and hips, with the spine and arms of `GAITS`."""
    times, locals_ = kit.clip(name)
    worlds = [kit.world(local) for local in locals_]
    w0, chest = kit.idle_world, kit.index['spine_03']
    for time, local, world in zip(times, locals_, worlds):
        c = stride(GAITS[name], time / times[-1])
        bend(kit, local, world, c['turn'])
        at, turned = world[chest][:3, 3], world[chest][:3, :3] @ w0[chest][:3, :3].T
        for s in SIDES:
            arm = c[s] if s == 'r' else left(c[s])
            i = kit.index[f'upperarm_{s}']
            start = (world[kit.parent[i]] @ np.append(local[i][:3, 3], 1.0))[:3]
            kit.arm(world, kit.idle, s, start, at + turned @ gl(arm['hand']) * kit.ratio, turned @ gl(arm['elbow']),
                    kit.turned(s, turned @ gl(arm['blade']), turned @ gl(arm['edge'])))
            for finger in (*cast.FINGERS, 'thumb'):
                for k in (1, 2, 3):
                    i = kit.index[f'{finger}_0{k}_{s}']
                    world[i] = world[kit.parent[i]] @ kit.idle[i]
    return list(times), worlds


# ---- the blades against the body ----

class Flesh:
    """The kit's own body, skinned in numpy, to cast the blades at."""

    def __init__(self, kit):
        self.kit, self.parts, self.faces, count = kit, [], [], 0
        doc = kit.doc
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

    def tree(self, world):
        out = []
        for position, joints, weights, skin, inverse in self.parts:
            bones = np.stack([world[j] @ inverse[n] for n, j in enumerate(skin)])
            out.append(np.einsum('vk,vkij,vj->vi', weights, bones[joints], position)[:, :3])
        self.points = np.concatenate(out)
        return BVHTree.FromPolygons(self.points.tolist(), self.faces)

    def cut(self, world):
        """For each side (does its blade pass through the body, its clearance in m, where)."""
        tree, found = self.tree(world), {}
        for s in SIDES:
            m = self.kit.dagger(world, s)
            hit, near = None, 9.0
            for line in BLADE:
                points = [Vector((m @ (0, y, z, 1))[:3]) for y, z in line]
                for a, b in zip(points, points[1:]):
                    where = tree.ray_cast(a, (b - a).normalized(), (b - a).length)[0]
                    if where is not None and hit is None:
                        hit = tuple(round(float(v), 2) for v in ruf(np.array(where)))
                # (nearer the guard the closest flesh is the hand that holds it)
                near = min(near, *(tree.find_nearest(p)[3] for p in points[2:]))
            found[s] = (hit, near)
        return found


def in_hand(name, time):
    """The sides whose dagger is in the hand at that time of a clip, the others on the back."""
    if name == 'Dagger_Rest':
        return ()
    takes = CLIPS.get(name, {}).get('takes')
    if not takes:
        return SIDES
    stows = name == 'Dagger_Stow'
    return tuple(s for s, at in zip(SIDES, takes) if (time * 1000 >= at - 0.5) != stows)


def blades(flesh, name, times, poses, every):
    """Prints how the blades clear the body; returns whether they always do."""
    cut, near = [], {s: (9.0, 0.0) for s in SIDES}
    for n in range(0, len(poses), every):
        for s, (hit, distance) in flesh.cut(poses[n]).items():
            if s not in in_hand(name, times[n]):
                continue
            if hit:
                cut.append((round(times[n], 2), s, hit))
            near[s] = min(near[s], (distance, times[n]))
    text = ' '.join(f'{s} {d * 1000:.0f} mm @{t:.2f}' for s, (d, t) in near.items())
    print(f'  {name}: blades clear by {text}' + (f'; CUTS {len(cut)}: {cut[:4]}' if cut else ''))
    return not cut


def over(kit, strike, gait):
    """A strike's pose as the game plays it over a gait: the hips and legs the gait's, the rest the strike's."""
    world = {}
    for i in kit.order:
        name, parent = kit.name[i], kit.parent.get(i)
        if name in ('root', 'pelvis') or name[:-2] in ('thigh', 'calf', 'foot', 'ball'):
            world[i] = gait[i]
        else:
            world[i] = world[parent] @ np.linalg.inv(strike[parent]) @ strike[i]
    return world


def main():
    argv = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []

    def option(flag, default=None):
        return argv[argv.index(flag) + 1] if flag in argv else default
    only = option('--clips', '')
    only = only.split(',') if only else []
    clean = True
    for body in [option('--kit')] if '--kit' in argv else ['male', 'female']:
        bpy.ops.wm.read_factory_settings(use_empty=True)
        kit = Armed(body)
        flesh = Flesh(kit)
        if '--shared' in argv:
            print(f'{kit.id}, the shared clips:')
            for a in kit.doc['animations']:
                times, locals_ = kit.clip(a['name'])
                blades(flesh, a['name'], times, [kit.world(x) for x in locals_], 2)
            continue
        print(f'{kit.id}: hand targets x{kit.ratio:.3f}')
        baked = {}
        for name in ORDER:
            if only and not any(o in name.lower() for o in only):
                continue
            if name in CLIPS:
                spec = CLIPS[name]
                times, poses, report = authored(kit, name, spec)
                cast.measure(kit, name, spec, times, poses, report)
            else:
                times, poses = carried(kit, name.removeprefix('Dagger_'))
                last = times[-1] * 1000
                spec = {'shots': [round(last * n / 8) for n in range(8)]}
            clean &= blades(flesh, name, times, poses, 1)
            baked[name] = (times, poses, spec)
        gaits = [baked[n][1] for n in ORDER if n in baked and (
            n.removeprefix('Dagger_') in GAITS or CLIPS[n].get('loop') or CLIPS[n].get('aloft'))]
        for name, (times, poses, spec) in baked.items():
            if gaits and 'strike' in spec and name != 'Dagger_Reel':
                mixed = [over(kit, poses[n], gait[(n * 2 + phase) % len(gait)])
                         for gait in gaits for phase in (0, 9, 18) for n in range(0, len(poses), 2)]
                clean &= blades(flesh, f'{name} on the run and aloft', [0.0] * len(mixed), mixed, 1)
        if {'Dagger_Draw_Ready', 'Dagger_To_Ready'} <= set(baked):
            # An enemy engaged late in the other draw: these arms from there on, over the step into the stance.
            (times, arms, _), (_, legs, _) = baked['Dagger_Draw_Ready'], baked['Dagger_To_Ready']
            for begun in range(next(n for n, t in enumerate(times) if t > 0.2), len(arms) - 5, 3):
                clock = range(max(len(arms) - begun, len(legs)))
                at = [min(begun + n, len(arms) - 1) for n in clock]
                mixed = [over(kit, arms[a], legs[min(n, len(legs) - 1)]) for n, a in zip(clock, at)]
                clean &= blades(flesh, 'Dagger_Draw_Ready', [times[a] for a in at], mixed, 1)
        if not clean and '--check' not in argv:
            sys.exit('A BLADE CUTS THE BODY: nothing written')
        if not only:
            path = os.path.join(ROOT, 'assets/animations/daggers', f'{kit.id}.glb')
            if '--check' in argv:
                path = os.path.join(bpy.app.tempdir, 'check.glb')
            size = cast.write(kit, {n: (t, p) for n, (t, p, _) in baked.items()}, path)
            print(f'  wrote {path}: {size:,} bytes')
        if option('--strips'):
            cast.preview(kit, baked, os.path.abspath(option('--strips')),
                         option('--views', 'game,shoulder,front,side').split(','), [], held(kit))
    if not clean:
        sys.exit('A BLADE CUTS THE BODY')
    print('every blade clear of the body')


def held(kit):
    """For the strips: puts the daggers where the clip has them at a pose."""
    c = Matrix(((1, 0, 0), (0, 0, -1), (0, 1, 0))).to_4x4()
    shown = {}
    for s in SIDES:
        before = set(bpy.context.scene.objects)
        bpy.ops.import_scene.gltf(filepath=DAGGER)
        shown[s] = [o for o in bpy.context.scene.objects if o not in before and o.type == 'MESH']

    def place(world, name, time):
        for s in SIDES:
            at = kit.dagger(world, s) if s in in_hand(name, time) else kit.stowed(world, s)
            for o in shown[s]:
                o.parent = None
                o.matrix_world = c @ Matrix(at.tolist()) @ c.inverted()
    return place


if __name__ == '__main__':
    main()
