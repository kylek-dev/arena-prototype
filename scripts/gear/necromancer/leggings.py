"""The trousers: plain black wool, straight, with a few folds at the knee, their ends in the boots."""
from base import *

HIDES = {"body": ["Trunks", "Body_Knees", "Body_Calves"]}
END = .305


@lru_cache(None)
def shell():
    keep = lambda p: np.minimum(p[:, 2] - END, 1.072 - p[:, 2])
    off = lambda p: girded(p, np.interp(p[:, 2], [END, .36, .42, .48, .54, .62, .70, .77, .84, .97, 1.05, 1.07], [.0022, .0028, .0060, .0075, .0065, .0070, .0040, -.0020, -.0070, -.0070, .0010, .0020]), .0040)

    def rolls(p):
        x, y, z = np.abs(p[:, 0]) - .118, p[:, 1] - .04, p[:, 2]
        a = np.arctan2(x, -y)
        band = np.exp(-((z - .445) / .035) ** 2) + .5 * np.exp(-((z - .60) / .05) ** 2)
        return .0028 * band * np.sin((z + .014 * np.sin(a + .6) + .012 * noise(p, .07, 811)) / .040 * 2 * np.pi)
    return Shell(body(), ["Trunks", "Body_Abdomen", "Body_Knees", "Body_Calves", "Body_Shins"], keep, off, ease=3).fold(rolls)


def under_coat(p):
    """What the coat hides in every pose: hips and seat, all but what its openings show, the one behind too when a leg is kicked up."""
    a = np.abs(angle(p))
    return (p[:, 2] > 1.02) | (p[:, 2] > .885) & (a > np.interp(p[:, 2], [.885, .93, .97, 1.02], [1.1, .9, .85, .6])) & ((a < 2.1) | (p[:, 2] > .975))


def parts(dense, b):
    s = shell()
    if dense:
        return [s.dense("trousers", WOOL, lambda p, n: hide_relief(501, .6, .06, edge=0)(p, n, np.full(len(p), .02)), 4)]
    return [covered(s.part("trousers", WOOL), {1: under_coat})]
