"""What a map's models are made with: painted shapes, and the way from Blender
into the game. A map's own script (`crypt_kit.py`) sets `OUT` and `MODULES`
and runs `main`. Each of `MODULES`
has PARTS = {file: function}; the function makes objects in an empty scene
and returns how `export` is to write them:

    dict(bake=1024)             every surface painted into one picture (an atlas)
    dict(tile="crypt-stone", metres=4)  a tiling picture times the corners' colours,
                                for ground too large for an atlas; with laid=True the
                                part has laid it itself, in a UV layer named "tile"
    lit=function, ambient=0.8   light painted into the picture: the function puts Blender
                                lights, and what stands in their way, into the scene; where
                                none falls, the colours are `ambient` as bright
    glow={"ember": 0.3}      which of the painted materials also shine with their own
                                colours, and how strongly (1: as bright as they are in
                                full light, whatever the scene's exposure)

Blender axes: x east, y NORTH (the game's -z), z up, metres; the floor's top
is z = 0. Writes `models/<part>.glb` in `OUT`, textures
beside them, and `models.json`. The rules' shapes come from the map file.
"""
import importlib
import json
import math
import random
import sys
import time
from pathlib import Path

import bmesh
import bpy
from mathutils import Matrix, Vector, noise

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
OUT = None
MODULES = []

PALETTE = {s["id"]: s["hex"] for f in json.loads((ROOT / "docs/palette.json").read_text(encoding="utf8"))["families"] for s in f["swatches"]}
TURN = Matrix.Rotation(math.pi, 4, "Z")


def rgb(swatch, k=1.0):
    """A palette swatch as linear light."""
    h = PALETTE[swatch].lstrip("#")
    c = [int(h[i:i + 2], 16) / 255 for i in (0, 2, 4)]
    return tuple(k * (v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4) for v in c) + (1.0,)


def hexagon(x, y, w, d, grow=0.0):
    w, d = w / 2 + grow, d / 2 + grow
    return [(x + w, y), (x + w / 2, y + d), (x - w / 2, y + d), (x - w, y), (x - w / 2, y - d), (x + w / 2, y - d)]


def inside_hex(px, py, s, grow=0.0):
    pts = hexagon(s[1], s[2], s[3], s[4], grow)
    return all((b[0] - a[0]) * (py - a[1]) - (b[1] - a[1]) * (px - a[0]) >= 0 for a, b in zip(pts, pts[1:] + pts[:1]))


def mixc(a, b, t):
    t = max(0, min(1, t)); return tuple(a[i]*(1-t)+b[i]*t for i in range(3))
def C(s, k=1.0): return rgb(s, k)[:3]
def ramp(stops, t):
    for (a, ca), (b, cb) in zip(stops, stops[1:]):
        if t <= b: return mixc(ca, cb, (t-a)/(b-a) if b > a else 0)
    return stops[-1][1]
def n3(x, y, z=0.0): return noise.noise(Vector((x, y, z)))
class Geo:
    """Vertices, faces and a painted colour for each face corner; the colour's alpha is glow."""
    def __init__(s): s.v = []; s.f = []; s.c = []
    def add(s, verts, faces, cols):
        """cols: one (r,g,b[,glow]) for all, a list per face, or a dict by vertex index"""
        k = len(s.v); s.v += [tuple(v) for v in verts]
        for i, f in enumerate(faces):
            s.f.append([k+j for j in f])
            if isinstance(cols, dict): cc = [cols[j] for j in f]
            elif isinstance(cols, list): cc = [cols[i]]*len(f)
            else: cc = [cols]*len(f)
            s.c.append([tuple(c[:3])+((c[3] if len(c) > 3 else 0.0),) for c in cc])
    def merge(s, g, m=None):
        k = len(s.v); s.v += [tuple(m @ Vector(v)) if m else v for v in g.v]
        s.f += [[k+j for j in f] for f in g.f]; s.c += g.c
    def data(s, name, mat):
        me = bpy.data.meshes.new(name); me.from_pydata(s.v, [], s.f)
        a = me.color_attributes.new("col", "FLOAT_COLOR", "CORNER")
        a.data.foreach_set("color", [x for f in s.c for c in f for x in c]); me.materials.append(mat); me.update(); return me
    def obj(s, name, mat, m=None, twin=False): return put(name, s.data(name, mat), m, twin)
def put(name, me, m=None, twin=False):
    out = []
    for t in ([Matrix(), TURN] if twin else [Matrix()]):
        o = bpy.data.objects.new(name, me); o.matrix_world = t @ (m or Matrix()); bpy.context.scene.collection.objects.link(o); out.append(o)
    return out[0]
def place(x, y, z, rz=0, s=1, rx=0, ry=0):
    s = s if isinstance(s, (tuple, list)) else (s, s, s)
    return Matrix.Translation((x, y, z)) @ Matrix.Rotation(rz, 4, "Z") @ Matrix.Rotation(ry, 4, "Y") @ Matrix.Rotation(rx, 4, "X") @ Matrix.Diagonal((*s, 1))

# ---------------------------------------------------------------- materials
class N:
    def __init__(s, name):
        s.m = bpy.data.materials.new(name); s.m.use_nodes = True; s.t = s.m.node_tree; s.t.nodes.clear()
    def n(s, kind, **kw):
        x = s.t.nodes.new("ShaderNode"+kind)
        for k, v in kw.items(): setattr(x, k, v)
        return x
    def link(s, a, b): s.t.links.new(a, b)
    def setin(s, sock, v):
        if isinstance(v, bpy.types.NodeSocket): s.link(v, sock)
        elif isinstance(v, tuple) and len(v) == 3 and sock.type == "RGBA": sock.default_value = (*v, 1)
        else: sock.default_value = v
    def math(s, op, a, b=0.0, clamp=False):
        x = s.n("Math", operation=op, use_clamp=clamp); s.setin(x.inputs[0], a); s.setin(x.inputs[1], b); return x.outputs[0]
    def mix(s, f, a, b, mode="MIX"):
        x = s.n("Mix", data_type="RGBA", blend_type=mode); s.setin(x.inputs[0], f); s.setin(x.inputs[6], a); s.setin(x.inputs[7], b); return x.outputs[2]
    def dot(s, a, v):
        x = s.n("VectorMath", operation="DOT_PRODUCT"); s.setin(x.inputs[0], a); s.setin(x.inputs[1], tuple(v)); return x.outputs["Value"]
    def smooth(s, x, lo, hi, a=0.0, b=1.0):
        r = s.n("MapRange", interpolation_type="SMOOTHSTEP"); s.setin(r.inputs[0], x)
        for i, v in enumerate((lo, hi, a, b)): r.inputs[i+1].default_value = v
        return r.outputs[0]
    def noise(s, vec, scale, detail=2.0, stretch=None):
        if stretch:
            mp = s.n("Mapping"); s.link(vec, mp.inputs[0]); mp.inputs["Scale"].default_value = stretch; vec = mp.outputs[0]
        x = s.n("TexNoise"); s.link(vec, x.inputs["Vector"]); x.inputs["Scale"].default_value = scale; x.inputs["Detail"].default_value = detail; return x.outputs[0]
def painted(name, edge="stone-6", edge_k=.5, radius=.07, scale=.35, paint=.35, glow="arcane-4", glow_k=1.0, rough=.9, spec=.15, facet=False, floor_k=0.0):
    """Painted surface: corner colours, broad brush variation, worn light edges; corner alpha glows."""
    n = N(name); col = n.n("VertexColor", layer_name="col"); geo = n.n("NewGeometry"); pos = geo.outputs["Position"]
    a = n.smooth(n.noise(pos, scale, 3), .38, .62); b = n.smooth(n.noise(pos, scale*4.2, 2, (1, 1.7, 1)), .42, .6)
    k = n.math("ADD", n.math("MULTIPLY", a, .65), n.math("MULTIPLY", b, .35))
    lo = tuple([1-paint]*3); hi = tuple([1+paint*.7]*3)
    base = n.mix(1.0, col.outputs[0], n.mix(k, lo, hi), "MULTIPLY")
    if facet:
        mp = n.n("Mapping"); n.link(pos, mp.inputs[0]); mp.inputs["Scale"].default_value = (.75, .75, .20); mp.inputs["Rotation"].default_value = (.25, .2, 0)
        vo = n.n("TexVoronoi"); n.link(mp.outputs[0], vo.inputs["Vector"]); vo.inputs["Scale"].default_value = 1.3; sp = n.n("SeparateColor"); n.link(vo.outputs["Color"], sp.inputs[0])
        base = n.mix(1.0, base, n.mix(sp.outputs[0], (.78, .78, .82), (1.18, 1.16, 1.12)), "MULTIPLY")
    bev = n.n("Bevel", samples=6); bev.inputs["Radius"].default_value = radius
    x = n.n("VectorMath", operation="DOT_PRODUCT"); n.link(bev.outputs[0], x.inputs[0]); n.link(geo.outputs["Normal"], x.inputs[1])
    e = n.math("MULTIPLY", n.smooth(x.outputs["Value"], .985, .80), n.math("ADD", .45, n.math("MULTIPLY", b, .55)))
    base = n.mix(n.math("MULTIPLY", e, edge_k), base, C(edge))
    p = n.n("BsdfPrincipled"); n.link(base, p.inputs["Base Color"]); p.inputs["Roughness"].default_value = rough; p.inputs["Specular IOR Level"].default_value = spec
    if glow == "self": n.link(base, p.inputs["Emission Color"])
    else: p.inputs["Emission Color"].default_value = rgb(glow)
    n.link(n.math("ADD", n.math("MULTIPLY", col.outputs[1], glow_k), floor_k), p.inputs["Emission Strength"])
    o = n.n("OutputMaterial"); n.link(p.outputs[0], o.inputs[0]); return n.m
def light(name, k=1.0):
    """Unlit: shows its corner colours as they are."""
    n = N(name); col = n.n("VertexColor", layer_name="col"); e = n.n("Emission"); n.link(col.outputs[0], e.inputs[0]); e.inputs[1].default_value = k
    o = n.n("OutputMaterial"); n.link(e.outputs[0], o.inputs[0]); return n.m

# ---------------------------------------------------------------- shapes

def hull(seed, sx, sy, sz, n=16, col=None, bevel=.0, box=.7):
    """A split slate block: the hull of points pushed towards a box, bevelled, coloured face by face."""
    r = random.Random(seed); bm = bmesh.new()
    for i in range(n):
        p = [r.uniform(-1, 1) for _ in range(3)]; m = max(abs(q) for q in p); p = [q/m*(1-r.random()*.25) if r.random() < box else q for q in p]
        bm.verts.new((p[0]*sx/2, p[1]*sy/2, p[2]*sz/2))
    h = bmesh.ops.convex_hull(bm, input=bm.verts); bmesh.ops.delete(bm, geom=list({g for g in h["geom_interior"]+h["geom_unused"] if isinstance(g, bmesh.types.BMVert)}), context="VERTS")
    bmesh.ops.dissolve_limit(bm, angle_limit=math.radians(14), verts=bm.verts, edges=bm.edges)
    worn = set()
    if bevel: worn = set(bmesh.ops.bevel(bm, geom=list(bm.edges), offset=bevel, segments=1, affect="EDGES", clamp_overlap=True)["faces"])
    bm.normal_update(); bm.verts.index_update(); g = Geo(); c = col or (C("night-8"), C("stone-2"))
    fs = []; cs = []
    for f in bm.faces:
        fs.append([v.index for v in f.verts]); u = f.normal.z*.5+.5; k = r.uniform(.82, 1.12); cs.append(mixc(tuple(q*k for q in mixc(c[0], c[1], u)), C("stone-5"), (.12+.3*u) if f in worn else 0))
    g.add([v.co.copy() for v in bm.verts], fs, cs); bm.free(); return g
AMETHYST = None
def shaft(g, foot, top, r, seed, zlo, zhi, tip=1.3, sides=6, stops=None, glow=(.10, .5), flat=1.0):
    """One faceted crystal; painted deep at zlo to pale at zhi (world heights), each facet its own shade."""
    rd = random.Random(seed); foot = Vector(foot); top = Vector(top); ax = (top-foot); L = ax.length; ax.normalize(); tip = min(tip, L*.6)
    a = ax.cross(Vector((.3, 1, .1))).normalized(); b = ax.cross(a); ph = rd.uniform(0, 6.28)
    ang = [ph+(i+rd.uniform(-.2, .2))*2*math.pi/sides for i in range(sides)]; rad = [r*rd.uniform(.9, 1.08) for _ in ang]
    hs = [0, .25, .5, .75, 1]; vs = []; body = L-tip
    skew = [rd.uniform(-.35, .35)*tip for _ in ang]
    for h in hs:
        for i, t in enumerate(ang):
            q = rad[i]*(.93+.07*h); vs.append(foot+ax*(body*h+(skew[i] if h == 1 else 0))+(a*math.cos(t)+b*math.sin(t)*flat)*q)
    off = (a*rd.uniform(-.35, .35)+b*rd.uniform(-.35, .35))*r; vs.append(top+off)
    fs = []; ks = [(.66, 1.02, .82, 1.16)[(i+seed) % 4]*rd.uniform(.94, 1.06) for i in range(sides)]; fc = []
    for h in range(len(hs)-1):
        for i in range(sides): j = (i+1) % sides; fs.append((h*sides+i, h*sides+j, (h+1)*sides+j, (h+1)*sides+i)); fc.append(ks[i])
    m = (len(hs)-1)*sides
    for i in range(sides): fs.append((m+i, m+(i+1) % sides, len(vs)-1)); fc.append(ks[i]*1.12)
    k0 = len(g.v); g.v += [tuple(v) for v in vs]; st = stops or AMETHYST
    for f, k in zip(fs, fc):
        g.f.append([k0+j for j in f]); cc = []
        for j in f:
            t = (vs[j].z-zlo)/(zhi-zlo); c = ramp(st, max(0, min(1, t))); e = glow[0]+(glow[1]-glow[0])*max(0, min(1, t))**1.5
            cc.append(tuple(q*k for q in c)+(e,))
        g.c.append(cc)
def clamp_hex(g, s, grow=.27, start=0, local=True):
    """Pulls anything past the solid's outline back onto it."""
    pts = hexagon(0, 0, s[3], s[4], grow)
    for i in range(start, len(g.v)):
        x, y, z = g.v[i]; k = 1.0
        for a, b in zip(pts, pts[1:]+pts[:1]):
            nx, ny = b[1]-a[1], -(b[0]-a[0]); d = nx*a[0]+ny*a[1]; q = nx*x+ny*y
            if q > d: k = min(k, d/q)
        g.v[i] = (x*k, y*k, z)
def mass(seed, hx, hy, layers, jag=1.0, step=2.2, corner=2.0, cap=True, lipfix=None, col=None):
    """Broken land: a rounded rectangle's outline pushed in and out layer by layer going down (z, push, jag)."""
    r = random.Random(seed); pts = []
    def side(a, b):
        n = max(1, round((Vector(b)-Vector(a)).length/step)); return [Vector(a).lerp(Vector(b), (i+r.uniform(-.25, .25)*(0 < i))/n) for i in range(n)]
    c = corner; loop = [(hx-c, -hy), (hx, -hy+c), (hx, hy-c), (hx-c, hy), (-hx+c, hy), (-hx, hy-c), (-hx, -hy+c), (-hx+c, -hy)]
    for a, b in zip(loop, loop[1:]+loop[:1]): pts += side(a, b)
    cols = col or [(0, C("stone-2")), (.12, C("night-8")), (.45, mixc(C("night-7"), C("sky-1"), .35)), (1, mixc(C("arcane-2"), C("sky-1"), .6))]
    cen = [r.uniform(-1, 1) for _ in pts]; vs = []; n = len(pts); zmin = layers[-1][0]
    for li, (z, push, jg) in enumerate(layers):
        for i, p in enumerate(pts):
            d = Vector((p.x/hx, p.y/hy)); q = max(abs(d.x), abs(d.y)); nrm = Vector((d.x if abs(d.x) > q-.12 else d.x*.3, d.y if abs(d.y) > q-.12 else d.y*.3)).normalized()
            j = (cen[i]*.7+n3(i*.31, li*.8, seed)*1.3)*jg*jag; w = push+j
            if lipfix: w = lipfix(p, z, w)
            fx = max(.04, 1+w*abs(nrm.x)/hx) if w < 0 else 1; fy = max(.04, 1+w*abs(nrm.y)/hy) if w < 0 else 1
            x = p.x*fx+(nrm.x*w if w > 0 else 0); y = p.y*fy+(nrm.y*w if w > 0 else 0)
            vs.append((x, y, z+(n3(i*.5, li, seed+3)*jg*.9 if li > 1 else 0)))
    g = Geo(); fs = []; cs = []
    for l in range(len(layers)-1):
        for i in range(n):
            j = (i+1) % n; t = min(1, max(0, (layers[l][0]+layers[l+1][0])/2/zmin)); k = r.uniform(.8, 1.15)
            cc = tuple(q*k for q in ramp(cols, t))
            fs += [(l*n+i, (l+1)*n+i, (l+1)*n+j), (l*n+i, (l+1)*n+j, l*n+j)]; cs += [cc, tuple(q*r.uniform(.9, 1.1) for q in cc)]
    if cap: fs.append(tuple(range(n))); cs.append(cols[0][1])
    fs.append(tuple(reversed(range((len(layers)-1)*n, len(layers)*n)))); cs.append(cols[-1][1]); g.add(vs, fs, cs); return g
def crag(seed, r0, depth, sides=11, tiers=5, squash=1.0, col=None, flat_top=True):
    """A hanging rock: stepped ledges going down to an off-centre point; flat top at z=0."""
    r = random.Random(seed); cols = col or [(0, C("stone-2")), (.15, C("night-8")), (.5, mixc(C("night-7"), C("sky-1"), .35)), (1, mixc(C("arcane-2"), C("sky-1"), .5))]
    ang = [(i+r.uniform(-.3, .3))*2*math.pi/sides for i in range(sides)]; rad = [r.uniform(.78, 1.12) for _ in ang]; tilt = (r.uniform(-.3, .3)*r0, r.uniform(-.3, .3)*r0)
    rows = [(0, 1.0)]
    for t in range(tiers):
        f = (t+1)/tiers; rows += [(-depth*(f-.35/tiers)*.92, (1-f**1.9)*.93+.10), (-depth*f*.95, max(.13, (1-f**1.5)*.86))]
    vs = []; n = sides
    for li, (z, q) in enumerate(rows):
        f = -z/depth
        for i, t in enumerate(ang):
            rr = r0*q*(rad[i]*(1-.25*f)+r.uniform(-.09, .09)*(li > 0)); vs.append((rr*math.cos(t)+tilt[0]*f, rr*math.sin(t)*squash+tilt[1]*f, z+(r.uniform(-.05, .05)*depth if li > 1 else 0)))
    vs.append((tilt[0], tilt[1], -depth*1.10)); fs = [tuple(range(n))]; cs = [cols[0][1]]
    for l in range(len(rows)-1):
        for i in range(n):
            j = (i+1) % n; t = -(rows[l][0]+rows[l+1][0])/2/depth; k = r.uniform(.8, 1.18); cc = tuple(q*k for q in ramp(cols, t))
            fs += [(l*n+i, (l+1)*n+i, (l+1)*n+j), (l*n+i, (l+1)*n+j, l*n+j)]; cs += [cc, cc]
    m = (len(rows)-1)*n
    for i in range(n): fs.append((m+i, len(vs)-1, m+(i+1) % n)); cs.append(cols[-1][1])
    g = Geo(); g.add(vs, fs, cs); return g
def box(g, m, sx, sy, sz, col, ch=.05):
    """Chamfered box."""
    bm = bmesh.new(); bmesh.ops.create_cube(bm, size=1, matrix=Matrix.Diagonal((sx, sy, sz, 1)))
    if ch: bmesh.ops.bevel(bm, geom=list(bm.edges), offset=ch, segments=1, affect="EDGES")
    bm.verts.index_update(); g.add([m @ v.co for v in bm.verts], [[v.index for v in f.verts] for f in bm.faces], col); bm.free()
def tube(g, m, r0, r1, h, col, sides=12, ends=True):
    a = [2*math.pi*i/sides for i in range(sides)]; vs = [m @ Vector((r0*math.cos(t), r0*math.sin(t), 0)) for t in a]+[m @ Vector((r1*math.cos(t), r1*math.sin(t), h)) for t in a]
    fs = [(i, (i+1) % sides, (i+1) % sides+sides, i+sides) for i in range(sides)]
    if ends: fs += [tuple(reversed(range(sides))), tuple(range(sides, 2*sides))]
    g.add(vs, fs, col)

# ---------------------------------------------------------------- floor

# ---------------------------------------------------------------- into the game
def cycles(samples):
    prefs = bpy.context.preferences.addons["cycles"].preferences
    for kind in ("OPTIX", "CUDA"):
        try:
            prefs.compute_device_type = kind
            prefs.get_devices()
            if any(d.type == kind for d in prefs.devices):
                break
        except TypeError:
            continue
    for d in prefs.devices:
        d.use = d.type == prefs.compute_device_type
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "GPU"
    scene.cycles.samples = samples


def joined(name):
    """Every mesh of the scene as one object with its transforms applied."""
    dg = bpy.context.evaluated_depsgraph_get()
    parts = []
    for o in [o for o in bpy.context.scene.objects if o.type == "MESH"]:
        me = bpy.data.meshes.new_from_object(o.evaluated_get(dg), preserve_all_data_layers=True, depsgraph=dg)
        me.transform(o.matrix_world)
        parts.append(bpy.data.objects.new(name, me))
        bpy.data.objects.remove(o)
    for p in parts:
        bpy.context.scene.collection.objects.link(p)
        p.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]
    if len(parts) > 1:
        bpy.ops.object.join()
    o = bpy.context.view_layer.objects.active
    o.name = o.data.name = name
    for other in bpy.context.selected_objects:
        other.select_set(other == o)
    return o


def picture(name, size, colour=True, deep=False):
    image = bpy.data.images.new(name, size, size, alpha=False, float_buffer=deep)
    image.colorspace_settings.name = "sRGB" if colour else "Non-Color"
    return image


def bake_into(o, image, kind, margin, **how):
    """Bakes `kind` of every material of `o` into `image`."""
    for m in o.data.materials:
        node = m.node_tree.nodes.new("ShaderNodeTexImage")
        node.image = image
        m.node_tree.nodes.active = node
    bpy.ops.object.bake(type=kind, margin=margin, use_clear=True, **how)


def paint_only(material):
    """Shows a painted material's colour itself, whatever the light."""
    tree = material.node_tree
    out = next(n for n in tree.nodes if n.type == "OUTPUT_MATERIAL")
    bsdf = next((n for n in tree.nodes if n.type == "BSDF_PRINCIPLED"), None)
    if bsdf is None:
        return
    e = tree.nodes.new("ShaderNodeEmission")
    source = bsdf.inputs["Base Color"]
    if source.is_linked:
        tree.links.new(source.links[0].from_socket, e.inputs[0])
    else:
        e.inputs[0].default_value = source.default_value
    tree.links.new(e.outputs[0], out.inputs[0])


def atlas(o, name, size, shade, fast, lit=None, ambient=1.0, glows=()):
    """Paints the whole object into one picture, with `shade` (0 to 1) of its
    own soft shadow in it, and gives the picture."""
    import numpy as np
    laid = o.data.uv_layers.get("atlas")
    o.data.uv_layers.active = laid or o.data.uv_layers.new(name="atlas")
    if not laid:
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.uv.smart_project(angle_limit=math.radians(50), island_margin=3 / size, area_weight=0.0, scale_to_bounds=False)
        bpy.ops.object.mode_set(mode="OBJECT")
    margin = max(2, size // 256)
    scene = bpy.context.scene
    if scene.world is None:
        scene.world = bpy.data.worlds.new("w")
    scene.world.light_settings.distance = 3.0
    cycles(8 if fast else 64)
    occlusion = picture(name + "-shade", size, False)
    if shade:
        bake_into(o, occlusion, "AO", margin)
    if lit:
        lit()
        scene.world.use_nodes = False
        scene.world.color = (0, 0, 0)
        cycles(16 if fast else 256)
        shining = picture(name + "-lit", size, False, True)
        bake_into(o, shining, "DIFFUSE", margin, pass_filter={"DIRECT"})
    for m in o.data.materials:
        paint_only(m)
    cycles(4 if fast else 16)
    paint = picture(name, size)
    bake_into(o, paint, "EMIT", margin)
    if shade:
        a = np.empty(size * size * 4, np.float32)
        b = np.empty(size * size * 4, np.float32)
        paint.pixels.foreach_get(a)
        occlusion.pixels.foreach_get(b)
        a, b = a.reshape(-1, 4), b.reshape(-1, 4)
        a[:, :3] *= 1 - shade * (1 - b[:, :1])
        paint.pixels.foreach_set(a.ravel())
        paint.update()
    if lit:
        # What glows itself keeps its colours.
        for m in o.data.materials:
            out = next(n for n in m.node_tree.nodes if n.type == "OUTPUT_MATERIAL")
            e = m.node_tree.nodes.new("ShaderNodeEmission")
            e.inputs[0].default_value = (1, 1, 1, 1) if m.name in glows else (0, 0, 0, 1)
            m.node_tree.links.new(e.outputs[0], out.inputs[0])
        own = picture(name + "-own", size, False)
        bake_into(o, own, "EMIT", margin)
        a, b, c = (np.empty(size * size * 4, np.float32) for _ in range(3))
        for image, pixels in ((paint, a), (shining, b), (own, c)):
            image.pixels.foreach_get(pixels)
        a, b, c = (pixels.reshape(-1, 4) for pixels in (a, b, c))
        # The paint's pixels are sRGB, the light's linear.
        linear = np.where(a[:, :3] <= 0.04045, a[:, :3] / 12.92, ((a[:, :3] + 0.055) / 1.055) ** 2.4)
        linear *= np.where(c[:, :1] > 0.5, 1, ambient + b[:, :3])
        a[:, :3] = np.clip(np.where(linear <= 0.0031308, linear * 12.92, 1.055 * np.maximum(linear, 1e-6) ** (1 / 2.4) - 0.055), 0, 1)
        paint.pixels.foreach_set(a.ravel())
        paint.update()
    return paint


def game_material(name, image, glow, uv, corners=False, rough=0.9, two_sided=False):
    """The one plain material the game gets."""
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    m.use_backface_culling = not two_sided
    tree = m.node_tree
    bsdf = next(n for n in tree.nodes if n.type == "BSDF_PRINCIPLED")
    bsdf.inputs["Roughness"].default_value = rough
    bsdf.inputs["Specular IOR Level"].default_value = 0.2
    at = tree.nodes.new("ShaderNodeUVMap")
    at.uv_map = uv
    tex = tree.nodes.new("ShaderNodeTexImage")
    tex.image = image
    tree.links.new(at.outputs[0], tex.inputs[0])
    colour = tex.outputs[0]
    if corners:
        attribute = tree.nodes.new("ShaderNodeVertexColor")
        attribute.layer_name = "col"
        mix = tree.nodes.new("ShaderNodeMix")
        mix.data_type, mix.blend_type = "RGBA", "MULTIPLY"
        mix.inputs[0].default_value = 1.0
        tree.links.new(colour, mix.inputs[6])
        tree.links.new(attribute.outputs[0], mix.inputs[7])
        colour = mix.outputs[2]
    tree.links.new(colour, bsdf.inputs["Base Color"])
    if glow:
        tree.links.new(tex.outputs[0], bsdf.inputs["Emission Color"])
        bsdf.inputs["Emission Strength"].default_value = glow
    return m


def tiled(o, metres):
    """Lays a tiling picture from above, or from the side a face looks to."""
    uv = o.data.uv_layers.new(name="tile")
    for p in o.data.polygons:
        n = p.normal
        axis = max(range(3), key=lambda i: abs(n[i]))
        for li in p.loop_indices:
            c = o.data.vertices[o.data.loops[li].vertex_index].co
            u, v = {0: (c.y, c.z), 1: (c.x, c.z), 2: (c.x, c.y)}[axis]
            uv.data[li].uv = (u / metres, v / metres)
    o.data.uv_layers.active = uv


def export(name, how, fast):
    import share_textures
    share_textures.MODELS = OUT / "models"
    o = joined(name)
    size = how.get("bake")
    if size:
        size = size // 4 if fast else size
        image = atlas(o, name, size, how.get("shade", 0.6), fast, how.get("lit"), how.get("ambient", 1.0), how.get("glow", {}))
        keep, corners = "atlas", False
    else:
        image = bpy.data.images.load(str(OUT / "textures" / f"{how['tile']}.jpg"))
        if not how.get("laid"):
            tiled(o, how.get("metres", 4))
        keep, corners = "tile", True
    glows = how.get("glow", {})
    # One game material for each strength of glow, all with the one picture.
    strengths = [glows.get(m.name, 0) for m in o.data.materials]
    kinds = sorted(set(strengths))
    slots = [kinds.index(strengths[p.material_index]) for p in o.data.polygons]
    o.data.materials.clear()
    for kind in kinds:
        o.data.materials.append(game_material(f"{name}-glow" if kind else name, image, kind, keep, corners, how.get("rough", 0.9), how.get("two_sided", False)))
    o.data.polygons.foreach_set("material_index", slots)
    for layer in [u.name for u in o.data.uv_layers if u.name != keep]:
        o.data.uv_layers.remove(o.data.uv_layers[layer])
    if not corners:
        for a in [a.name for a in o.data.color_attributes]:
            o.data.color_attributes.remove(o.data.color_attributes[a])
    o.data.calc_loop_triangles()
    count = len(o.data.loop_triangles)
    # Empty nodes the game looks for by name (fx-fire: `fire.rs`) go along.
    for mark in bpy.context.scene.objects:
        if mark.type == "EMPTY":
            mark.select_set(True)
    path = OUT / "models" / f"{name}.glb"
    path.parent.mkdir(parents=True, exist_ok=True)
    (path.parent / "textures").mkdir(exist_ok=True)
    bpy.ops.export_scene.gltf(filepath=str(path), export_format="GLB", use_selection=True, export_image_format="JPEG", export_jpeg_quality=88,
                              export_animations=False, export_vertex_color="ACTIVE" if corners else "NONE", export_yup=True, export_apply=False)
    share_textures.share(path)
    low = [min(v.co[i] for v in o.data.vertices) for i in range(3)]
    high = [max(v.co[i] for v in o.data.vertices) for i in range(3)]
    manifest = OUT / "models/models.json"
    known = json.loads(manifest.read_text()) if manifest.exists() else {}
    known[name] = {"triangles": count, "size": [round(b - a, 2) for a, b in zip(low, high)], "script": how["script"], "picture": size or how["tile"]}
    manifest.write_text(json.dumps(dict(sorted(known.items())), indent=1) + "\n", newline="\n")
    print("PART", name, count, "triangles", path.stat().st_size // 1024, "KB")


def prune():
    """Deletes the pictures that no model uses any more."""
    import share_textures
    models = OUT / "models"
    used = {Path(uri).name for path in models.glob("*.glb") for uri in share_textures.referenced(path)[1]}
    for picture_file in (models / "textures").iterdir():
        if picture_file.name not in used:
            picture_file.unlink()


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    wanted, fast = [a for a in argv if not a.startswith("--")], "--fast" in argv
    sys.path[:0] = [str(HERE), str(ROOT / "scripts/hub")]
    sys.modules["model_kit"] = sys.modules[__name__]
    for module in MODULES:
        if not (HERE / f"{module}.py").exists():
            continue
        for part, make in importlib.import_module(module).PARTS.items():
            if wanted and part not in wanted:
                continue
            start = time.time()
            bpy.ops.wm.read_factory_settings(use_empty=True)
            import addon_utils
            addon_utils.enable("cycles")
            addon_utils.enable("io_scene_gltf2")
            export(part, {"script": f"scripts/arenas/{module}.py", **make()}, fast)
            print("  took", round(time.time() - start, 1), "s")
    prune()

