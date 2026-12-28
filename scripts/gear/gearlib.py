"""Shared helpers for the gear tools (ADR 0129): load the kit bodies, move a
piece of gear from the source body to every other body, pose bodies, and render.

Every body has the human male kit's vertices, UVs, skeleton and sockets, only
reshaped. Gear is authored once on the source body (the human male kit, in its
rest pose, Blender Z-up metres) and carried to the others by these functions.
Runs inside Blender 5.3 (headless)."""
import math, os, sys
import bpy, bmesh, mathutils
import numpy as np
from mathutils.bvhtree import BVHTree
from mathutils.geometry import barycentric_transform

V = mathutils.Vector
M = mathutils.Matrix
REPO = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
# the source body: the shipped male kit, or PITBORN_MALE_KIT (a rebuilt kit not yet in this checkout)
KIT = os.path.expanduser(os.environ.get(
    "PITBORN_MALE_KIT", os.path.join(REPO, "assets/characters/kits/meshy-human-male/meshy-human-male.glb")))
FOLD_KEY = "EarFold"   # the kits' ear fold morph target (scripts/finished_kit/ear_fold.py)
REGIONS = ["Body_Head", "Body_Neck", "Body_Chest", "Body_Abdomen", "Body_Shoulders", "Body_UpperArms",
           "Body_Forearms", "Body_Hands", "Body_Knees", "Body_Calves", "Body_Shins", "Body_Feet"]
SHOWN = REGIONS + ["Trunks", "Eyes", "Brows_Natural"]
# slot -> (attach bone, socket, kind, triangle budget); rigid pieces ride a socket; worn ones
# ride the body's joints and followers of their own (gate_worn.py)
SLOTS = {
    "head": ("Head", "socket_head", "rigid", 6000),
    "head_legendary": ("Head", "socket_head", "rigid", 12000),
    "shoulder_l": ("clavicle_l", "socket_shoulder_l", "worn", 8000),
    "shoulder_r": ("clavicle_r", "socket_shoulder_r", "worn", 8000),
}


def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def imp(path):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=path)
    return [o for o in bpy.data.objects if o not in before]


def base_name(o):
    return o.name.split(".")[0]


class Body:
    """One kit body in the scene, in its rest pose unless posed."""

    def __init__(self, name, objs):
        self.name = name
        self.objs = objs
        self.arm = next(o for o in objs if o.type == "ARMATURE")
        self.arm.data.pose_position = "REST"
        for o in objs:
            if o.type == "MESH" and base_name(o) not in SHOWN:
                o.hide_render = True
                o.hide_viewport = True
        self.shape = None      # shape key that makes this body (None for the source)
        # shape key that folds the ears under a helmet: a kit's own ear fold target, if it has one
        keys = self.get("Body_Head").data.shape_keys
        self.fold = FOLD_KEY if keys and FOLD_KEY in keys.key_blocks else None
        self.rest = {r: [v.co.copy() for v in self.get(r).data.vertices] for r in REGIONS + ["Trunks"]}

    def get(self, prefix):
        return next(o for o in self.objs if base_name(o) == prefix)

    def meshes(self):
        return [o for o in self.objs if o.type == "MESH" and base_name(o) in SHOWN]

    def set_helmet(self, on):
        """Body shape keys for helmet on or off (ears fold under a helmet)."""
        for o in self.objs:
            if o.type != "MESH" or not o.data.shape_keys:
                continue
            for kb in o.data.shape_keys.key_blocks:
                if kb.name == self.shape:
                    kb.value = 0.0 if (on and self.fold and base_name(o) == "Body_Head") else 1.0
                elif kb.name == self.fold:
                    kb.value = 1.0 if on else 0.0
                elif kb.name in ("Elf", "EarTuck"):
                    kb.value = 0.0

    def pose(self, action=None, frame=None):
        if action is None:
            self.arm.data.pose_position = "REST"
            return
        self.arm.data.pose_position = "POSE"
        ad = self.arm.animation_data or self.arm.animation_data_create()
        ad.action = action
        if action.slots:
            ad.action_slot = action.slots[0]
        bpy.context.scene.frame_set(int(frame))

    def world_tris(self, prefixes=None):
        """Evaluated (posed, shape-keyed) triangles of the shown body pieces."""
        dg = bpy.context.evaluated_depsgraph_get()
        verts, tris = [], []
        self.tri_region = []
        for o in self.meshes():
            if prefixes and base_name(o) not in prefixes:
                continue
            ev = o.evaluated_get(dg)
            me = ev.to_mesh()
            base = len(verts)
            mw = o.matrix_world
            verts += [mw @ v.co for v in me.vertices]
            for p in me.polygons:
                vs = list(p.vertices)
                for i in range(1, len(vs) - 1):
                    tris.append((base + vs[0], base + vs[i], base + vs[i + 1]))
                    self.tri_region.append(base_name(o))
            ev.to_mesh_clear()
        return verts, tris

    def eyes(self):
        """World centres of the two eyes (left of screen first), evaluated."""
        dg = bpy.context.evaluated_depsgraph_get()
        o = self.get("Eyes")
        ev = o.evaluated_get(dg)
        me = ev.to_mesh()
        pts = [o.matrix_world @ v.co for v in me.vertices]
        ev.to_mesh_clear()
        mid = sum(p.x for p in pts) / len(pts)
        out = []
        for side in (lambda p: p.x < mid, lambda p: p.x >= mid):
            g = [p for p in pts if side(p)]
            out.append(sum(g, V()) / len(g))
        return out


def load_kit(name="human-male", path=KIT):
    return Body(name, imp(path))


# ---- ears of the male kit head (rest coordinates); used by the elf test body ----
def _sm(x, a, b):
    t = min(max((x - a) / (b - a), 0.0), 1.0)
    return t * t * (3 - 2 * t)


def ear_mask(p):
    return (_sm(abs(p.x), 0.0655, 0.0705) * _sm(p.y, -0.012, -0.004) * (1 - _sm(p.y, 0.056, 0.064))
            * _sm(p.z, 1.652, 1.66) * (1 - _sm(p.z, 1.732, 1.74)))


def _ear_s(p):
    return min(max(((p.z - 1.69) / 0.035) * 0.6 + ((p.y - 0.01) / 0.04) * 0.4, 0.0), 1.25)


def ear_point(p):
    sx = 1 if p.x > 0 else -1
    return V((sx * 0.010, 0.030, 0.036)) * (ear_mask(p) * _ear_s(p) ** 2.2)


def ear_fold(p):
    m, s = ear_mask(p), _ear_s(p)
    sx = 1 if p.x > 0 else -1
    return V((-sx * max(abs(p.x) - 0.0625, 0) * 0.85, 0.018 * s * s, -0.004 * s)) * m


# ---- test body: the kit reshaped by per-bone length and thickness changes ----
ELF_TEST = {"thigh": (1.07, 0.90), "calf": (1.07, 0.90), "foot": (1.0, 0.92), "ball": (1.0, 0.92),
            "pelvis": (1.0, 0.90), "spine": (1.03, 0.90), "neck": (1.12, 0.88), "Head": (1.0, 0.95),
            "clavicle": (0.95, 0.92), "upperarm": (1.04, 0.88), "lowerarm": (1.04, 0.88), "root": (1.0, 1.0)}


def _factor(table, bone):
    for k, v in table.items():
        if bone == k or bone.startswith(k):
            return v
    return (1.03, 0.94)  # hands and fingers


def make_test_body(body, table=ELF_TEST, ears=True, key="Elf"):
    """Reshape an imported kit in place. Writes shape key `key` (and EarTuck)
    on every skinned mesh and moves the bones; keeps vertices, UVs and weights.
    A stand-in for real race bodies, not a design."""
    T, newbone = {}, {}

    def build(b, parent_t):
        h, t = b.head_local.copy(), b.tail_local.copy()
        u = (t - h).normalized()
        L, r = _factor(table, b.name)
        h2 = parent_t(h) if parent_t else h.copy()
        uu = M(((u.x * u.x, u.x * u.y, u.x * u.z), (u.y * u.x, u.y * u.y, u.y * u.z), (u.z * u.x, u.z * u.y, u.z * u.z)))
        Mb = uu * L + (M.Identity(3) - uu) * r
        T[b.name] = (h, h2, Mb)
        newbone[b.name] = (h2, h2 + L * (t - h))
        f = lambda p, h=h, h2=h2, Mb=Mb: h2 + Mb @ (p - h)
        for c in b.children:
            build(c, f)

    for b in body.arm.data.bones:
        if b.parent is None:
            build(b, None)

    def lbs(o, p, v):
        acc, ws = V(), 0.0
        for g in v.groups:
            n = o.vertex_groups[g.group].name
            if n in T and g.weight > 0:
                h, h2, Mb = T[n]
                acc += g.weight * (h2 + Mb @ (p - h))
                ws += g.weight
        return acc / ws if ws > 0 else p.copy()

    shaped = {}
    for o in body.objs:
        if o.type != "MESH" or not o.vertex_groups:
            continue
        me = o.data
        if not me.shape_keys:
            o.shape_key_add(name="Basis")
        basis = [v.co.copy() for v in me.vertices]
        co = [lbs(o, basis[i], me.vertices[i]) for i in range(len(basis))]
        if ears and base_name(o) == "Body_Head":
            fold = [co[i] + ear_fold(p) for i, p in enumerate(basis)]
            co = [co[i] + ear_point(p) for i, p in enumerate(basis)]
            shaped["__fold"] = fold
        shaped[base_name(o)] = (o, co)
    dz = -min(c.z for c in shaped["Body_Feet"][1])   # longer legs push the soles below the floor
    for n, (o, co) in [(k, v) for k, v in shaped.items() if k != "__fold"]:
        k = o.shape_key_add(name=key, from_mix=False)
        for i, c in enumerate(co):
            k.data[i].co = c + V((0, 0, dz))
        if n == "Body_Head" and "__fold" in shaped:
            kf = o.shape_key_add(name="EarTuck", from_mix=False)
            for i, c in enumerate(shaped["__fold"]):
                kf.data[i].co = c + V((0, 0, dz))
    bpy.context.view_layer.objects.active = body.arm
    bpy.ops.object.mode_set(mode="EDIT")
    for eb in body.arm.data.edit_bones:
        h2, t2 = newbone[eb.name]
        eb.head = h2 + V((0, 0, dz))
        eb.tail = t2 + V((0, 0, dz))
    bpy.ops.object.mode_set(mode="OBJECT")
    body.shape = key
    body.fold = "EarTuck" if ears else None
    for r in REGIONS + ["Trunks"]:
        o = body.get(r)
        kb = o.data.shape_keys.key_blocks[key]
        body.rest[r] = [d.co.copy() for d in kb.data]
    body.set_helmet(False)
    return body


BODIES = {
    "human-male": lambda: load_kit("human-male"),
    # the fitted female kit (scripts/bodyfit on feat/human-female-kit, head B), not in Git yet;
    # PITBORN_FEMALE_KIT points elsewhere
    "human-female": lambda: load_kit("human-female", KIT_FILES["human-female"]),
    "elf-test": lambda: make_test_body(load_kit("elf-test")),
}


FEMALE_KIT = os.path.expanduser(os.environ.get(
    "PITBORN_FEMALE_KIT", "~/pitborn-art/bodyfit/human-female-head/kit/meshy-human-female.glb"))
KIT_FILES = {"human-female": FEMALE_KIT}


def available_bodies():
    """Body names whose kit file is present (the source body first)."""
    return [n for n in BODIES if os.path.exists(KIT_FILES.get(n, KIT))]


def check_same_layout(src, dst):
    for r in REGIONS + ["Trunks"]:
        if len(src.rest[r]) != len(dst.rest[r]):
            raise SystemExit(f"{dst.name}: {r} has {len(dst.rest[r])} vertices, the source has {len(src.rest[r])}; "
                             "every body must share the kit's vertex layout (ADR 0129)")


# ---- moving gear between bodies ----
def rigid_transfer(src, dst, piece_obj, bone):
    """Best-fit affine change of the body around the piece's bone, applied to a rigid piece.
    Only vertices that move with that bone alone (weight 0.9 or more) are used.
    Returns (matrix, max residual in metres)."""
    bb = [piece_obj.matrix_world @ V(c) for c in piece_obj.bound_box]
    lo = V([min(p[i] for p in bb) - 0.03 for i in range(3)])
    hi = V([max(p[i] for p in bb) + 0.03 for i in range(3)])
    X, Y = [], []
    for r in REGIONS:
        o = src.get(r)
        gi = o.vertex_groups.get(bone)
        if gi is None:
            continue
        for i, v in enumerate(o.data.vertices):
            p = src.rest[r][i]
            if not all(lo[k] <= p[k] <= hi[k] for k in range(3)):
                continue
            w = {o.vertex_groups[g.group].name: g.weight for g in v.groups}
            tot = sum(w.values()) or 1.0
            if w.get(bone, 0.0) / tot < 0.9 or (r == "Body_Head" and ear_mask(o.data.vertices[i].co) > 0):
                continue
            X.append([*p, 1.0])
            Y.append(list(dst.rest[r][i]))
    X, Y = np.array(X), np.array(Y)
    A, *_ = np.linalg.lstsq(X, Y, rcond=None)
    res = float(np.sqrt(((X @ A - Y) ** 2).sum(1)).max())
    m = M(((A[0, 0], A[1, 0], A[2, 0], A[3, 0]), (A[0, 1], A[1, 1], A[2, 1], A[3, 1]),
           (A[0, 2], A[1, 2], A[2, 2], A[3, 2]), (0, 0, 0, 1)))
    return m, res


def helmet_rest(body, region):
    """Rest positions of a body region as they are with a helmet on (the ear fold applied)."""
    if region == "Body_Head" and body.fold:
        kb = body.get(region).data.shape_keys.key_blocks[body.fold]
        return [d.co.copy() for d in kb.data]
    return body.rest[region]


def _phi(r):
    # the 3D biharmonic kernel, written -r so it is conditionally positive definite with a
    # constant term and the smoothing adds to the diagonal: least bending energy, and it
    # grows only linearly away from the head, so crests and horns far out are carried, not
    # flung. (Rounded kernels such as multiquadrics were tried: with pushing points 5 mm
    # apart they ring and bend the piece far more.)
    return -r


class Spline:
    """3D biharmonic spline: the smoothest field (least bending energy) through the given
    displacements at points X, plus a constant shift. No linear term: the affine change is
    fitted separately, and a linear term would stretch the whole piece to suit a few points.
    `smooth` (metres) lets it miss them very slightly, which keeps it stable."""

    def __init__(self, X, U, smooth=1e-4):
        n = len(X)
        K = _phi(np.linalg.norm(X[:, None] - X[None], axis=2))
        S = np.block([[K + smooth * np.eye(n), np.ones((n, 1))], [np.ones((1, n)), np.zeros((1, 1))]])
        self.Si = np.linalg.inv(S)
        self.X = X
        self.set(U)

    def set(self, U):
        sol = self.Si @ np.vstack([U, np.zeros((1, 3))])
        self.w, self.c = sol[:-1], sol[-1]

    def cardinal(self, Q):
        """How much each point's displacement shows at Q (rows: Q, columns: X)."""
        B = np.hstack([_phi(np.linalg.norm(np.asarray(Q)[:, None] - self.X[None], axis=2)), np.ones((len(Q), 1))])
        return (B @ self.Si)[:, :-1]

    def __call__(self, Q):
        Q = np.asarray(Q, float).reshape(-1, 3)
        out = np.repeat(self.c[None], len(Q), axis=0)
        for i in range(0, len(Q), 2048):
            out[i:i + 2048] += _phi(np.linalg.norm(Q[i:i + 2048, None] - self.X[None], axis=2)) @ self.w
        return out


class HeadWarp:
    """Non-rigid transfer for rigid head pieces (helmets), ADR 0129.

    Every body has the source body's vertex layout, so head vertex i on one body
    is head vertex i on another. The warp is the body's best-fit affine change
    around the attach bone (`rigid_transfer`) plus the smoothest residual field
    (a 3D biharmonic spline, see `Spline`) that does two things and no more:

    - at the two eye centres the piece moves exactly as the eyes moved, so its eye
      and face openings stay over the eyes;
    - wherever skin (head or brows) would come closer to the piece than `target`
      (or than the piece's authored gap there, if that is smaller), or cross it,
      a point under that skin pushes the nearest part of the piece away from it
      (along the skin's normal where it is crossed) by just what it lacks. The
      pushes are solved together, so each moves the piece exactly that far at the
      tight spot, and repeated until no skin is too close.

    Where the new head is smaller than the affine guess the piece is left where the
    affine put it (looser is not a crossing), so the design changes only where it
    has to. Pushing points are head vertices at least `spacing` apart, set `depth`
    under the skin: the kernel has a sharp point at each, and there the piece never
    is, so it only sees the smooth part. Ears are left out on bodies that fold them
    under helmets (a shape key); on bodies without a fold they are skin like any
    other. On the source body nothing moves. The piece stays rigid to its bone in
    game; the warp only makes a per-body variant at build time. `grow` scales the
    affine guess uniformly about the eyes first (`transfer_piece` chooses it). If
    the pushes have not cleared every skin vertex after `rounds`, the warp stops
    and the gate's own checks report it.

    mode "follow" makes every head vertex move the piece as it moved itself (the
    piece keeps its authored gap everywhere, so it copies every difference between
    the heads); kept for comparison: it bends designs far more."""

    def __init__(self, src, dst, piece_obj, bone, target=0.003, spacing=0.005, depth=0.01,
                 smooth=1e-4, margin=0.03, mode="push", rounds=12, grow=1.0):
        self.affine, self.affine_residual = rigid_transfer(src, dst, piece_obj, bone)
        self.A = A = np.array(self.affine)
        if grow != 1.0:   # a uniform scale about the eyes on top of the affine (no distortion)
            em = sum(dst.eyes(), V()) / 2
            Sg = np.eye(4)
            Sg[:3, :3] *= grow
            Sg[:3, 3] = np.array(em) * (1 - grow)
            self.A = A = Sg @ A
        P0, tris = mesh_arrays(piece_obj)
        lo, hi = P0.min(0) - margin, P0.max(0) + margin
        # the skin that must stay clear: head and brows, in rest, as worn under a helmet
        X, Y, N, head = [], [], [], []
        for r in ("Body_Head", "Brows_Natural"):
            so, do = src.get(r), dst.get(r)
            if r in src.rest:
                xs, ys = np.array(src.rest[r]), np.array(helmet_rest(dst, r))
            else:
                xs = np.array([v.co for v in so.data.vertices])
                ys = np.array([v.co for v in do.data.vertices])
            ok = np.all((xs >= lo) & (xs <= hi), axis=1)
            if r == "Body_Head" and dst.fold:
                ok &= np.array([ear_mask(v.co) == 0 for v in so.data.vertices])
            X.append(xs[ok]); Y.append(ys[ok]); head.append(np.full(ok.sum(), r == "Body_Head"))
            N.append(np.array([v.normal for v in so.data.vertices])[ok])
        X, Y, N, head = map(np.concatenate, (X, Y, N, head))
        R = Y - (X @ A[:3, :3].T + A[:3, 3])          # where each skin vertex lands off the affine guess
        self.residual_max = float(np.linalg.norm(R, axis=1).max())
        # pushing points: head vertices one per cube of `spacing`, `depth` under the skin
        hi_ = np.flatnonzero(head)
        key = np.floor(X[hi_] / spacing).astype(np.int64)
        dc = np.linalg.norm(X[hi_] - (key + 0.5) * spacing, axis=1)
        order = np.lexsort((dc, key[:, 2], key[:, 1], key[:, 0]))
        first = np.ones(len(order), bool)
        first[1:] = np.any(key[order][1:] != key[order][:-1], axis=1)
        drv = hi_[np.sort(order[first])]
        owner = np.argmin(np.linalg.norm(X[:, None] - X[drv][None], axis=2), axis=1)   # each skin vertex's nearest
        ex = np.array([np.array(e) for e in src.eyes()])
        ey = np.array([np.array(e) for e in dst.eyes()])
        eu = ey - (ex @ A[:3, :3].T + A[:3, 3])
        if mode == "follow":
            self.field = Spline(np.vstack([ex, X[drv]]), np.vstack([eu, R[drv]]), smooth)
            self.rounds, self.pushes, self.min_gap = 1, len(drv), None
            return
        DX = X[drv] - depth * N[drv]
        # where each skin vertex meets the authored piece on the source body
        sb = BVHTree.FromPolygons([V(c) for c in P0], [list(t) for t in tris])
        near = [sb.find_nearest(V(x), 0.03) for x in X]
        has = np.array([h[0] is not None for h in near])
        Pn = np.array([h[0] if h[0] is not None else (0, 0, 0) for h in near], float)
        D0 = Pn - X
        L0 = np.linalg.norm(D0, axis=1)
        D0 /= np.maximum(L0, 1e-9)[:, None]
        # never ask for more room than the piece gave this skin on the source body
        want = np.where(has, np.minimum(target, L0), target)
        act = []                      # active pushing points (indices into drv)
        U = np.zeros((0, 3))
        self.field = Spline(ex, eu, smooth)
        self.rounds = 0
        while True:
            self.rounds += 1
            W = self(P0)
            wb = BVHTree.FromPolygons([V(c) for c in W], [list(t) for t in tris])
            nr = [wb.find_nearest(V(y), 0.05) for y in Y]
            gap = np.array([h[3] if h[0] is not None else 0.05 for h in nr])
            sig = np.full(len(X), np.inf)
            sig[has] = ((self(Pn[has]) - Y[has]) * D0[has]).sum(1)   # gap along the authored direction (below 0: crossed)
            lack = want - np.minimum(gap, sig)
            self.min_gap = float(np.minimum(gap, sig).min())
            bad = lack > 2e-4
            if not bad.any() or self.rounds > rounds:
                break
            # for each pushing point, its worst skin vertex: the piece point there and the way out
            worst = {}
            for j in np.flatnonzero(bad):
                k = int(owner[j])
                if k not in worst or lack[j] > lack[worst[k]]:
                    worst[k] = j
            ks, hp, ad, need = [], [], [], []
            for k, j in worst.items():
                if sig[j] < gap[j]:   # crossed: the authored meeting point, out along the skin normal
                    sp, a = Pn[j], N[j]
                else:                 # the nearest point of the piece, back in source space, straight away
                    loc, _, fi, _ = nr[j]
                    t3 = tris[fi]
                    b = barycentric_transform(loc, *[V(W[q]) for q in t3], V((1, 0, 0)), V((0, 1, 0)), V((0, 0, 1)))
                    sp = b[0] * P0[t3[0]] + b[1] * P0[t3[1]] + b[2] * P0[t3[2]]
                    a = np.array((loc - V(Y[j])).normalized())
                ks.append(k); hp.append(sp); ad.append(a); need.append(lack[j])
            # the pushing points under the tight spots join, holding the field's current value,
            # so joining moves nothing
            new = [k for k in ks if k not in act]
            if new:
                U = np.vstack([U, self.field(DX[new])])
                act += new
                self.field = Spline(np.vstack([ex, DX[act]]), np.vstack([eu, U]), smooth)
            # solve the pushes together: push_k along a_k so that each tight spot moves out by its lack
            C = self.field.cardinal(np.array(hp))[:, 2:]          # rows: tight spots, columns: active points
            col = [act.index(k) for k in ks]
            Ad = np.array(ad)
            M = C[:, col] * (Ad @ Ad.T)
            push = np.linalg.lstsq(M, np.array(need), rcond=None)[0]
            push = np.clip(push, 0.0, 0.02)
            U[col] += push[:, None] * Ad
            self.field.set(np.vstack([eu, U]))
        self.pushes = len(act)

    def affine_points(self, pts):
        P = np.asarray(pts, float).reshape(-1, 3)
        return P @ self.A[:3, :3].T + self.A[:3, 3]

    def __call__(self, pts):
        P = np.asarray(pts, float).reshape(-1, 3)
        return self.affine_points(P) + self.field(P)

    def apply(self, piece_obj):
        """Warp a piece in place (its transform must already be applied)."""
        me = piece_obj.data
        co = np.zeros(len(me.vertices) * 3)
        me.vertices.foreach_get("co", co)
        me.vertices.foreach_set("co", self(co.reshape(-1, 3)).ravel())
        me.update()


GROWS = (1.0, 1.01, 1.02, 1.03, 1.04, 1.05)
# how far the warp may change a design (see `distortion`), set before the warp was measured;
# the gate's defaults
LIMITS = {"stretch_p99": 0.06, "stretch_max": 0.12, "anisotropy_p99": 0.10, "anisotropy_max": 0.15,
          "bend_p99_deg": 1.5, "bend_max_deg": 4.0}


def transfer_piece(src, dst, piece_obj, slot, method=None, limits=LIMITS):
    """Carry a rigid piece (transform applied, source body's rest space) to `dst`, in place.
    Head pieces take `HeadWarp`; other rigid pieces, or method "affine", take the affine
    change alone. For head pieces the warp is tried with the piece first grown uniformly
    by each of GROWS (about the eyes; a uniform scale keeps the design's proportions) and
    the least growth whose distortion meets `limits` (see `distortion`) is kept: a slightly
    larger helmet needs far smaller pushes. If none meets them, the one closest to them
    is kept and the gate reports the failure. Returns (info dict, function mapping
    source points to dst points)."""
    bone = SLOTS[slot][0]
    if dst is src:
        return {"method": "none (source body)"}, lambda p: np.asarray(p, float).reshape(-1, 3)
    method = method or ("warp" if slot.startswith("head") else "affine")
    me = piece_obj.data
    if method == "warp":
        P0, tris = mesh_arrays(piece_obj)
        best = None
        for g in GROWS:
            w = HeadWarp(src, dst, piece_obj, bone, grow=g)
            d = distortion(w.affine_points(P0), w(P0), tris)
            over = max(d[k] / v for k, v in limits.items()) if limits else 0.0
            if best is None or over < best[0]:
                best = (over, g, w)
            if over <= 1.0:
                break
        over, g, w = best
        w.apply(piece_obj)
        return ({"method": "affine + biharmonic warp", "affine_residual_mm": round(w.affine_residual * 1000, 2),
                 "grow": g, "pushes": w.pushes, "rounds": w.rounds,
                 "warp_min_gap_mm": round(w.min_gap * 1000, 2)}, w)
    m, res = rigid_transfer(src, dst, piece_obj, bone)
    A = np.array(m)
    co = np.zeros(len(me.vertices) * 3)
    me.vertices.foreach_get("co", co)
    f = lambda p: np.asarray(p, float).reshape(-1, 3) @ A[:3, :3].T + A[:3, 3]
    me.vertices.foreach_set("co", f(co).ravel())
    me.update()
    return {"method": "affine", "affine_residual_mm": round(res * 1000, 2)}, f


def mesh_arrays(obj, world=True):
    """Welded vertex positions (n,3) and triangles (m,3) of a mesh; texture seams joined."""
    me = obj.data
    co = np.zeros(len(me.vertices) * 3)
    me.vertices.foreach_get("co", co)
    co = co.reshape(-1, 3)
    if world:
        mw = np.array(obj.matrix_world)
        co = co @ mw[:3, :3].T + mw[:3, 3]
    tris = []
    for p in me.polygons:
        vs = list(p.vertices)
        tris += [(vs[0], vs[i], vs[i + 1]) for i in range(1, len(vs) - 1)]
    return co, np.array(tris, np.int64)


def distortion(p0, p1, tris, min_height=0.0002, min_aspect=0.1):
    """How a piece's shape changed from p0 to p1 (same vertices), with any uniform scale removed.
    stretch: edge length change against the median change; anisotropy: per triangle, how much
    more it stretched one way than the other (s1/s2 - 1); bend: change of the angle between
    neighbouring faces, in degrees (a new crease).
    Percent numbers are fractions here. Slivers (a triangle less than `min_height` tall,
    or less tall than `min_aspect` of its longest edge) are left out: a reduced mesh has
    many, their shape cannot be seen, and a long thin triangle turns the slightest
    curve of the field into a large shear."""
    _, inv = np.unique(np.round(p0, 6), axis=0, return_inverse=True)   # weld seams
    inv = inv.ravel()
    t = inv[tris]
    t = t[(t[:, 0] != t[:, 1]) & (t[:, 1] != t[:, 2]) & (t[:, 0] != t[:, 2])]
    q0 = np.zeros((inv.max() + 1, 3)); q0[inv] = p0
    q1 = np.zeros_like(q0); q1[inv] = p1
    e0a, e0b = q0[t[:, 1]] - q0[t[:, 0]], q0[t[:, 2]] - q0[t[:, 0]]
    e1a, e1b = q1[t[:, 1]] - q1[t[:, 0]], q1[t[:, 2]] - q1[t[:, 0]]
    n0 = np.cross(e0a, e0b)
    a0 = np.linalg.norm(n0, axis=1)
    longest = np.max(np.stack([np.linalg.norm(e0a, axis=1), np.linalg.norm(e0b, axis=1),
                               np.linalg.norm(e0b - e0a, axis=1)]), axis=0)
    height = a0 / np.maximum(longest, 1e-12)
    good = (height > min_height) & (height > min_aspect * longest)   # slivers: no shape to see, and they magnify noise
    t, e0a, e0b, e1a, e1b, n0, a0 = t[good], e0a[good], e0b[good], e1a[good], e1b[good], n0[good], a0[good]
    u = e0a / np.linalg.norm(e0a, axis=1)[:, None]
    nn = n0 / a0[:, None]
    v = np.cross(nn, u)
    B = np.stack([np.stack([(e0a * u).sum(1), (e0a * v).sum(1)], 1), np.stack([(e0b * u).sum(1), (e0b * v).sum(1)], 1)], 2)  # 2x2
    E = np.stack([e1a, e1b], 2)   # 3x2
    J = E @ np.linalg.inv(B)
    s = np.linalg.svd(J, compute_uv=False)
    aniso = s[:, 0] / np.maximum(s[:, 1], 1e-12) - 1
    # edges
    ed = np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), axis=1)
    fe = np.concatenate([np.arange(len(t))] * 3)
    ue, einv = np.unique(ed, axis=0, return_inverse=True)
    einv = einv.ravel()
    l0 = np.linalg.norm(q0[ue[:, 1]] - q0[ue[:, 0]], axis=1)
    l1 = np.linalg.norm(q1[ue[:, 1]] - q1[ue[:, 0]], axis=1)
    ok = l0 > 1e-5
    ratio = l1[ok] / l0[ok]
    stretch = np.abs(ratio / np.median(ratio) - 1)
    # bend: faces sharing an edge (manifold edges only)
    m1 = np.cross(e1a, e1b)
    m1 /= np.maximum(np.linalg.norm(m1, axis=1), 1e-20)[:, None]
    order = np.argsort(einv, kind="stable")
    se = einv[order]
    pair = np.flatnonzero(se[1:] == se[:-1])
    fa, fb = fe[order[pair]], fe[order[pair + 1]]
    ang = lambda A, Bn: np.degrees(np.arccos(np.clip((A * Bn).sum(1), -1, 1)))
    bend = np.abs(ang(m1[fa], m1[fb]) - ang(nn[fa], nn[fb]))
    pct = lambda x, q: float(np.percentile(x, q)) if len(x) else 0.0
    return {"stretch_p99": pct(stretch, 99), "stretch_max": float(stretch.max()),
            "anisotropy_p99": pct(aniso, 99), "anisotropy_max": float(aniso.max()),
            "bend_p99_deg": pct(bend, 99), "bend_max_deg": float(bend.max()) if len(bend) else 0.0,
            "scale": float(np.median(ratio))}



def opening_centre(piece_bvh, eye, h_range=60, v_range=40, step=3):
    """Seen from one eye: the mean direction (degrees left/right, up/down) of the clear
    rays through the piece's openings, and the share of rays that are clear."""
    hs, vs, n = [], [], 0
    for h in range(-h_range, h_range + 1, step):
        for v in range(-v_range, v_range + 1, step):
            d = V((math.sin(math.radians(h)) * math.cos(math.radians(v)), -math.cos(math.radians(h)) * math.cos(math.radians(v)),
                   math.sin(math.radians(v))))
            n += 1
            if piece_bvh.ray_cast(eye + d * 0.004, d, 0.5)[0] is None:
                hs.append(h)
                vs.append(v)
    if not hs:
        return None, None, 0.0
    return sum(hs) / len(hs), sum(vs) / len(vs), len(hs) / n


class SurfaceMap:
    """Carries points that sit on or near the source body onto another body
    (same layout), triangle by triangle. For skinned and body-hugging pieces."""

    def __init__(self, src, dst):
        self.pb, self.pe, self.tris = [], [], []
        for r in REGIONS + ["Trunks"]:
            o = src.get(r)
            base = len(self.pb)
            self.pb += src.rest[r]
            self.pe += dst.rest[r]
            for p in o.data.polygons:
                vs = list(p.vertices)
                for i in range(1, len(vs) - 1):
                    self.tris.append((base + vs[0], base + vs[i], base + vs[i + 1]))
        self.bvh = BVHTree.FromPolygons(self.pb, self.tris)

    def __call__(self, points):
        out = []
        for g in points:
            loc, nor, idx, dist = self.bvh.find_nearest(g)
            near = sorted(self.bvh.find_nearest_range(g, dist + 0.006), key=lambda r: r[3])[:6] or [(loc, nor, idx, dist)]
            acc, ws = V(), 0.0
            for (_, _, ti, d) in near:
                a, b, c = self.tris[ti]
                q = barycentric_transform(g, self.pb[a], self.pb[b], self.pb[c], self.pe[a], self.pe[b], self.pe[c])
                w = 1.0 / (d + 2e-4) ** 2
                acc += w * q
                ws += w
            out.append(acc / ws)
        return out


# ---- rendering on the GPU (CUDA; OptiX does not start in WSL) ----
def use_gpu(scene):
    p = bpy.context.preferences.addons["cycles"].preferences
    p.compute_device_type = "CUDA"
    p.get_devices()
    for d in p.devices:
        d.use = d.type == "CUDA"
    scene.cycles.device = "GPU"


def setup_render(res=(700, 700), samples=32):
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"
    use_gpu(sc)
    sc.cycles.samples = samples
    sc.cycles.use_denoising = True
    sc.render.resolution_x, sc.render.resolution_y = res
    w = bpy.data.worlds.new("w")
    sc.world = w
    w.use_nodes = True
    bg = w.node_tree.nodes["Background"]
    bg.inputs[0].default_value = (0.16, 0.17, 0.19, 1)
    bg.inputs[1].default_value = 0.5

    def light(name, loc, energy, size=3):
        l = bpy.data.lights.new(name, "AREA")
        l.energy, l.size = energy, size
        o = bpy.data.objects.new(name, l)
        o.location = loc
        sc.collection.objects.link(o)
        o.rotation_euler = (V((0, 0, 1.4)) - V(loc)).to_track_quat("-Z", "Y").to_euler()

    light("key", (2.5, -3, 3.2), 900)
    light("fill", (-3, -2, 1.6), 350)
    light("rim", (0, 3.5, 3), 700)
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    sc.collection.objects.link(cam)
    sc.camera = cam

    def shot(path, loc, target, lens):
        cam.location = loc
        cam.data.lens = lens
        cam.rotation_euler = (V(target) - V(loc)).to_track_quat("-Z", "Y").to_euler()
        sc.render.filepath = path
        bpy.ops.render.render(write_still=True)

    return shot
