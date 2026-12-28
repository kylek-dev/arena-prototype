"""Finds and separates faces that flicker in the hub's models (ADR 0195).

Two faces in one plane, looking the same way and overlapping, are drawn in
turn as the camera moves (z-fighting). `pairs` finds them in any set of
triangles; `settle` parts those of one model as it is built, by sinking the
lesser face a few millimetres into its own stone; `tests/unit/
test_hub_flush.py` looks at the models as they stand in the hub, where two
of them may meet. Needs NumPy (Blender brings it).
"""

import numpy as np

# Faces nearer than this flicker, WebGL2's coarser depth included; what is
# laid on another face on purpose keeps at least this over it.
NEAR = 0.0018
# How far apart `settle` sets them.
PART = 0.0035
# Overlaps smaller than this (m²) are contacts of corners.
LEAST = 3e-4


def planes(tris):
    """Unit normals, offsets and areas of triangles (n, 3, 3)."""
    n = np.cross(tris[:, 1] - tris[:, 0], tris[:, 2] - tris[:, 0])
    size = np.linalg.norm(n, axis=1)
    n = n / np.maximum(size, 1e-12)[:, None]
    return n, (n * tris.mean(axis=1)).sum(axis=1), size / 2


def pairs(tris, group=None, near=NEAR, least=LEAST, cell=0.5):
    """[(i, j, area, offset of j over i, a point of the overlap)] of the
    triangles closer than `near`, looking the same way (within a degree) and
    sharing `least` or more; none within one `group`."""
    tris = np.asarray(tris, dtype=np.float64)
    normal, offset, area = planes(tris)
    keep = np.flatnonzero(area > least / 2)
    if not len(keep):
        return []
    t, n, d = tris[keep], normal[keep], offset[keep]
    who = None if group is None else np.asarray(group)[keep]
    lo, hi = t.min(axis=1), t.max(axis=1)
    # Every cell a triangle's plane passes through inside its box.
    first = np.floor((lo - near) / cell).astype(np.int64)
    span = np.floor((hi + near) / cell).astype(np.int64) - first + 1
    count = span.prod(axis=1)
    index = np.repeat(np.arange(len(t)), count)
    step = np.arange(len(index)) - np.repeat(np.cumsum(count) - count, count)
    sx, sy = span[index, 0], span[index, 1]
    at = np.stack([step % sx, step // sx % sy, step // (sx * sy)], axis=1) + first[index]
    reach = np.abs(((at + 0.5) * cell * n[index]).sum(axis=1) - d[index])
    through = reach <= cell / 2 * np.abs(n[index]).sum(axis=1) + near
    at, index = at[through], index[through]
    at -= at.min(axis=0)
    size = at.max(axis=0) + 1
    key = (at[:, 0] * size[1] + at[:, 1]) * size[2] + at[:, 2]
    order = np.argsort(key, kind="stable")
    key, index = key[order], index[order]
    starts = np.flatnonzero(np.r_[True, key[1:] != key[:-1]])
    found = [np.empty((0, 2), dtype=np.int64)]
    for i, j in _within(starts, np.diff(np.r_[starts, len(key)])):
        i, j = index[i], index[j]
        alike = (n[i] * n[j]).sum(axis=1) > 0.99985
        if who is not None:
            alike &= who[i] != who[j]
        i, j = i[alike], j[alike]
        low, high = np.maximum(lo[i], lo[j]), np.minimum(hi[i], hi[j])
        middle = (low + high) / 2
        gap = (d[j] - (n[j] * middle).sum(axis=1)) - (d[i] - (n[i] * middle).sum(axis=1))
        # Measured again where they overlap; a degree over half a cell.
        close = (high - low > -near).all(axis=1) & (np.abs(gap) < near + 0.01)
        found.append(np.stack([np.minimum(i, j)[close], np.maximum(i, j)[close]], axis=1))
    found = np.unique(np.concatenate(found), axis=0)
    out = []
    if not len(found):
        return out
    n0 = n[found[:, 0]]
    u = np.cross(n0, np.eye(3)[np.argmin(np.abs(n0), axis=1)])
    u /= np.linalg.norm(u, axis=1)[:, None]
    v = np.cross(n0, u)
    flat = [np.stack([(t[found[:, k]] * u[:, None]).sum(axis=2), (t[found[:, k]] * v[:, None]).sum(axis=2)], axis=2) for k in (0, 1)]
    shared = np.minimum(flat[0].max(axis=1), flat[1].max(axis=1)) - np.maximum(flat[0].min(axis=1), flat[1].min(axis=1))
    for q in np.flatnonzero((shared > 1e-3).all(axis=1)):
        polygon = _clip(flat[0][q].tolist(), flat[1][q].tolist())
        size = abs(_area(polygon)) if len(polygon) > 2 else 0.0
        if size < least:
            continue
        i, j = found[q]
        middle = np.mean(polygon, axis=0)
        point = u[q] * middle[0] + v[q] * middle[1] + n[i] * d[i]
        gap = (d[j] - n[j] @ point) / (n[i] @ n[j])
        if abs(gap) < near:
            out.append((int(keep[i]), int(keep[j]), size, float(gap), point))
    return out


def _within(starts, sizes, most=2_000_000):
    """Every two places of the same run, for runs of `sizes` from `starts`:
    (first, second) arrays, some `most` pairs at a time."""
    # Each place with all that come after it in its run.
    place = np.arange(sizes.sum())
    after = np.repeat(starts + sizes, sizes) - place - 1
    place, after = place[after > 0], after[after > 0]
    total = np.cumsum(after)
    a = 0
    while a < len(place):
        b = max(a + 1, np.searchsorted(total, (total[a - 1] if a else 0) + most, side="right"))
        many = after[a:b]
        first = np.repeat(place[a:b], many)
        yield first, first + 1 + np.arange(len(first)) - np.repeat(np.cumsum(many) - many, many)
        a = b


def _area(p):
    return 0.5 * sum(p[k - 1][0] * p[k][1] - p[k][0] * p[k - 1][1] for k in range(len(p)))


def _clip(subject, by):
    """The part of a convex polygon inside another."""
    if _area(by) < 0:
        by = by[::-1]
    for k in range(len(by)):
        (ax, ay), (bx, by_) = by[k - 1], by[k]
        side = [(bx - ax) * (y - ay) - (by_ - ay) * (x - ax) for x, y in subject]
        out = []
        for m in range(len(subject)):
            s0, s1 = side[m - 1], side[m]
            if (s0 > 0) != (s1 > 0):
                f = s0 / (s0 - s1)
                (px, py), (qx, qy) = subject[m - 1], subject[m]
                out.append((px + (qx - px) * f, py + (qy - py) * f))
            if s1 > 0:
                out.append(subject[m])
        subject = out
        if len(subject) < 3:
            return []
    return subject


def settle(points, tris, block, rank):
    """New positions of a model's `points` (n, 3) in which no two faces of
    different solids flicker, and how many faces sank. `tris` are its
    triangles (m, 3 indices), `block` the solid and `rank` the material's
    standing of each (the higher stays in front; then the larger face does)."""
    points = np.array(points, dtype=np.float64)
    tris, block, rank = np.asarray(tris), np.asarray(block), np.asarray(rank)
    sunk = 0
    for _ in range(6):
        corners = points[tris]
        # What is near one of a pair must keep clear of it too.
        near = pairs(corners, block, near=4 * PART)
        flicker = {k for i, j, _, gap, _ in near if abs(gap) < NEAR for k in (i, j)}
        if not flicker:
            return points, sunk
        normal, offset, area = planes(corners)
        # A face: the triangles of one solid in one plane.
        face, members = {}, []
        by_block = {}
        for k in sorted({k for i, j, *_ in near for k in (i, j)}):
            for f in by_block.setdefault(int(block[k]), []):
                m = members[f][0]
                if normal[k] @ normal[m] > 0.99999 and abs(offset[k] - offset[m]) < 2e-4:
                    break
            else:
                f = len(members)
                members.append([])
                by_block[int(block[k])].append(f)
            members[f].append(k)
            face[k] = f
        touching = [{} for _ in members]
        for i, j, size, gap, _ in near:
            a, b = face[i], face[j]
            if a != b:
                touching[a][b], touching[b][a] = gap, -gap
        order = sorted(range(len(members)), key=lambda f: (-max(rank[k] for k in members[f]), -round(sum(area[k] for k in members[f]), 4),
                                                            int(block[members[f][0]]), *np.round(normal[members[f][0]], 3), round(offset[members[f][0]], 3)))
        depth = {}
        for f in order:
            taken = [(gap, depth[g]) for g, gap in touching[f].items() if g in depth]
            # `gap` is how far the other stands over this one.
            down = 0
            if any(abs(gap - deep) < NEAR for gap, deep in taken):
                down = next(s * PART for s in range(1, 40) if all(abs(gap - deep + s * PART) >= min(NEAR * 1.2, PART) for gap, deep in taken))
            depth[f] = down
            if down:
                sunk += 1
        moves = {}
        for f, down in depth.items():
            if down:
                m = members[f][0]
                own = np.flatnonzero((block == block[m]) & (normal @ normal[m] > 0.99999) & (np.abs(offset - offset[m]) < 2e-4))
                for vertex in np.unique(tris[own]):
                    moves.setdefault(int(vertex), []).append(normal[m] * down)
        for vertex, by in moves.items():
            points[vertex] -= np.sum(by, axis=0)
    return points, sunk
