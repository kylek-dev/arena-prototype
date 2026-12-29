"""The shirt: ash gray wool with a round neck, its sleeves full to the elbow and gathered into the bracers."""
from base import *
import reliefs
import shirt as _shirt
from undershirt import along

STRAP = .142                                     # the arm straps hold the sleeve here (pauldrons.py)
HIDES = {"body": ["Body_Chest", "Body_Abdomen", "Body_Shoulders", "Body_UpperArms", "Body_Forearms with:wrists,hands"]}


@lru_cache(None)
def shell():
    b = body()
    down = along(b)

    def keep(p):
        a = np.abs(angle(p))
        neck = np.interp(a, [0, .4, .9, 1.5, np.pi], [1.482, 1.492, 1.510, 1.522, 1.524])
        return np.minimum(neck - p[:, 2], np.where(np.abs(p[:, 0]) < .2, p[:, 2] - 1.035, .165 - down(p)))

    def off(p):
        x, d = np.abs(p[:, 0]), down(p)
        sleeve = smooth(x, .20, .245)
        full = np.interp(d, [-.24, -.17, -.09, -.02, .025, .060, .10, .165], [.0050, .0085, .0125, .0155, .0150, .0060, .0040, .0036])
        return np.where(p[:, 2] < 1.18, SHIRT, .0036) * (1 - sleeve) + sleeve * full
    s = Shell(b, ["Body_Neck", "Body_Chest", "Body_Abdomen", "Body_Shoulders", "Body_UpperArms", "Body_Forearms", "Trunks"], keep, off, ease=3)
    f = _shirt.folds(b)
    j, e = b.rest["upperarm_l"], b.rest["lowerarm_l"]
    on = lambda p: (np.c_[np.abs(p[:, 0]), p[:, 1:]] - j) @ (e - j) / np.linalg.norm(e - j)          # metres down the upper arm
    return s.fold(lambda p: 1.1 * f(p)[0] * (1 - smooth(down(p), .030, .055)) * (1 - np.exp(-((on(p) - STRAP) / .022) ** 2)))


def relief(b):
    big = _shirt.relief(b)

    def f(p, n):
        h, a = big(p, n)
        g, c = reliefs.wool(p, n)
        return h + .6 * g, dict(edge=np.clip(.8 * a["edge"] + .5 * c["edge"], 0, 1), pull=np.clip(a["pull"] + c["pull"], 0, 1), hole=0 * g)
    return f


def parts(dense, b):
    s = shell()
    out = [s.dense("shirt", CLOTH, relief(b), 4) if dense else s.part("shirt", CLOTH)]
    for i, r in enumerate(s.rims()):
        if s.v[r][:, 2].mean() > 1.45:
            q = bind_edge("neck", s, r, dense, .010, .0012)
            q.mat = CLOTH
            out.append(skinned(q, b, ["Body_Neck", "Body_Chest"]))
    if dense:
        return out
    import hauberk
    p = covered(out[0], {1: lambda p: hauberk.under_mantle(p, .022) & (p[:, 2] > 1.33) | (p[:, 2] > 1.484) & (np.abs(p[:, 0]) < .13) | (np.abs(p[:, 0]) < .20) & (p[:, 2] < 1.30) | (np.abs(p[:, 0]) < .162) & (p[:, 2] < 1.40) | (np.abs(p[:, 0]) < .105) & (p[:, 2] < 1.484)})
    for q in out[1:]:                                                    # the neckline, inside the collar
        covered(q, {1: lambda p: p[:, 2] > 0})
    # with the trunk, as the mail over it; under the mantle, seen only without the mail, with the skin of neck and shoulders
    _, up, r, lo = hauberk.seen(p.v)
    g = smooth(np.abs(p.v[:, 0]), .200, .165) * (1 - smooth((up - lo) * r, .004, .040) * smooth(p.v[:, 2], 1.36, 1.41))
    w = trunk_ride(p.v)
    p.carry = {n: p.carry.get(n, 0) * (1 - g) + g * w.get(n, 0) for n in set(w) | set(p.carry)}
    import pauldrons
    p.carry = pauldrons.under_cap(p.v, p.carry)
    for s_ in "lr":
        out = [held(o, {f"lowerarm_{s_}": 1.}, lambda p: smooth(along(b)(p), .045, .080) * (p[:, 0] * (1 if s_ == "l" else -1) > .2)) for o in out]
    return out
