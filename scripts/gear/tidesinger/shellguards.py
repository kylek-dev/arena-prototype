"""The shoulders: a matching pair, each a bronze dome with a low flange at the neck and a seashell raised on it, and two
ribbed plates below it over the arm. They follow the arm by shares (follow.json, ADR 0208); a strap round the arm holds them."""
from tide import *

import marks
from pauldrons import arm_strap, d
from scipy.spatial import cKDTree
from tunic import STRAP

HIDES = {}
PLATES = ["shell_dome_l", "shell_plate_1_l", "shell_plate_2_l"]
SHORT = .40        # the dome ends this much (radians) earlier behind: the staff on her back passes there in the run
TUCK = .019     # and is drawn in this much there
# each bow's highest line (x out, z up), alpha, h, w, reach to the front and the back
_b = np.array([[x - h * np.sin(a), z - h * np.cos(a), a, h, w, f, r] for x, z, a, h, w, f, r in [
    (.150, 1.534, .114, .140, .094, 1.20, 1.34 - SHORT),
    (.166, 1.514, .193, .130, .094, 1.24, 1.42 - SHORT),
    (.214, 1.506, .480, .104, .096, 1.48, 1.56 - SHORT),
    (.272, 1.400, 1.010, .108, .099, 1.40, 1.46),
    (.296, 1.345, 1.170, .112, .094, 1.24, 1.30),
    (.316, 1.290, 1.310, .114, .088, 1.14, 1.18)]])
RIBS = 11
LAP = .30                                                    # of a plate, in rows, under the one above


def corner(u):
    """0 at a plate's middle, 1 at its two ends."""
    return np.abs(u) ** 1.9


class Shells(d.Form):
    """Plates cut as petals: deepest at the outer side of the arm, their edge rising before and behind to a point under the
    plate above."""
    RISE = (0, .66, 1.24)

    def surface(self, sig, t, pad=0.0):
        """Drawn in behind, most at the neck and at the lower corner: the staff on her back passes there. In front the ends
        stand off her breast: they lay in the mail. Behind they stand farther out: her shoulder blades rise when she reaches
        forward."""
        p = super().surface(sig, t, pad)
        p = p + smooth(np.broadcast_to(t, p.shape[:-1]), .45, 1)[..., None] * [.0090, -.0200, 0]
        p = p + smooth(-np.broadcast_to(t, p.shape[:-1]), .45, 1)[..., None] * [.0120, .0060, 0]
        p = p - (smooth(-np.broadcast_to(t, p.shape[:-1]), .15, .75) * (1 - smooth(np.broadcast_to(sig, p.shape[:-1]), 3., 4.2)))[..., None] * [0, TUCK, 0]
        y, z = p[..., 1], p[..., 2]
        g = smooth(y, .025, .115)
        low = np.maximum(smooth(z, 1.45, 1.51), .75 * smooth(z, 1.40, 1.36))
        return p - np.stack([0 * y, g * (.0050 + .0065 * low), .0060 * g * smooth(z, 1.45, 1.51)], -1)

    def edge(self, i, u):
        return 3.0 + i - self.RISE[i] * corner(u)

    def _plate(self, i):
        lap = LAP / (1 + LAP)

        def at(s, t):
            s, t = np.broadcast_arrays(np.asarray(s, float), np.asarray(t, float))
            u = 2 * t - 1
            a = self.edge(i - 1, u)
            sig = np.where(s < lap, a - LAP * (1 - s / lap), a + (s - lap) / (1 - lap) * (self.edge(i, u) - a))
            return self.sunk(sig, u * (.95 + .05 * smooth(s, lap, 1)), d.GAP * (1 - np.clip((s - lap) / (1 - lap), 0, None)) + d.TUCK * np.clip(1 - s / lap, 0, 1))
        sh = k.grown(k.Sheet(at), d.HALF, top=False)
        sh.lap = lap
        return sh


FORM = Shells(_b, wane=(.60, .40, 2.0))


def tabled(at, lo=-.12, hi=1.12, n=(240, 1000)):
    """A sheet's face read off a fine table: the dense twin asks for it a hundred million times."""
    from scipy.interpolate import RectBivariateSpline
    s, t = (np.linspace(lo, hi, m) for m in n)
    f = [RectBivariateSpline(s, t, x, kx=3, ky=3) for x in np.moveaxis(at(s[:, None], t[None]), -1, 0)]

    def read(a, b):
        a, b = np.broadcast_arrays(np.asarray(a, float), np.asarray(b, float))
        return np.stack([g.ev(a, b) for g in f], -1)
    return read


def ribbed(sh, dense=False, ribs=9, high=.0042):
    """A lower plate with round ridges running down it, strongest at its edge."""
    u = np.linspace(0, 1, 400)
    run = np.r_[0, np.cumsum(np.linalg.norm(np.diff(sh.at(.85 + 0 * u, u), axis=0), axis=1))]
    run /= run[-1]                                               # even along the edge, not in t

    def at(s, t):
        p, n, *_ = sh.frame(s, t)
        s, t = np.broadcast_arrays(np.asarray(s, float), np.asarray(t, float))
        c = np.abs(np.sin(np.pi * ribs * np.interp(t, u, run))) ** .75
        return p + n * (high * (c - .3) * smooth(s, sh.lap * .8, 1) * smooth(np.minimum(t, 1 - t), .0, .05))[..., None]
    q = k.Sheet(tabled(at) if dense else at)
    q.lap, q.cols = sh.lap, np.interp(np.linspace(0, 1, 4 * ribs + 1), run, u)
    return q


def with_upper(s):
    """How much of a plate goes with the one above it, by its rows: its covered edge wholly, its free edge not at all. So its top
    can neither come up through what covers it nor slide out from under it."""
    return smooth(np.asarray(s, float), .80, .05)


def slid(part, i):
    """Plate `i` (0 the first below the dome), carried so."""
    s, t = [x.ravel() for x in np.meshgrid(np.linspace(0, 1, 60), np.linspace(0, 1, 90))]
    g = with_upper(s[cKDTree(FORM.plates[i].at(s, t)).query(part.v)[1]])
    part.carry = {PLATES[i]: g, PLATES[i + 1]: 1 - g}
    return part


WIDE = 1.20                                                  # the shell reaches round to the front and the back


def on_dome(hinge=.95):
    """Metres beside and up from a hinge at the middle of the dome's rim -> the dome's face."""
    sh = FORM.dome
    s = np.linspace(.18, 1, 60)
    *_, ls, _ = sh.frame(s, .5 + 0 * s)
    up = np.r_[0, np.cumsum((ls[1:] + ls[:-1]) / 2 * np.diff(s))]
    y0 = np.interp(hinge, s, up)

    def at(x, y, off):
        s_ = np.interp(y0 - y, up, s)
        *_, lt = sh.frame(s_, .5 + 0 * s_)
        p, n, *_ = sh.frame(s_, np.clip(.5 + x / lt, .02, .98))
        return p + n * np.asarray(off)[..., None]
    return at, y0


def metal(dense):
    out = []

    def one(name, sheet, r, c, ri, sides, joint, shown=None):
        if dense:
            r, c, ri = lin(300) if name == "dome" else lin(150), lin(480), lin(40)
        a = k.plate(name, sheet, r, c, inner_rows=ri, shown=shown, mat=BRONZE, relief=marks.steel_relief(71 + len(name) + len(out), 10) if dense else None)
        e = k.rim(name + "_rim", sheet, sides, r if len(sides) == 4 or dense else r[1:], c, d.CORNER_DENSE if dense else d.CORNER_LOW, mat=BRIGHT, pieces=1 if dense else 3,
                  around=40 if dense else None, relief=marks.bronze_relief if dense else None, width=.0075, proud=.0024)
        out.extend(rigid(p, joint) for p in (a, e))
    one("dome", FORM.dome, np.array([0, .14, .26, .34, .42, .52, .64, .76, .88, 1.]), np.r_[0, .02, lin(23)[1:-1], .98, 1], np.array([0, .26, .5, .76, 1.]), ("back", "bottom", "front", "top"), PLATES[0])
    at, y0 = on_dome()
    out.append(rigid(fan("dome_shell", at, y0 * .95, 1.52, RIBS, dense, rib=.0085, crown=.0165, first=.05, scallop=.07, wide=WIDE, domed=True), PLATES[0]))
    p, n, *_ = FORM.dome.frame(.95, .5)
    out.append(rigid(stud("dome_knob", p + n * .003, n, dense, .017), PLATES[0]))
    out[-1].mat = BRIGHT
    for i, sh in enumerate(FORM.plates):
        sh = ribbed(sh, dense)
        one(f"plate_{i + 1}", sh, np.array([0, sh.lap, .62, 1.]), sh.cols, np.array([0, 1.]), ("back", "bottom", "front"), PLATES[i + 1], (sh.lap * .75, 1))
        if not dense:
            for p in out[-2:]:
                slid(p, i)
    return out


def parts(dense, b):
    out = metal(dense) + [arm_strap(b, "arm_strap", STRAP, dense)]
    out[-1].mat = EDGE
    out[-1].v = on_sleeve(out[-1].v, b)
    if not dense:                                                # and it bends with the sleeve
        import seacoat
        c = seacoat.parts(False, b)[0]
        d_, i = cKDTree(c.v).query(out[-1].v, k=4)
        w = 1 / (d_ + .002)
        w /= w.sum(1, keepdims=True)
        out[-1].carry = {n: (np.asarray(x)[i] * w).sum(1) for n, x in c.carry.items() if np.max(np.asarray(x)[i]) > .004}
        # but round the outside of the arm it goes with the last plate, which it holds: it came out over it in the landing
        q, t = [x.ravel() for x in np.meshgrid(np.linspace(0, 1, 60), np.linspace(0, 1, 90))]
        p, n_, *_ = FORM.plates[-1].frame(q, t)
        d_, i = cKDTree(p).query(out[-1].v)
        aside = np.sqrt(np.maximum(d_ ** 2 - ((out[-1].v - p[i]) * n_[i]).sum(1) ** 2, 0))
        g = smooth(aside, .040, .030) * smooth(np.minimum(t[i], 1 - t[i]), .0, .10)
        out[-1].carry = {m: x * (1 - g) for m, x in out[-1].carry.items()} | {PLATES[-1]: g}
    return out + mirrored(out)


def on_sleeve(v, b, proud=.0036):
    """The strap laid on the sleeve, which is drawn in under the plates: at one height off the arm it stood in the last plate."""
    import seacoat
    j, e = b.rest["upperarm_l"], b.rest["lowerarm_l"]
    x = (e - j) / np.linalg.norm(e - j)
    y = np.cross(x, [0, 1., 0]); y /= np.linalg.norm(y)
    z = np.cross(x, y)

    def polar(p):
        q = p - j
        return q @ x, np.arctan2(q @ z, q @ y), np.hypot(q @ y, q @ z)
    c = seacoat.parts(False, b)[0]                               # the game's own sleeve, its quads filled with points
    q = c.v[c.f[(c.v[c.f][:, :, 0].min(1) > .16)]]
    i, k_ = [g.ravel()[None, :, None] for g in np.meshgrid(np.linspace(0, 1, 9), np.linspace(0, 1, 9))]
    q = ((q[:, :1] * (1 - i) + q[:, 1:2] * i) * (1 - k_) + (q[:, 3:4] * (1 - i) + q[:, 2:3] * i) * k_).reshape(-1, 3)
    h, a, r = polar(q)
    ok = (h > .115) & (h < .170) & (r < .095)
    bins = 90                                                    # the highest place across the strap's width, all the way round
    n = ((a[ok] + np.pi) / (2 * np.pi) * bins).astype(int) % bins
    top = np.array([r[ok][n == m].max() for m in range(bins)])
    top = np.maximum.reduce([np.roll(top, m) for m in (-1, 0, 1)])
    top = np.mean([np.roll(top, m) for m in (-1, 0, 1)], 0)
    mid = (np.arange(bins) + .5) / bins * 2 * np.pi - np.pi
    _, a0, r0 = polar(arm_strap(b, "arm_strap", STRAP, False).v)
    o = np.argsort(a0)
    high = np.array([r0[np.abs((a0 - t + np.pi) % (2 * np.pi) - np.pi) < .12].max() for t in a0[o]])
    h, a, r = polar(v)
    new = np.interp(a, mid, top, period=2 * np.pi) + proud + r - np.interp(a, a0[o], high, period=2 * np.pi)
    return j + h[:, None] * x + (np.cos(a) * new)[:, None] * y + (np.sin(a) * new)[:, None] * z
