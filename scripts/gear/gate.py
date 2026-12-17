"""Automatic gear gate (ADR 0129): put one piece on every body, run the checks,
and render one review sheet. A person looks at a piece only after it passes.

blender -b --factory-startup -P scripts/gear/gate.py -- PIECE.glb --slot head --out DIR
    [--bodies human-male,elf-test] [--frames 6] [--clips Idle,Attack,...] [--no-render]

PIECE.glb is authored on the source body (human male kit, rest pose, kit space).
Writes DIR/report.json, DIR/report.md and DIR/sheet.png; exits 1 when a check fails."""
import argparse, collections, json, math, os, sys
sys.path.insert(0, os.path.dirname(__file__))
import bpy, bmesh
from gearlib import (V, M, BVHTree, SLOTS, BODIES, reset, imp, base_name, check_same_layout,
                     rigid_transfer, setup_render)

ap = argparse.ArgumentParser()
ap.add_argument("piece")
ap.add_argument("--slot", required=True, choices=sorted(SLOTS))
ap.add_argument("--out", required=True)
ap.add_argument("--bodies", default="human-male,elf-test")
ap.add_argument("--frames", type=int, default=6, help="frames checked per clip")
ap.add_argument("--clips", default="", help="comma list; default all clips")
ap.add_argument("--clearance", type=float, default=0.002, help="smallest allowed gap to covered skin in rest (m)")
ap.add_argument("--min-texel", type=float, default=10.24, help="px per cm")
ap.add_argument("--no-render", action="store_true")
a = ap.parse_args(sys.argv[sys.argv.index("--") + 1:])
os.makedirs(a.out, exist_ok=True)
bone, socket, kind, budget = SLOTS[a.slot]
if kind != "rigid":
    sys.exit(f"slot {a.slot}: skinned pieces are not supported by the gate yet")

reset()
names = a.bodies.split(",")
bodies = [BODIES[n]() for n in names]
src = bodies[0]
for b in bodies[1:]:
    check_same_layout(src, b)
report = {"piece": os.path.abspath(a.piece), "slot": a.slot, "budget": budget, "bodies": {}, "checks": []}
def check(name, ok, detail):
    report["checks"].append({"check": name, "pass": bool(ok), "detail": detail})

# ---- the piece, once per body ----
def load_piece():
    objs = imp(a.piece)
    ms = [o for o in objs if o.type == "MESH"]
    bpy.ops.object.select_all(action="DESELECT")
    for o in ms:
        o.select_set(True)
    bpy.context.view_layer.objects.active = ms[0]
    if len(ms) > 1:
        bpy.ops.object.join()
    p = bpy.context.view_layer.objects.active
    bpy.ops.object.parent_clear(type="CLEAR_KEEP_TRANSFORM")
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    for o in objs:
        if o is not p and o.name in bpy.data.objects:
            bpy.data.objects.remove(o)
    return p
pieces = {}
src_piece = load_piece()
tri = sum(len(p.vertices) - 2 for p in src_piece.data.polygons)
check("triangles", tri <= budget, f"{tri} of {budget}")
for b in bodies:
    if b is src:
        p, res = src_piece, 0.0
    else:
        p = load_piece()
        m, res = rigid_transfer(src, b, p, bone)
        p.matrix_world = m @ p.matrix_world
    p.name = f"piece_{b.name}"
    sock = b.get(socket)
    mw = p.matrix_world.copy()
    p.parent = sock
    p.matrix_world = mw
    pieces[b.name] = p
    report["bodies"][b.name] = {"transfer_residual_mm": round(res * 1000, 2)}
bpy.context.view_layer.update()

# ---- piece quality, once: open edges, flush overlapping faces, texel density ----
bm = bmesh.new()
bm.from_mesh(src_piece.data)
bm.transform(src_piece.matrix_world)
weld = bm.copy()   # files split points along texture seams; weld before looking for holes
bmesh.ops.remove_doubles(weld, verts=weld.verts, dist=1e-5)
nonman = sum(1 for e in weld.edges if not e.is_manifold)
weld.free()
check("closed surface", nonman == 0, f"{nonman} open or non-manifold edges after welding seams")
sys.path.insert(0, os.path.expanduser("~/.claude/skills/blender-asset-qa/scripts"))
try:
    import qa_check
    q = qa_check.run(objects=[src_piece.name], profile="game")
    zf = [e for e in q.get("errors", []) + q.get("warnings", []) if "z-fighting" in e]
    check("no flush overlapping faces", not zf, zf[0] if zf else "none")
    report["asset_qa"] = {"errors": q.get("errors", []), "warnings": q.get("warnings", [])}
except ImportError:
    report["asset_qa"] = "not run: blender-asset-qa scripts not installed"
uv = bm.loops.layers.uv.active
img = None
for s in src_piece.material_slots:
    if s.material and s.material.node_tree:
        for n in s.material.node_tree.nodes:
            if n.type == "TEX_IMAGE" and n.image and n.image.colorspace_settings.name == "sRGB":
                img = n.image
if uv and img:
    dens = []
    for f in bm.faces:
        wa = f.calc_area() * 1e4   # cm^2
        ls = [l[uv].uv for l in f.loops]
        ua = abs(sum(ls[i].x * ls[(i + 1) % len(ls)].y - ls[(i + 1) % len(ls)].x * ls[i].y for i in range(len(ls)))) / 2
        if wa > 1e-6:
            dens.append(math.sqrt(ua * img.size[0] * img.size[1] / wa))
    dens.sort()
    med = dens[len(dens) // 2] if dens else 0
    check("texel density", med >= a.min_texel, f"median {med:.1f} px/cm with a {img.size[0]}x{img.size[1]} colour map (need {a.min_texel})")
else:
    check("texel density", True, "not measured: no UVs or colour map (a shell)")
bm.free()

# ---- per body: rest clearance, eyes, and every clip frame ----
def piece_bvh(p):
    dg = bpy.context.evaluated_depsgraph_get()
    ev = p.evaluated_get(dg)
    me = ev.to_mesh()
    mw = p.matrix_world
    t = BVHTree.FromPolygons([mw @ v.co for v in me.vertices], [list(f.vertices) for f in me.polygons])
    ev.to_mesh_clear()
    return t
actions = [act for act in bpy.data.actions if act.name.split(".")[0] in ([c for c in a.clips.split(",") if c] or [act.name.split(".")[0]])]
seen, uniq = set(), []
for act in actions:
    k = act.name.split(".")[0]
    if k not in seen:
        seen.add(k)
        uniq.append(act)
worst_pose = {}
for b in bodies:
    p = pieces[b.name]
    others = [q for n, q in pieces.items() if n != b.name]
    for q in others:
        q.hide_viewport = True
    b.set_helmet(a.slot.startswith("head"))
    b.pose(None)
    bpy.context.view_layer.update()
    pt = piece_bvh(p)
    verts, tris = b.world_tris()
    bt = BVHTree.FromPolygons(verts, tris)
    hits = pt.overlap(bt)
    r = report["bodies"][b.name]
    r["rest_overlaps"] = len(hits)
    r["rest_overlap_regions"] = dict(collections.Counter(b.tri_region[j] for _, j in hits))
    check(f"{b.name}: nothing pokes through at rest", not hits, f"{len(hits)} crossing triangle pairs {r['rest_overlap_regions'] or ''}")
    if a.slot.startswith("head"):
        hv, _ = b.world_tris(["Body_Head"])
        gaps = [pt.find_nearest(v)[3] for v in hv]
        inside = [g for g in gaps if g is not None]
        mn = min(inside) if inside else None
        r["min_gap_mm"] = round(mn * 1000, 1) if mn is not None else None
        check(f"{b.name}: gap to the head at rest", mn is not None and mn >= a.clearance, f"smallest {r['min_gap_mm']} mm (need {a.clearance * 1000:.0f})")
        eyes = b.eyes()
        fwd = V((0, -1, 0))
        straight = [pt.ray_cast(e + fwd * 0.004, fwd, 0.5)[0] is None for e in eyes]
        cone, clear = 0, 0
        for e in eyes:
            for h in range(-30, 31, 5):
                for vv in range(-6, 7, 3):
                    d = V((math.sin(math.radians(h)), -math.cos(math.radians(h)), math.tan(math.radians(vv)))).normalized()
                    cone += 1
                    clear += pt.ray_cast(e + d * 0.004, d, 0.5)[0] is None
        r["eyes_straight_clear"] = straight
        r["eye_view_clear_pct"] = round(100 * clear / cone)
        check(f"{b.name}: both eyes see straight out", all(straight), f"left {straight[0]}, right {straight[1]}")
        check(f"{b.name}: field of view through the opening", clear / cone >= 0.5, f"{r['eye_view_clear_pct']}% of rays within 30 degrees left/right clear (need 50%)")
    worst = (0, None, None)
    tested = 0
    for act in uniq:
        f0, f1 = act.frame_range
        for k in range(a.frames):
            fr = round(f0 + (f1 - f0) * k / max(a.frames - 1, 1))
            b.pose(act, fr)
            bpy.context.view_layer.update()
            pt = piece_bvh(p)
            verts, tris = b.world_tris()
            hh = pt.overlap(BVHTree.FromPolygons(verts, tris))
            n = len(hh)
            tested += 1
            if n > worst[0]:
                worst = (n, act.name.split(".")[0], fr)
                r["worst_pose_regions"] = dict(collections.Counter(b.tri_region[j] for _, j in hh))
    b.pose(None)
    r["pose_frames_tested"] = tested
    r["worst_pose"] = {"overlaps": worst[0], "clip": worst[1], "frame": worst[2]}
    worst_pose[b.name] = worst
    check(f"{b.name}: nothing pokes through in any clip", worst[0] == 0,
          f"{tested} frames; worst {worst[0]} crossing pairs" + (f" in {worst[1]} frame {worst[2]} {r.get('worst_pose_regions')}" if worst[1] else ""))
    for q in others:
        q.hide_viewport = False
report["pass"] = all(c["pass"] for c in report["checks"])
json.dump(report, open(os.path.join(a.out, "report.json"), "w"), indent=1)
with open(os.path.join(a.out, "report.md"), "w") as f:
    f.write(f"# Gear gate: {os.path.basename(a.piece)} ({a.slot})\n\n**{'PASS' if report['pass'] else 'FAIL'}**\n\n| Check | Result | Detail |\n| --- | --- | --- |\n")
    for c in report["checks"]:
        f.write(f"| {c['check']} | {'pass' if c['pass'] else 'FAIL'} | {c['detail']} |\n")
print("GATE", "PASS" if report["pass"] else "FAIL")
for c in report["checks"]:
    print(" ", "ok  " if c["pass"] else "FAIL", c["check"], "-", c["detail"])

# ---- review sheet: each body alone, close-ups, game distance, worst clip frame ----
if not a.no_render:
    shot = setup_render((600, 600), 32)
    tiles = []
    for b in bodies:
        for o in bpy.data.objects:
            if o.type in ("MESH", "EMPTY", "ARMATURE"):
                o.hide_render = True
        for o in b.meshes():
            o.hide_render = False
        pieces[b.name].hide_render = False
        b.set_helmet(a.slot.startswith("head"))
        b.pose(None)
        bpy.context.view_layer.update()
        bb = [pieces[b.name].matrix_world @ V(c) for c in pieces[b.name].bound_box]
        ctr = sum(bb, V()) / 8
        size = max((bb[6] - bb[0]).length, 0.2)
        dist = size * 2.6
        row = []
        for tag, d, lens in (("front", V((0, -1, 0.05)), 60), ("three-quarter", V((0.7, -0.7, 0.1)), 60),
                             ("side", V((1, 0.02, 0.05)), 60), ("back", V((-0.35, 1, 0.15)), 60)):
            path = os.path.join(a.out, f"{b.name}_{tag}.png")
            shot(path, ctr + d.normalized() * dist, ctr, lens)
            row.append(path)
        path = os.path.join(a.out, f"{b.name}_game.png")
        shot(path, V((0, -9.0, 4.5)), V((0, 0, 1.0)), 110)
        row.append(path)
        n, clip, fr = worst_pose[b.name]
        act = next((x for x in uniq if x.name.split(".")[0] == (clip or "Attack")), uniq[0] if uniq else None)
        if act:
            b.pose(act, fr if clip else sum(act.frame_range) / 2)
            bpy.context.view_layer.update()
            bb = [pieces[b.name].matrix_world @ V(c) for c in pieces[b.name].bound_box]
            ctr = sum(bb, V()) / 8
            path = os.path.join(a.out, f"{b.name}_pose.png")
            shot(path, ctr + V((0.8, -0.8, 0.15)).normalized() * dist * 1.5, ctr, 60)
            row.append(path)
            b.pose(None)
        tiles.append(row)
    json.dump({"rows": tiles, "bodies": names}, open(os.path.join(a.out, "tiles.json"), "w"))

sys.stdout.flush()
os._exit(0 if report["pass"] else 1)   # Blender ignores SystemExit from -P scripts
