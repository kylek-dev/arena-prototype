"""The red shirt under the armor: soft oxblood leather, high collar, sleeves down into the bracers."""
from common import *

HIDES = {"body": ["Body_Chest", "Body_Abdomen", "Body_Shoulders", "Body_UpperArms"]}


def shell(b):
    down = b.rest["hand_l"] - b.rest["lowerarm_l"]

    def keep(p):
        f = (np.c_[np.abs(p[:, 0]), p[:, 1:]] - b.rest["lowerarm_l"]) @ down / (down @ down)
        return np.minimum(np.minimum(1.566 - p[:, 2], p[:, 2] - 1.035), np.maximum((.52 - f) * np.linalg.norm(down), .2 - np.abs(p[:, 0])))
    off = lambda p: .0050 + .0012 * smooth(np.abs(p[:, 0]), .22, .29) - .0025 * smooth(p[:, 2], 1.26, 1.19) * (np.abs(p[:, 0]) < .2)
    return Shell(b, ["Body_Neck", "Body_Chest", "Body_Abdomen", "Body_Shoulders", "Body_UpperArms", "Body_Forearms", "Trunks"], keep, off, ease=2)


def relief(b):
    j, e, h = b.rest["upperarm_l"], b.rest["lowerarm_l"], b.rest["hand_l"]

    def f(p, n):
        q = np.c_[np.abs(p[:, 0]), p[:, 1:]]
        sleeve = smooth(q[:, 0], .19, .24)
        d = (h - j) / np.linalg.norm(h - j)
        a = (q - j) @ d                                                  # down the arm
        # folds run round the arm, slanting, thickest at the elbow and under the shoulder
        elbow = np.exp(-((a - (e - j) @ d) / .055) ** 2)
        s = np.stack([a + .35 * q[:, 1], q[:, 0] * .25, q[:, 1] * .25], -1)
        w = noise(s + .012 * noise(p, .05, 801)[:, None], .021, 802) + .5 * noise(s, .011, 803)
        x = 1 - np.abs(w) * 1.7
        ridge = np.clip(x, 0, 1) ** 2 * sleeve * (.35 + .8 * elbow) * smooth(noise(p, .06, 804), -.5, .3)
        # a hanging wrinkle or two on the trunk's sides
        t = np.stack([p[:, 0], p[:, 1], p[:, 2] * 2.2 + .5 * np.abs(p[:, 0])], -1)
        side = np.clip(1 - np.abs(noise(t, .05, 805)) * 2.4, 0, 1) ** 2 * (1 - sleeve) * .35 * (.25 + .75 * smooth(p[:, 2], 1.30, 1.20))
        r = ridge + side
        # seams: down the front of the collar, round the armhole, along the sleeve
        line = np.minimum(np.where((p[:, 1] < .05) & (p[:, 2] > 1.42), np.abs(p[:, 0]), 1), np.abs(np.abs(q[:, 0] - .192) + .4 * np.clip(1.40 - p[:, 2], 0, 1) * 0))
        c = np.cross(q - j, d)
        line = np.minimum(line, np.where((sleeve > .5) & (c[:, 1] > 0), np.abs(c[:, 0] + .004), 1))
        s_ = np.exp(-(line / .0016) ** 2)
        lip = np.exp(-((line - .0048) / .0024) ** 2)
        hem = np.exp(-((p[:, 2] - 1.556) / .0014) ** 2) * (np.abs(p[:, 0]) < .1)
        height = .0034 * r - .0012 * s_ + .0006 * lip - .0009 * hem + .0006 * fbm(p, .02, 31, 3)
        return height, dict(edge=np.clip(.75 * r + .5 * lip, 0, 1), pull=np.clip(.55 * s_ + .5 * hem + .5 * (elbow * sleeve) * np.clip(-w, 0, 1), 0, 1))
    return f


from scipy.spatial import cKDTree
from smithkit import fbm, noise


def parts(dense, b):
    s = shell(b)
    if dense:
        return [s.dense("shirt", k.OXBLOOD, relief(b), 4)]
    import chest
    w = chest.trunk(b)

    def under_chest(p):
        r = p - [0, .055, 0]
        a = np.arctan2(r[:, 0], -r[:, 1])
        a = np.where(np.abs(a) > np.pi / 2, np.pi - np.abs(a), np.abs(a))          # from the front's or the back's middle
        front = r[:, 1] < 0
        s_ = np.clip((np.where(front, 1.47, 1.48) - p[:, 2]) / .25, 0, 1)
        top = np.where(front, np.interp(a, [0, .30, .62, .80, 1.1], [1.385, 1.392, 1.415, 1.428, 1.430]), 1.448)
        return (np.abs(p[:, 0]) < .20) & (((p[:, 2] < top) & (a < chest.WIDE(s_) - .02) & (p[:, 2] > 1.10)) | ((p[:, 2] < 1.27) & (p[:, 2] > 1.112)))
    q = covered(s.part("shirt", k.OXBLOOD), {2: lambda p: p[:, 2] < 1.095, 1: under_chest})
    # near the chest plates it goes with them, so an arm that swings pulls it from under, not through
    g = np.stack(np.meshgrid(lin(40), lin(60)), -1).reshape(-1, 2)
    near = cKDTree(np.concatenate([chest.half(w, x).at(g[:, 0], g[:, 1]) for x in (True, False)]))
    arm = sum(q.carry.get(f"upperarm_{x}", 0) for x in "lr")                   # but what the arm mostly moves stays the arm's
    return [held(q, chest.plate_ride(b), lambda p: smooth(near.query(p)[0], .048, .016) * (1 - smooth(arm, .10, .45)))]
