"""The shirt under the jacket: thin charcoal leather with an open throat, its sleeves pushed into folds at the elbow and
closed over the gloves; past the elbow the bracers hide them."""
from forms import *
import shirt as _shirt

HIDES = {"body": ["Body_Chest", "Body_Abdomen", "Body_Shoulders", "Body_UpperArms", "Body_Forearms with:hands"]}
LAPS = .040                                      # its end lies this far above the wrist, over the glove


def along(b):
    """Metres down the forearm from the elbow."""
    down = b.rest["hand_l"] - b.rest["lowerarm_l"]
    return lambda p: (np.c_[np.abs(p[:, 0]), p[:, 1:]] - b.rest["lowerarm_l"]) @ down / np.linalg.norm(down)


def shell(b):
    down = along(b)
    end = np.linalg.norm(b.rest["hand_l"] - b.rest["lowerarm_l"]) - LAPS

    def keep(p):
        a = np.abs(np.arctan2(p[:, 0], .045 - p[:, 1]))
        neck = np.interp(a, [0, .3, .7, 1.2, np.pi], [1.462, 1.482, 1.512, 1.522, 1.532])
        return np.minimum(neck - p[:, 2], np.where(np.abs(p[:, 0]) < .2, p[:, 2] - 1.035, end - down(p)))

    def off(p):
        x = np.abs(p[:, 0])
        sleeve = smooth(x, .19, .235)
        # under the jacket's armholes it lies closer in than her skin, which it hides: room for the arm to move it
        close = .0085 * smooth(x, .105, .135) * smooth(x, .186, .172) * smooth(p[:, 2], 1.20, 1.25) * smooth(p[:, 2], 1.49, 1.45)
        return .0042 - close + sleeve * (.0062 * (1 - smooth(down(p), .020, .062)) + .0030 * smooth(down(p), end - .050, end - .025))
    s = Shell(b, ["Body_Neck", "Body_Chest", "Body_Abdomen", "Body_Shoulders", "Body_UpperArms", "Body_Forearms", "Trunks"], keep, off, ease=3)
    f = _shirt.folds(b)
    return s.fold(lambda p: .72 * f(p)[0] * (1 - smooth(down(p), .035, .062)))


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
            out.append(skinned(bind_edge(f"cuff_{i}", s, r, dense, .008, .0024, pieces=1), b, ["Body_Forearms"]))
    if not dense:
        import jacket
        import mantle
        import vambraces
        out[0] = covered(out[0], {1: jacket.over(b, out[0]), 2: lambda p, under=vambraces.beneath(): under(p) | (along(b)(p) > .094) & (np.abs(p[:, 0]) > .2)})
        out[1:] = [covered(p, {2: lambda v: np.full(len(v), p.name.startswith("cuff"))}) for p in out[1:]]
        # at the armhole it goes with the jacket over it, not with the arm; its end goes with the bracer
        w, x = jacket.goes(b)(out[0].v), np.abs(out[0].v[:, 0])
        g = smooth(x, .215, .188) * smooth(out[0].v[:, 2], 1.10, 1.14)
        out[0].carry = {n: out[0].carry.get(n, 0) * (1 - g) + g * w.get(n, 0) for n in set(w) | set(out[0].carry)}
        for s_ in "lr":
            out = [held(o, {f"lowerarm_{s_}": 1.}, lambda p: smooth(along(b)(p), .050, .085) * (p[:, 0] * (1 if s_ == "l" else -1) > .2)) for o in out]
        out[0].carry = mantle.under(out[0].v, out[0].carry)
        out[0] = held(out[0], {"pelvis": 1.}, lambda p: .9 * smooth(p[:, 2], 1.165, 1.115) * (np.abs(p[:, 0]) < .2))
    return out
