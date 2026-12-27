"""The pants: dark blue-gray cloth, loose over the thigh, gathered below the knee into the boots."""
from common import *


def parts(dense, b):
    keep = lambda p: (p[:, 2] > .40) & (p[:, 2] < 1.075)
    off = lambda p: .0030 + .017 * smooth(p[:, 2], .56, .63) * (1 - smooth(p[:, 2], .66, .80)) + .007 * smooth(p[:, 2], .60, .54)
    s = Shell(b, ["Trunks", "Body_Abdomen", "Body_Knees", "Body_Calves"], keep, off, ease=2)
    return [s.part("pants", k.CLOTH)]
