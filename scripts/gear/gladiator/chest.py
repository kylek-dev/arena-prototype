"""The chest: a steel front and back plate over an oxblood leather vest, joined by brown straps."""
from scipy.interpolate import PchipInterpolator
from scipy.ndimage import gaussian_filter1d

from common import *

TOP = 1.60
WIDE = PchipInterpolator([-.2, 0, .22, .40, .58, .72, 1, 1.2], [1.12, 1.12, .98, 1.02, 1.28, 1.42, 1.46, 1.46])


def trunk(b):
    return Wrap(b.cloud(["Body_Chest", "Body_Abdomen", "Trunks"], lambda p: np.abs(p[:, 0]) < .185), [[0, .055, TOP], [0, .055, .84]],
                hull=True, soft=(.012, .10))


def half(w, front):
    """A plate over the breast (or the back): wide below the arms, narrow at the shoulders, its low edge an arch."""
    turn = 0 if front else np.pi

    def at(s, t):
        u = 2 * t - 1
        wide = WIDE(s)
        a = u * wide
        top = np.interp(np.abs(u), [0, .30, .62, .80, 1], [1.430, 1.438, 1.468, 1.490, 1.490] if front else [1.464, 1.466, 1.476, 1.490, 1.490])
        low = np.interp(np.abs(u), [0, .4, .8, 1], [1.222, 1.206, 1.178, 1.172] if front else [1.205, 1.198, 1.178, 1.172])
        z = top + s * (low - top)
        return w.at(TOP - z, a + turn, .0165 + .004 * np.exp(-((s - .55) / .3) ** 2))
    return k.Sheet(at)


def parts(dense, b):
    w = trunk(b)
    out = []
    z = lambda s: 1.215 - s * (1.215 - 1.035)
    vest = w.sheet(lambda s, t: TOP - z(s), lambda s, t: 2 * np.pi * (t - .5) * .9999, lambda s, t: .0085 + 0 * s)
    seam = marks.Seam(vest, ("bottom",))
    v = leather("vest", vest, 6, 37, dense)
    out.append(skinned(v, b, ["Body_Chest", "Body_Abdomen", "Trunks"]))
    front, back = half(w, True), half(w, False)
    f = armor("front", front, 10, 21, dense, 11, 22, fine=(420, 460)) + studs("front_stud", front, [(.07, .10), (.07, .90), (.93, .05), (.93, .95)], dense)
    r = armor("rear", back, 9, 19, dense, 12, 16, fine=(420, 460)) + studs("rear_stud", back, [(.07, .10), (.07, .90), (.93, .05), (.93, .95)], dense)
    out += carried(f + r, "spine_03")
    # over the shoulders, front plate to back plate
    for m, n in ((1, "l"), (-1, "r")):
        c = b.cloud(["Body_Chest", "Body_Neck", "Body_Shoulders"], lambda q: np.abs(q[:, 0] - .104 * m) < .017)
        y = np.linspace(-.036, .118, 30)
        z = np.array([c[np.abs(c[:, 1] - v) < .008][:, 2].max() for v in y])
        z = gaussian_filter1d(z, 2, mode="nearest") + .0155
        p = np.c_[np.full(30, .104 * m), y, z]
        t = np.gradient(p, axis=0)
        o = np.cross(t, [1., 0, 0])
        o *= np.sign(o[:, 2:])
        out += carried(strap(f"over_{n}", (p, o), dense, low=10, pieces=1), "spine_03")
        for i, h in enumerate((1.300, 1.205)):                                    # and at the side
            q = w.hoop(TOP - h, .0215, (np.pi / 2 * m - .34, np.pi / 2 * m + .34), 24)
            out += carried(strap(f"side_{n}_{i}", q, dense, low=6, pieces=1), "spine_03")
    return out
