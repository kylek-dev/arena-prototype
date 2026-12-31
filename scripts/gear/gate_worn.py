"""The gate for pieces that ride the body by joints: shoulder guards, and later what is skinned (ADR 0129, 0208).

gate.py hands over to `main` for a shoulder and to `whole_set` for a folder with a set. It reads the very files the game wears (scripts/gear/export.py), one a
body, and moves body and piece as the game does (`kitpose.py`: every clip library, the shoulders' helper joints, the
piece's followers). Crossings are counted as pairs of triangles, and as how far skin stands past the piece."""
import collections, json, math, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

import kitpose
from kitpose import G2B, KIT_ID, Kit, accessor, read_glb

PREFIX = "gear:"
FINGERS = "thumb", "index", "middle", "ring", "pinky"
OFF_FINGER = .0045        # how far nearly all of a glove's finger may stand off the finger in it


class Worn:
    """A piece as exported: its meshes as one, its skin, followers and what it hides."""

    def __init__(self, path):
        doc, blob = read_glb(path)
        V, N, U, J, W, T, self.when, base = [], [], [], [], [], [], [], 0
        for m in doc["meshes"]:
            p = m["primitives"][0]
            get = lambda k: accessor(doc, blob, p["attributes"][k])
            V.append(get("POSITION").astype(float)); N.append(get("NORMAL").astype(float)); U.append(get("TEXCOORD_0").astype(float))
            J.append(get("JOINTS_0").astype(int)); W.append(get("WEIGHTS_0").astype(float))
            T.append(accessor(doc, blob, p["indices"])[:, 0].astype(int).reshape(-1, 3) + base)
            self.when += [m["name"].partition(" ")[2]] * len(T[-1])         # "", "unless:<slot>" or "when:<slot>", a triangle each
            base += len(V[-1])
        self.v, self.n, self.uv, self.j, self.w, self.t = map(np.concatenate, (V, N, U, J, W, T))
        self.when = np.array(self.when)
        self.w /= self.w.sum(1, keepdims=True)
        skin = doc["skins"][0]
        self.names, self.followers = [], []
        self.drape = next((n["extras"]["drape"]["points"] for n in doc["nodes"] if "drape" in (n.get("extras") or {})), None)     # a long coat's net
        self.bind = accessor(doc, blob, skin["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)
        for j, b in zip(skin["joints"], self.bind):
            n = doc["nodes"][j]
            name = n["name"].removeprefix(PREFIX)
            self.names.append(name)
            told = n.get("extras") or {}
            if f := told.get("follow"):
                self.followers.append(dict(name=name, bone=f["bone"], pivot=(-b[:3, 3]).tolist(), gains=f["gains"], whole=f.get("whole")))
            if h := told.get("hang"):
                x = h["bones"]
                self.followers.append(dict(name=name, hangs=[q["bone"] for q in x], pivot=(-b[:3, 3]).tolist(), way=h["way"],
                                           gains=[q["gain"] for q in x], **{"from": [q["past"] for q in x]}))
        self.hides = next((n["extras"]["hides"] for n in doc["nodes"] if "hides" in (n.get("extras") or {})), [])
        with open(os.path.join(os.path.dirname(path), doc["images"][0]["uri"]), "rb") as f:
            self.color = f.read()
        # the loose parts, seams welded: which joint each rides whole, if one
        _, self.weld = np.unique(np.round(self.v / 1e-6).astype(np.int64), axis=0, return_inverse=True)
        self.weld = self.weld.reshape(-1)
        of = np.arange(self.weld.max() + 1)
        tw = self.weld[self.t]
        while True:
            low = np.minimum.reduce([of[tw[:, i]] for i in range(3)])
            new = of.copy()
            for i in range(3):
                np.minimum.at(new, tw[:, i], low)
            if (new == of).all():
                break
            of = new
        self.part = of[self.weld]

    def shown(self, slots):
        """Its triangles that are seen when exactly these slots are."""
        way = {w: (w[7:] not in slots if w.startswith("unless:") else w[5:] in slots) if w else True for w in set(self.when)}
        return self.t[[way[w] for w in self.when]]

    def at(self, M):
        A = np.stack([M[n] for n in self.names])[:, :3]
        return np.einsum("vk,vkij,vj->vi", self.w, A[self.j], np.c_[self.v, np.ones(len(self.v))]) @ G2B[:3, :3].T


def image_size(jpeg):
    i = 2
    while i < len(jpeg):
        kind, n = jpeg[i + 1], int.from_bytes(jpeg[i + 2:i + 4], "big")
        if 0xC0 <= kind <= 0xC3:
            return int.from_bytes(jpeg[i + 7:i + 9], "big"), int.from_bytes(jpeg[i + 5:i + 7], "big")
        i += 2 + n


def drape():
    """The long coat's net (necromancer/drape.py), for the sets that have one."""
    if (home := os.path.join(os.path.dirname(os.path.abspath(__file__)), "necromancer")) not in sys.path:
        sys.path.append(home)
    import drape
    return drape


tree = lambda v, t: BVHTree.FromPolygons(v.tolist(), t.tolist())


def sunk(pv, tris, body):
    """How deep (m) the crossing triangles of the piece lie in the body: at their corners, sides and middles."""
    q = pv[tris]
    pts = np.concatenate([q[:, 0], q[:, 1], q[:, 2], (q[:, 0] + q[:, 1]) / 2, (q[:, 1] + q[:, 2]) / 2, (q[:, 2] + q[:, 0]) / 2, q.mean(1)])
    out = 0
    for p in np.unique(np.round(pts, 5), axis=0):
        c, n, _, d = body.find_nearest(p.tolist())
        if (p - np.array(c)) @ np.array(n) < 0:
            out = max(out, d)
    return out


def surface(check, name, g, a, r, opened=None):
    """What holds of a piece's file alone: closed, sharp enough, no faces that flicker."""
    edges = collections.Counter()
    for i, k in ((0, 1), (1, 2), (2, 0)):
        e = np.sort(g.weld[g.t[:, [i, k]]], axis=1)
        edges.update(map(tuple, e.tolist()))
    bad = sum(1 for n in edges.values() if n % 2)
    known = opened or {"edges": 0}                      # reviewed.json `opened`: hidden faces a script took away on purpose
    check(f"{name}: closed surface", bad <= known["edges"], f"{bad} open edges in {len(np.unique(g.part))} loose parts" + (f", up to {known['edges']} reviewed: {known['why']}" if opened else ""))
    # texels
    size = image_size(g.color)
    e1, e2 = g.v[g.t[:, 1]] - g.v[g.t[:, 0]], g.v[g.t[:, 2]] - g.v[g.t[:, 0]]
    area = np.linalg.norm(np.cross(e1, e2), axis=1) / 2 * 1e4
    u1, u2 = g.uv[g.t[:, 1]] - g.uv[g.t[:, 0]], g.uv[g.t[:, 2]] - g.uv[g.t[:, 0]]
    dens = np.sqrt(np.abs(u1[:, 0] * u2[:, 1] - u1[:, 1] * u2[:, 0]) / 2 * size[0] * size[1] / np.maximum(area, 1e-9))
    o = np.argsort(dens)
    half = dens[o][np.searchsorted(np.cumsum(area[o]), area.sum() / 2)]
    med = np.median(dens)
    check(f"{name}: texel density", med >= a.min_texel, f"median {med:.1f} px/cm over the faces, {half:.1f} over their area (hidden insides are painted coarser), with a {size[0]}x{size[1]} color map (need {a.min_texel})")
    # faces that flicker: two loose parts facing the same way, within FLUSH of each other over a face, both seen from outside
    v = [Vector(p) for p in g.v @ G2B[:3, :3].T]
    count, worst = 0, []
    for slots in (SET, [x for x in SET if x != "chest"]):    # the two sets of straps are never seen together
        t = g.shown(slots)
        b = BVHTree.FromPolygons(v, t.tolist())
        fn = [(v[q] - v[p]).cross(v[r_] - v[p]).normalized() for p, q, r_ in t.tolist()]
        for i, (p, q, r_) in enumerate(t.tolist()):
            mid = (v[p] + v[q] + v[r_]) / 3
            near = collections.Counter()
            for x in (mid, *(mid.lerp(v[k], .6) for k in (p, q, r_))):
                for j in {j for at, _, j, _ in b.find_nearest_range(x, FLUSH) if fn[i].dot(fn[j]) > .999 and g.part[t[j][0]] != g.part[p]}:
                    near[g.part[t[j][0]]] += 1
            if near and max(near.values()) >= 3 and b.ray_cast(mid + fn[i] * 2 * FLUSH, fn[i], .3)[0] is None:
                count += 1
                worst.append(np.round(mid, 3).tolist())
    check(f"{name}: no flush overlapping faces", count == 0, f"{count} faces {worst[:3]}" if count else "none")


SET = ["head", "shoulders", "chest", "shirt", "wrists", "hands", "waist", "legs", "feet"]
STEP, DEEP = .0010, .0060                            # what stands past a layer by less is not seen; the most a set may show
UNDER = .040                                         # what lies this near below a layer's outer face is covered by it
REACH = .040                                         # how far past a layer it is still looked for
RIM = .010                                           # cloth may go over a layer's edge: a cut counts from this far inside it
NEAR = .030                                          # what stands out this near a cut belongs to it
_t = np.arange(16) + .5                              # directions over a half sphere: the ways somebody can look at a point
_z, _a = 1 - .85 * _t / 16, 2.39996 * _t
LOOKS = np.c_[np.sqrt(1 - _z ** 2) * np.cos(_a), np.sqrt(1 - _z ** 2) * np.sin(_a), _z]
FLUSH = .0002                                        # two faces nearer than this, both seen, flicker
PLACE = .040                                         # what shows through within this of a place at rest belongs to it


def places(found, reviewed):
    """What shows through, gathered by place: the deepest first, with all within PLACE of it at rest between the same two
    layers. A place is let past DEEP only by an exception somebody has looked at: the same two layers, within PLACE of its
    point, no deeper than it says. A new place, or an old one gone deeper, has none."""
    out = []
    for pair, marks in found.items():
        left = sorted(marks.values(), key=lambda o: -o["deepest_mm"])
        while left:
            o = left[0]
            near = [math.dist(q["where"], o["where"]) < PLACE for q in left]
            clips = sorted({c for q, n in zip(left, near) if n for c in q["clips"]})
            left = [q for q, n in zip(left, near) if not n]
            why = [e["why"] for e in reviewed if e["what"] == pair and math.dist(e["where"], o["where"]) < PLACE and o["deepest_mm"] <= e["mm"]]
            out.append({"what": pair, **o, "clips": clips, **({"reviewed": why[0]} if why else {})})
    return sorted(out, key=lambda o: -o["deepest_mm"])


def fingers(check, body, kit, g):
    """Every finger of a closed glove lies on its own finger of the body at rest: a glove carried over from another body
    by the nearest skin mixes neighbors, which no crossing shows. A glove is closed when it hides the hands."""
    M = kit.skinning(kit.local(), g.followers)
    v, skin, t = g.at(M), kit.posed("Body_Hands", M)[0], kit.mesh("Body_Hands")[1]
    j, w = kit.mesh("Body_Hands")[2:4]
    rides = lambda names, j, w: np.array(names)[j[np.arange(len(j)), w.argmax(1)]]
    ours, own, far = rides(g.names, g.j, g.w), rides(kit.joints, j, w), {}
    for finger in FINGERS:
        for s in "lr":
            joints = [f"{finger}_02_{s}", f"{finger}_03_{s}"]
            points, on = v[np.isin(ours, joints)], np.isin(own, joints)
            bare = tree(skin, t[on[t].all(1)])
            far[f"{finger}_{s}"] = float(np.quantile([bare.find_nearest(p.tolist())[3] for p in points], .95)) if len(points) else math.inf
    bad = {n: round(d * 1000, 1) for n, d in far.items() if d > OFF_FINGER}
    check(f"{body} hands: each finger on its own", not bad, f"at most {max(far.values()) * 1000:.1f} mm off, allowed {OFF_FINGER * 1000:.1f}" + (f": {bad}" if bad else ""))


def whole_set(a, budget):
    """A whole set on each body: every file by itself, then, over every clip, what comes out through a layer that covers
    it at rest: the body's skin, or a piece through the piece over it."""
    checks, report = [], dict(piece=a.piece, slot="set", budget=budget, bodies={})

    def check(name, ok, detail):
        checks.append({"check": name, "pass": bool(ok), "detail": detail})
        print("  ok  " if ok else "  FAIL", name, "-", detail, flush=True)
    home = os.path.join(os.path.dirname(os.path.abspath(__file__)), os.path.basename(os.path.dirname(a.piece.rstrip("/"))), "reviewed.json")
    reviewed = json.load(open(home)) if os.path.exists(home) else {}
    skip = reviewed.get("never_played", {})          # clips this class has no ability for; --clips still runs them
    for c, why in skip.items():
        print(f"        not run: {c}* - {why}", flush=True)
    for body in a.bodies.split(","):
        kit = Kit(body)
        worn = {s: Worn(os.path.join(a.piece.replace("{kit}", KIT_ID[body]), s + ".glb")) for s in SET}
        r = report["bodies"][body] = {}
        for s, g in worn.items():
            surface(check, f"{body} {s}", g, a, r.setdefault(s, {}), reviewed.get("opened", {}).get(s))
        if "Body_Hands" in worn["hands"].hides:
            fingers(check, body, kit, worn["hands"])
        drawn = sum(len(g.shown(SET)) for g in worn.values())
        check(f"{body}: triangles", drawn <= budget, f"{drawn} seen of {sum(len(g.t) for g in worn.values())}, budget {budget}")
        hides = {h.partition(" with:")[0] for g in worn.values() for h in g.hides}     # every slot is seen here
        skin = [n for n in kitpose.REGIONS if n not in hides]
        follow = [f for g in worn.values() for f in g.followers]

        nets = [g.drape for g in worn.values() if g.drape]

        def moved(L, clip=None, time=0.):
            """The joints now, those of a long coat's net too: it lives through the clip, or falls to rest in a moment between two."""
            M = kit.skinning(L, follow)
            for points in nets:
                M.update(drape().at(kit, points, L, clip, time))
            return M

        def pose(M):
            """Every layer's vertices now, the skin first."""
            return {**{n: kit.posed(n, M)[0] for n in skin}, **{s: g.at(M) for s, g in worn.items()}}
        faces = {**{n: kit.mesh(n)[1] for n in skin}, **{s: g.shown(SET) for s, g in worn.items()}}
        rest = pose(moved(kit.local()))
        trees = {s: tree(rest[s], faces[s]) for s in SET}
        links = {}                                   # (below, over, which loose part of it): the vertices below
        for n in rest:
            t = faces[n]
            p = rest[n]
            vn = vertex_normals(p, t)
            for i in np.unique(t):
                for s in SET:
                    if s == n and s != "shoulders":  # plates lie over each other in one file, each on its own joint
                        continue
                    f = cover(trees[s], p[i], vn[i])
                    if f is None:
                        continue
                    q = int(worn[s].part[faces[s][f][0]])
                    if s == n and q == worn[s].part[i]:
                        continue
                    links.setdefault((n, s, q), []).append(i)
                    links.setdefault(("face", s, q), set()).add(tuple(faces[s][f].tolist()))
        where = {k: np.unique(x).astype(int) for k, x in links.items() if k[0] != "face"}
        covered = collections.Counter()
        for (n, s, _), x in where.items():
            covered[f"{n} by {s}"] += len(x)
        print("        covered at rest:", dict(covered), flush=True)
        own = {(s, q): outside(rest[s], faces[s][worn[s].part[faces[s][:, 0]] == q], links["face", s, q]) for _, s, q in where}
        # what may cut a cover: in its own file, only the parts that lie under it
        under = {(n, s, q): faces[n] if n != s else faces[n][np.isin(worn[n].part[faces[n][:, 0]], worn[n].part[i])] for (n, s, q), i in where.items()}
        tested, found = 0, {}
        only = [c for c in kit.clips if (c.split("/")[1] in a.clips.split(",") if a.clips else not c.startswith(tuple(skip)))]
        moments = [(c, round(float(t), 2), lambda c=c, t=t: kit.local(c, t)) for c in only for t in kit.frames(c, a.fps)]
        blends = [(f"{c} into {d}", round(t, 2), lambda c=c, t=t, d=d: kit.between(kit.local(c, t), kit.local(d, 0.), .5))
                  for c, t, d in kit.turning() if c in only and not d.startswith(tuple(skip))]
        for c, at, moment in moments + blends:
            now = pose(moved(moment(), *((c, at) if c in kit.clips else ())))
            tested += 1
            cache, normals = {}, {}
            for (n, s, q), i in where.items():
                if n not in normals:
                    normals[n] = vertex_normals(now[n], faces[n])
                outer, rim = own[s, q]
                if (s, q) not in cache:
                    cache[s, q] = tree(now[s], outer)
                over, past = cache[s, q], []
                for k_ in i:
                    # past the outer face of what covered it at rest, wherever along that layer it has got to since: the
                    # nearest of the layer is that face itself, straight below the point, and not its edge
                    p, up = now[n][k_], normals[n][k_]
                    h, fn, f, d = over.find_nearest(p.tolist(), REACH)
                    if h is not None and d >= STEP and up @ np.array(fn) >= .3 and (p - np.array(h)) @ np.array(fn) >= .8 * d:
                        past.append((k_, d, p, np.array(h), np.array(fn), outer[f]))
                past = above(past, now[s], rest[s], rim)
                if not past:
                    continue
                # it went over the edge, unless the two cut each other well inside it, where somebody can see that
                below, one = under[n, s, q], ("one", n, q if n == s else None)
                if one not in cache:
                    cache[one] = tree(now[n], below)
                pairs = np.array(cache[one].overlap(over), int).reshape(-1, 2)
                at_, home, fn = cuts(now[n], below[pairs[:, 0]], now[s], outer[pairs[:, 1]], rest[s])
                inside = rim.far(home) if len(home) else np.zeros(0)
                keep = inside > RIM
                if not keep.any():
                    continue
                if "all" not in cache:
                    V, T, base = [], [], 0
                    for z in now:
                        V.append(now[z]); T.append(faces[z] + base); base += len(now[z])
                    cache["all"] = tree(np.concatenate(V), np.concatenate(T))
                # one look for each cubic centimeter of the cut, at its innermost point there
                looks = {}
                for x in np.flatnonzero(keep)[np.argsort(-inside[keep])]:
                    looks.setdefault(tuple((at_[x] // .01).astype(int)), x)
                open_ = [x for x in looks.values() if seen_from(cache["all"], at_[x], fn[x])]
                if not open_:
                    continue
                for k_, d, p, h, fn, _ in past:
                    near = np.linalg.norm(at_[open_] - h, axis=1)
                    if near.min() > NEAR:
                        continue
                    o = found.setdefault(f"{n} through {s}", {}).setdefault(int(k_), dict(deepest_mm=0, inside_mm=0, clips=set()))
                    o["clips"].add(c)
                    o["inside_mm"] = max(o["inside_mm"], round(min(float(inside[open_][near <= NEAR].max()), .1) * 1000, 1))
                    if d * 1000 > o["deepest_mm"]:
                        o.update(deepest_mm=round(d * 1000, 1), clip=c, at=at, where=np.round(rest[n][k_], 3).tolist(),
                                 then=np.round(p, 3).tolist(), out=np.round(fn, 2).tolist())
        r["through"] = seen = places({k: {i: o for i, o in m.items() if o["deepest_mm"]} for k, m in found.items()}, reviewed.get(body, []))
        deep = [o for o in seen if o["deepest_mm"] > DEEP * 1000]
        new = [o for o in deep if "reviewed" not in o]
        check(f"{body}: nothing shows through over the clips", not new,
              f"{tested} moments of {len(only)} clips, {len(blends)} of them between two; {len(seen)} places, {len(deep)} deeper than {DEEP * 1000:.0f} mm, "
              f"{len(deep) - len(new)} of them reviewed exceptions")
        for o in deep:
            print("       ", "reviewed" if "reviewed" in o else "NEW     ", o["what"], {x: o[x] for x in ("deepest_mm", "inside_mm", "where", "clip", "at")}, len(o["clips"]), "clips", flush=True)
    finish(a, report, checks)


class Points:
    """How far many points are from the nearest of a few (Blender's Python has no scipy)."""

    def __init__(self, p):
        self.p = p

    def far(self, x):
        d = np.concatenate([((x[i:i + 512, None] - self.p[None]) ** 2).sum(-1).min(1) for i in range(0, len(x), 512)])
        return np.sqrt(d)


def outside(v, t, hit):
    """The outer face of one loose part, spread from the faces that cover something until it turns
    away from them, at a sharp edge or round a hem: its
    triangles, and its rim's points."""
    fn = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
    fn /= np.maximum(np.linalg.norm(fn, axis=1), 1e-12)[:, None]
    key = [[tuple(x) for x in np.round(v[f], 5).tolist()] for f in t]
    edges = collections.defaultdict(list)
    for i, k in enumerate(key):
        for a, b in ((0, 1), (1, 2), (2, 0)):
            edges[frozenset((k[a], k[b]))].append(i)
    todo = [i for i, f in enumerate(t.tolist()) if tuple(f) in hit]
    got = {i: i for i in todo}                       # which covering face each came from
    while todo:
        i = todo.pop()
        for a, b in ((0, 1), (1, 2), (2, 0)):
            for j in edges[frozenset((key[i][a], key[i][b]))]:
                if j not in got and fn[got[i]] @ fn[j] > .5:
                    got[j] = got[i]; todo.append(j)
    ends = [np.array(p) for e, fs in edges.items() if len(e) == 2 and sum(f in got for f in fs) == 1 for p in (lambda a, b: (a, b, tuple((np.array(a) + b) / 2)))(*e)]
    rim = Points(np.array(ends) if ends else np.full((1, 3), 9.))
    return t[sorted(got)], rim


def cuts(v, a, w, b, home):
    """Where the triangles `a` (of v) and `b` (of w), pair by pair, cut each other: the points now, the same points of `b`
    at rest (`home`), and the way `b` faces."""
    out = [[], [], []]
    if not len(a):
        return (np.zeros((0, 3)),) * 3
    B = w[b]
    n = np.cross(B[:, 1] - B[:, 0], B[:, 2] - B[:, 0])
    n /= np.maximum(np.linalg.norm(n, axis=1), 1e-12)[:, None]

    def meet(p, q, T):
        """The segments p-q through the triangles T: which, how far along, and where in T."""
        e1, e2, d = T[:, 1] - T[:, 0], T[:, 2] - T[:, 0], q - p
        h = np.cross(d, e2)
        det = (e1 * h).sum(1)
        ok = np.abs(det) > 1e-16
        det = np.where(ok, det, 1)
        s = p - T[:, 0]
        u = (s * h).sum(1) / det
        c = np.cross(s, e1)
        y, t = (d * c).sum(1) / det, (e2 * c).sum(1) / det
        return ok & (u >= 0) & (y >= 0) & (u + y <= 1) & (t >= 0) & (t <= 1), t, u, y
    for i, j in ((0, 1), (1, 2), (2, 0)):
        ok, t, u, y = meet(v[a[:, i]], v[a[:, j]], B)
        m = np.stack([1 - u - y, u, y], 1)[ok]
        out[0].append((B[ok] * m[..., None]).sum(1)); out[1].append((home[b[ok]] * m[..., None]).sum(1)); out[2].append(n[ok])
        ok, t, _, _ = meet(B[:, i], B[:, j], v[a])
        t = t[ok][:, None]
        out[0].append(B[ok, i] * (1 - t) + B[ok, j] * t); out[1].append(home[b[ok, i]] * (1 - t) + home[b[ok, j]] * t); out[2].append(n[ok])
    return tuple(np.concatenate(x) for x in out)


def above(past, now, rest, rim):
    """Of the points that stand out, those with the layer still under them: their foot on it lies inside its edge."""
    if not past:
        return past
    c = np.array([x[5] for x in past])
    a, b, e = (now[c[:, i]] for i in range(3))
    h = np.array([x[3] for x in past])
    n = np.cross(b - a, e - a)
    area = np.maximum((n * n).sum(1), 1e-20)
    u, w = (np.cross(e - b, h - b) * n).sum(1) / area, (np.cross(a - e, h - e) * n).sum(1) / area
    home = rest[c[:, 0]] * u[:, None] + rest[c[:, 1]] * w[:, None] + rest[c[:, 2]] * (1 - u - w)[:, None]
    return [x for x, far in zip(past, rim.far(home)) if far > RIM]


def seen_from(everything, p, up):
    """Can somebody look at this point from outside, and not only up an armpit: from a third of all sides?"""
    x = np.cross(up, [0, 0, 1.] if abs(up[2]) < .9 else [1., 0, 0])
    x /= np.linalg.norm(x)
    ways = LOOKS @ np.stack([x, np.cross(up, x), up])
    return sum(everything.ray_cast((p + up * .0006).tolist(), w.tolist(), 1.)[0] is None for w in ways) >= 5


def cover(over, p, up):
    """The outer face over a point, or None. A plate is solid: its inner wall comes first and is passed."""
    at, left = p + up * 1e-5, UNDER
    while left > 0:
        h, fn, f, d = over.ray_cast(at.tolist(), up.tolist(), left)
        if h is None:
            return None
        if up @ np.array(fn) > 0:
            return f
        at, left = np.array(h) + up * 1e-5, left - d - 1e-5
    return None


def vertex_normals(p, t):
    fn = np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]])
    vn = np.zeros_like(p)
    for i in range(3):
        np.add.at(vn, t[:, i], fn)
    return vn / np.maximum(np.linalg.norm(vn, axis=1), 1e-12)[:, None]


def finish(a, report, checks):
    report["checks"], report["pass"] = checks, all(c["pass"] for c in checks)
    json.dump(report, open(os.path.join(a.out, "report.json"), "w"), indent=1)
    print("GATE", "PASS" if report["pass"] else "FAIL")
    sys.stdout.flush()
    os._exit(0 if report["pass"] else 1)


def main(a, budget):
    check_list, report = [], {"piece": a.piece, "slot": a.slot, "budget": budget, "bodies": {}}

    def check(name, ok, detail):
        check_list.append({"check": name, "pass": bool(ok), "detail": detail})
        print("  ok  " if ok else "  FAIL", name, "-", detail, flush=True)
    for name in a.bodies.split(","):
        kit = Kit(name)
        path = a.piece.replace("{kit}", KIT_ID[name])
        g = Worn(path)
        r = report["bodies"][name] = {"file": path}
        check(f"{name}: triangles", len(g.t) <= budget, f"{len(g.t)} of {budget}")
        surface(check, name, g, a, r)
        # rest, then every clip
        solo = {n: (g.w * (g.j == i)).sum(1) > .999 for i, n in enumerate(g.names)}
        plates = [f["name"] for f in g.followers]
        # what to call a place on the piece: the plate it is, the leather bent between plates, or what lies on the body
        kind_of = np.full(len(g.v), "strap", object)
        rides = sum((g.w * (g.j == g.names.index(n))).sum(1) for n in plates) if plates else np.zeros(len(g.v))
        for q in np.unique(g.part):
            of = g.part == q
            if (rides[of] > .999).all():
                kind_of[of] = next((n for n in plates if solo[n][of].all()), "leather")
        kinds = {n: g.t[solo[n][g.t].all(1)] for n in plates}

        def look(M):
            v, t, region = kit.body(M)
            pv = g.at(M)
            pt = tree(pv, g.t)
            bt = tree(v, t)
            pairs = pt.overlap(bt)
            hit = np.unique([i for i, _ in pairs]).astype(int)
            depth = sunk(pv, g.t[hit], bt) if pairs else 0
            hv, ht = kit.posed("Body_Head", M)
            hb = tree(hv, ht)
            gap = min(hb.find_nearest(p.tolist())[3] for p in pv[solo[plates[0]]][::2])
            own = {}
            for i, x in enumerate(plates):
                for y in plates[i + 1:]:
                    if len(kinds[x]) and len(kinds[y]):
                        own[x, y] = len(tree(pv, kinds[x]).overlap(tree(pv, kinds[y])))
            where = collections.Counter(f"{kind_of[g.t[i, 0]]} in {region[b].removeprefix('Body_')}" for i, b in pairs)
            return pairs, depth, where, gap, own, pv
        pairs, depth, where, gap, own0, _ = look(kit.skinning(kit.local(), g.followers))
        r["rest"] = {"pairs": len(pairs), "regions": dict(where), "head_gap_mm": round(gap * 1000, 1)}
        check(f"{name}: nothing crosses at rest", not pairs, f"{len(pairs)} crossing pairs {dict(where) or ''}")
        clips, tested, near = {}, 0, (9, None, None)
        self_hit = {}
        for c in kit.clips:
            if a.clips and c.split("/")[1] not in a.clips.split(","):
                continue
            for s in kit.frames(c, a.fps):
                pairs, depth, where, gap, own, _ = look(kit.skinning(kit.local(c, s), g.followers))
                tested += 1
                if gap < near[0]:
                    near = (gap, c, round(float(s), 2))
                for k, n in own.items():
                    if n > own0[k] and n - own0[k] > self_hit.get(c, (0,))[0]:
                        self_hit[c] = (n - own0[k], " and ".join(k), round(float(s), 2))
                if pairs:
                    o = clips.setdefault(c, dict(frames=0, deepest_mm=0, pairs=0))
                    o["frames"] += 1
                    for k, n in where.items():
                        o.setdefault("all", {})[k] = max(n, o.get("all", {}).get(k, 0))
                    if (depth, len(pairs)) >= (o["deepest_mm"] / 1000, o["pairs"]):
                        o.update(deepest_mm=round(depth * 1000, 1), pairs=len(pairs), at=round(float(s), 2), regions=dict(where))
        r.update(frames=tested, clips=clips, plates_cross=self_hit, nearest_head=dict(mm=round(near[0] * 1000, 1), clip=near[1], at=near[2]))
        bad = sum(o["frames"] for o in clips.values())
        top = max(clips.items(), key=lambda i: i[1]["deepest_mm"], default=None)
        check(f"{name}: nothing crosses in any clip", not clips,
              f"{tested} frames of {len(kit.clips)} clips; {bad} with a crossing" + (f", deepest {top[1]['deepest_mm']} mm in {top[0]} at {top[1]['at']} s {top[1]['regions']}" if top else ""))
        check(f"{name}: clear of the head and jaw", near[0] >= .004, f"nearest {near[0] * 1000:.1f} mm in {near[1]} at {near[2]} s (need 4)")
        for c, o in sorted(clips.items(), key=lambda i: -i[1]["deepest_mm"]):
            print("       ", c, o, flush=True)
        for c, o in self_hit.items():
            print("        plates:", c, o)
        # hairstyles: told, not judged
        r["hair"] = {}
        for h in [] if a.no_hair else sorted(n for n in kit.at if n.startswith(("Hair_", "Beard_")) and "mesh" in kit.nodes[kit.at[n]] and not n.endswith("_Scalp")):
            worst, count, frames, rest = (0, None, None), 0, 0, None
            for c, s in [(None, 0.)] + [(c, s) for c in kit.clips if not c.endswith("_Upper") for s in kit.frames(c, 4)]:
                M = kit.skinning(kit.local(c, s), g.followers)
                hv, ht = kit.posed(h, M)
                n = len(tree(g.at(M), g.t).overlap(tree(hv, ht)))
                rest = n if rest is None else rest
                frames += 1
                count += n > 0
                if n > worst[0]:
                    worst = (n, c, round(float(s), 2))
            r["hair"][h] = dict(rest=rest, frames=count, of=frames, worst=worst)
            print("       ", name, h, r["hair"][h], flush=True)
    finish(a, report, check_list)
