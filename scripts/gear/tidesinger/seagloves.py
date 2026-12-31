"""The gloves: brown leather over the whole hand, into the bracers."""
from tide import *
import gloves as _gloves

HIDES = {"body": ["Body_Hands"]}


def parts(dense, b):
    out = [hard(p, EDGE) for p in _gloves.parts(dense, b) if p.name == "glove"]
    if not dense:
        h = b.rest["hand_l"]
        d = (h - b.rest["lowerarm_l"]) / np.linalg.norm(h - b.rest["lowerarm_l"])
        held(out[0], {"lowerarm_l": 1.}, lambda p: smooth(-((p - h) @ d), .004, .024))
    return out + mirrored(out)
