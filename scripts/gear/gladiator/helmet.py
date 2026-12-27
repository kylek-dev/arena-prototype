"""The Gladiator's helmet: a bowl with a ridge, a face opening like a T, cheek plates and a short neck guard."""
from common import *

C = np.array([0, .012, 1.655])                      # the skull's middle
AX = np.array([.099, .127, .134])                   # bowl, out to the sides, front and back, up


def ball(z, a, grow=0.0):
    """The bowl's face at a height over the skull's middle; below it the wall goes straight down, a little inward."""
    z, a, grow = np.broadcast_arrays(np.asarray(z, float), np.asarray(a, float), np.asarray(grow, float))
    x = np.sqrt(np.clip(1 - np.clip(z / AX[2], 0, 1) ** 2.2, 0, 1))
    low = np.clip(-z, 0, None)
    x = x - .55 * low * (np.abs(np.sin(a)) ** 2) + .35 * low * np.clip(-np.cos(a), 0, 1) * smooth(low, .05, .1)
    return C + np.stack([(AX[0] * x + grow) * np.sin(a), -(AX[1] * x + grow) * np.cos(a), z + grow * np.clip(z / AX[2], 0, 1)], -1)


def parts(dense, b):
    out = []
    BROW = .030
    bowl = k.Sheet(lambda s, t: ball(AX[2] * np.cos(.06 + s * (np.arccos(BROW / AX[2]) - .06)), 2 * np.pi * (t - .5), .0070))
    out += armor("bowl", bowl, 8, 29, dense, 1, 16, sides=("bottom",))
    # from cheek edge round the back to the other cheek
    def edge(s):                                   # the opening: wide at the eyes, narrow at the mouth
        z = BROW + .006 - s * .150
        return np.interp(z, [-.115, -.10, -.045, -.030, .012, .036], [.36, .30, .30, .64, .70, .60])

    def low(a):                                    # how far down: long cheeks, short nape
        return .118 + .012 * smooth(np.abs(a), 1.3, .35) - .020 * smooth(np.abs(a), .9, 1.7) * (1 - smooth(np.abs(a), 1.9, 2.8))
    def wall(s, t):
        a = np.pi + (2 * t - 1) * (np.pi - edge(s))
        a = np.where(a > np.pi, a - 2 * np.pi, a)
        z = BROW + .006 - s * (BROW + .006 + low(a))
        return ball(z, a, .0005 + .010 * smooth(s, .75, 1) * smooth(np.abs(a), 1.9, 2.6))
    side = k.Sheet(wall)
    out += armor("cheeks", side, np.array([0, .12, .24, .38, .48, .62, .8, 1.]), 27, dense, 2, 14, sides=("back", "bottom", "front"))
    # brow and nose
    nose = k.Sheet(lambda s, t: ball(BROW + .004 - s * .078, (2 * t - 1) * (.115 - .035 * np.sin(np.pi * np.clip(s, 0, 1))),   .011 + .006 * s))
    out += armor("nose", nose, 5, 4, dense, 3, 3, sides=("back", "bottom", "front"))
    # the ridge over the crown, front to back
    ph = lambda s: -.95 + s * 2.35
    ridge = k.Sheet(lambda s, t: C + np.stack([(t - .5) * -.020 * np.ones_like(s), np.sin(ph(s)) * (AX[1] + .0105 + .006 * np.sin(np.pi * t)),
                                               np.cos(ph(s)) * (AX[2] + .0105 + .006 * np.sin(np.pi * t))], -1))
    out.append(k.plate("ridge", ridge, lin(200) if dense else lin(13), lin(40) if dense else lin(4), thick=.006, mat=k.BRONZE,
                       relief=(lambda p, n, s, t: marks.bronze_relief(p, n, s, t)) if dense else None))
    out += studs("stud", bowl, [(.90, .5 + x) for x in (-.36, -.22, -.09, .09, .22, .36)], dense)
    return carried(out, "Head")
