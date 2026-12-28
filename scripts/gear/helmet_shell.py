"""Helmet fit shell (ADR 0129): a closed volume built outward from the source
body's head, with the eye opening cut where the eyes look out and a T-shaped
face opening. It fixes fit only: every helmet keeps its inside outside this
shell's inner surface and keeps the eye opening clear, while its outside shape
(crest, horns, guards, hood, crown, mask) is free. Not a helmet look.

blender -b --factory-startup -P scripts/gear/helmet_shell.py -- OUT.glb [--clearance 0.008] [--thickness 0.006]"""
import argparse, json, math, os, sys
sys.path.insert(0, os.path.dirname(__file__))
import bpy, bmesh
from gearlib import V, BVHTree, reset, load_kit, base_name

ap = argparse.ArgumentParser()
ap.add_argument("out")
ap.add_argument("--clearance", type=float, default=0.008, help="gap between skin and the inner surface (m)")
ap.add_argument("--thickness", type=float, default=0.006)
ap.add_argument("--az", type=int, default=56, help="columns around the head")
ap.add_argument("--el", type=int, default=28, help="rows from chin to crown")
ap.add_argument("--rim-z", type=float, default=0.015, help="lowest edge, metres above the head's lowest point")
ap.add_argument("--view-h", type=float, default=38, help="eye opening, degrees left/right of straight ahead")
ap.add_argument("--view-up", type=float, default=9)
ap.add_argument("--view-down", type=float, default=7)
ap.add_argument("--mouth-w", type=float, default=0.020, help="half width of the opening below the eyes (m)")
ap.add_argument("--mouth-drop", type=float, default=0.085, help="how far the opening reaches below the eyes (m)")
ap.add_argument("--trim", help="trim set folder (trim_sheet.py output): dress the shell with the shared trim")
ap.add_argument("--repeats", type=int, default=4, help="trim repeats around the head")
a = ap.parse_args(sys.argv[sys.argv.index("--") + 1:])

reset()
body = load_kit()
head = body.get("Body_Head")
pts = body.rest["Body_Head"]
lo = V([min(p[i] for p in pts) for i in range(3)])
hi = V([max(p[i] for p in pts) for i in range(3)])
c = (lo + hi) / 2
c.z = lo.z + 0.62 * (hi.z - lo.z)   # centre a little high, so the crown rays are short
eyes = body.eyes()
src = [head, body.get("Eyes"), body.get("Brows_Natural"), body.get("Body_Neck")]
vs, tris = [], []
for o in src:
    base = len(vs)
    vs += [v.co.copy() for v in o.data.vertices]
    for p in o.data.polygons:
        q = list(p.vertices)
        for i in range(1, len(q) - 1):
            tris.append((base + q[0], base + q[i], base + q[i + 1]))
bvh = BVHTree.FromPolygons(vs, tris)

NA, NE = a.az, a.el
els = [math.radians(-80 + 170 * j / NE) for j in range(NE + 1)]   # -80 deg .. +90 deg
def direction(i, j):
    az = 2 * math.pi * i / NA
    el = els[j]
    return V((math.cos(el) * math.sin(az), -math.cos(el) * math.cos(az), math.sin(el)))  # az 0 = facing -Y

# head radius along each direction: farthest surface hit, from outside inward
R = [[0.0] * (NE + 1) for _ in range(NA)]
for i in range(NA):
    for j in range(NE + 1):
        d = direction(i, j)
        hit = bvh.ray_cast(c + d * 0.4, -d, 0.4)
        R[i][j] = (0.4 - hit[3]) if hit[0] is not None else 0.0
# the neck only matters near the rim; above the jaw the head decides
# fill misses from the row above, then dilate and blur so ears and brows leave no dents
for j in range(NE - 1, -1, -1):
    for i in range(NA):
        if R[i][j] <= 0:
            R[i][j] = R[i][j + 1]
def nb(i, j):
    for di in (-1, 0, 1):
        for dj in (-1, 0, 1):
            jj = j + dj
            if 0 <= jj <= NE:
                yield (i + di) % NA, jj
D = [[max(R[ii][jj] for ii, jj in nb(i, j)) for j in range(NE + 1)] for i in range(NA)]
for _ in range(2):
    D = [[sum(D[ii][jj] for ii, jj in nb(i, j)) / len(list(nb(i, j))) for j in range(NE + 1)] for i in range(NA)]
D = [[max(D[i][j], R[i][j]) for j in range(NE + 1)] for i in range(NA)]
# below the equator the skirt hangs straight or flares, never tucks in, and is smoothed around the head
j0 = next(j for j in range(NE + 1) if els[j] >= 0)
for j in range(j0 - 1, -1, -1):
    for i in range(NA):
        D[i][j] = max(D[i][j], D[i][j + 1] * math.cos(els[j + 1]) / math.cos(els[j]))
for _ in range(4):
    for j in range(j0):
        row = [D[i][j] for i in range(NA)]
        for i in range(NA):
            D[i][j] = max(row[i], (row[i - 1] + 2 * row[i] + row[(i + 1) % NA]) / 4)
pole = sum(D[i][NE] for i in range(NA)) / NA   # every column meets at one crown point
for i in range(NA):
    D[i][NE] = pole
inner = [[c + direction(i, j) * (D[i][j] + a.clearance) for j in range(NE + 1)] for i in range(NA)]
outer = [[c + direction(i, j) * (D[i][j] + a.clearance + a.thickness) for j in range(NE + 1)] for i in range(NA)]

def cut(p):
    """True where the shell is open: below the rim, in the eyes' view, or the T opening."""
    if p.z < lo.z + a.rim_z:
        return True
    for e in eyes:
        v = p - e
        if v.y >= -1e-4:
            continue
        h = math.degrees(math.atan2(v.x, -v.y))
        vv = math.degrees(math.atan2(v.z, -v.y))
        if abs(h) <= a.view_h and -a.view_down <= vv <= a.view_up:
            return True
    ez = sum(e.z for e in eyes) / 2
    ex = sum(e.x for e in eyes) / 2
    return p.y < c.y - 0.03 and abs(p.x - ex) < a.mouth_w and ez - a.mouth_drop < p.z < ez
keep = {}
opening = {}   # cut for the eyes or the face, not below the rim
for i in range(NA):
    for j in range(NE):
        cs = [outer[(i + di) % NA][j + dj] for di in (0, 1) for dj in (0, 1)]
        ctr = sum(cs, V()) / 4
        # a cell reaching above the rim is kept; its low corners are flattened onto the rim below
        above = max(p.z for p in cs) > lo.z + a.rim_z + 1e-4
        keep[(i, j)] = above and not cut(V((ctr.x, ctr.y, max(ctr.z, lo.z + a.rim_z + 1e-3))))
        opening[(i, j)] = above and not keep[(i, j)]

rim = lo.z + a.rim_z
for i in range(NA):
    for j in range(NE + 1):
        for grid in (inner, outer):
            p = grid[i][j]
            if p.z < rim:
                grid[i][j] = V((p.x, p.y, rim))
bm = bmesh.new()
VO = [[bm.verts.new(outer[i][j]) for j in range(NE + 1)] for i in range(NA)]
VI = [[bm.verts.new(inner[i][j]) for j in range(NE + 1)] for i in range(NA)]
uvl = bm.loops.layers.uv.new("UVMap")
trim = json.load(open(os.path.join(a.trim, "trim.json"))) if a.trim else None
bands = {b["name"]: (b["v0"], b["v1"]) for b in trim["bands"]} if trim else {}
ez = sum(e.z for e in eyes) / 2
def band_of(i, j):
    """Which trim band dresses this cell: frames round the openings, a knotwork hem, a vine brow band."""
    if any(opening.get(((i + di) % NA, j + dj), False) for di, dj in ((1, 0), (-1, 0), (0, 1), (0, -1))):
        return "gold_bar"
    z = sum(outer[(i + di) % NA][j + dj].z for di in (0, 1) for dj in (0, 1)) / 4
    if z < rim + 0.022:
        return "knotwork"
    if z < rim + 0.030:
        return "gold_line_d"
    if ez + 0.014 < z < ez + 0.040:
        return "filigree"
    return "hammered_steel"
runs = {}
for i in range(NA):   # vertical runs of one band per column, so a band spans its rows once
    j = 0
    while j < NE:
        if not keep[(i, j)]:
            j += 1
            continue
        b = band_of(i, j)
        k = j
        while k < NE and keep[(i, k)] and band_of(i, k) == b:
            k += 1
        for jj in range(j, k):
            runs[(i, jj)] = (b, j, k)
        j = k
def vband(b, f):
    v0, v1 = bands[b]
    return 1.0 - (v0 + min(max(f, 0.002), 0.998) * (v1 - v0))   # Blender V runs up
def tri(x):
    x = x % 2.0
    return x if x < 1 else 2 - x
def cell_uvs(i, j, verts_ij):
    b, j0, j1 = runs[(i, j)]
    out = []
    for (ii, jj) in verts_ij:
        u = ii / NA * a.repeats
        if b == "hammered_steel":
            f = 0.18 + 0.64 * tri(outer[ii % NA][jj].z / 0.05)   # the band's middle, away from its edge highlights
        else:
            f = 1.0 - (jj - j0) / max(j1 - j0, 1)   # top of the band image at the top of the run
        out.append((u, vband(b, f)))
    return out
def quad(vs, uvs=None):
    try:
        f = bm.faces.new(vs)
    except ValueError:
        return None
    if uvs and trim:
        for l, uv in zip(f.loops, uvs):
            l[uvl].uv = uv
    return f
for (i, j), k in keep.items():
    if not k:
        continue
    i2 = (i + 1) % NA
    if j == NE - 1:   # the crown row closes on the pole: triangles
        quad([VO[i][j], VO[i2][j], VO[i][j + 1]], cell_uvs(i, j, [(i, j), (i + 1, j), (i, j + 1)]))
        quad([VI[i][j], VI[i][j + 1], VI[i2][j]], cell_uvs(i, j, [(i, j), (i, j + 1), (i + 1, j)]))
    else:
        quad([VO[i][j], VO[i2][j], VO[i2][j + 1], VO[i][j + 1]], cell_uvs(i, j, [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]))
        quad([VI[i][j], VI[i][j + 1], VI[i2][j + 1], VI[i2][j]], cell_uvs(i, j, [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)]))
# walls along every open edge, joining outer and inner
def is_kept(i, j):
    return 0 <= j < NE and keep[(i % NA, j)]
for (i, j), k in keep.items():
    if not k:
        continue
    i2 = (i + 1) % NA
    edges = [((i, j), (i2, j), (i, j - 1)), ((i2, j + 1), (i, j + 1), (i, j + 1)),
             ((i, j + 1), (i, j), (i - 1, j)), ((i2, j), (i2, j + 1), (i + 1, j))]
    for (a1, b1, nbcell) in edges:
        if j == NE - 1 and nbcell == (i, j + 1):
            continue
        if not is_kept(*nbcell):
            ua = (a1[0] + a1[1]) / NA * a.repeats
            ub = (b1[0] + b1[1]) / NA * a.repeats
            if b1[0] < a1[0] - 1:
                ub += NA / NA * a.repeats
            wall = [(ua, vband("gold_edge", 0.0)), (ua, vband("gold_edge", 1.0)), (ub, vband("gold_edge", 1.0)), (ub, vband("gold_edge", 0.0))] if trim else None
            quad([VO[a1[0]][a1[1]], VI[a1[0]][a1[1]], VI[b1[0]][b1[1]], VO[b1[0]][b1[1]]], wall)
pole_o, pole_i = VO[0][NE], VI[0][NE]
bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
loose = [v for v in bm.verts if not v.link_faces]
bmesh.ops.delete(bm, geom=loose, context="VERTS")
bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
me = bpy.data.meshes.new("HelmetShell")
bm.to_mesh(me)
bm.free()
ob = bpy.data.objects.new("HelmetShell", me)
bpy.context.scene.collection.objects.link(ob)
mat = bpy.data.materials.new("Trim" if trim else "ShellSteel")
nt = mat.node_tree
bs = next(n for n in nt.nodes if n.type == "BSDF_PRINCIPLED")
if trim:
    def tex(name, colour):
        n = nt.nodes.new("ShaderNodeTexImage")
        n.image = bpy.data.images.load(os.path.join(a.trim, name))
        n.image.colorspace_settings.name = "sRGB" if colour else "Non-Color"
        return n
    bc, orm, nrm = tex("T_Trim_BC.png", True), tex("T_Trim_ORM.png", False), tex("T_Trim_N.png", False)
    nt.links.new(bc.outputs["Color"], bs.inputs["Base Color"])
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs["Color"], sep.inputs["Color"])
    nt.links.new(sep.outputs["Green"], bs.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bs.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(nrm.outputs["Color"], nm.inputs["Color"])
    nt.links.new(nm.outputs["Normal"], bs.inputs["Normal"])
else:
    bs.inputs["Base Color"].default_value = (0.11, 0.115, 0.125, 1)
    bs.inputs["Metallic"].default_value = 0.9
    bs.inputs["Roughness"].default_value = 0.4
me.materials.append(mat)
for p in me.polygons:
    p.use_smooth = True
tri = sum(len(p.vertices) - 2 for p in me.polygons)
bpy.ops.object.select_all(action="DESELECT")
ob.select_set(True)
bpy.ops.export_scene.gltf(filepath=a.out, use_selection=True, export_format="GLB")
bm2 = bmesh.new(); bm2.from_mesh(me)
bad = [e for e in bm2.edges if not e.is_manifold]
import collections
print("NONMANIFOLD", len(bad), collections.Counter((round(sum((v.co for v in e.verts), V()).z / 2, 2)) for e in bad).most_common(8))
bm2.free()
print(f"SHELL {a.out} triangles={tri} centre={tuple(round(x, 3) for x in c)} eyes={[tuple(round(x, 3) for x in e) for e in eyes]}")
