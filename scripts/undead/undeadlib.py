"""GLB access and UV-space baking for the undead kits (runs in Blender's Python).

The undead bodies are made from the finished human kits
(`assets/characters/kits/meshy-human-*`): same skeleton, clips, regions,
sockets, morph targets and UV layout; a gaunter mesh and new paint.
"""
import json
import struct

import numpy as np

CT = {5126: np.float32, 5125: np.uint32, 5123: np.uint16, 5121: np.uint8}
NC = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4, 'MAT4': 16}


class Glb:
    """A GLB whose accessors and images can be read and replaced."""

    def __init__(self, path):
        data = open(path, 'rb').read()
        length = struct.unpack('<I', data[12:16])[0]
        self.g = json.loads(data[20:20 + length])
        at = 20 + length
        size = struct.unpack('<I', data[at:at + 4])[0]
        self.buf = bytes(data[at + 8:at + 8 + size])
        # bufferView index -> replacement bytes
        self.views = {}

    def view_bytes(self, index):
        if index in self.views:
            return self.views[index]
        view = self.g['bufferViews'][index]
        start = view.get('byteOffset', 0)
        return self.buf[start:start + view['byteLength']]

    def accessor(self, index):
        a = self.g['accessors'][index]
        dt = np.dtype(CT[a['componentType']])
        n = NC[a['type']]
        view = self.g['bufferViews'][a['bufferView']]
        raw = self.view_bytes(a['bufferView'])
        stride = view.get('byteStride', dt.itemsize * n)
        off = a.get('byteOffset', 0)
        if stride == dt.itemsize * n:
            arr = np.frombuffer(raw[off:off + a['count'] * stride], dt).reshape(a['count'], n)
        else:
            rows = np.frombuffer(raw[off:off + a['count'] * stride], np.uint8).reshape(a['count'], stride)
            arr = rows[:, :dt.itemsize * n].copy().view(dt).reshape(a['count'], n)
        if a.get('normalized'):
            arr = arr.astype(np.float32) / np.iinfo(dt).max
        return arr.copy()

    def set_positions(self, index, values):
        """Replace a tightly packed float VEC3 accessor's values (bounds too)."""
        a = self.g['accessors'][index]
        view = self.g['bufferViews'][a['bufferView']]
        assert a['componentType'] == 5126 and a['type'] == 'VEC3'
        assert view.get('byteStride', 12) == 12
        raw = bytearray(self.view_bytes(a['bufferView']))
        off = a.get('byteOffset', 0)
        chunk = np.asarray(values, np.float32).tobytes()
        raw[off:off + len(chunk)] = chunk
        self.views[a['bufferView']] = bytes(raw)
        a['min'] = [float(v) for v in np.min(values, 0)]
        a['max'] = [float(v) for v in np.max(values, 0)]

    def image_index(self, name):
        return next(i for i, im in enumerate(self.g['images']) if im.get('name') == name)

    def image_bytes(self, name):
        return self.view_bytes(self.g['images'][self.image_index(name)]['bufferView'])

    def set_image(self, name, data, mime):
        image = self.g['images'][self.image_index(name)]
        self.views[image['bufferView']] = data
        image['mimeType'] = mime

    def material(self, name):
        return next(m for m in self.g['materials'] if m['name'] == name)

    def save(self, path):
        out = bytearray()
        for i, view in enumerate(self.g['bufferViews']):
            data = self.view_bytes(i)
            while len(out) % 4:
                out += b'\0'
            view['byteOffset'] = len(out)
            view['byteLength'] = len(data)
            out += data
        while len(out) % 4:
            out += b'\0'
        self.g['buffers'] = [{'byteLength': len(out)}]
        js = json.dumps(self.g, separators=(',', ':')).encode()
        while len(js) % 4:
            js += b' '
        head = struct.pack('<III', 0x46546C67, 2, 12 + 8 + len(js) + 8 + len(out))
        blob = head + struct.pack('<II', len(js), 0x4E4F534A) + js
        blob += struct.pack('<II', len(out), 0x004E4942) + bytes(out)
        open(path, 'wb').write(blob)


def local_matrix(node):
    if 'matrix' in node:
        return np.array(node['matrix']).reshape(4, 4).T
    x, y, z, w = node.get('rotation', [0, 0, 0, 1])
    r = np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                  [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                  [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])
    m = np.eye(4)
    m[:3, :3] = r * np.array(node.get('scale', [1, 1, 1]))
    m[:3, 3] = node.get('translation', [0, 0, 0])
    return m


def joints(glb):
    """Bind-pose world position of every joint of the first skin, by name,
    and each joint's children (names)."""
    g = glb.g
    skin = g['skins'][0]
    inverse = glb.accessor(skin['inverseBindMatrices']).reshape(-1, 4, 4).transpose(0, 2, 1)
    names = [g['nodes'][j]['name'] for j in skin['joints']]
    at = {n: np.linalg.inv(m)[:3, 3] for n, m in zip(names, inverse)}
    kids = {}
    for j in skin['joints']:
        kids[g['nodes'][j]['name']] = [g['nodes'][c]['name'] for c in g['nodes'][j].get('children', [])
                                       if c in skin['joints']]
    return names, at, kids


def primitives(glb):
    """Every primitive: (mesh name, primitive dict, material name)."""
    g = glb.g
    for mesh in g['meshes']:
        for prim in mesh['primitives']:
            mat = g['materials'][prim['material']]['name'] if 'material' in prim else None
            yield mesh['name'], prim, mat


def bake(glb, material, size, values):
    """Rasterize every primitive of `material` in UV space at `size`²:
    returns (covered mask, per-texel interpolated `values(prim)` [N,k])."""
    out = None
    mask = np.zeros((size, size), bool)
    for _, prim, mat in primitives(glb):
        if mat != material:
            continue
        uv = glb.accessor(prim['attributes']['TEXCOORD_0'])
        idx = glb.accessor(prim['indices']).reshape(-1, 3).astype(np.int64)
        val = values(prim)
        if out is None:
            out = np.zeros((size, size, val.shape[1]), np.float32)
        px = uv * size - 0.5
        tri = px[idx]
        lo = np.floor(tri.min(1)).astype(int) - 1
        hi = np.ceil(tri.max(1)).astype(int) + 1
        for t in range(len(idx)):
            x0, y0 = np.clip(lo[t], 0, size - 1)
            x1, y1 = np.clip(hi[t], 0, size - 1)
            if x1 < x0 or y1 < y0:
                continue
            xs, ys = np.meshgrid(np.arange(x0, x1 + 1), np.arange(y0, y1 + 1))
            a, b, c = tri[t]
            d = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1])
            if abs(d) < 1e-12:
                continue
            w0 = ((b[1] - c[1]) * (xs - c[0]) + (c[0] - b[0]) * (ys - c[1])) / d
            w1 = ((c[1] - a[1]) * (xs - c[0]) + (a[0] - c[0]) * (ys - c[1])) / d
            w2 = 1 - w0 - w1
            eps = -0.02
            inside = (w0 >= eps) & (w1 >= eps) & (w2 >= eps)
            if not inside.any():
                continue
            v = val[idx[t]]
            interp = w0[..., None] * v[0] + w1[..., None] * v[1] + w2[..., None] * v[2]
            yy, xx = ys[inside], xs[inside]
            out[yy, xx] = interp[inside]
            mask[yy, xx] = True
    return mask, out


def dilate(img, mask, rounds=8):
    """Grow covered texels outward so seams never sample the background."""
    img = img.copy()
    mask = mask.copy()
    for _ in range(rounds):
        grown = img.copy()
        count = np.zeros(mask.shape, np.float32)
        acc = np.zeros(img.shape, np.float32)
        for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            m = np.roll(mask, (dy, dx), (0, 1))
            acc += np.roll(img, (dy, dx), (0, 1)) * m[..., None]
            count += m
        new = (~mask) & (count > 0)
        grown[new] = acc[new] / count[new][:, None]
        img, mask = grown, mask | new
    return img
