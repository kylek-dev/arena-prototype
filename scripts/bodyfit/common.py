"""Shared pieces of the body fitter: config loading, paths, the sculpt in work space.

Work space is the finished kit's (scripts/finished_kit/kitlib.py): Blender axes, Z up, the character faces -Y,
its left on +X, metres, soles at z = 0, scaled to the body's height from the YAML file.
Config = bodies/defaults.yaml, overlaid by bodies/<name>.yaml (a dict merge, key by key)."""
import hashlib, glob, io, json, os, struct, sys
import numpy as np
import yaml

HERE = os.path.dirname(os.path.abspath(__file__))
FK = os.path.join(HERE, '..', 'finished_kit')
sys.path.insert(0, FK)
from gltfkit import read_glb, accessor          # noqa: E402  (finished_kit helpers)

ART = os.environ.get('PITBORN_ART', os.path.expanduser('~/pitborn-art'))


def merge(a, b):
    out = dict(a)
    for k, v in (b or {}).items():
        out[k] = merge(out[k], v) if isinstance(v, dict) and isinstance(out.get(k), dict) else v
    return out


def load_config(name):
    d = yaml.safe_load(open(os.path.join(HERE, 'bodies', 'defaults.yaml')))
    b = yaml.safe_load(open(os.path.join(HERE, 'bodies', name + '.yaml')))
    for sec in ('gates', 'landmark_overrides', 'solver'):               # every override of a default needs a reason
        for k, v in (b.get(sec) or {}).items():
            if sec != 'solver' and not (isinstance(v, dict) and v.get('reason')):
                raise SystemExit(f'{name}.yaml: {sec}.{k} overrides without a reason:')
    c = merge(d, b); c['name'] = name
    c['out'] = os.path.join(ART, 'bodyfit', name) + '/'
    c['work'] = c['out'] + 'work/'
    os.makedirs(c['work'], exist_ok=True)
    c['sculpt'] = os.path.join(ART, c['sculpt'])
    return c


def base_path(p):
    """Base-side data: files in scripts/bodyfit/base, or (big arrays) in the art workspace."""
    return os.path.join(HERE, 'base', p) if not p.startswith('art:') else os.path.join(ART, p[4:])


def code_hash():
    h = hashlib.sha256()
    for f in sorted(glob.glob(os.path.join(HERE, '*.py')) + glob.glob(os.path.join(HERE, 'base', '*')) + [os.path.join(HERE, 'bodies', 'defaults.yaml')]):
        h.update(os.path.basename(f).encode()); h.update(open(f, 'rb').read())
    return h.hexdigest()[:16]


def gltf_to_blender(p):
    p = np.asarray(p, np.float64)
    return np.stack([p[..., 0], -p[..., 2], p[..., 1]], -1)


def sculpt_transform(P_blender, height):
    """Uniform scale to the body height, soles on z = 0, centred in x. Returns (scale, offset)."""
    lo, hi = P_blender.min(0), P_blender.max(0)
    s = height / (hi[2] - lo[2])
    off = np.array([-(lo[0] + hi[0]) / 2 * s, 0.0, -lo[2] * s])
    return s, off


def load_sculpt(path):
    """First primitive of a GLB in Blender axes: positions, uvs, triangles, and the base colour image (PIL)."""
    g, buf = read_glb(path)
    pr = g['meshes'][0]['primitives'][0]
    P = gltf_to_blender(accessor(g, buf, pr['attributes']['POSITION']).astype(np.float64))
    UV = accessor(g, buf, pr['attributes']['TEXCOORD_0']).astype(np.float64)
    F = accessor(g, buf, pr['indices']).reshape(-1, 3).astype(np.int64)
    from PIL import Image
    m = g['materials'][pr.get('material', 0)]
    t = g['textures'][m['pbrMetallicRoughness']['baseColorTexture']['index']]
    bv = g['bufferViews'][g['images'][t['source']]['bufferView']]
    o = bv.get('byteOffset', 0)
    img = Image.open(io.BytesIO(bytes(buf[o:o + bv['byteLength']]))).convert('RGB')
    return P, UV, F, img


def unit(v):
    v = np.asarray(v, float); return v / np.linalg.norm(v, axis=-1, keepdims=True)


def save_json(path, obj):
    def conv(o):
        if isinstance(o, np.ndarray): return o.tolist()
        if isinstance(o, (np.floating,)): return float(o)
        if isinstance(o, (np.integer,)): return int(o)
        if isinstance(o, (np.bool_,)): return bool(o)
        raise TypeError(type(o))
    json.dump(obj, open(path, 'w'), indent=1, default=conv)
