"""The Tidesinger's mail: the Sunwarden's way of laying rings (sunwarden/rings.py) with finer rings, level round her, on the
coat's own face above the belt and on the skirt's form below it."""
import importlib.util
import os

from tide import *
import mailcoat

_s = importlib.util.spec_from_file_location("sun_rings", os.path.join(HERE, "../sunwarden/rings.py"))
sun = importlib.util.module_from_spec(_s)
_s.loader.exec_module(sun)
sun.PITCH, sun.ROW, sun.RING, sun.WIRE = .0096, .0065, .0046, .00125
BELT_AT = 1.088                                                  # under the belt the two halves meet


@lru_cache(None)
def _coat():
    g = mailcoat.face()
    return sun.Level(lambda a, v: g.at(a * g.R, v, 0 * v), 1.05, 1.56)


@lru_cache(None)
def _hem():
    f = fall()
    return sun.Level(lambda a, v: f.at(a * f.R, v, PEPLUM + folds(a * f.R, v)), .99, 1.12)


def on(p, piece):
    """Metres outward, how near a wire's crest, how open, and which ring, at points of the mail."""
    up, low = _coat().rings(angle(p), p[:, 2]), _hem().rings(angle(p, .035), p[:, 2])
    return tuple(np.where(p[:, 2] > BELT_AT, x, y) for x, y in zip(up, low))
