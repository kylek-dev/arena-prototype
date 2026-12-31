"""Pictures of a piece of gear, alone or worn, on the processor (never the graphics card).

blender -b --factory-startup -P shoot.py -- JOB.json

JOB: {"out": DIR, "samples": 48, "shots": [{"name", "size": [w, h], "view": VIEW, "piece": PIECE, "body": "human-female",
"hair": "Hair_Waves", "clip": "kit/Idle", "time": 0.5, "dense": false, "clay": false, "backdrop": 0.2}]}
VIEW: {"concept": [camera numbers of form.json]} or {"from": [x, y, z], "at": [x, y, z], "lens": 60}.
PIECE: {"mesh": low.npz, "maps": DIR, "follow": follow.json} or null; "extra": more meshes of the same kind."""
import json
import os
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import kitpose
from gearlib import use_gpu
from kitpose import Kit, G2B

job = json.load(open(sys.argv[sys.argv.index("--") + 1]))
os.makedirs(job["out"], exist_ok=True)
kits = {}
CLAY = [(.17, .17, .17), (.40, .24, .11), (.095, .012, .014), (.060, .030, .018), (.12, .11, .10), (.45, .38, .26), (.035, .042, .060)]


def kit(name):
    if name not in kits:
        kits[name] = Kit(name)
    return kits[name]


def mesh_object(name, v, f, st=None, mats=None, mat_of=None, smooth=True, sharp=None):
    me = bpy.data.meshes.new(name)
    f = np.asarray(f)
    if f.shape[1] == 4:
        tri = f[:, 2] == f[:, 3]
        n = np.where(tri, 3, 4)
        loops = f.ravel()[np.tile([True] * 4, len(f)) & ~(np.repeat(tri, 4) & (np.tile(np.arange(4), len(f)) == 3))]
        keep = ~(np.repeat(tri, 4) & (np.tile(np.arange(4), len(f)) == 3))
    else:
        n, loops, keep = np.full(len(f), 3), f.ravel(), np.ones(f.size, bool)
    me.vertices.add(len(v)); me.vertices.foreach_set("co", np.asarray(v, np.float32).ravel())
    me.loops.add(len(loops)); me.loops.foreach_set("vertex_index", loops.astype(np.int32))
    me.polygons.add(len(n)); me.polygons.foreach_set("loop_start", np.r_[0, np.cumsum(n)[:-1]].astype(np.int32))
    if st is not None:
        uv = me.uv_layers.new(name="UVMap")
        uv.data.foreach_set("uv", st.reshape(-1, 2)[keep].astype(np.float32).ravel())
    for m in mats or []:
        me.materials.append(m)
    if mat_of is not None:
        me.polygons.foreach_set("material_index", np.asarray(mat_of, np.int32))
    me.update(calc_edges=True)
    me.validate()
    if smooth:
        me.shade_smooth()
        if sharp:                                    # unbaked: hard edges as the bake will show them
            me.set_sharp_from_angle(angle=sharp)
    ob = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(ob)
    return ob


def image_node(nt, path, data):
    n = nt.nodes.new("ShaderNodeTexImage")
    n.image = bpy.data.images.load(path, check_existing=True)
    if data:
        n.image.colorspace_settings.name = "Non-Color"
    return n


def principled(name, rgb=(.5, .5, .5), rough=.5, metal=0.):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    b.inputs["Base Color"].default_value = (*rgb, 1)
    b.inputs["Roughness"].default_value = rough
    b.inputs["Metallic"].default_value = metal
    return m, b


def painted(maps, tag=""):
    """The piece's one material: colour, normal, and occlusion, roughness, metal in one map (glTF's order)."""
    m, b = principled("gear")
    nt = m.node_tree
    c = image_node(nt, os.path.join(maps, f"color{tag}.png"), False)
    o = image_node(nt, os.path.join(maps, f"orm{tag}.png"), True)
    n = image_node(nt, os.path.join(maps, f"normal{tag}.png"), True)
    s = nt.nodes.new("ShaderNodeSeparateColor")
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(c.outputs[0], b.inputs["Base Color"])
    nt.links.new(o.outputs[0], s.inputs[0])
    nt.links.new(s.outputs[1], b.inputs["Roughness"])
    nt.links.new(s.outputs[2], b.inputs["Metallic"])
    nt.links.new(n.outputs[0], nm.inputs["Color"])
    nt.links.new(nm.outputs[0], b.inputs["Normal"])
    return m


def tiled(m, b, tile):
    """An unbaked material's small pattern (mail): a gray height picture laid round the trunk, `size` metres a tile, so that it
    rides on the piece's rest shape."""
    nt = m.node_tree
    rest = nt.nodes.new("ShaderNodeAttribute")
    rest.attribute_name = "laid"
    im = image_node(nt, tile["image"], True)
    nt.links.new(rest.outputs["Vector"], im.inputs[0])
    bump = nt.nodes.new("ShaderNodeBump")
    bump.inputs["Distance"].default_value = tile.get("deep", .002)
    nt.links.new(im.outputs[0], bump.inputs["Height"])
    nt.links.new(bump.outputs[0], b.inputs["Normal"])
    mix = nt.nodes.new("ShaderNodeMix")
    mix.data_type = "RGBA"
    col = [i for i in mix.inputs if i.type == "RGBA"]
    col[0].default_value = (.004, .004, .004, 1)
    col[1].default_value = b.inputs["Base Color"].default_value[:]
    nt.links.new(im.outputs[0], mix.inputs[0])
    nt.links.new([o for o in mix.outputs if o.type == "RGBA"][0], b.inputs["Base Color"])


def creviced(m, b, rgb, far=.012):
    """An unbaked material's hollows in another color (verdigris in a shell's furrows)."""
    nt = m.node_tree
    ao = nt.nodes.new("ShaderNodeAmbientOcclusion")
    ao.inputs["Distance"].default_value = far
    r = nt.nodes.new("ShaderNodeMapRange")
    r.inputs["From Min"].default_value, r.inputs["From Max"].default_value = .55, .92
    mix = nt.nodes.new("ShaderNodeMix")
    mix.data_type = "RGBA"
    col = [i for i in mix.inputs if i.type == "RGBA"]
    col[0].default_value, col[1].default_value = (*rgb, 1), b.inputs["Base Color"].default_value[:]
    nt.links.new(ao.outputs["AO"], r.inputs["Value"])
    nt.links.new(r.outputs[0], mix.inputs[0])
    nt.links.new([o for o in mix.outputs if o.type == "RGBA"][0], b.inputs["Base Color"])


def lay(ob, v, size, y0=.045, r=.15):
    """`laid`: every point's place on that pattern."""
    me = ob.data
    a = me.attributes.new("laid", "FLOAT_VECTOR", "CORNER")
    i, n, s = np.zeros(len(me.loops), int), np.zeros(len(me.polygons), int), np.zeros(len(me.polygons), int)
    me.loops.foreach_get("vertex_index", i); me.polygons.foreach_get("loop_total", n); me.polygons.foreach_get("loop_start", s)
    g = np.arctan2(v[:, 0], y0 - v[:, 1])[i]
    first = np.repeat(g[s], n)
    g = first + (g - first + np.pi) % (2 * np.pi) - np.pi        # no face runs back round her where the angle starts again
    p = np.c_[g * r / size[0], v[i, 2] / size[1], 0 * g]
    a.data.foreach_set("vector", p.astype(np.float32).ravel())


def glb_material(path):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=path)
    new = [o for o in bpy.data.objects if o not in before]
    m = next(o for o in new if o.type == "MESH").data.materials[0]
    for o in new:
        bpy.data.objects.remove(o)
    return m


def clear():
    for o in list(bpy.data.objects):
        if not o.get("stage"):
            bpy.data.objects.remove(o)


bodies = {}


def body(name, hair, clip, time, extra, tuck=None):
    """The kit's own meshes and materials, its vertices put where the game would have them."""
    k = kit(name)
    if name not in bodies:
        before = set(bpy.data.objects)
        bpy.ops.import_scene.gltf(filepath=os.path.join(kitpose.KITS, k.id, k.id + ".glb"))
        new = [o for o in bpy.data.objects if o not in before]
        bodies[name] = {o.name.split(".")[0]: o.data for o in new if o.type == "MESH"}
        for o in new:
            bpy.data.objects.remove(o)
        for me in bodies[name].values():
            me.use_fake_user = True
    L = k.local(clip, time)
    M = k.skinning(L, extra)
    want = kitpose.REGIONS + ["Eyes", "Eyelids", "Brows_Natural"] + ([hair] if hair else [])
    if hair and hair + "_Scalp" in bodies[name]:
        want.append(hair + "_Scalp")
    for part, me in bodies[name].items():
        if part not in want or part not in k.at:
            continue
        v, _ = k.posed(part, M)
        assert len(v) == len(me.vertices), (part, len(v), len(me.vertices))
        me = me.copy()
        if tuck and part.startswith("Hair_"):          # held by a lowered hood
            v, kept = k.posed(part, M, tuck)
            kept = {tuple(sorted(x)) for x in kept.tolist()}
            cut = bmesh.new()
            cut.from_mesh(me)
            bmesh.ops.delete(cut, geom=[f for f in cut.faces if tuple(sorted(q.index for q in f.verts)) not in kept], context="FACES_ONLY")
            cut.to_mesh(me)
            cut.free()
        if me.shape_keys:
            o = bpy.data.objects.new(part, me)
            o.shape_key_clear()
            bpy.data.objects.remove(o)
        me.vertices.foreach_set("co", v.astype(np.float32).ravel())
        me.normals_split_custom_set_from_vertices(np.zeros((len(v), 3), np.float32)) if False else None
        me.update()
        ob = bpy.data.objects.new(part, me)
        bpy.context.scene.collection.objects.link(ob)
        if part.startswith("Hair") and me.materials:
            for m in me.materials:
                b = next((n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED"), None)
                if b and not m.get("dyed") and job.get("hair_color"):
                    m["dyed"] = 1
                    link = b.inputs["Base Color"].links
                    mix = m.node_tree.nodes.new("ShaderNodeMix")
                    mix.data_type, mix.blend_type = "RGBA", "MULTIPLY"
                    mix.inputs[0].default_value = 1
                    col = [i for i in mix.inputs if i.type == "RGBA"]
                    col[1].default_value = (*job["hair_color"], 1)
                    if link:
                        m.node_tree.links.new(link[0].from_socket, col[0])
                    m.node_tree.links.new([o_ for o_ in mix.outputs if o_.type == "RGBA"][0], b.inputs["Base Color"])
    return M


def worn(d, M):
    """A piece's vertices moved by the joints it rides."""
    v = d["v"] @ G2B[:3, :3]                      # to glTF space
    A = np.stack([M[str(n)] for n in d["joints"]])[:, :3]
    w = d["carry"] / d["carry"].sum(1, keepdims=True)
    return np.einsum("vk,kij,vj->vi", w, A, np.c_[v, np.ones(len(v))]) @ G2B[:3, :3].T


def stage():
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"
    use_gpu(sc)
    sc.cycles.samples = job.get("samples", 48)
    sc.cycles.use_denoising = True
    sc.cycles.denoiser = "OPENIMAGEDENOISE"
    sc.view_settings.view_transform = job.get("transform", "Standard")
    sc.view_settings.look = "None"
    w = bpy.data.worlds.new("w")
    sc.world = w
    w.use_nodes = True
    nt = w.node_tree
    bg = next(n for n in nt.nodes if n.type == "BACKGROUND")
    # a plain studio: soft gray round about, bright above
    g = nt.nodes.new("ShaderNodeTexGradient")
    tc = nt.nodes.new("ShaderNodeTexCoord")
    mp = nt.nodes.new("ShaderNodeMapping")
    mp.vector_type = "TEXTURE" if False else "POINT"
    mp.inputs["Rotation"].default_value = (0, np.pi / 2, 0)
    mp.inputs["Location"].default_value = (.5, 0, 0)
    mp.inputs["Scale"].default_value = (.5, .5, .5)
    r = nt.nodes.new("ShaderNodeValToRGB")
    r.color_ramp.elements[0].color = (.75, .78, .84, 1)
    r.color_ramp.elements[1].color = (.10, .095, .09, 1)
    e = r.color_ramp.elements.new(.48)
    e.color = (.20, .20, .21, 1)
    nt.links.new(tc.outputs["Generated"], mp.inputs[0])
    nt.links.new(mp.outputs[0], g.inputs[0])
    nt.links.new(g.outputs[0], r.inputs[0])
    nt.links.new(r.outputs[0], bg.inputs[0])
    bg.inputs[1].default_value = job.get("world", .9)
    sc.render.film_transparent = True
    for name, frm, size, power, col in job.get("lights", [
            ("key", (.55, -1.5, 2.9), .7, 46, (1, .97, .92)), ("fill", (-1.9, -1.3, 1.5), 1.3, 14, (.85, .92, 1)),
            ("rim", (-1.2, 1.6, 2.5), .8, 34, (.9, .95, 1)), ("low", (.9, -1.2, .7), 1.0, 5, (1, .95, .9))]):
        l = bpy.data.lights.new(name, "AREA")
        l.size, l.energy, l.color = size, power, col
        o = bpy.data.objects.new(name, l)
        o["stage"] = 1
        o.location = frm
        o.rotation_euler = (Vector((-.2, .05, 1.35)) - Vector(frm)).to_track_quat("-Z", "Y").to_euler()
        sc.collection.objects.link(o)
    c = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    c["stage"] = 1
    sc.collection.objects.link(c)
    sc.camera = c
    return sc, c


def aim(cam, view, size):
    cam.data.sensor_fit = "HORIZONTAL"
    cam.data.sensor_width = 36
    cam.data.clip_start = .01
    cam.data.shift_x = cam.data.shift_y = 0
    if "concept" in view:
        az, el, roll, dist, foc, u0, v0, tx, ty, tz = view["concept"]
        d = np.array([-np.sin(az) * np.cos(el), -np.cos(az) * np.cos(el), np.sin(el)])
        right = np.array([np.cos(az), -np.sin(az), 0])
        up = np.cross(d, right)
        up = up if up[2] > 0 else -up
        r2, u2 = np.cos(roll) * right + np.sin(roll) * up, -np.sin(roll) * right + np.cos(roll) * up
        m = np.eye(4)
        m[:3, 0], m[:3, 1], m[:3, 2], m[:3, 3] = r2, u2, d, np.array([tx, ty, tz]) + d * dist
        cam.matrix_world = Matrix(m.tolist())
        cam.data.lens = foc / 1024 * 36
        cam.data.shift_x, cam.data.shift_y = (512 - u0) / 1024, (v0 - 512) / 1024
    else:
        f, a = Vector(view["from"]), Vector(view["at"])
        cam.matrix_world = Matrix.Translation(f) @ (a - f).to_track_quat("-Z", "Y").to_matrix().to_4x4()
        cam.data.lens = view.get("lens", 60)


bpy.ops.wm.read_factory_settings(use_empty=True)
sc, cam = stage()
painted_of = {}
for shot in job["shots"]:
    clear()
    extra, joints = [], None
    p = shot.get("piece", job.get("piece"))
    if p and p.get("follow"):
        own = json.load(open(p["follow"]))
        extra = own["joints"]
    hidden = set(shot.get("hide_body", []))
    M = body(shot["body"], shot.get("hair"), shot.get("clip"), shot.get("time", 0.), extra, shot.get("tuck")) if shot.get("body") else None
    if M and p and p.get("follow") and "drape" in own:             # a long coat hangs in a net that lives through the clip
        sys.path.append(os.path.join(os.path.dirname(os.path.abspath(__file__)), "necromancer"))
        import drape
        M.update(drape.moment(kit(shot["body"]), own["drape"], shot.get("clip"), shot.get("time", 0.)))
    for part in hidden:
        if part in bpy.data.objects:
            bpy.data.objects.remove(bpy.data.objects[part])
    for q in ([p] if p else []) + shot.get("extra", []):
        files = q["mesh"] if isinstance(q["mesh"], list) else [q["mesh"]]
        for path in files:
            d = np.load(path)
            v = worn(d, M) if M and "carry" in d else d["v"]
            d = dict(d)
            if q.get("hide"):                              # parts another piece covers
                off = [i for i, n in enumerate(d["names"]) if any(str(n).startswith(h) for h in q["hide"])]
                keep = ~np.isin(d["part"][d["f"][:, 0]], off)
                if "under" in d:
                    keep &= ~np.isin(d["under"], [int(h[1:]) for h in q["hide"] if h.startswith(":")] or [-1])
                d.update({x: d[x][keep] for x in ("f", "st", "mat")})
            if q.get("maps") and "st" in d:
                key = (q["maps"], q.get("tag", ""))
                if key not in painted_of:
                    painted_of[key] = painted(*key)
                m = painted_of[key]
                if m.name not in bpy.data.materials:
                    m = painted_of[key] = painted(*key)
                mesh_object("piece", v, d["f"], d["st"], [m])
            else:
                metal = job.get("clay_metal", (0, 1))
                mats = [principled(f"c{i}", c, .42 if i in metal else .6, .85 if i in metal else 0) for i, c in enumerate(job.get("clay") or CLAY)]
                tiles = job.get("clay_tiles", {})
                for i, t in tiles.items():
                    tiled(*mats[int(i)], t)
                for i, c in job.get("clay_hollows", {}).items():
                    creviced(*mats[int(i)], c)
                mats = [m for m, _ in mats]
                mat = d["mat"] if len(d["mat"]) == len(d["f"]) else d["mat"][d["f"][:, 0]]
                ob = mesh_object("piece", v, d["f"], d["st"] if "st" in d else None, mats, mat, sharp=1.0)
                for t in tiles.values():
                    lay(ob, d["v"], t["size"])
    sc.render.resolution_x, sc.render.resolution_y = shot.get("size", [1024, 1024])
    aim(cam, shot["view"], shot.get("size"))
    sc.render.filepath = os.path.join(job["out"], shot["name"] + ".png")
    bpy.ops.render.render(write_still=True)
    print("SHOT", sc.render.filepath, flush=True)
