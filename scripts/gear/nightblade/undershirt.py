"""The shirt under the jacket: thin charcoal leather with an open throat, its sleeves pushed into folds at the elbow."""
from forms import *
import shirt as _shirt

HIDES = {"body": ["Body_Chest", "Body_Abdomen", "Body_Shoulders", "Body_UpperArms"]}


def shell(b):
    down = b.rest["hand_l"] - b.rest["lowerarm_l"]
    L = np.linalg.norm(down)
    along = lambda p: (np.c_[np.abs(p[:, 0]), p[:, 1:]] - b.rest["lowerarm_l"]) @ down / L

    def keep(p):
        a = np.abs(np.arctan2(p[:, 0], .045 - p[:, 1]))
        neck = np.interp(a, [0, .3, .7, 1.2, np.pi], [1.462, 1.482, 1.512, 1.522, 1.532])
        return np.minimum(np.minimum(neck - p[:, 2], p[:, 2] - 1.035), np.maximum(.105 - along(p), .2 - np.abs(p[:, 0])))

    def off(p):
        x = np.abs(p[:, 0])
        sleeve = smooth(x, .19, .235)
        return .0042 + sleeve * (.0062 * (1 - smooth(along(p), .020, .062)))
    s = Shell(b, ["Body_Neck", "Body_Chest", "Body_Abdomen", "Body_Shoulders", "Body_UpperArms", "Body_Forearms", "Trunks"], keep, off, ease=3)
    f = _shirt.folds(b)
    return s.fold(lambda p: .72 * f(p)[0] * (1 - smooth(along(p), .035, .062)))


def relief(b):
    big, own = _shirt.relief(b), hide_relief(61, creases=.6, size=.04, edge=0)

    def f(p, n):
        h, a = big(p, n)
        g, c = own(p, n, np.ones(len(p)))
        return h + g, dict(edge=np.clip(.8 * a["edge"] + c["edge"], 0, 1), pull=np.clip(a["pull"] + c["pull"], 0, 1), hole=0 * g)
    return f


def parts(dense, b):
    s = shell(b)
    out = [s.dense("shirt", CHARCOAL, relief(b), 4) if dense else s.part("shirt", CHARCOAL)]
    for i, r in enumerate(sorted(s.rims(), key=lambda r: -s.v[r][:, 2].mean())):
        if s.v[r][:, 2].mean() > 1.45:
            out.append(skinned(bind_edge("neck", s, r, dense, .008, .0012), b, ["Body_Neck", "Body_Chest"]))
        elif abs(s.v[r][:, 0].mean()) > .2:
            out.append(skinned(bind_edge(f"cuff_{i}", s, r, dense, .008, .0008, pieces=1), b, ["Body_Forearms"]))
    if not dense:
        import jacket
        import vambraces
        out[0] = covered(out[0], {1: jacket.over(b, out[0]), 2: vambraces.beneath()})
        out[0] = held(out[0], {"pelvis": 1.}, lambda p: .9 * smooth(p[:, 2], 1.165, 1.115) * (np.abs(p[:, 0]) < .2))
    return out
