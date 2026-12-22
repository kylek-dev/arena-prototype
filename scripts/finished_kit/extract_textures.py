"""Extract the embedded textures of the raw Meshy GLBs into src/ (read-only on the downloads).
A body without a rigged low export (BODY['low'] is None) has only the dense model's textures."""
import json, os, struct, sys, io
from PIL import Image
from bodies import BODY, KIT, RAW
D = RAW
OUT = KIT + 'src/'
for name, tag in ((BODY['low'], 'low'), (BODY['dense'], 'dense')):
    if name is None: continue
    f = open(D + name, 'rb'); f.read(12); clen, _ = struct.unpack('<II', f.read(8)); g = json.loads(f.read(clen)); f.read(8); bin0 = f.tell()
    m = g['materials'][0]; pbr = m['pbrMetallicRoughness']
    role = {pbr['baseColorTexture']['index']: 'basecolor'}
    if 'normalTexture' in m: role[m['normalTexture']['index']] = 'normal'
    if 'metallicRoughnessTexture' in pbr: role[pbr['metallicRoughnessTexture']['index']] = 'orm'
    for ti, t in enumerate(g['textures']):
        bv = g['bufferViews'][g['images'][t['source']]['bufferView']]; f.seek(bin0 + bv.get('byteOffset', 0)); b = f.read(bv['byteLength'])
        im = Image.open(io.BytesIO(b)); p = f'{OUT}{tag}_{role[ti]}.png'; im.save(p); print(p, im.size, im.mode)
        if role[ti] == 'basecolor':
            im.convert('RGB').resize((1024, 1024), Image.LANCZOS).save(f'{OUT}{tag}_basecolor_preview.png')
