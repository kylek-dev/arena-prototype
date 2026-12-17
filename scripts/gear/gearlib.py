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
KIT = os.path.join(REPO, "assets/characters/kits/meshy-human-male/meshy-human-male.glb")
REGIONS = ["Body_Head", "Body_Neck", "Body_Chest", "Body_Abdomen", "Body_Shoulders", "Body_UpperArms",
           "Body_Forearms", "Body_Hands", "Body_Knees", "Body_Calves", "Body_Shins", "Body_Feet"]
SHOWN = REGIONS + ["Trunks", "Eyes", "Brows_Natural"]
# slot -> (attach bone, socket, kind, triangle budget); rigid pieces ride a socket, skinned ones follow the body
SLOTS = {
    "head": ("Head", "socket_head", "rigid", 6000),
    "head_legendary": ("Head", "socket_head", "rigid", 12000),
    "shoulder_l": ("clavicle_l", "socket_shoulder_l", "rigid", 8000),
    "shoulder_r": ("clavicle_r", "socket_shoulder_r", "rigid", 8000),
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
        self.fold = None       # shape key that folds the ears under a helmet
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
    "elf-test": lambda: make_test_body(load_kit("elf-test")),
}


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
