"""Reads the full model and closes the seams its file cut into it."""

import os

import bmesh
import bpy

ART = os.environ['GHOUL_ART']
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=ART + '/ghoul-meshy.glb')
body = next(one for one in bpy.data.objects if one.type == 'MESH')
mesh = bmesh.new()
mesh.from_mesh(body.data)
bmesh.ops.remove_doubles(mesh, verts=mesh.verts, dist=1e-6)
print('faces', len(mesh.faces), 'open edges', sum(edge.is_boundary for edge in mesh.edges))
mesh.to_mesh(body.data)
bpy.ops.wm.save_as_mainfile(filepath=ART + '/work/high.blend')
