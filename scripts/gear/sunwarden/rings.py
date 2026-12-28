"""The mail's rings, worked out for any point of it: one ring size on the coif, the coat and the knees.

They are finer than a dense mesh is worth, so they are laid straight on the texture sheet (paint_ash.py). A row of rings
runs level round her; every row has as many as fit its girth, as a mail maker adds and drops rings, so none is stretched.
Each ring leans over the row below it and reaches into the two rows beside its own."""
from scipy.ndimage import map_coordinates

from base import *
import cowl
import hauberk

PITCH, ROW, RING, WIRE = .0112, .0076, .0054, .00140                # ring to ring, row to row, a ring's middle radius, half its wire
SPLIT = 361


class Level:
    """Rows by height: `at(a, v)` gives points round her at angles `a` (0 in front) and row place `v` (metres)."""

    def __init__(self, at, lo, hi):
        self.lo, self.hi, n = lo, hi, max(int((hi - lo) / .003), 4)
        a, v = np.meshgrid(np.linspace(-np.pi, np.pi, SPLIT), np.linspace(lo, hi, n), indexing="ij")
        p = at(a, v)
        s = np.concatenate([np.zeros((1, n)), np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=-1), 0)])
        self.long = s[-1]
        self.t = (s - s[SPLIT // 2]) / s[-1]
        self.v = np.linspace(lo, hi, n)

    def rings(self, a, v):
        t = map_coordinates(self.t, [(a + np.pi) / (2 * np.pi) * (SPLIT - 1), np.clip((v - self.lo) / (self.hi - self.lo), 0, 1) * (len(self.v) - 1)], order=1, mode="nearest")
        return rings(t, v, lambda z: np.interp(z, self.v, self.long))


def rings(t, v, long):
    """`t` how far round the row, -.5 to .5, `v` metres up, `long(v)` a row's girth -> metres outward, 0-1 how near the
    wire's crest, 0-1 how open it is there, and which ring (0 to 1)."""
    h, near, who = np.full(t.shape, -9.), np.zeros(t.shape), np.zeros(t.shape)
    row = np.floor(v / ROW)
    for r in (row - 1, row, row + 1):
        y = (r + .5) * ROW
        L = long(y)
        n = np.round(L / PITCH)
        x = t * n - .5 * (r % 2)
        for i in (np.floor(x), np.floor(x) + 1):
            dx, dy = (x - i) * L / n, v - y
            wob = 1 + .11 * np.sin(12.9898 * i + 78.233 * r)
            d = np.abs(np.hypot(dx, dy) - RING * wob)
            up = np.sqrt(np.clip(1 - (d / WIRE) ** 2, 0, 1))
            z = np.where(d < WIRE, WIRE * up + .00085 * dy / RING + .00025 * np.where(r % 2 == 0, 1, -1) * dx / RING, -9.)
            new = z > h
            h, near, who = np.where(new, z, h), np.where(new, up, near), np.where(new, (np.sin(i * 127.1 + r * 311.7) * 43758.5453) % 1, who)
    gap = h < -1
    return np.where(gap, -.0016, h), near, gap.astype(float), who


@lru_cache(None)
def _coat():
    g = robe()
    return Level(lambda a, v: g.at(a * g.R, v, MAILED), .57, 1.56)


@lru_cache(None)
def _mantle():
    """Rows from the mantle's edge up; a row is told by its place between the edge and the neck."""
    a = np.linspace(-np.pi, np.pi, SPLIT)
    _, lo, hi = hauberk.mantle()
    lo, hi = (np.interp((a + np.pi) / (2 * np.pi) * hauberk.NA, np.arange(hauberk.NA + 1), np.r_[q, q[:1]]) for q in (lo, hi))
    y = np.linspace(-.1, 1.1, 60)
    p = hauberk.mantle_at(a[:, None], lo[:, None] + (hi - lo)[:, None] * y)
    high = np.linalg.norm(np.diff(p, axis=1), axis=-1).sum(1).mean() / 1.2
    return Level(lambda a_, v: hauberk.mantle_at(a_, np.interp(a_, a, lo) + np.interp(a_, a, hi - lo) * v / high), -.02, high * 1.1), a, lo, hi, high


@lru_cache(None)
def _coif():
    t = Wrap(body().cloud(["Body_Head"]), [[0, .012, 1.775], [0, .012, 1.53]], hull=True, soft=(.008, .10))
    return Level(lambda a, v: t.at(np.clip(1.775 - v, 0, t.len), a, .005), 1.44, 1.762)


def coat(p):
    return _coat().rings(angle(p), p[:, 2])


def mantle(p):
    level, a, lo, hi, high = _mantle()
    b, up, _, _ = hauberk.seen(p)
    l, h = np.interp(b, a, lo), np.interp(b, a, hi)
    return level.rings(b, (up - l) / (h - l) * high)


def coif(p):
    return _coif().rings(angle(p, .012), p[:, 2])


def knee(p):
    return rings(np.abs(p[:, 0]) - .124, p[:, 2] + .3 * (np.abs(p[:, 0]) - .124) ** 2 / .05, lambda z: np.ones(np.shape(z)))


def on(p, piece):
    """The rings at points of a piece's mail."""
    if piece == "breeches":
        return knee(p)
    if piece == "cowl":
        return coif(p)
    a, up, r, lo = hauberk.seen(p)
    over = (np.abs(r - np.linalg.norm(hauberk.mantle_at(a, up) - hauberk.MID, axis=-1)) < .0035) & (up > lo - .02) & (p[:, 2] > 1.33)
    return tuple(np.where(over, x, y) for x, y in zip(mantle(p), coat(p)))
