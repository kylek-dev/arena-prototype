"""The hands: brown leather bands wound round wrist and palm; thumb and fingers bare."""
from base import *
import gloves as _gloves
import wraps as _wraps

HIDES = {}
END = dict(thumb=.22, index=-.20, middle=-.20, ring=-.20, pinky=-.20)


@lru_cache(None)
def shell():
    b = body()
    h = b.rest["hand_l"]
    d = (h - b.rest["lowerarm_l"]) / np.linalg.norm(h - b.rest["lowerarm_l"])
    keep = _wraps.END
    _wraps.END = END
    try:
        c = _wraps.cover(b)
        s = Shell(b, ["Body_Forearms", "Body_Hands"], c, lambda p: .0040 + .0008 * smooth(-((p - h) @ d), -.02, .03) + .0050 * np.exp(-(np.linalg.norm(p - _wraps.FOLD, axis=1) / .017) ** 2), ease=2)
    finally:
        _wraps.END = keep

    return s.fold(lambda p: .0018 * (1 - np.abs(2 * (turn(p, h, d) % 1) - 1))), h, d


def under(b):
    """The point of the skin every point of the finished bands was made from, in the file's order (refit_gloves.py)."""
    s = _gloves.thinned(shell()[0], 1100)
    s.v = s.skin
    q = [s.part("wrap", LEATHER, tuck=0)]
    return np.concatenate([p.v for p in q + mirrored(q)])


def turn(p, h, d):
    """Which turn of the band a point lies on, counted up the hand."""
    a = np.arctan2(p[:, 0] - h[0], -(p[:, 1] - h[1]))
    return ((p - h) @ d + .010 * np.sin(a + .8)) / .021


def band(p, n, h, d):
    t = (turn(p, h, d) + .04 * noise(p, .02, 551)) % 1
    x = np.minimum(t, 1 - t) * .021                                      # metres from where one turn ends on the next
    g = np.exp(-(x / .0011) ** 2)
    e, c = hide_relief(552, .7, .030, edge=0)(p, n, x)
    return e - .0014 * g + .0008 * smooth(t, .95, .55), dict(edge=np.clip(c["edge"] + np.exp(-((x - .0025) / .0016) ** 2) * (t < .5), 0, 1), pull=np.clip(c["pull"] + g, 0, 1), hole=0 * e)


def parts(dense, b):
    s, h, d = shell()
    if dense:
        q = s.dense("wrap", LEATHER, lambda p, n: band(p, n, h, d), 4)
        return [q] + mirrored([q])
    out = [_gloves.thinned(s, 1100).part("wrap", LEATHER, tuck=.0012)]
    out[0] = held(out[0], {"lowerarm_l": 1.}, lambda p: smooth(-((p - h) @ d), .004, .024))
    return out + mirrored(out)
