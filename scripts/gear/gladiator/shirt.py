"""The red shirt under the armor: soft oxblood leather, high collar, sleeves down into the bracers."""
from common import *

HIDES = {"body": ["Body_Chest", "Body_Abdomen", "Body_Shoulders", "Body_UpperArms"]}


def shell(b):
    down = b.rest["hand_l"] - b.rest["lowerarm_l"]

    def keep(p):
        f = (np.c_[np.abs(p[:, 0]), p[:, 1:]] - b.rest["lowerarm_l"]) @ down / (down @ down)
        return np.minimum(np.minimum(1.566 - p[:, 2], p[:, 2] - 1.035), np.maximum((.52 - f) * np.linalg.norm(down), .2 - np.abs(p[:, 0])))
    off = lambda p: .0050 + .0030 * smooth(p[:, 2], 1.38, 1.42) * smooth(np.abs(p[:, 0]), .14, .10) * smooth(p[:, 1], .05, .0) * smooth(p[:, 2], 1.53, 1.49) + .0012 * smooth(np.abs(p[:, 0]), .22, .29) - .0025 * smooth(p[:, 2], 1.26, 1.19) * (np.abs(p[:, 0]) < .2)
    s = Shell(b, ["Body_Neck", "Body_Chest", "Body_Abdomen", "Body_Shoulders", "Body_UpperArms", "Body_Forearms", "Trunks"], keep, off, ease=2)
    f = folds(b)
    return s.fold(lambda p: f(p)[0])


def folds(b):
    """The sleeve's big soft folds: slanting round the arm, bunched at the elbow, wide and shallow above it.
    -> metres outward (none inward), crest 0-1, hollow 0-1."""
    j, e, h = b.rest["upperarm_l"], b.rest["lowerarm_l"], b.rest["hand_l"]
    d = (h - j) / np.linalg.norm(h - j)
    le, lh = (e - j) @ d, (h - j) @ d

    def f(p):
        q = np.c_[np.abs(p[:, 0]), p[:, 1:]] - j
        a = q @ d
        o = q - a[:, None] * d
        u = a + .42 * o[:, 1] - .30 * o[:, 2] + .016 * noise(p, .07, 831)
        wave = 1.6 * np.abs(np.sin(np.pi * u / .040)) ** .8 - .6                # round crests, tight hollows
        bunch = np.exp(-((a - le + .012) / .058) ** 2)
        upper = smooth(a, .10, .17) * (1 - smooth(a, le - .06, le))
        size = (.0080 * bunch * (.75 + .5 * noise(p, .06, 832)) + .0034 * upper) * (1 - smooth(a, le + .055, le + .085))
        size = size * smooth(np.abs(p[:, 0]), .24, .28)
        rate = np.clip(size / .006, 0, 1)
        return size * (wave + .6), np.clip(wave, 0, 1) * rate, np.clip(-wave / .6, 0, 1) * rate
    return f


def relief(b):
    j, e, h = b.rest["upperarm_l"], b.rest["lowerarm_l"], b.rest["hand_l"]
    big = folds(b)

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
        ridge = np.clip(x, 0, 1) ** 2 * sleeve * (.25 + .4 * elbow) * smooth(noise(p, .06, 804), -.5, .3)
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
        _, crest, low = big(p)
        return height, dict(edge=np.clip(.75 * r + .5 * lip + .55 * crest, 0, 1), pull=np.clip(.55 * s_ + .5 * hem + .8 * low + .5 * (elbow * sleeve) * np.clip(-w, 0, 1), 0, 1))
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
        top = np.where(front, np.interp(a, [0, .30, .62, .80, 1.1], [1.388, 1.394, 1.412, 1.422, 1.425]), 1.448)
        return (np.abs(p[:, 0]) < .20) & (((p[:, 2] < top) & (a < chest.WIDE(s_) - .02) & (p[:, 2] > 1.10)) | ((p[:, 2] < 1.27) & (p[:, 2] > 1.112)))
    q = s.part("shirt", k.OXBLOOD)
    sleeve = sum(q.carry.get(f"upperarm_{x}", 0) for x in "lr") > .04            # never hidden: it swings out from under
    q = covered(q, {2: lambda p: p[:, 2] < 1.095, 1: lambda p: under_chest(p) & ~sleeve})
    # near the chest plates it goes with them, so an arm that swings pulls it from under, not through
    g = np.stack(np.meshgrid(lin(40), lin(60)), -1).reshape(-1, 2)
    near = cKDTree(np.concatenate([chest.half(w, x).at(g[:, 0], g[:, 1]) for x in (True, False)]))
    arm = sum(q.carry.get(f"upperarm_{x}", 0) for x in "lr")                   # but what the arm mostly moves stays the arm's
    held(q, chest.plate_ride(b), lambda p: smooth(near.query(p)[0], .048, .016) * (1 - smooth(arm, .10, .45))
         * (1 - .5 * smooth(p[:, 2], 1.395, 1.43) * (np.abs(p[:, 0]) < .14) * (p[:, 1] < .06)))                             # the throat stays the neck's
    # the side straps hold it down in the armpit, and the belt at the waist
    strap = cKDTree(np.concatenate([w.hoop(chest.TOP - 1.315, .008, (np.pi / 2 * m - .42, np.pi / 2 * m + .42), 40)[0] for m in (1, -1)]))
    held(q, chest.plate_ride(b), lambda p: smooth(strap.query(p)[0], .050, .022) * (1 - smooth(arm, .45, .80)))
    return [held(q, {"pelvis": 1.}, lambda p: .9 * smooth(p[:, 2], 1.165, 1.115) * (np.abs(p[:, 0]) < .2))]
