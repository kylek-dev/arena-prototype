"""The bracers: a brown leather cuff, a bronze plate over the outer half of the forearm, rising to a point at the elbow, and
two buckled straps. Rides the forearm."""
from tide import *
import reliefs
from vambraces import OUT, R, arm

HIDES = {}


def plate(u, v):
    a = u / R - OUT
    return .0150 + .0030 * np.cos(a * 1.2) + .0095 * smooth(v, .080, .010) + .0040 * smooth(v, .180, .222)


EDGES = np.array([(0, -.006), (-.62, .022), (-1.10, .058), (-1.04, .130), (-.96, .222), (0, .230), (.96, .222), (1.04, .130), (1.10, .058), (.62, .022)])


def parts(dense, b):
    s = arm()

    def cuff(x, y):
        z = .126 + y * .100
        return .0088 + .0044 * smooth(z, .075, .026) + .0010 * np.sin(z / .026 * 2 * np.pi + 1.4 * np.sin(2 * np.pi * x)) * smooth(z, .15, .20)
    line = lambda z: (lambda x: np.c_[(OUT + 2 * np.pi * np.asarray(x, float)) * R, np.full(np.shape(x), z)])
    out = [ribbon("cuff", s, line(.126), .200, dense, EDGE, cuff, thick=.0030, low=18, across=8, closed=True, pieces=1)]
    q = EDGES * [R, 1] + [OUT * R, 0]
    r = [.002, .02, .010, .05, .006, .05, .006, .05, .010, .02]
    out += [panel("plate", s, q, dense, BRONZE, plate, thick=.0024, r=r, step=.020, relief=reliefs.blows(81)),
            hard(binding("plate_rim", s, q, dense, plate, thick=.0024, r=r, step=.022, width=.0068, proud=.0022, pieces=2), BRIGHT)]
    for i, (z, w) in enumerate(((.070, .024), (.182, .022))):
        g = .86
        out.append(ribbon(f"strap_{i}", s, lambda x, z=z: np.c_[(OUT + g + (2 * np.pi - 2 * g) * np.asarray(x, float)) * R, np.full(np.shape(x), z)], w, dense, EDGE,
                          lambda x, y, z=z: .0144 + .0036 * smooth(z, .10, .05) - .0040 * (1 - smooth(np.minimum(x, 1 - x), .0, .08)), low=12, pieces=1))
        at = lambda x, y, z=z: s.frame((OUT + 4.55) * R + y, z + x, .0158 + .0036 * smooth(z, .10, .05))
        out += [hard(p, FITTING) for p in frame_buckle(f"buckle_{i}", at, dense, (.0145, .0115), (.0021, .0018))]
    out = ride(out, {"lowerarm_l": 1.})
    return out + mirrored(out)
