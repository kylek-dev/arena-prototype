"""Helmet base shell (ADR 0129): a closed helmet volume built outward from the
source body's head, with the eye opening cut where the eyes look out and a
T-shaped face opening. It is the fitting template that helmet designs decorate,
not finished art.

blender -b --factory-startup -P scripts/gear/helmet_shell.py -- OUT.glb [--clearance 0.008] [--thickness 0.006]"""
import argparse, math, os, sys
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
for i in range(NA):
    for j in range(NE):
        cs = [outer[(i + di) % NA][j + dj] for di in (0, 1) for dj in (0, 1)]
        ctr = sum(cs, V()) / 4
        # a cell reaching above the rim is kept; its low corners are flattened onto the rim below
        keep[(i, j)] = max(p.z for p in cs) > lo.z + a.rim_z + 1e-4 and not cut(V((ctr.x, ctr.y, max(ctr.z, lo.z + a.rim_z + 1e-3))))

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
def quad(vs):
    try:
        return bm.faces.new(vs)
    except ValueError:
        return None
for (i, j), k in keep.items():
    if not k:
        continue
    i2 = (i + 1) % NA
    if j == NE - 1:   # the crown row closes on the pole: triangles
        quad([VO[i][j], VO[i2][j], VO[i][j + 1]])
        quad([VI[i][j], VI[i][j + 1], VI[i2][j]])
    else:
        quad([VO[i][j], VO[i2][j], VO[i2][j + 1], VO[i][j + 1]])
        quad([VI[i][j], VI[i][j + 1], VI[i2][j + 1], VI[i2][j]])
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
            quad([VO[a1[0]][a1[1]], VI[a1[0]][a1[1]], VI[b1[0]][b1[1]], VO[b1[0]][b1[1]]])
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
mat = bpy.data.materials.new("ShellSteel")
mat.use_nodes = True
bs = next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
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
