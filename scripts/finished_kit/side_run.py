"""The female's strafes: her run forward with the legs running to a side, in place, on an installed kit (ADR 0173).

    python side_run.py            # then dagger_run.py, which takes its strafes from these

Every joint keeps the motion the forward run gives it, turned about the vertical by a share of its own: the legs run
straight to the side, the hips go most of the way, the chest a little, and the head looks ahead. The legs are solved
again from the turned hips to the run's own footfalls. The turns are the user's, made in Blender on 2026-12-22.

Replaces the values of `Strafe_Left` and `Strafe_Right` in the kit; running it twice changes nothing more."""
import os

import numpy as np

from dagger_run import Rotation, between, cast, poses, unit
from gltfkit import mat_to_quat
from mend import KITS, write

LEGS, HIPS, CHEST, HEAD = 90, 70, 36, 0
SHARES = {'pelvis': HIPS, 'spine_01': HIPS + (CHEST - HIPS) * .33, 'spine_02': HIPS + (CHEST - HIPS) * .68,
          'spine_03': CHEST, 'neck_01': (CHEST + HEAD) / 2, 'Head': HEAD}
for _s in 'lr':
    SHARES |= {f'thigh_{_s}': LEGS - 6, f'calf_{_s}': LEGS - 3, f'foot_{_s}': LEGS - 4, f'ball_{_s}': LEGS - 4}


def sideways(kit, run, sign):
    """The poses `run` with the legs running to her left (`sign` 1) or right (-1)."""
    at = kit.index
    shares = {}
    for i in kit.order:
        shares[i] = SHARES.get(kit.name[i], shares.get(kit.parent.get(i), 0))

    def turn(degrees):
        return Rotation.from_euler('y', sign * degrees, degrees=True)
    middle = np.array([0, 0, kit.world(dict(kit.rest))[at['pelvis']][2, 3]])

    def aside(point):
        return middle + turn(LEGS).apply(point - middle)
    out = []
    for w in run:
        turned = {i: turn(shares[i]) * Rotation.from_matrix(w[i][:3, :3]) for i in kit.order}

        def posed():
            pose = {}
            for i in kit.order:
                p, m = kit.parent.get(i), np.eye(4)
                m[:3, 3] = w[i][:3, 3] if p is None else (pose[p] @ np.linalg.inv(w[p]) @ w[i])[:3, 3]
                if i == at['pelvis']:
                    m[:3, 3] = aside(w[i][:3, 3])
                m[:3, :3] = turned[i].as_matrix()
                pose[i] = m
            return pose
        pose = posed()
        for s in 'lr':
            thigh, calf, foot = (at[f'{j}_{s}'] for j in ('thigh', 'calf', 'foot'))
            hip, knee, ankle = (pose[j][:3, 3] for j in (thigh, calf, foot))
            a, b = np.linalg.norm(knee - hip), np.linalg.norm(ankle - knee)
            reach = aside(w[foot][:3, 3]) - hip
            n = min(np.linalg.norm(reach), (a + b) * .998)
            reach = unit(reach)
            along = (a * a - b * b + n * n) / (2 * n)
            pole = turn(LEGS).apply(w[calf][:3, 3] - w[thigh][:3, 3])
            pole = unit(pole - reach * (pole @ reach))
            bent = hip + reach * along + pole * np.sqrt(max(a * a - along * along, 0))
            turned[thigh] = between(knee - hip, bent - hip) * turned[thigh]
            turned[calf] = between(ankle - knee, hip + reach * n - bent) * turned[calf]
        out.append(posed())
    return out


def replace(kit, clips, closed=True):
    """Writes the loops `clips` (or, not `closed`, moves with an end) over the kit's own clips of those names, key for
    key."""
    views = {}
    for name, loop in clips.items():
        loop = [*loop, loop[0]] if closed else loop
        clip = next(a for a in kit.doc['animations'] if a['name'] == name)
        for channel in clip['channels']:
            node, path = channel['target']['node'], channel['target']['path']
            data = kit.doc['accessors'][clip['samplers'][channel['sampler']]['output']]
            if data['count'] != len(loop):
                raise SystemExit(f'{name}: {data["count"]} keys for {len(loop)} poses')
            p = kit.parent.get(node)
            local = [m[node] if p is None else np.linalg.inv(m[p]) @ m[node] for m in loop]
            if path == 'translation':
                values = np.array([m[:3, 3] for m in local])
            else:
                values = np.array([mat_to_quat(m[:3, :3]) for m in local])
                for j in range(1, len(values)):
                    if values[j] @ values[j - 1] < 0:
                        values[j] = -values[j]
            if 'min' in data:
                data['min'], data['max'] = (f(values.astype('<f4'), 0).tolist() for f in (np.min, np.max))
            views[data['bufferView']] = values.astype('<f4').tobytes()
    write(os.path.join(KITS, kit.id, f'{kit.id}.glb'), kit.doc, kit.bin, views)


def main():
    kit = cast.Kit('female')
    run = poses(kit, 'Move_Forward')[:-1]
    replace(kit, {'Strafe_Left': sideways(kit, run, 1), 'Strafe_Right': sideways(kit, run, -1)})
    print(f'{kit.id}: both strafes from Move_Forward, {len(run)} frames')


if __name__ == '__main__':
    main()
