"""Which triangles of a UV chart lie over others of it: paint and normals baked there belong to two places at once."""
import numpy as np


def overlapping(uv, size=1024, least=6, share=.12, upper=False):
    """uv: (n, 3, 2). True for triangles that share more than `least` cells, and `share` of their own, of a size x size
    grid laid over the chart with others (edges they merely touch along do not count). `upper`: only those lying on ones that came before them."""
    low = uv.reshape(-1, 2).min(0)
    T = (uv - low) / max((uv.reshape(-1, 2).max(0) - low).max(), 1e-12) * size
    own = np.full((size, size), -1)
    shared, cells = np.zeros(len(T), int), np.zeros(len(T), int)
    for i, t in enumerate(T):
        a, b = np.floor(t.min(0)).astype(int), np.minimum(np.ceil(t.max(0)).astype(int), size)
        X, Y = np.meshgrid(np.arange(a[0], b[0]) + .5, np.arange(a[1], b[1]) + .5)
        d = (t[1, 0] - t[0, 0]) * (t[2, 1] - t[0, 1]) - (t[1, 1] - t[0, 1]) * (t[2, 0] - t[0, 0])
        if not X.size or abs(d) < 1e-9:
            continue
        one = ((X - t[0, 0]) * (t[2, 1] - t[0, 1]) - (Y - t[0, 1]) * (t[2, 0] - t[0, 0])) / d
        two = ((t[1, 0] - t[0, 0]) * (Y - t[0, 1]) - (t[1, 1] - t[0, 1]) * (X - t[0, 0])) / d
        m = (one > 1e-3) & (two > 1e-3) & (one + two < 1 - 1e-3)
        y, x = Y[m].astype(int), X[m].astype(int)
        there = own[y, x]
        there = there[there >= 0]
        cells[i] = m.sum()
        shared[i] += len(there)
        if not upper:
            np.add.at(shared, there, 1)
        own[y, x] = i
    return (shared > least) & (shared > share * cells)
