"""Gloves from one hand onto another of the same mesh: another body's, or the same body's when its hands changed shape."""
import numpy as np
from scipy.spatial import cKDTree

from kitpose import G2B
from smithkit import smooth

REGIONS = "Body_Forearms", "Body_Hands"


def unit(x):
    return x / np.maximum(np.linalg.norm(x, axis=-1, keepdims=True), 1e-12)


def places(under, src, dst):
    """Where the skin points `under` of `src` lie on `dst`, the way out of the skin at both, and how far off the skin of
    `src` each point was."""
    A, B, T, n0 = [], [], [], 0
    for r in REGIONS:
        (a, t), (b, u) = src.kit.mesh(r)[:2], dst.kit.mesh(r)[:2]
        assert np.array_equal(t, u), f"{r}: not one mesh"
        A.append(a); B.append(b); T.append(t + n0)
        n0 += len(a)
    A, B, T = np.concatenate(A) @ G2B[:3, :3].T, np.concatenate(B) @ G2B[:3, :3].T, np.concatenate(T)
    same = np.unique(np.round(A / 2e-5).astype(np.int64), axis=0, return_inverse=True)[1].reshape(-1)       # welded over texture seams

    def out(P):
        n, c = np.zeros((same.max() + 1, 3)), np.cross(P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]])
        for i in range(3):
            np.add.at(n, same[T[:, i]], c)
        e = np.concatenate([same[T[:, [0, 1]]], same[T[:, [1, 2]]], same[T[:, [2, 0]]]])
        for _ in range(3):                                              # evened as Shell.push does
            q = np.zeros_like(n)
            np.add.at(q, e[:, 0], n[e[:, 1]]); np.add.at(q, e[:, 1], n[e[:, 0]])
            n = unit(q)
        return n[same]
    N, M = out(A), out(B)
    near = cKDTree(A[T].mean(1)).query(under, 24)[1]
    best, at, n, m = np.full(len(under), 9.), under.copy(), np.zeros_like(under), np.zeros_like(under)
    for t in near.T:
        c = T[t]
        bar = np.stack(closest(under, *(A[c[:, i]] for i in range(3))), 1)
        on = lambda X: np.einsum("ni,nij->nj", bar, X[c])
        d = np.linalg.norm(under - on(A), axis=1)
        k = d < best - 1e-9
        best[k] = d[k]
        at[k], n[k], m[k] = on(B)[k], unit(on(N))[k], unit(on(M))[k]
    return at, n, m, best


def on_hands(v, under, src, dst, change):
    """A glove from her hands onto his. The two bodies' hands and forearms are one mesh in two shapes, so every point goes
    to the same place on his skin as the one it was made from (`under`) has on hers, and stands as high above it. By nearness, as other
    cloth goes, a finger takes up its neighbour's shape and is pushed away from it. `change`: for what lies on no skin."""
    at, n, m, far = places(under, src, dst)
    q = at + ((v - under) * n).sum(1, keepdims=True) * m
    far = far > .002                                                    # the middle of the lid inside the cuff lies on no skin
    assert far.sum() <= 2, far.sum()
    q[far] = change(v[far], .040)
    return q


def moved_with(v, under, old, new):
    """A glove when the hands it was made on change shape, and its skin points then. Where the skin stays, so does the
    glove; where it goes far, the glove is laid on it anew. Points that are not a number stay (a plate)."""
    soft = np.isfinite(under).all(1)
    if not soft.all():
        q, at = v.copy(), under.copy()
        q[soft], at[soft] = moved_with(v[soft], under[soft], old, new)
        return q, at
    at, n, m, far = places(under, old, new)
    off = v - under
    high = (off * n).sum(1, keepdims=True)
    along = v + (at - under) + high * (m - n)
    x = smooth(np.linalg.norm(at - under, axis=1), .001, .006)[:, None]
    q = along * (1 - x) + (at + high * m) * x
    lid = np.flatnonzero(far > .002)                                    # inside a finger's or the cuff's end: goes with its rim
    if len(lid):
        rim = np.flatnonzero(far <= .002)
        by = rim[cKDTree(v[rim]).query(v[lid], 8)[1]]
        q[lid], at[lid] = v[lid] + (q[by] - v[by]).mean(1), under[lid] + (at[by] - under[by]).mean(1)
    still = (far <= .002) & ((np.linalg.norm(at - under, axis=1) < 2e-6) & (np.linalg.norm(m - n, axis=1) < 1e-6))
    q[still], at[still] = v[still], under[still]
    return q, at


def closest(p, a, b, c):
    """Where on the triangles a, b, c the points nearest to p lie, as shares of the three corners."""
    ab, ac = b - a, c - a
    dot = lambda x, y: (x * y).sum(1)
    n = np.cross(ab, ac)
    nn = np.maximum(dot(n, n), 1e-20)
    y, z = dot(np.cross(p - a, ac), n) / nn, dot(np.cross(ab, p - a), n) / nn
    out = [np.stack([1 - y - z, y, z], 1)]
    far = [np.where((out[0] >= 0).all(1), 0, 9.)]
    for i, (s, e) in enumerate(((a, b), (b, c), (c, a))):
        x = np.clip(dot(p - s, e - s) / np.maximum(dot(e - s, e - s), 1e-20), 0, 1)
        q = np.zeros((len(p), 3))
        q[:, i], q[:, (i + 1) % 3] = 1 - x, x
        out.append(q)
        far.append(np.linalg.norm(p - s - x[:, None] * (e - s), axis=1))
    i = np.argmin(far, 0)
    return tuple(np.stack(out)[i, np.arange(len(p))].T)
