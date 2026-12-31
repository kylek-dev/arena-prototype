"""Writes a finished piece as the GLB the game wears; gladiator/ship.py calls it for a whole set.

(numpy, Pillow.) One skin, one material, its three textures as files beside it, shared by every body's copy. Its joints
are named `gear:<joint>`: the ones the body has are found on the wearer by name; a follower's node says in its extras what
it follows, and hangs from the wearer (`worn_gear.rs`). The nodes stand at the body's rest places, so the file also looks
right alone. What another piece covers, or what is there only with it, is a mesh of its own: `Gear unless:<slot>` or
`Gear when:<slot>`. The root's extras name the body's parts the piece covers."""
import json
import os
import struct

import numpy as np
from PIL import Image

from kitpose import G2B, Kit

PREFIX = "gear:"
MAPS = ("color", "orm", "normal")


def quat(m):
    """The quaternion (x, y, z, w) of a rotation matrix."""
    w = np.linalg.eigh(np.array([
        [m[0, 0] - m[1, 1] - m[2, 2], m[0, 1] + m[1, 0], m[0, 2] + m[2, 0], m[2, 1] - m[1, 2]],
        [m[0, 1] + m[1, 0], m[1, 1] - m[0, 0] - m[2, 2], m[1, 2] + m[2, 1], m[0, 2] - m[2, 0]],
        [m[0, 2] + m[2, 0], m[1, 2] + m[2, 1], m[2, 2] - m[0, 0] - m[1, 1], m[1, 0] - m[0, 1]],
        [m[2, 1] - m[1, 2], m[0, 2] - m[2, 0], m[1, 0] - m[0, 1], m[0, 0] + m[1, 1] + m[2, 2]]]))[1][:, -1]
    return w if w[3] >= 0 else -w


def corners(low):
    """One vertex for every (vertex, texture place): which vertex, its UV; the triangles and the quad each is of."""
    f, st = low["f"], low["st"]
    t = np.concatenate([np.stack([f[:, i] for i in q], 1) for q in ((0, 1, 2), (0, 2, 3))])
    u = np.concatenate([np.stack([st[:, i] for i in q], 1) for q in ((0, 1, 2), (0, 2, 3))])
    quad = np.tile(np.arange(len(f)), 2)
    ok = (t[:, 0] != t[:, 1]) & (t[:, 1] != t[:, 2]) & (t[:, 0] != t[:, 2])
    a, b, c = (low["v"][t[:, i]] for i in range(3))
    ok &= np.linalg.norm(np.cross(b - a, c - a), axis=1) > 1e-12          # nor any without area
    t, u, quad = t[ok], u[ok], quad[ok]
    key = np.c_[t.reshape(-1, 1), np.round(u.reshape(-1, 2) * 65536)].astype(np.int64)
    _, first, back = np.unique(key, axis=0, return_index=True, return_inverse=True)
    v = t.reshape(-1)[first]
    uv = u.reshape(-1, 2)[first] * [1, -1] + [0, 1]           # glTF counts down from the top
    return v, uv, back.reshape(-1, 3), quad


def pictures(maps, size, folder, stem, quality=92):
    """The piece's textures as JPEG files of the size they ship at."""
    os.makedirs(folder, exist_ok=True)
    for k in MAPS:
        im = Image.open(os.path.join(maps, f"{k}_{size}.png")).convert("RGB")
        assert im.size == (size, size)
        im.save(os.path.join(folder, f"{stem}-{k}.jpg"), "JPEG", quality=quality, subsampling=0)


def write(low, normals, kit, followers, path, textures, faces, hides, more=None):
    """`textures`: their path up to `-color.jpg` from the GLB's folder. `faces`: {condition or "": which quads}.
    `hides`: the body's nodes it covers (`Hair_*`: every one that starts so). `more`: what else the root tells, as
    `Covers` in worn_gear.rs reads it (`tuck`, `behind`)."""
    v, uv, tri, quad = corners(low)
    p = (low["v"] @ G2B[:3, :3])[v].astype("<f4")
    n = (normals @ G2B[:3, :3])[v].astype("<f4")
    n /= np.linalg.norm(n, axis=1)[:, None]
    names = [str(j) for j in low["joints"]]
    w = low["carry"][v]
    w = np.pad(w, ((0, 0), (0, max(4 - w.shape[1], 0))))      # always four places a vertex, however few joints
    top = np.argsort(-w, axis=1)[:, :4]
    w = np.take_along_axis(w, top, 1)
    w = np.round(w / w.sum(1, keepdims=True) * 65535)
    w[:, 0] += 65535 - w.sum(1)
    top = np.where(w > 0, top, 0)
    rest = kit.rest_world()
    nodes, binds = [], []
    follow = {f["name"]: f for f in followers}
    for j in names:
        if j in follow and "hangs" in follow[j]:
            f = follow[j]
            up = kit.nodes[kit.above[kit.at[f["hangs"][0]]]]["name"]
            m = np.eye(4)
            m[:3, 3] = f["pivot"]
            extra = dict(bones=[dict(bone=n, rest=[float(x) for x in kit.rest[n][1]], axis=[float(x) for x in kit.axis(n)], gain=g, past=o)
                                for n, g, o in zip(f["hangs"], f["gains"], f["from"])], way=f["way"],
                         basis=[float(x) for x in quat(rest[up][:3, :3])], at=[float(x) for x in (np.linalg.inv(rest[up]) @ m)[:3, 3]])
            if f.get("chained"):
                extra["chained"] = True
            nodes.append(dict(name=PREFIX + j, translation=m[:3, 3].tolist(), extras=dict(hang=extra)))
            binds.append(np.linalg.inv(m))
        elif j in follow and "sway" in follow[j]:                          # a joint of a coat's skirt (necromancer/drape.py)
            m = np.eye(4)
            m[:3, 3] = follow[j]["pivot"]
            nodes.append(dict(name=PREFIX + j, translation=m[:3, 3].tolist(), extras=dict(sway=follow[j]["sway"])))
            binds.append(np.linalg.inv(m))
        elif j in follow:
            f = follow[j]
            up = kit.nodes[kit.above[kit.at[f["bone"]]]]["name"]
            m = np.eye(4)
            m[:3, 3] = f["pivot"]
            here = np.linalg.inv(rest[up]) @ m
            extra = dict(bone=f["bone"], gains=[float(g) for g in f["gains"]], whole=f.get("whole"),
                         rest=[float(x) for x in kit.rest[f["bone"]][1]], axis=[float(x) for x in kit.axis(f["bone"])],
                         basis=[float(x) for x in quat(rest[up][:3, :3])], at=[float(x) for x in here[:3, 3]])
            nodes.append(dict(name=PREFIX + j, translation=m[:3, 3].tolist(), extras=dict(follow=extra)))
            binds.append(np.linalg.inv(m))
        else:
            m = rest[j]
            nodes.append(dict(name=PREFIX + j, translation=m[:3, 3].tolist(), rotation=quat(m[:3, :3]).tolist()))
            binds.append(kit.bind[j])
    blob, views, accs = bytearray(), [], []

    def view(raw, target=None):
        while len(blob) % 4:
            blob.append(0)
        views.append(dict(buffer=0, byteOffset=len(blob), byteLength=len(raw), **({"target": target} if target else {})))
        blob.extend(raw)
        return len(views) - 1

    def acc(a, kind, comp, target=None, **more):
        accs.append(dict(bufferView=view(np.ascontiguousarray(a).tobytes(), target), componentType=comp, count=len(a), type=kind, **more))
        return len(accs) - 1
    meshes, count = [], {}
    for name, keep in faces.items():
        t = tri[keep[quad]]
        if not len(t):
            continue
        used, t = np.unique(t, return_inverse=True)
        q = p[used]
        attr = dict(POSITION=acc(q, "VEC3", 5126, 34962, min=q.min(0).tolist(), max=q.max(0).tolist()),
                    NORMAL=acc(n[used], "VEC3", 5126, 34962), TEXCOORD_0=acc(uv[used].astype("<f4"), "VEC2", 5126, 34962),
                    JOINTS_0=acc(top[used].astype("u1"), "VEC4", 5121, 34962),
                    WEIGHTS_0=acc(w[used].astype("<u2"), "VEC4", 5123, 34962, normalized=True))
        index = acc(t.astype("<u2").reshape(-1), "SCALAR", 5123, 34963)
        title = f"Gear {name}".strip()
        meshes.append(dict(name=title, primitives=[dict(attributes=attr, indices=index, material=0)]))
        count[name or "always"] = len(t)
    bind = acc(np.stack([b.T for b in binds]).reshape(-1, 16).astype("<f4"), "MAT4", 5126)
    title = os.path.splitext(os.path.basename(path))[0]
    here = len(nodes)
    doc = dict(
        asset=dict(version="2.0", generator="pitborn scripts/gear/export.py"), scene=0,
        scenes=[dict(name=title, nodes=[here + len(meshes)])],
        nodes=nodes + [dict(name=m["name"], mesh=i, skin=0) for i, m in enumerate(meshes)]
        + [dict(name="gear", children=list(range(here + len(meshes))), extras=dict(hides=hides, **(more or {})))],
        meshes=meshes,
        skins=[dict(joints=list(range(here)), inverseBindMatrices=bind)],
        materials=[dict(name="gear", pbrMetallicRoughness=dict(baseColorTexture=dict(index=0), metallicRoughnessTexture=dict(index=1)),
                        normalTexture=dict(index=2), occlusionTexture=dict(index=1))],
        textures=[dict(source=i, sampler=0) for i in range(3)],
        samplers=[dict(magFilter=9729, minFilter=9987)], images=[dict(name=k, uri=f"{textures}-{k}.jpg") for k in MAPS], accessors=accs, bufferViews=views,
        buffers=[dict(byteLength=0)])
    while len(blob) % 4:
        blob.append(0)
    doc["buffers"][0]["byteLength"] = len(blob)
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True)
    with open(path, "wb") as f:
        f.write(struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(blob)) + struct.pack("<I4s", len(text), b"JSON") + text
                + struct.pack("<I4s", len(blob), b"BIN\0") + blob)
    print(f"{path}: triangles {count}, {len(v)} vertices, {here} joints, {os.path.getsize(path) / 1e6:.2f} MB")
