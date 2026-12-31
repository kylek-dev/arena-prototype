"""The gloves: brown leather over the whole hand, into the bracers."""
from tide import *
import gloves as _gloves

HIDES = {"body": ["Body_Hands"]}


def under(b):
    """The point of the skin every point of the finished gloves was made from, in the file's order (carry_over.py)."""
    h = b.rest["hand_l"]
    d = (h - b.rest["lowerarm_l"]) / np.linalg.norm(h - b.rest["lowerarm_l"])
    s = Shell(b, ["Body_Forearms", "Body_Hands"], lambda p: (p[:, 0] > 0) & (((p - h) @ d) > -.095), lambda p: .0030 + .0012 * smooth(-((p - h) @ d), -.02, .03), ease=1)
    s = _gloves.thinned(_gloves.cut(s, lambda p: (p - h) @ d + .055), 1740)
    s.v = s.skin
    q = s.part("glove", EDGE, tuck=0)
    return np.concatenate([p.v for p in [q] + mirrored([q])])


def parts(dense, b):
    out = [hard(p, EDGE) for p in _gloves.parts(dense, b) if p.name == "glove"]
    if not dense:
        h = b.rest["hand_l"]
        d = (h - b.rest["lowerarm_l"]) / np.linalg.norm(h - b.rest["lowerarm_l"])
        held(out[0], {"lowerarm_l": 1.}, lambda p: smooth(-((p - h) @ d), .004, .024))
    return out + mirrored(out)
