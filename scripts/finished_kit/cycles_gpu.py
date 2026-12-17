"""Blender only: Cycles on the GPU through CUDA (OptiX fails to start in WSL). Review renders never run on the CPU."""
import bpy


def use_gpu(scene, samples=32):
    p = bpy.context.preferences.addons['cycles'].preferences
    p.compute_device_type = 'CUDA'; p.get_devices()
    for d in p.devices: d.use = d.type == 'CUDA'
    assert any(d.use for d in p.devices), 'no CUDA device: refusing to render on the CPU'
    scene.render.engine = 'CYCLES'; scene.cycles.device = 'GPU'; scene.cycles.samples = samples
    scene.cycles.use_denoising = False
