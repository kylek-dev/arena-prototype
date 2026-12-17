"""Step 6: a kit GLB for the gates, built by the existing finished_kit stages from the fit.
A staging art workspace (OUT/stage) holds the body's kit directory: the existing kit's sources, textures and
intermediate files copied in (skin and textures are out of scope: they are the existing kit's), then the fitter's
pose, fit, eye and region files on top. Then, with PITBORN_ART pointing at the stage:
repose.py (when the sculpt's palms do not face in like the base), faces.py, brows.py, ear_fold.py, build_kit.py.
The real kits are only read.   python kit.py BODY  -> OUT/kit/<kit_id>.glb, kit.json"""
import json, os, shutil, subprocess, sys
from common import load_config, ART, FK

c = load_config(sys.argv[1]); out = c['out']; stage = out + 'stage/'
sys.path.insert(0, FK)
from bodies import BODIES
kb = BODIES[c['kit_body']]; kdir = stage + kb['build']; real = os.path.join(ART, kb['build'])
log = json.load(open(c['work'] + 'fit_log.json'))
need_repose = log['pose']['palms'] != 'in'
assert need_repose == kb['repose'], 'the sculpt\'s palms (%s) disagree with finished_kit/bodies.py repose=%s' % (log['pose']['palms'], kb['repose'])
if os.path.exists(stage): shutil.rmtree(stage)
os.makedirs(stage)
hair_dirs = {p.split('/')[0] for p in (kb['hair']['busts'], kb['hair']['pieces']) if p}   # the hair busts and built pieces, read only
for d in sorted({'character-sheets', 'build'} | hair_dirs):
    if os.path.exists(os.path.join(ART, d)): os.symlink(os.path.join(ART, d), stage + d)
if kb['layout_from']:                                                    # the reference kit, read only
    rb = BODIES[kb['layout_from']]['build']; os.symlink(os.path.join(ART, rb), stage + rb.rstrip('/'))
os.makedirs(kdir + 'out'); os.makedirs(kdir + 'qa'); os.symlink(real + 'src', kdir + 'src')
shutil.copytree(real + 'tex', kdir + 'tex'); shutil.copytree(real + 'work', kdir + 'work')
for f in ('pose.npz', 'fit.npz', 'fit_eyes.npz', 'eye_parts.npz', 'regions.npz', 'regions_report.json', 'target_clean.npz', 'eye_outline.json'):
    shutil.copy(c['work'] + f, kdir + 'work/' + f)
for f in ('fit_rest.npz', 'pose_rest.npz', 'face_morphs.npz', 'brows.npz', 'ear_fold.npz'):     # rebuilt below
    if os.path.exists(kdir + 'work/' + f): os.remove(kdir + 'work/' + f)
env = dict(os.environ, PITBORN_ART=stage.rstrip('/'), KIT_BODY=c['kit_body'])
py = os.environ.get('KIT_PYTHON', os.path.expanduser('~/dev/warrior/.venv/bin/python'))
for script in (['repose.py'] if need_repose else []) + ['faces.py', 'brows.py', 'ear_fold.py', 'build_kit.py']:
    r = subprocess.run([py, script], cwd=FK, env=env, capture_output=True, text=True)
    print('%s: %s' % (script, (r.stdout.strip().splitlines() or [''])[-1]))
    if r.returncode: sys.exit(r.stdout[-2000:] + r.stderr[-3000:])
os.makedirs(out + 'kit', exist_ok=True)
for f in os.listdir(kdir + 'out'): shutil.copy(kdir + 'out/' + f, out + 'kit/' + f)
print('kit:', ', '.join(sorted(os.listdir(out + 'kit'))))
