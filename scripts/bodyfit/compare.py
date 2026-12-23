"""Side by side: the raw head target vs the fitted kit's face, same cameras (front, three-quarter), game tints.
python compare.py BODY [OUT.png]  (a body with a separate head target)  -> ART/bodyfit/compare_<head>.png"""
import json, os, subprocess, sys
import numpy as np
from PIL import Image, ImageDraw
from common import load_config, ART, FK, HERE

c = load_config(sys.argv[1]); W = c['work']; ht = np.load(W + 'head_target.npz')
out_png = sys.argv[2] if len(sys.argv) > 2 else os.path.join(ART, 'bodyfit', 'compare_%s.png' % os.path.splitext(os.path.basename(c['head_target']))[0])
ids = ht['lm_ids'].tolist(); P = ht['lm_p']
centre = (P[ids.index(168)] if 168 in ids else P.mean(0)) + np.array([0, 0, -0.025])      # between the eyes, a little lower
lin = lambda x: np.where(np.asarray(x) <= 0.04045, np.asarray(x) / 12.92, ((np.asarray(x) + 0.055) / 1.055) ** 2.4)
hexrgb = lambda h: np.array([int(h[i:i + 2], 16) / 255 for i in (1, 3, 5)])
DARK_BROWN = '#342215'                                                    # the hair-dark-brown of before ADR 0181 (eyes 'brown' and hair 'dark-brown')
HAIR = {'black': '#141210', 'dark-brown': '#342215', 'brown': '#5a3c23', 'chestnut': '#6f381b', 'auburn': '#833217', 'ginger': '#b35a23',
        'strawberry': '#c38359', 'blonde': '#c3a361', 'platinum': '#d7cfb2', 'grey': '#878784', 'white': '#ebebe5'}   # docs/palette.json grave-hair-* (everybody's before ADR 0181)
hp_ = json.load(open(c['out'] + 'head/headpaint.json')); bc_ = np.array(hp_.get('brow_colour') or hexrgb(DARK_BROWN))
brow_swatch = min(HAIR, key=lambda k: np.linalg.norm(hexrgb(HAIR[k]) - bc_))            # the hair colour a player would pick for these brows
tints = {'Eye_Iris': (lin(hexrgb(DARK_BROWN)) / lin([0.53, 0.53, 0.52])).tolist(),      # the kit's default eyes 'brown'; irisAtlas (web/src/domain/appearance.ts)
         'Brows': (lin(hexrgb(HAIR[brow_swatch])) / lin([0.78, 0.78, 0.76])).tolist()}  # hairAtlas
tmp = c['out'] + 'compare/'; os.makedirs(tmp, exist_ok=True)
args = dict(kit=c['out'] + 'kit/' + [f for f in os.listdir(c['out'] + 'kit') if f.endswith('.glb')][0], head=os.path.join(ART, c['head_target']),
            brows='Brows_Natural' if (c.get('head_hook') or {}).get('brows') == 'layer' else 'none', head_tf=c['out'] + 'head/work/transform.json', align=ht['align'].tolist(), centre=centre.tolist(), out=tmp, tints=tints, finished_kit=FK)
r = subprocess.run([os.path.expanduser('~/dev/blender-5.3/blender'), '-b', '--factory-startup', '--python-exit-code', '1', '-P', os.path.join(HERE, 'render_compare.py'), '--', json.dumps(args)],
                   capture_output=True, text=True)
if r.returncode: sys.exit(r.stdout[-3000:] + r.stderr[-2000:])
tiles = [[Image.open(tmp + 'cmp_%s_%s.png' % (k, v)).convert('RGB') for k in ('raw', 'kit')] for v in ('front', 'threequarter')]
w, h = tiles[0][0].size; sheet = Image.new('RGB', (2 * w, 2 * h + 30), (20, 20, 22)); d = ImageDraw.Draw(sheet)
d.text((10, 8), 'raw head target (%s)' % os.path.basename(c['head_target']), fill=(230, 230, 230)); d.text((w + 10, 8), 'fitted kit (%s), game tints: eyes brown; %s' % (c['name'], 'brow layer tinted ' + brow_swatch if (c.get('head_hook') or {}).get('brows') == 'layer' else 'brows painted in the skin, brow layer None'), fill=(230, 230, 230))
for j, row in enumerate(tiles):
    for i, im in enumerate(row): sheet.paste(im, (i * w, 30 + j * h))
sheet.save(out_png); print('compare sheet: %s (brow swatch %s for measured brow colour %s)' % (out_png, brow_swatch, bc_.round(3)))
