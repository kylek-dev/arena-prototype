"""The gate for pieces that ride the body by joints: shoulder guards, and later what is skinned (ADR 0129, 0208).

gate.py hands over to `main` for such a slot. It reads the very files the game wears (scripts/gear/export.py), one a
body, and moves body and piece as the game does (`kitpose.py`: every clip library, the shoulders' helper joints, the
piece's followers). Crossings are counted as pairs of triangles, and as how far skin stands past the piece."""
import collections, json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bpy
import numpy as np
from mathutils.bvhtree import BVHTree

import kitpose
from kitpose import G2B, KIT_ID, Kit, accessor, read_glb

PREFIX = "gear:"


class Worn:
    """A piece as exported: its mesh, skin and followers."""

    def __init__(self, path):
        doc, blob = read_glb(path)
        p = doc["meshes"][0]["primitives"][0]
        get = lambda k: accessor(doc, blob, p["attributes"][k])
        self.v = get("POSITION").astype(float)
        self.uv, self.j, self.w = get("TEXCOORD_0").astype(float), get("JOINTS_0").astype(int), get("WEIGHTS_0").astype(float)
        self.w /= self.w.sum(1, keepdims=True)
        self.t = accessor(doc, blob, p["indices"])[:, 0].astype(int).reshape(-1, 3)
        skin = doc["skins"][0]
        self.names, self.followers = [], []
        self.bind = accessor(doc, blob, skin["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)
        for j, b in zip(skin["joints"], self.bind):
            n = doc["nodes"][j]
            name = n["name"].removeprefix(PREFIX)
            self.names.append(name)
            f = (n.get("extras") or {}).get("follow")
            if f:
                self.followers.append(dict(name=name, bone=f["bone"], pivot=(-b[:3, 3]).tolist(), gains=f["gains"], whole=f.get("whole")))
        i = doc["bufferViews"][doc["images"][0]["bufferView"]]
        self.color = blob[i["byteOffset"]:i["byteOffset"] + i["byteLength"]]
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
        edges = collections.Counter()
        for i, k in ((0, 1), (1, 2), (2, 0)):
            e = np.sort(g.weld[g.t[:, [i, k]]], axis=1)
            edges.update(map(tuple, e.tolist()))
        bad = sum(1 for n in edges.values() if n != 2)
        check(f"{name}: closed surface", bad == 0, f"{bad} open or non-manifold edges in {len(np.unique(g.part))} loose parts")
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
        # flush faces, with the asset-qa skill
        me = bpy.data.meshes.new(f"piece_{name}")
        me.from_pydata((g.v @ G2B[:3, :3].T).tolist(), [], g.t.tolist())
        ob = bpy.data.objects.new(f"piece_{name}", me)
        bpy.context.scene.collection.objects.link(ob)
        bpy.context.view_layer.update()
        sys.path.insert(0, os.path.expanduser("~/.claude/skills/blender-asset-qa/scripts"))
        try:
            import qa_check
            q = qa_check.run(objects=[ob.name], profile="game")
            flush = [e for e in q.get("errors", []) + q.get("warnings", []) if "z-fighting" in e]
            check(f"{name}: no flush overlapping faces", not flush, flush[0] if flush else "none")
            r["asset_qa"] = {"errors": q.get("errors", []), "warnings": q.get("warnings", [])}
        except ImportError:
            check(f"{name}: no flush overlapping faces", False, "not run: the blender-asset-qa scripts are not installed")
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
    report["checks"], report["pass"] = check_list, all(c["pass"] for c in check_list)
    json.dump(report, open(os.path.join(a.out, "report.json"), "w"), indent=1)
    print("GATE", "PASS" if report["pass"] else "FAIL")
    sys.stdout.flush()
    os._exit(0 if report["pass"] else 1)
