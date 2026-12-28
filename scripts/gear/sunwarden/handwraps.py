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

    def turns(p):
        a = np.arctan2(p[:, 0] - h[0], -(p[:, 1] - h[1]))
        z = ((p - h) @ d + .010 * np.sin(a + .8)) / .021
        return .0018 * (1 - np.abs(2 * (z % 1) - 1))
    return s.fold(turns), h, d


def parts(dense, b):
    s, h, d = shell()
    if dense:
        raise NotImplementedError
    out = [_gloves.thinned(s, 1100).part("wrap", LEATHER, tuck=.0012)]
    out[0] = held(out[0], {"lowerarm_l": 1.}, lambda p: smooth(-((p - h) @ d), .004, .024))
    return out + mirrored(out)
