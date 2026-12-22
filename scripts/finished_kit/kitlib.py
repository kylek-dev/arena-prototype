"""Shared helpers for the finished kit build. Work space: Blender axes (Z up, character faces -Y,
character's left on +X), metres, final game scale (BODY['height'] to the scalp), soles at z = 0.
KIT_BODY picks the body (bodies.py); the default is the shipped human male."""
import json, os, sys
import numpy as np
from gltfkit import read_glb, write_glb, accessor, world_matrices, parents, local_matrix, quat_to_mat, mat_to_quat
from bodies import ART, BODY, KIT, RAW, REF_KIT

# The art workspace holds the raw generator output and every intermediate file; it stays outside Git
# (docs/ART-PRODUCTION.md, Files). Set PITBORN_ART to move it.
OLD_KIT = ART + '/build/meshy-human-male/meshy-human-male.glb'    # the first Meshy kit: bind pose and clips (every body)
LOW_GLB = RAW + BODY['low'] if BODY['low'] else None
DENSE_GLB = RAW + BODY['dense']
GAME_SCALE = BODY['game_scale']
DENSE_TO_LOW = BODY['dense_to_low']
# the fitted body and the scaffold pose in the kit's rest pose (repose.py writes them for a body whose arms differ)
REST_FIT = KIT + 'work/' + ('fit_rest.npz' if BODY['repose'] else 'fit_eyes.npz')
REST_POSE = KIT + 'work/' + ('pose_rest.npz' if BODY['repose'] else 'pose.npz')
REST_FINGERS = KIT + 'work/' + ('fit_rest.npz' if BODY['repose'] else 'fit.npz')

def gltf_to_blender(p):
    p = np.asarray(p, np.float64)
    return np.stack([p[..., 0], -p[..., 2], p[..., 1]], -1)


def low_to_work(p_gltf):
    return gltf_to_blender(p_gltf) * GAME_SCALE


def dense_to_work(p_gltf):
    s, dz = DENSE_TO_LOW
    q = gltf_to_blender(p_gltf) * s
    q[..., 2] += dz
    return q * GAME_SCALE


def load_mesh(path):
    """First primitive of a GLB: positions, uvs, triangle indices (glTF space)."""
    g, buf = read_glb(path)
    pr = g['meshes'][0]['primitives'][0]
    P = accessor(g, buf, pr['attributes']['POSITION']).astype(np.float64)
    UV = accessor(g, buf, pr['attributes']['TEXCOORD_0']).astype(np.float64)
    F = accessor(g, buf, pr['indices']).reshape(-1, 3).astype(np.int64)
    return g, buf, P, UV, F


def weld(P, F, tol=1e-6):
    """Merge vertices that share a position. Returns welded verts, faces, and old->new map."""
    key = np.round(P / tol).astype(np.int64)
    _, first, inv = np.unique(key, axis=0, return_index=True, return_inverse=True)
    inv = inv.reshape(-1)
    Fw = inv[F]
    ok = (Fw[:, 0] != Fw[:, 1]) & (Fw[:, 1] != Fw[:, 2]) & (Fw[:, 0] != Fw[:, 2])
    return P[first], Fw[ok], inv, ok


def vertex_normals(V, F):
    n = np.cross(V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 0]])
    N = np.zeros_like(V)
    for k in range(F.shape[1] if F.shape[1] == 3 else 3):
        np.add.at(N, F[:, k], n)
    return N / np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-20)


def reference_vertices():
    """The reference body's fitted vertices (the male kit, REF_KIT), or None for the reference body itself.
    Every body shares its layout, so a vertex or a point on a triangle names the same place on both."""
    return np.load(REF_KIT + 'work/fit_eyes.npz')['V'] if REF_KIT else None


def reference_points(C, T, fi, V):
    """Points C lying on triangles T[fi] of this body's mesh V, carried to the same place on the reference body by
    their barycentric coordinates. Zones measured once on the reference head (hair_fit.py, hair_cut.py: hairline,
    face, ears) then hold on every body. The reference body gets C back unchanged."""
    Vr = reference_vertices()
    if Vr is None: return C
    A, B, D = V[T[fi, 0]], V[T[fi, 1]], V[T[fi, 2]]; e1, e2, p = B - A, D - A, C - A
    d11, d12, d22 = (e1 * e1).sum(1), (e1 * e2).sum(1), (e2 * e2).sum(1); p1, p2 = (p * e1).sum(1), (p * e2).sum(1)
    den = np.where(np.abs(d11 * d22 - d12 ** 2) > 1e-30, d11 * d22 - d12 ** 2, 1.0)
    v = (d22 * p1 - d12 * p2) / den; w = (d11 * p2 - d12 * p1) / den
    return Vr[T[fi, 0]] * (1 - v - w)[:, None] + Vr[T[fi, 1]] * v[:, None] + Vr[T[fi, 2]] * w[:, None]


def quads_to_tris(Q):
    return np.concatenate([Q[:, [0, 1, 2]], Q[:, [0, 2, 3]]])


def bilinear(img, uv):
    """Sample an HxWxC float image at glTF UVs (v down)."""
    h, w = img.shape[:2]
    x = np.clip(uv[:, 0] % 1.0 * w - 0.5, 0, w - 1.001); y = np.clip(uv[:, 1] % 1.0 * h - 0.5, 0, h - 1.001)
    x0 = x.astype(int); y0 = y.astype(int); fx = (x - x0)[:, None]; fy = (y - y0)[:, None]
    return (img[y0, x0] * (1 - fx) * (1 - fy) + img[y0, x0 + 1] * fx * (1 - fy)
            + img[y0 + 1, x0] * (1 - fx) * fy + img[y0 + 1, x0 + 1] * fx * fy)


def raster(tuv, R):
    """Rasterise triangles given in texture space (0..1, rows down): triangle id and barycentrics per texel."""
    tid = np.full((R, R), -1, np.int32); bary = np.zeros((R, R, 3), np.float32); P2 = tuv * R
    for t in range(len(P2)):
        x, y = P2[t, :, 0], P2[t, :, 1]
        x0, x1 = max(int(np.floor(x.min())), 0), min(int(np.ceil(x.max())), R - 1); y0, y1 = max(int(np.floor(y.min())), 0), min(int(np.ceil(y.max())), R - 1)
        if x0 > x1 or y0 > y1: continue
        d = (y[1] - y[2]) * (x[0] - x[2]) + (x[2] - x[1]) * (y[0] - y[2])
        if abs(d) < 1e-12: continue
        gx, gy = np.meshgrid(np.arange(x0, x1 + 1) + 0.5, np.arange(y0, y1 + 1) + 0.5)
        l0 = ((y[1] - y[2]) * (gx - x[2]) + (x[2] - x[1]) * (gy - y[2])) / d; l1 = ((y[2] - y[0]) * (gx - x[2]) + (x[0] - x[2]) * (gy - y[2])) / d; l2 = 1 - l0 - l1
        ins = (l0 >= -1e-4) & (l1 >= -1e-4) & (l2 >= -1e-4)
        tid[y0:y1 + 1, x0:x1 + 1][ins] = t; bary[y0:y1 + 1, x0:x1 + 1][ins] = np.stack([l0, l1, l2], -1)[ins]
    return tid, bary
