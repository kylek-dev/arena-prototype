"""A finished kit body in any frame of any clip, in numpy (ADR 0129).

Reads the kit and the clip libraries the game loads (`assets/animations/*/<kit>.glb`), and gives the skinned
vertices the game would draw: joints by name, the shoulders' helper joints at half of their arm's turn
(arena-client's `shoulders.rs`), and the follower joints a piece of armour brings (`Kit.skinning`).
Needs only numpy, so it runs inside Blender (the gate) and outside it (measurements).

Space: Blender's, Z up, metres, the character facing -Y, as every other gear tool."""
import json
import os
import struct

import numpy as np

REPO = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
KITS = os.path.join(REPO, "assets/characters/kits")
CLIPS = os.path.join(REPO, "assets/animations")
REGIONS = ["Body_Head", "Body_Neck", "Body_Chest", "Body_Abdomen", "Body_Shoulders", "Body_UpperArms",
           "Body_Forearms", "Body_Hands", "Body_Knees", "Body_Calves", "Body_Shins", "Body_Feet", "Trunks"]
KIT_ID = {"human-female": "meshy-human-female", "human-male": "meshy-human-male"}
# glTF (Y up, facing +Z) to Blender (Z up, facing -Y)
G2B = np.array([[1, 0, 0, 0], [0, 0, -1, 0], [0, 1, 0, 0], [0, 0, 0, 1]], float)
B2G = G2B.T
TYPES = {5126: "<f4", 5125: "<u4", 5123: "<u2", 5122: "<i2", 5121: "u1", 5120: "i1"}
WIDTH = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


def read_glb(path):
    data = open(path, "rb").read()
    n = struct.unpack("<I", data[12:16])[0]
    return json.loads(data[20:20 + n]), data[28 + n:]


def accessor(doc, blob, i):
    a = doc["accessors"][i]
    dt, n = np.dtype(TYPES[a["componentType"]]), WIDTH[a["type"]]

    def view(v, offset, count, dt, n):
        bv = doc["bufferViews"][v]
        start = bv.get("byteOffset", 0) + offset
        stride = bv.get("byteStride") or dt.itemsize * n
        raw = np.frombuffer(blob, "u1", stride * (count - 1) + dt.itemsize * n, start)
        rows = np.lib.stride_tricks.as_strided(raw, (count, dt.itemsize * n), (stride, 1))
        return np.ascontiguousarray(rows).view(dt).reshape(count, n)
    if "bufferView" in a:
        out = view(a["bufferView"], a.get("byteOffset", 0), a["count"], dt, n).copy()
    else:
        out = np.zeros((a["count"], n), dt)
    if "sparse" in a:
        s = a["sparse"]
        at = view(s["indices"]["bufferView"], s["indices"].get("byteOffset", 0), s["count"],
                  np.dtype(TYPES[s["indices"]["componentType"]]), 1)[:, 0]
        out[at] = view(s["values"]["bufferView"], s["values"].get("byteOffset", 0), s["count"], dt, n)
    return out / float(np.iinfo(dt).max) if a.get("normalized") else out


def quat_mat(q):
    x, y, z, w = q
    return np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                     [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                     [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])


def quat_mul(a, b):
    ax, ay, az, aw = a
    bx, by, bz, bw = b
    return np.array([aw * bx + ax * bw + ay * bz - az * by, aw * by - ax * bz + ay * bw + az * bx,
                     aw * bz + ax * by - ay * bx + az * bw, aw * bw - ax * bx - ay * by - az * bz])


def slerp(a, b, t):
    d = float(np.dot(a, b))
    if d < 0:
        b, d = -b, -d
    if d > 0.9995:
        q = a + t * (b - a)
        return q / np.linalg.norm(q)
    h = np.arccos(d)
    return (np.sin((1 - t) * h) * a + np.sin(t * h) * b) / np.sin(h)


def swing(rest, now, axis):
    """How far a bone has swung from rest, without its turn about its own length (`axis`, in the bone's space): a
    rotation vector in its parent's space. Plates round a limb follow this: they do not roll with it."""
    turn = quat_mul(now, rest * np.array([-1, -1, -1, 1]))
    a = quat_mat(rest) @ axis
    t = np.array([*(a * np.dot(turn[:3], a)), turn[3]])
    n = np.linalg.norm(t)
    t = t / n if n > 1e-9 else np.array([0, 0, 0, 1.0])
    s = quat_mul(turn, t * np.array([-1, -1, -1, 1]))
    s = -s if s[3] < 0 else s
    h = np.linalg.norm(s[:3])
    return s[:3] * (2 * np.arctan2(h, s[3]) / h) if h > 1e-9 else np.zeros(3)


def shared(v, gains, whole=None):
    """A follower's part of its bone's swing `v`: `gains` of it round each axis (three for turns the positive way, three
    for the other), and from `whole[0]` to `whole[1]`
    degrees of swing more and more of all of it, so that a raised arm takes its plates along."""
    g = np.where(np.asarray(v) >= 0, gains[:3], gains[-3:])
    if whole:
        x = np.clip((np.degrees(np.linalg.norm(v)) - whole[0]) / (whole[1] - whole[0]), 0, 1)
        g = g + (np.maximum(g, 1) - g) * x * x * (3 - 2 * x)
    return v * g


def turned(v):
    """The rotation matrix of a rotation vector."""
    h = np.linalg.norm(v)
    return quat_mat(np.r_[v * (np.sin(h / 2) / h), np.cos(h / 2)]) if h > 1e-9 else np.eye(3)


def tucked(v, t, tuck):
    """Hair (rest vertices in glTF space, triangles) as a lowered hood holds it; `Tuck` in worn_gear.rs is the same."""
    line, d = np.array(tuck["line"], float), -v[:, 2]
    most = np.interp(v[:, 1], line[::-1, 0], line[::-1, 1]) * np.sqrt(np.clip(1 - (v[:, 0] / tuck["wide"]) ** 2, 0, None))
    under = (d >= tuck["from"]) & (v[:, 1] < line[0, 0])
    v = v.copy()
    v[under, 2] = -np.minimum(d, np.maximum(most, tuck["from"]))[under]
    gone = under & (v[:, 1] < line[-1, 0])
    return v, t[~gone[t].any(1)]


def bound(v, bind, name=""):
    """Hair (rest vertices in glTF space) over a band round the head; `Bind` in worn_gear.rs is the same. Hair keeps its shape
    and falls over the band. Only what is too thin to cover it (`thin`: by hairstyle, how much of it goes and how
    thick it is, for each way round) is laid under it, in its own order."""
    thin = next((q for q in bind.get("thin", []) if name.startswith(q[0])), None)
    if thin is None:
        return v
    y0, z0 = bind["middle"]
    low, top, share, thick = (np.array(q, float) for q in (*bind["inner"], *thin[1:]))
    x, z, up = v[:, 0], v[:, 2] - z0, v[:, 1] - y0
    r, at = np.hypot(x, z), (np.arctan2(x, z) + np.pi) / (2 * np.pi) * len(low)
    i = np.floor(at).astype(int)
    f, i, j = at - i, i % len(low), (i + 1) % len(low)
    row = lambda q: q[i] * (1 - f) + q[j] * f
    smooth = lambda q: np.clip(q, 0, 1) ** 2 * (3 - 2 * np.clip(q, 0, 1))
    t, room = np.clip((up + bind["half"]) / (2 * bind["half"]), 0, 1), bind["room"]
    foot = row(low) * (1 - t) + row(top) * t - room
    # nor does it sink into the skull, which is wider under the band
    skin = np.array(bind["skin"], float)
    down = np.clip((-up - bind["half"]) / bind["deep"], 0, 1) * (len(skin) - 1)
    a = np.minimum(down.astype(int), len(skin) - 2)
    foot = np.where(down > 0, np.maximum(foot, (skin[a, i] * (1 - f) + skin[a, j] * f) * (1 - down + a) + (skin[a + 1, i] * (1 - f) + skin[a + 1, j] * f) * (down - a)), foot)
    d, most = r - foot, np.maximum(row(thick), 1e-4)
    part = row(share) * (1 - smooth((np.abs(up) - bind["half"]) / REACH)) * (1 - smooth((d / most - 1.25) / .75))
    # what lies within the band already stays where it is
    k = (d > room) & (part > 0)
    far = (foot + np.maximum(d * (1 - part), room))[k] / r[k]
    v = v.copy()
    v[k, 0], v[k, 2] = x[k] * far, z0 + z[k] * far
    return v


REACH = .030                                         # so far over and under the band thin hair is laid down less and less
LATER = ("_Release", "_Land", "_Fall", "/Jump")
STANDS = 5.0                                         # seconds: a clip this long is a stance somebody stands in


class Kit:
    """One body: its rest shape, its skin and its clips."""

    def __init__(self, name):
        self.name, self.id = name, KIT_ID[name]
        self.doc, self.blob = read_glb(os.path.join(KITS, self.id, self.id + ".glb"))
        self.nodes = self.doc["nodes"]
        self.at = {n["name"]: i for i, n in enumerate(self.nodes) if "name" in n}
        self.above = {c: i for i, n in enumerate(self.nodes) for c in n.get("children", [])}
        skin = self.doc["skins"][0]
        self.joints = [self.nodes[j]["name"] for j in skin["joints"]]
        self.bind = {n: m.reshape(4, 4).T for n, m in zip(self.joints, accessor(self.doc, self.blob,
                                                                              skin["inverseBindMatrices"]))}
        self.rest = {n: self._trs(i) for n, i in self.at.items()}
        self.meshes = {}
        self.clips = {}
        self._library(self.doc, self.blob, "kit")
        for folder in sorted(os.listdir(CLIPS)):
            path = os.path.join(CLIPS, folder, self.id + ".glb")
            if os.path.exists(path):
                self._library(*read_glb(path), folder)

    def _trs(self, i):
        n = self.nodes[i]
        return (np.array(n.get("translation", [0, 0, 0]), float), np.array(n.get("rotation", [0, 0, 0, 1]), float),
                np.array(n.get("scale", [1, 1, 1]), float))

    def _library(self, doc, blob, folder):
        for a in doc.get("animations", []):
            tracks = {}
            for c in a["channels"]:
                s = a["samplers"][c["sampler"]]
                node = doc["nodes"][c["target"]["node"]].get("name")
                assert s.get("interpolation", "LINEAR") in ("LINEAR", "STEP"), s
                if node in self.at:
                    tracks[node, c["target"]["path"]] = (accessor(doc, blob, s["input"])[:, 0].astype(float),
                                                         accessor(doc, blob, s["output"]).astype(float),
                                                         s.get("interpolation") == "STEP")
            length = max(t[0][-1] for t in tracks.values())
            self.clips[f"{folder}/{a['name']}"] = (tracks, length)

    def mesh(self, name):
        """Rest vertices (glTF space), triangles, joints and weights of one node's mesh."""
        if name not in self.meshes:
            V, T, J, W, N = [], [], [], [], []
            base = 0
            for p in self.doc["meshes"][self.nodes[self.at[name]]["mesh"]]["primitives"]:
                get = lambda k: accessor(self.doc, self.blob, p["attributes"][k])
                v = get("POSITION").astype(float)
                V.append(v); J.append(get("JOINTS_0").astype(int)); W.append(get("WEIGHTS_0").astype(float))
                N.append(get("NORMAL").astype(float))
                T.append(accessor(self.doc, self.blob, p["indices"])[:, 0].astype(int).reshape(-1, 3) + base)
                base += len(v)
            w = np.concatenate(W)
            self.meshes[name] = (np.concatenate(V), np.concatenate(T), np.concatenate(J),
                                 w / w.sum(1, keepdims=True), np.concatenate(N))
        return self.meshes[name]

    def local(self, clip=None, time=0.0):
        """Every node's translation, rotation and scale in that moment (rest without a clip)."""
        L = {n: list(v) for n, v in self.rest.items()}
        if clip:
            for (node, path), (t, v, step) in self.clips[clip][0].items():
                if path == "weights":
                    continue
                i = int(np.clip(np.searchsorted(t, time, "right") - 1, 0, len(t) - 1))
                k = min(i + 1, len(t) - 1)
                u = 0.0 if step or k == i else (time - t[i]) / (t[k] - t[i])
                u = min(max(u, 0.0), 1.0)
                slot = {"translation": 0, "rotation": 1, "scale": 2}[path]
                L[node][slot] = slerp(v[i], v[k], u) if slot == 1 else v[i] + u * (v[k] - v[i])
            for s in "lr":
                if f"shoulder_{s}" in L:
                    L[f"shoulder_{s}"][1] = slerp(self.rest[f"shoulder_{s}"][1], L[f"upperarm_{s}"][1], 0.5)
        return L

    def between(self, a, b, x):
        """Two moments of clips (what `local` gives) crossfaded, `x` of the second: what the client draws while one clip
        takes over from another. The shoulder helpers follow the blended arm, as there."""
        L = {n: [p[0] + x * (b[n][0] - p[0]), slerp(p[1], b[n][1], x), p[2] + x * (b[n][2] - p[2])] for n, p in a.items()}
        for s in "lr":
            if f"shoulder_{s}" in L:
                L[f"shoulder_{s}"][1] = slerp(self.rest[f"shoulder_{s}"][1], L[f"upperarm_{s}"][1], 0.5)
        return L

    def turning(self, fps=15):
        """Moments between two clips: every clip that stands, where its shoulders are farthest up and down, halfway
        into the start of every other clip that can follow a stance (a release follows its charge, a fall its jump)."""
        r = self.rest_world()
        lift = lambda L, w: sum((np.linalg.inv(w["spine_03"]) @ w[f"upperarm_{s}"])[:3, 3] @ (np.linalg.inv(r["spine_03"])[:3, 1]) for s in "lr")
        out = []
        for c, (_, length) in self.clips.items():
            if length < STANDS:
                continue
            ts = self.frames(c, fps)
            up = [lift(L, self.world(L)) for L in (self.local(c, t) for t in ts)]
            for t in (ts[int(np.argmax(up))], ts[int(np.argmin(up))]):
                out += [(c, float(t), d) for d in self.clips if d != c and not d.endswith(LATER)]
        return out

    def world(self, L):
        """World matrix (glTF space) of every node."""
        W = {}

        def w(i):
            if i not in W:
                t, r, s = L[self.nodes[i]["name"]] if "name" in self.nodes[i] else self._trs(i)
                m = np.eye(4)
                m[:3, :3], m[:3, 3] = quat_mat(r) * s, t
                W[i] = w(self.above[i]) @ m if i in self.above else m
            return W[i]
        return {n: w(i) for n, i in self.at.items()}

    def rest_world(self):
        if not hasattr(self, "_rest_world"):
            self._rest_world = self.world(self.local())
        return self._rest_world

    def axis(self, bone):
        """A bone's own length in its own space: to its first jointed child."""
        c = next(self.nodes[c] for c in self.nodes[self.at[bone]]["children"] if self.nodes[c].get("name") in self.bind)
        v = np.array(c["translation"], float)
        return v / np.linalg.norm(v)

    def swung(self, L, bone):
        """`swing` of a bone, in the model's axes at rest."""
        up = self.nodes[self.above[self.at[bone]]]["name"]
        r = self.rest_world()[up][:3, :3]
        return r / np.linalg.norm(r, axis=0) @ swing(self.rest[bone][1], L[bone][1], self.axis(bone))

    def pushed(self, L, f):
        """How far the limbs behind a hanging strip push it out from straight down (radians, its own way): the farther of
        them, each by its share of what it swings past `from`. The game lets it fall back slower than the limb does
        (`worn_gear.rs`). `chained`: the second is the first's child, and pushes by both their swings."""
        x = [f["way"] * self.swung(L, b)[0] for b in f["hangs"]]
        if f.get("chained"):
            x[1] += x[0]
        return max(0.0, *(g * (a - o) for a, g, o in zip(x, f["gains"], f["from"])))

    def skinning(self, L, followers=()):
        """Rest-to-now matrix of every joint by name (glTF space). `followers` are the joints a piece brings: each
        {name, bone, pivot, gains, whole} hangs on its bone's parent at `pivot` (rest, model space) and turns by its bone's
        swing times `gains`, one for each of the model's axes and ways (`shared`). One with `hangs` (the limbs behind it)
        in place of `bone` only swings out before them, round the model's x axis (`pushed`)."""
        world, rest = self.world(L), self.rest_world()
        M = {n: world[n] @ b for n, b in self.bind.items()}
        for f in followers:
            if "sway" in f:                                            # a long coat's: necromancer/drape.py steps those
                continue
            if "hangs" in f:
                up = self.nodes[self.above[self.at[f["hangs"][0]]]]["name"]
                p = np.array(f["pivot"], float)
                T = np.eye(4)
                T[:3, :3] = turned(np.array([f["way"] * self.pushed(L, f), 0, 0]))
                T[:3, 3] = p - T[:3, :3] @ p
                M[f["name"]] = world[up] @ np.linalg.inv(rest[up]) @ T
                continue
            up = self.nodes[self.above[self.at[f["bone"]]]]["name"]
            p = np.array(f["pivot"], float)
            T = np.eye(4)
            T[:3, :3] = turned(shared(self.swung(L, f["bone"]), f["gains"], f.get("whole")))
            T[:3, 3] = p - T[:3, :3] @ p
            M[f["name"]] = world[up] @ np.linalg.inv(rest[up]) @ T
        return M

    def posed(self, name, M, tuck=None):
        """A mesh's vertices now, in Blender's space, and its triangles; hair with `tuck` as a hood holds it."""
        v, t, j, w, _ = self.mesh(name)
        if tuck:
            if tuck.get("line"):
                v, t = tucked(v, t, tuck)
            if tuck.get("bind"):
                v = bound(v, tuck["bind"], name)
        A = np.stack([M[n] for n in self.joints])[:, :3]
        h = np.c_[v, np.ones(len(v))]
        p = np.einsum("vk,vkij,vj->vi", w, A[j], h)
        return p @ G2B[:3, :3].T, t

    def body(self, M, regions=REGIONS):
        V, T, R, base = [], [], [], 0
        for r in regions:
            v, t = self.posed(r, M)
            V.append(v); T.append(t + base); R += [r] * len(t)
            base += len(v)
        return np.concatenate(V), np.concatenate(T), R

    def frames(self, clip, fps=30, least=2):
        length = self.clips[clip][1]
        return np.linspace(0, length, max(int(round(length * fps)) + 1, least))
