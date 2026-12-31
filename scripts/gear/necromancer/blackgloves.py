"""The gloves: black leather over the whole hand, their ends under the cuffs."""
import importlib.util

from base import *

_s = importlib.util.spec_from_file_location("smith_gloves", os.path.join(HERE, "../gladiator/gloves.py"))
_smith = importlib.util.module_from_spec(_s)
_s.loader.exec_module(_smith)
HIDES = {"body": ["Body_Hands"]}


def parts(dense, b):
    h = b.rest["hand_l"]
    d = (h - b.rest["lowerarm_l"]) / np.linalg.norm(h - b.rest["lowerarm_l"])
    s = Shell(b, ["Body_Forearms", "Body_Hands"], lambda p: np.where(p[:, 0] > 0, .060 + (p - h) @ d, -1.), lambda p: .0024 + .0030 * smooth(-((p - h) @ d), -.01, .03), ease=1)
    if dense:
        return [s.dense("glove", LEATHER, lambda p, n: hide_relief(401, .8, .025, edge=0)(p, n, np.full(len(p), .02)), 3)]
    q = _smith.thinned(s, 1500).part("glove", LEATHER, tuck=.0012)
    q = held(q, {"lowerarm_l": 1.}, lambda p: smooth(-((p - h) @ d), .004, .030))
    return [q] + mirrored([q])
