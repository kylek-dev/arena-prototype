"""Blender only: Cycles on the graphics card. Review renders never run on the CPU.

OptiX when it starts (about twice as fast as CUDA), else CUDA; Metal on a Mac. WSL ships only a stub of OptiX, so
`scripts/optix-wsl.sh` keeps the real libraries in ~/dev/optix-wsl (or PITBORN_OPTIX) and they are loaded here, before
Cycles first looks for them. They must match the Windows driver: after a driver update this says so and uses CUDA
until the script is run again. KIT_CYCLES_DEVICE=CUDA (or OPTIX) forces one."""
import ctypes
import os
import subprocess
import sys

import bpy

_ready = None


def _load_optix():
    """Loads WSL's missing OptiX libraries. Elsewhere the driver has its own."""
    if not os.path.exists('/usr/lib/wsl/lib/libcuda.so.1'):
        return True
    home = os.path.expanduser(os.environ.get('PITBORN_OPTIX', '~/dev/optix-wsl'))
    try:
        with open(os.path.join(home, 'windows-driver')) as f:
            made_for = f.read().strip()
        now = subprocess.run(['/usr/lib/wsl/lib/nvidia-smi', '--query-gpu=driver_version', '--format=csv,noheader'],
                             capture_output=True, text=True, timeout=20, check=True).stdout.split()[0]
        if now != made_for:
            raise OSError(f'made for Windows driver {made_for}, this is {now}')
        # Cycles asks for libnvoptix.so.1 by name and gets the one already loaded; it asks for the others the same way.
        names = sorted(n for n in os.listdir(home) if n.startswith(('libnvidia-gpucomp', 'libnvidia-rtcore')))
        for name in names + ['libnvoptix.so.1']:
            ctypes.CDLL(os.path.join(home, name), mode=ctypes.RTLD_GLOBAL)
        return True
    except (OSError, IndexError, subprocess.SubprocessError) as why:
        print(f'cycles_gpu: no OptiX, using CUDA ({why}); run scripts/optix-wsl.sh', flush=True)
        return False


def pick_device(scene):
    """Puts Cycles on the card and returns the kind used: OPTIX, CUDA or METAL."""
    global _ready
    forced = os.environ.get('KIT_CYCLES_DEVICE')
    kinds = [forced] if forced in ('CUDA', 'OPTIX') else ['METAL'] if sys.platform == 'darwin' else ['OPTIX', 'CUDA']
    if 'OPTIX' in kinds:
        if _ready is None:
            _ready = _load_optix()
        if not _ready:
            kinds.remove('OPTIX')
    p = bpy.context.preferences.addons['cycles'].preferences
    for kind in kinds:
        try:
            p.compute_device_type = kind
        except TypeError:  # this Blender was built without it
            continue
        p.get_devices()
        for d in p.devices:
            d.use = d.type == kind
        if any(d.use for d in p.devices):
            scene.cycles.device = 'GPU'
            print('cycles_gpu:', kind, flush=True)
            return kind
    raise AssertionError('no graphics card Cycles can use: refusing to render on the CPU')


def use_gpu(scene, samples=32):
    scene.render.engine = 'CYCLES'
    pick_device(scene)
    scene.cycles.samples = samples
    scene.cycles.use_denoising = False
