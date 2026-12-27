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


def surface(check, name, g, a, r):
    """What holds of a piece's file alone: closed, sharp enough, no faces that flicker."""
    edges = collections.Counter()
    for i, k in ((0, 1), (1, 2), (2, 0)):
        e = np.sort(g.weld[g.t[:, [i, k]]], axis=1)
        edges.update(map(tuple, e.tolist()))
    bad = sum(1 for n in edges.values() if n % 2)
    check(f"{name}: closed surface", bad == 0, f"{bad} open edges in {len(np.unique(g.part))} loose parts")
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
ASIDE = .015                                         # what slid this far along a layer came out from under it, not through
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


def whole_set(a, budget):
    """A whole set on each body: every file by itself, then, over every clip, what comes out through a layer that covers
    it at rest: the body's skin, or a piece through the piece over it."""
    checks, report = [], dict(piece=a.piece, slot="set", budget=budget, bodies={})

    def check(name, ok, detail):
        checks.append({"check": name, "pass": bool(ok), "detail": detail})
        print("  ok  " if ok else "  FAIL", name, "-", detail, flush=True)
    home = os.path.join(os.path.dirname(os.path.abspath(__file__)), os.path.basename(os.path.dirname(a.piece.rstrip("/"))), "reviewed.json")
    reviewed = json.load(open(home)) if os.path.exists(home) else {}
    for body in a.bodies.split(","):
        kit = Kit(body)
        worn = {s: Worn(os.path.join(a.piece.replace("{kit}", KIT_ID[body]), s + ".glb")) for s in SET}
        r = report["bodies"][body] = {}
        for s, g in worn.items():
            surface(check, f"{body} {s}", g, a, r.setdefault(s, {}))
        drawn = sum(len(g.shown(SET)) for g in worn.values())
        check(f"{body}: triangles", drawn <= budget, f"{drawn} seen of {sum(len(g.t) for g in worn.values())}, budget {budget}")
        hides = {h.partition(" with:")[0] for g in worn.values() for h in g.hides}     # every slot is seen here
        skin = [n for n in kitpose.REGIONS if n not in hides]
        follow = [f for g in worn.values() for f in g.followers]

        def pose(M):
            """Every layer's vertices now, the skin first."""
            return {**{n: kit.posed(n, M)[0] for n in skin}, **{s: g.at(M) for s, g in worn.items()}}
        faces = {**{n: kit.mesh(n)[1] for n in skin}, **{s: g.shown(SET) for s, g in worn.items()}}
        rest = pose(kit.skinning(kit.local(), follow))
        trees = {s: tree(rest[s], faces[s]) for s in SET}
        links = {}                                   # (below, over): vertex below; its cover's corners and weights
        for n in rest:
            t = faces[n]
            p = rest[n]
            fn = np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]])
            vn = np.zeros_like(p)
            for i in range(3):
                np.add.at(vn, t[:, i], fn)
            vn /= np.maximum(np.linalg.norm(vn, axis=1), 1e-12)[:, None]
            for i in np.unique(t):
                for s in SET:
                    if s == n:
                        continue
                    hit, _, f, d = trees[s].ray_cast((p[i] + vn[i] * 1e-5).tolist(), vn[i].tolist(), .030)
                    if hit is None or np.dot(vn[i], np.cross(*(rest[s][faces[s][f][[1, 2]]] - rest[s][faces[s][f][0]]))) < 0:
                        continue                     # nothing over it, or only the inside of a piece it lies against
                    c = faces[s][f]
                    m = np.linalg.lstsq(np.r_[rest[s][c].T, np.ones((1, 3))], np.r_[np.array(hit), 1], rcond=None)[0]
                    links.setdefault((n, s), []).append((i, *c, *m))
        links = {k: np.array(x) for k, x in links.items()}
        print("        covered at rest:", {f"{n} by {s}": len(x) for (n, s), x in links.items()}, flush=True)
        tested, found = 0, {}
        for c in kit.clips:
            if a.clips and c.split("/")[1] not in a.clips.split(","):
                continue
            for at in kit.frames(c, a.fps):
                now = pose(kit.skinning(kit.local(c, at), follow))
                tested += 1
                cache = {}
                for (n, s), x in links.items():
                    i, co, m = x[:, 0].astype(int), x[:, 1:4].astype(int), x[:, 4:]
                    q = now[s][co]
                    over = (q * m[..., None]).sum(1)
                    nn = np.cross(q[:, 1] - q[:, 0], q[:, 2] - q[:, 0])
                    nn /= np.maximum(np.linalg.norm(nn, axis=1), 1e-12)[:, None]
                    out = ((now[n][i] - over) * nn).sum(1)
                    aside = np.linalg.norm(now[n][i] - over - out[:, None] * nn, axis=1)
                    for k_ in np.flatnonzero((out > STEP) & (aside < ASIDE)):
                        # is it really outside every layer, seen from out there?
                        p = now[n][i[k_]]
                        if (n, s) not in cache:
                            cache[n, s] = [tree(now[z], faces[z]) for z in SET if z != n]
                        hits = [z.ray_cast((p + nn[k_] * .0004).tolist(), nn[k_].tolist(), 1.) for z in cache[n, s]]
                        if any(h[0] is not None and (h[3] < .06 or h[1].dot(Vector(nn[k_])) > 0) for h in hits):
                            continue                     # still inside, or under another layer
                        z, _, _, d = tree_of(cache, now, faces, s).find_nearest(p.tolist())
                        o = found.setdefault(f"{n} through {s}", {}).setdefault(int(i[k_]), dict(deepest_mm=0, clips=set()))
                        o["clips"].add(c)
                        if d * 1000 > o["deepest_mm"]:
                            o.update(deepest_mm=round(d * 1000, 1), clip=c, at=round(float(at), 2), where=np.round(rest[n][i[k_]], 3).tolist(),
                                     then=np.round(p, 3).tolist(), out=np.round(nn[k_], 2).tolist())
        r["through"] = seen = places({k: {i: o for i, o in m.items() if o["deepest_mm"]} for k, m in found.items()}, reviewed.get(body, []))
        deep = [o for o in seen if o["deepest_mm"] > DEEP * 1000]
        new = [o for o in deep if "reviewed" not in o]
        check(f"{body}: nothing shows through over the clips", not new,
              f"{tested} moments of {len(kit.clips)} clips; {len(seen)} places, {len(deep)} deeper than {DEEP * 1000:.0f} mm, "
              f"{len(deep) - len(new)} of them reviewed exceptions")
        for o in deep:
            print("       ", "reviewed" if "reviewed" in o else "NEW     ", o["what"], {x: o[x] for x in ("deepest_mm", "where", "clip", "at")}, len(o["clips"]), "clips", flush=True)
    finish(a, report, checks)


def tree_of(cache, now, faces, s):
    if ("one", s) not in cache:
        cache["one", s] = tree(now[s], faces[s])
    return cache["one", s]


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
