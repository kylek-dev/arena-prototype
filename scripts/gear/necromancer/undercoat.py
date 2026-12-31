"""The shirt under the coat: thin black wool with a round neck and long sleeves, their ends in the cuffs."""
from base import *
from undershirt import along

HIDES = {"body": ["Body_Chest", "Body_Abdomen", "Body_Shoulders", "Body_UpperArms", "Body_Forearms with:hands"]}


@lru_cache(None)
def shell():
    b = body()
    down = along(b)

    def keep(p):
        neck = np.interp(np.abs(angle(p)), [0, .4, .9, 1.5, np.pi], [1.462, 1.478, 1.506, 1.516, 1.520])
        return np.minimum(neck - p[:, 2], np.where(np.abs(p[:, 0]) < .2, p[:, 2] - 1.035, .215 - down(p)))
    return Shell(b, SLEEVED, keep, lambda p: girded(p, .0026 + .0016 * smooth(np.abs(p[:, 0]), .2, .25)), ease=3)


def parts(dense, b):
    s = shell()
    out = [s.dense("shirt", WOOL, lambda p, n: hide_relief(801, .5, .05, edge=0)(p, n, np.full(len(p), .02)), 4) if dense else s.part("shirt", WOOL)]
    for i, r in enumerate(s.rims()):
        if s.v[r][:, 2].mean() > 1.45:
            q = bind_edge("neck", s, r, dense, .010, .0012)
            q.mat = WOOL
            out.append(skinned(q, b, ["Body_Neck", "Body_Chest"]))
    if not dense:
        for p in out:
            p.carry = settled(p.v, p.carry)
            covered(p, {1: lambda v: v[:, 2] > 0})                     # the coat covers all of it
    return out
