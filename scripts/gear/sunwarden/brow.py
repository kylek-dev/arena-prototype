"""The head: a narrow forged iron band, level round the brow, with small rivets and one round stud at the forehead.

It is measured on the body it is made for (`parts(False, Body("human-male"))`): over the brows of every face, close on the
forehead, and a hair's thickness off the skull at the sides and behind. The hair falls over it; only hair too thin to
cover it is laid under it, by the game (`TELLS`, `Bind` in worn_gear.rs)."""
from base import *
from kitpose import G2B, accessor
from scipy.ndimage import gaussian_filter1d
import reliefs

HIDES = {}
HIGH, THICK, STUD, SMALL = .021, .0023, .0135, .0066
PLACE = {"human-female": (1.7222, .014), "human-male": (1.7664, -.004)}      # its middle's height, just over the bold brows; the head's middle
THIN = .0068, .0078                                            # hair standing off the band's inner face by less lies under it, by more over it
CROPPED = "Hair_CloseCrop",                                      # tufts of one length, which would come and go over it: under it all round
FRONT, ROOM = .0012, .0036                                       # off the forehead; off the skull where hair lies between
RIVETS = (-2.62, -1.95, -1.22, -.56, .56, 1.22, 1.95, 2.62)
NA = 72
UNDER = .0034                                                  # so thick is the hair that lies under the band already
DEEP = np.linspace(0, .050, 6)                                 # how far under the band's lower edge the skin is told


@lru_cache(None)
def outline(name):
    """The skin's tight outline round the head at a height off the band's middle, over every face: a way out for each of NA places round
    (0 in front, growing to the left)."""
    b = body() if name == "human-female" else Body(name)
    z0, y0 = PLACE[name]
    m = b.kit.doc["meshes"][b.kit.nodes[b.kit.at["Body_Head"]]["mesh"]]
    faces = [i for i, t in enumerate(m["extras"]["targetNames"]) if not t.startswith(("EarFold", "Blink", "Mouth", "Smirk"))]
    pts = []
    for p in m["primitives"]:
        base_ = accessor(b.kit.doc, b.kit.blob, p["attributes"]["POSITION"]).astype(float)
        t = accessor(b.kit.doc, b.kit.blob, p["indices"])[:, 0].astype(int).reshape(-1, 3)
        for move in [0.] + [accessor(b.kit.doc, b.kit.blob, p["targets"][i]["POSITION"]).astype(float) for i in faces]:
            q = ((base_ + move) @ G2B[:3, :3].T)[t]
            q = q[np.abs(q[:, :, 2].mean(1) - z0) < .085]
            pts += [q[:, 0] * i / 6 + q[:, 1] * j / 6 + q[:, 2] * (6 - i - j) / 6 for i in range(7) for j in range(7 - i)]
    pts = np.concatenate(pts)
    a = np.linspace(-np.pi, np.pi, NA, endpoint=False)
    way = np.c_[np.sin(a), -np.cos(a)]
    fine = np.linspace(-np.pi, np.pi, 720, endpoint=False)

    def at(z):
        q = pts[np.abs(pts[:, 2] - z0 - z) < .0022][:, :2] - [0, y0]
        far = (np.c_[np.sin(fine), -np.cos(fine)] @ q.T).max(1)              # the outline a tight ribbon would take
        return np.min(far[None] / np.maximum(np.cos(a[:, None] - fine[None]), .2), 1)
    return at


def even(r):
    """The same on both sides, and smooth."""
    return gaussian_filter1d((r + r[::-1][np.r_[NA - 1, np.arange(NA - 1)]]) / 2, 1.3, mode="wrap")


@lru_cache(None)
def inner(name):
    """The band's inner face, as `outline` tells the skin's, at its lower and its upper edge."""
    a = np.linspace(-np.pi, np.pi, NA, endpoint=False)
    out = np.array([outline(name)(z) for z in np.linspace(-HIGH / 2, HIGH / 2, 5)])
    lift = np.linspace(0, 1, 5)[:, None]
    # straight from edge to edge, and nowhere inside the skin between them
    low, top = out[0], out[-1]
    low = low + np.maximum(out - (low + (top - low) * lift), 0).max(0)
    top = top + np.maximum(out - (low + (top - low) * lift), 0).max(0)
    gap = FRONT + (ROOM - FRONT) * smooth(np.abs(a), .80, 1.45)
    return tuple(even(r) + gap for r in (low, top))


def face(name, a, y, off=0.):
    """Points of the band: round, along its height (-1 to 1), and out from its inner face."""
    a, y, off = np.broadcast_arrays(*(np.asarray(x, float) for x in (a, y, off)))
    z0, y0 = PLACE[name]
    at = (a + np.pi) / (2 * np.pi) * NA % NA
    low, top = (CubicSpline(np.arange(NA + 1), np.r_[r, r[:1]], bc_type="periodic")(at) for r in inner(name))
    r = low + (top - low) * (y + 1) / 2 + off
    return np.stack([r * np.sin(a), y0 - r * np.cos(a), z0 + y * HIGH / 2], -1)


def thin(name):
    """The hairstyles that are too thin somewhere to cover the band: how much of them is laid under it there, and how
    thick they are off the skull, a value for each of NA ways round from behind."""
    b = body() if name == "human-female" else Body(name)
    z0, y0 = PLACE[name]
    low, top = inner(name)
    wide = lambda g: np.maximum(np.maximum(np.roll(g, 1), np.roll(g, -1)), g)

    def soft(g, times=2):
        for _ in range(times):
            g = (np.roll(g, 1) + 2 * g + np.roll(g, -1)) / 4
        return g
    out = []
    for hair in sorted(n for n in b.kit.at if n.startswith("Hair_")):
        v, t = b.kit.mesh(hair)[:2]
        T = v[t][np.abs(v[t][:, :, 1] - z0).min(1) < .03]
        q = np.concatenate([(T[:, 0] * i + T[:, 1] * j + T[:, 2] * (10 - i - j)) / 10 for i in range(11) for j in range(11 - i)])
        q = q[np.abs(q[:, 1] - z0) < HIGH * .3 + .006] - [0, z0, -y0]
        at = (np.arctan2(q[:, 0], q[:, 2]) + np.pi) / (2 * np.pi) * NA
        i, f, lift = np.floor(at).astype(int), at % 1, np.clip(q[:, 1] / HIGH + .5, 0, 1)
        edge = lambda r: r[i % NA] * (1 - f) + r[(i + 1) % NA] * f
        off = np.hypot(q[:, 0], q[:, 2]) - edge(low) * (1 - lift) - edge(top) * lift

        def outer(cap):                                               # what stands off further hangs over the hair, as a tail does
            g = np.full(NA, -.02)
            np.maximum.at(g, np.round(at[off < cap]).astype(int) % NA, off[off < cap])
            return g
        near, full = wide(outer(.016)), soft(wide(wide(outer(.05))), 6)
        over = 0 if hair in CROPPED else smooth(full, *THIN)
        less = soft(np.maximum(near + .0003, 0) * (1 - over))
        thick = near + UNDER + .0004
        share = np.clip(less / np.maximum(thick, 1e-4), 0, .95)
        if share.max() > .02:
            out.append([hair, [round(float(x), 3) for x in share], [round(max(float(x), 0), 4) for x in thick]])
    return out


def tells(name):
    z0, y0 = PLACE[name]
    return {"bind": {"what": "Hair_*", "middle": [z0, -y0], "half": HIGH / 2, "room": UNDER,
                     "inner": [[round(float(x) - .0004, 4) for x in r] for r in inner(name)], "thin": thin(name),
                     "skin": [[round(float(x), 4) for x in even(outline(name)(-HIGH / 2 - d))] for d in DEEP], "deep": float(DEEP[-1])}}


TELLS = tells


def beaten(p, n, *_):
    """Hammered by hand: shallow flats, an edge that is not quite straight, pits."""
    h, a = reliefs.blows(43, 6)(p, n, np.full(p.shape[:-1], .01))
    return .8 * h + .00035 * fbm(p, .012, 811, 3) - .00025 * np.clip(noise(p, .0022, 812) - .45, 0, 1), a


def parts(dense, b):
    name = b.kit.name
    n = 1200 if dense else 48
    a = np.linspace(-np.pi, np.pi, n, endpoint=False)
    # its section: along the height, out from the inner face
    sec = np.array([(-1, .0004), (-.86, THICK), (.86, THICK), (1, .0004), (.90, 0), (-.90, 0)])
    if dense:
        t = np.r_[0, np.cumsum(np.linalg.norm(np.diff(np.r_[sec, sec[:1]] * [HIGH / 2, 1], axis=0), axis=1))]
        sec = np.stack([gaussian_filter1d(np.interp(np.linspace(0, t[-1], 90, endpoint=False), t, np.r_[sec, sec[:1]][:, c]), 1.2, mode="wrap") for c in (0, 1)], 1)
    P = face(name, a[:, None], sec[None, :, 0], sec[None, :, 1])
    from helmet import loop_bar
    out = [loop_bar("band", P, sec * [HIGH / 2, 1], dense, 1 if dense else 4, mat=STEEL, relief=beaten)]
    for i, (x, big) in enumerate([(0., STUD)] + [(x, SMALL) for x in RIVETS]):
        p, e = face(name, x, 0., THICK), .02
        n_ = np.cross(face(name, x + e, 0., THICK) - p, face(name, x, .5, THICK) - p)
        n_ *= np.sign(n_ @ (p - [0, PLACE[name][1], p[2]]))
        out.append(k.rivet(f"stud_{i}", p - n_ / np.linalg.norm(n_) * .0002, n_, big, 14 if big == STUD else 8, 5 if big == STUD else None, mat=IRON))
    return [rigid(q, "Head") for q in out]
