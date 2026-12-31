"""The boots: plain near-black leather to just below the knee, a few creases at the ankle, a seam behind
(sunwarden/highboots.py with its own height and fall)."""
from tide import *
import highboots as h

HIDES = {"body": ["Body_Feet", "Body_Shins"]}
h.TOP_ = .452
h.slouch = lambda v: .0075 * np.exp(-((v - .150) / .013) ** 2) + .0052 * np.exp(-((v - .118) / .011) ** 2) + .0048 * np.exp(-((v - .192) / .013) ** 2) - .0014 * np.exp(-((v - .133) / .006) ** 2)
h.off = lambda u, v: .0036 + np.interp(v, [.15, .22, .30, .38, .452], [.0008, .0030, .0020, .0020, .0050]) + h.slouch(v) * (1 + .35 * np.sin(4 * np.pi * u / h.C + 1))


def parts(dense, b):
    return [hard(p, DARK) for p in h.parts(dense, b)]
