"""Renders the shield round the spell's picture on a cast bar no interrupt can stop.

    blender -b --factory-startup -P scripts/blender/cast_guard.py -- OUT.png

A shield-shaped frame in the cast bar art's black stone between two gold
rims, its middle open for the picture. Lit from the top left as the bar is.
Cropped to the shield, 128 px wide, it is assets/ui/cast-guard.webp
(assets/provenance/interface.md).
"""

import sys

import bpy
from mathutils import Vector

OUT = sys.argv[sys.argv.index("--") + 1]
WIDTH, HEIGHT = 1.0, 1.16

# Inset from the outline and height over the page, from outside to inside.
GOLD_OUTER = [(0.0, 0.0), (0.0, 0.07), (0.014, 0.11), (0.04, 0.116), (0.062, 0.09), (0.068, 0.05)]
STONE = [(0.068, 0.05), (0.078, 0.082), (0.1, 0.094), (0.135, 0.09), (0.15, 0.05)]
GOLD_INNER = [(0.15, 0.05), (0.158, 0.08), (0.172, 0.085), (0.188, 0.06), (0.194, 0.0)]


def bezier(a, b, c, d, n):
    for i in range(n):
        t = i / n
        u = 1 - t
        yield a * u**3 + b * 3 * u * u * t + c * 3 * u * t * t + d * t**3


def outline():
    """The right half from the top's point to the foot, mirrored to a loop."""
    w, h = WIDTH / 2, HEIGHT / 2
    v = lambda x, y: Vector((x, y))
    right = [
        *bezier(v(0, h), v(0.12 * w, 0.9 * h), v(0.55 * w, 0.84 * h), v(w, 0.86 * h), 40),
        *bezier(v(w, 0.86 * h), v(0.97 * w, 0.5 * h), v(1.03 * w, 0.2 * h), v(0.94 * w, -0.14 * h), 50),
        *bezier(v(0.94 * w, -0.14 * h), v(0.82 * w, -0.56 * h), v(0.4 * w, -0.82 * h), v(0, -h), 70),
        v(0, -h),
    ]
    return right + [v(-p.x, p.y) for p in reversed(right[1:-1])]


def inset(points, distance):
    """The loop drawn in by a distance; it runs clockwise, so out is on the left."""
    out = []
    n = len(points)
    for i, p in enumerate(points):
        a = (p - points[i - 1]).normalized()
        b = (points[(i + 1) % n] - p).normalized()
        na, nb = Vector((-a.y, a.x)), Vector((-b.y, b.x))
        m = (na + nb).normalized()
        out.append(p - m * distance / max(0.5, m.dot(na)))
    # A point drawn in across a corner's middle line stops at the corner.
    for c, p in enumerate(points):
        before, after = (p - points[c - 1]).normalized(), (points[(c + 1) % n] - p).normalized()
        if before.dot(after) > 0.95 or not distance:
            continue
        line = out[c] - p
        side = lambda q: line.x * (q.y - p.y) - line.y * (q.x - p.x)
        for step in (-1, 1):
            for k in range(1, 35):
                i = (c + step * k) % n
                if side(points[i]) * side(out[i]) <= 0:
                    out[i] = out[c].copy()
    return out


def band(name, points, profile, material):
    verts, faces, n = [], [], len(points)
    for d, z in profile:
        verts += [(q.x, q.y, z) for q in inset(points, d)]
    for r in range(len(profile) - 1):
        for i in range(n):
            j = (i + 1) % n
            faces.append((r * n + i, r * n + j, (r + 1) * n + j, (r + 1) * n + i))
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    mesh.materials.append(material)
    for face in mesh.polygons:
        face.use_smooth = True
    ob = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(ob)
    bpy.context.view_layer.objects.active = ob
    ob.select_set(True)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.mesh.normals_make_consistent(inside=False)
    bpy.ops.object.mode_set(mode="OBJECT")
    ob.select_set(False)
    return ob


def material(name, dark, light, metallic, rough, scale, bump):
    """Two tones broken up by noise, pits and dents by the same noise."""
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    bsdf = next(n for n in nodes if n.type == "BSDF_PRINCIPLED")
    place = nodes.new("ShaderNodeTexCoord")
    noise = nodes.new("ShaderNodeTexNoise")
    noise.inputs["Scale"].default_value = scale
    noise.inputs["Detail"].default_value = 6
    noise.inputs["Roughness"].default_value = 0.65
    links.new(place.outputs["Object"], noise.inputs["Vector"])
    ramp = nodes.new("ShaderNodeValToRGB")
    ramp.color_ramp.elements[0].position = 0.36
    ramp.color_ramp.elements[0].color = (*dark, 1)
    ramp.color_ramp.elements[1].position = 0.66
    ramp.color_ramp.elements[1].color = (*light, 1)
    links.new(noise.outputs[0], ramp.inputs[0])
    links.new(ramp.outputs[0], bsdf.inputs["Base Color"])
    dent = nodes.new("ShaderNodeBump")
    dent.inputs["Strength"].default_value = bump
    dent.inputs["Distance"].default_value = 0.03
    links.new(noise.outputs[0], dent.inputs["Height"])
    links.new(dent.outputs[0], bsdf.inputs["Normal"])
    bsdf.inputs["Metallic"].default_value = metallic
    bsdf.inputs["Roughness"].default_value = rough
    return mat


def light(name, at, size, power):
    data = bpy.data.lights.new(name, "AREA")
    data.size, data.energy = size, power
    ob = bpy.data.objects.new(name, data)
    ob.location = at
    ob.rotation_euler = (-Vector(at)).to_track_quat("-Z", "Y").to_euler()
    bpy.context.collection.objects.link(ob)


for ob in list(bpy.data.objects):
    bpy.data.objects.remove(ob)
gold = material("gold", (0.32, 0.14, 0.025), (0.95, 0.6, 0.2), 1.0, 0.36, 7, 0.35)
stone = material("stone", (0.03, 0.031, 0.036), (0.24, 0.24, 0.27), 0.25, 0.5, 11, 0.8)
loop = outline()
band("rim", loop, GOLD_OUTER, gold)
band("band", loop, STONE, stone)
band("lip", loop, GOLD_INNER, gold)
light("key", (-1.6, 1.9, 1.7), 1.2, 110)
light("fill", (1.8, -1.2, 2.2), 2.5, 14)

scene = bpy.context.scene
camera = bpy.data.cameras.new("camera")
camera.type, camera.ortho_scale = "ORTHO", 1.22
eye = bpy.data.objects.new("camera", camera)
eye.location = (0, 0, 4)
bpy.context.collection.objects.link(eye)
scene.camera = eye
world = scene.world or bpy.data.worlds.new("world")
scene.world = world
world.use_nodes = True
back = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
back.inputs[0].default_value = (0.3, 0.32, 0.38, 1)
back.inputs[1].default_value = 0.5
scene.render.engine = "CYCLES"
scene.cycles.samples = 128
scene.render.film_transparent = True
scene.render.resolution_x = scene.render.resolution_y = 1024
scene.view_settings.view_transform = "Standard"
scene.render.image_settings.file_format = "PNG"
scene.render.image_settings.color_mode = "RGBA"
scene.render.filepath = OUT
prefs = bpy.context.preferences.addons["cycles"].preferences
for kind in ("OPTIX", "CUDA"):
    try:
        prefs.compute_device_type = kind
        prefs.get_devices()
        if any(d.type == kind for d in prefs.devices):
            for d in prefs.devices:
                d.use = d.type == kind
            scene.cycles.device = "GPU"
            break
    except TypeError:
        continue
print("device", scene.cycles.device, prefs.compute_device_type)
bpy.ops.render.render(write_still=True)
