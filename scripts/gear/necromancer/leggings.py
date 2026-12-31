"""The trousers: plain black wool, straight, with a few folds at the knee, their ends in the boots."""
from base import *
import wear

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
    """What the coat hides in every pose: hips and seat, all but what its openings show, the one behind too when a leg is kicked up:
    there it opens to right under the belt, and without the seat one would see through her."""
    a = np.abs(angle(p))
    return (p[:, 2] > np.where(a < 1.7, 1.02, 1.052)) | (p[:, 2] > .885) & (a > np.interp(p[:, 2], [.885, .93, .97, 1.02], [1.1, .9, .85, .6])) & (a < np.where(p[:, 2] > .975, 1.7, 2.1))


def parts(dense, b):
    s = shell()
    if dense:
        return [s.dense("trousers", WOOL, wear.trousers, 4)]
    return [covered(s.part("trousers", WOOL), {1: under_coat})]
