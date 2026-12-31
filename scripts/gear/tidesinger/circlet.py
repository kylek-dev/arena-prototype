"""The head: a slim bronze circlet, level and low on the brow, with one small seashell plate at the forehead. Made on each
body's own head like the Sunwarden's brow band (sunwarden/brow.py): hair keeps its shape and falls over the band, and only
hair too thin to cover it is laid under it."""
from tide import *
import brow

brow.HIGH, brow.THICK = .0125, .0024
HIDES = {}
WIDE = (.0250, .034)                                             # the plate: half its width, its height


def tells(name):
    return brow.tells(name)


TELLS = tells


def parts(dense, b):
    name = b.kit.name
    out = [hard(p, BRONZE) for p in brow.parts(dense, b) if p.name == "band"]
    r = float(np.mean(brow.inner(name)[0])) + brow.THICK
    lean = brow.HIGH / 2

    def at(x, y, off):
        # above the band it leans back with the forehead's own slope
        z = (y - .0125) / lean
        return brow.face(name, x / r, z, brow.THICK + .0008 + off)
    out.append(fan("plate", at, WIDE[1], 1.15, 7, dense, mat=BRONZE, rib=.0026, crown=.0034, base_=-.0022, first=.16, scallop=.08, wide=.90, short=.10))
    return [rigid(q, "Head") for q in out]
