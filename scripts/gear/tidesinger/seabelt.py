"""The belt: one wide near-black strap, level at the waist, with a round bronze buckle; its own end lies flat
on it under one keeper. Nothing hangs from it."""
from tide import *

HIDES = {}
AT = 1.074                                                       # the buckle's middle


def parts(dense, b):
    w, f = waist(), fall()
    import mailcoat
    g = mailcoat.face()

    def face(u, v):
        """Close on her, but over the mail and the coat."""
        a = u / w.R
        r = w.w.r(1.20 - v, a)
        # the mail above the belt's middle, its hem and the pointed panel below
        up = g.w.r(TOPZ - np.maximum(v, 1.085), a * 1.) + .0058
        # `fall` turns about another middle (y .035 for .045)
        low = f.w.r(1.20 - v, a) + PEPLUM + .0052 - .010 * np.cos(a)
        return np.maximum(BELT, np.maximum(np.where(v > 1.085, up, 0), low) - r)
    ring = lambda x: np.c_[2 * np.pi * np.asarray(x, float) * w.R, np.full(np.shape(x), GRIP)]
    out = [ribbon("belt", w, ring, HIGH, dense, DARK, lambda x, y: face(2 * np.pi * x * w.R, GRIP + y * HIGH / 2), thick=.0040, low=44, across=4, closed=True, pieces=3, relief=strap_relief)]
    X = lambda x, z: float(w.by_x(x, z))
    # the end, back through the buckle and laid flat along the belt to her left, under a keeper
    q = [(X(.030, GRIP), GRIP - .0245), (X(.108, GRIP), GRIP - .0245), (X(.121, GRIP), GRIP), (X(.108, GRIP), GRIP + .0245), (X(.030, GRIP), GRIP + .0245)]
    out.append(panel("belt_over", w, q, dense, DARK, lambda u, v: face(u, v) + .0046, thick=.0040, r=.005, step=.024))
    q = [(X(.072, GRIP), GRIP - .0325), (X(.089, GRIP), GRIP - .0325), (X(.089, GRIP), GRIP + .0325), (X(.072, GRIP), GRIP + .0325)]
    out.append(panel("belt_loop", w, q, dense, DARK, lambda u, v: face(u, v) + .0092, thick=.0040, r=.004, step=.024))
    # the buckle
    a = np.linspace(0, 2 * np.pi, 160 if dense else 24, endpoint=False)
    r = .0435

    def at(x, z):
        u = w.by_x(np.asarray(x, float), np.full(np.shape(x), AT))
        P = w.at(u, z, 0 * u)
        P[:, 1] = float(w.at(0., AT, face(np.array(0.), np.array(AT)))[1]) - .0070 + 3.0 * P[:, 0] ** 2      # flat, bowed a little round her
        return P, np.tile([0., -1, 0], (len(P), 1)) + np.c_[P[:, 0] * 3, 0 * P[:, :2]]
    P, O = at(r * np.sin(a), AT + r * np.cos(a))
    out.append(k.ring_bar("buckle", P, O, (.0105, .0036), FITTING, sides=24 if dense else 6, relief=marks.bronze_relief if dense else None))
    x = np.linspace(-.047, .004, 30 if dense else 4)
    P, O = at(x, np.full(len(x), AT))
    out.append(k.tube("buckle_pin", P + O * np.interp(x, [-.047, -.030, .004], [.0040, .0046, -.0030])[:, None], O, (.0032, .0028), FITTING, sides=16 if dense else 5, relief=marks.iron_relief if dense else None))
    for p in out:
        rigid(p, "pelvis")
    return out
