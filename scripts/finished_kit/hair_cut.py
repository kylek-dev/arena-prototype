"""Cut the hair (or a beard) out of a fitted bust: the raw surface that stands clear of the kit head.
The piece's open edge is sunk under the kit skin, so no gap shows at the hairline, and the rest of it is
kept at least MIN_GAP above the skin, so the scalp never pokes through.
python hair_cut.py FIT.npz OUT.npz [--cut MM] [--zmin Z] [--smooth N] [--no-ears | --cover-ears MM [--tuck]] [--hang MM] [--feather MM]
                   [--paint RAW_BASECOLOR.png [--paint-smooth N] [--union] [--beard [--no-nose]]]   (FIT.npz from hair_fit.py)
By default the piece is found by geometry alone (below). With --paint, where the generator painted hair or skin
decides instead, for pieces too thin to tell from the generated skin by thickness (a fade, a moustache): build
time only, the piece is still its own mesh and material. --beard limits the piece to the lower face.
--union keeps what the geometry finds as well as the paint (a thick fringe over the brows, which paint alone leaves
out with the brows). --hang MM keeps hair that hangs below the head (a braid down the back); --cover-ears MM is for
a style that covers an ear: see below.
-> OUT.npz: dense piece V, F, CUV (UVs per face corner, raw texture space), which vertices are on its edge (and with
   --hang, which hang)"""
import sys
import numpy as np
import igl
from scipy import sparse
from scipy.sparse.csgraph import connected_components
from kitlib import *
from mh import MH
import layout

a = sys.argv[1:]; fit_path, out = a[0], a[1]
opt = lambda k, d: float(a[a.index(k) + 1]) if k in a else d
CUT, FACE_CUT, CORE, GROW, ZMIN = (opt('--cut', 2.0) / 1e3, opt('--face-cut', 8.0) / 1e3, opt('--core', 6.0) / 1e3,
                                   opt('--grow', 2.0) / 1e3, opt('--zmin', 1.58))
# The generated face is not the kit face: below the hairline it stands up to 7.5 mm proud of the kit's cheeks,
# brow and jaw, and its head is wider behind the ears. Hair is thicker than that at its edge, so in front of the
# ears below the hairline and on the jaw below the ear tops a face must stand FACE_CUT clear to count as hair.
# Below the back hairline there is no hair at all: the generated neck is thicker than the kit's, so its skin
# under the nape stands as clear as hair does. The line's heights on the kit (by distance from the middle) were
# read off the swept-back concept, 1 mm under its painted hairline: flat across the nape, rising behind the ears.
# Tested on the closest kit point, which does not drift with the generated head, carried to the reference (male)
# head, where these heights were measured (kitlib.reference_points; the shared layout makes it the same place).
face_zone = lambda C: ((C[:, 1] < -0.02) & (C[:, 2] < 1.745)) | ((C[:, 1] < 0.01) & (C[:, 2] < 1.68))
NAPE_X, NAPE_Z = [0.0, 0.02, 0.03, 0.04, 0.05, 0.06, 0.09], [1.636, 1.638, 1.645, 1.654, 1.681, 1.703, 1.703]
nape_line = lambda C: np.interp(np.abs(C[:, 0]), NAPE_X, NAPE_Z)
no_hair = lambda C: (C[:, 1] > -0.02) & (C[:, 2] < nape_line(C))
SINK, MIN_GAP, SMOOTH_EDGE = 0.0012, 0.0015, int(opt('--smooth', 8))

mh = MH(); L = layout.compute(mh); KV, KQ, region, RN = L['V'], L['Q'], L['region'], L['names']; Vref = reference_vertices()
HQ_sel = (region == RN.index('Head')) | (region == RN.index('Neck')); HT = quads_to_tris(KQ[HQ_sel])
HT_neck = np.tile(region[HQ_sel] == RN.index('Neck'), 2)                 # which head triangles are the neck's
d = np.load(fit_path)
V, F, inv, ok = weld(d['V'], d['F'], 1e-7)                                  # glTF splits vertices at UV seams; weld for topology
CUV = d['UV'][d['F'][ok]]                                                   # and keep the UVs per face corner
sd = np.zeros(len(V)); sd[inv] = d['sd']

def face_components(Fs):
    """Connected components of faces that share an edge."""
    E = np.concatenate([Fs[:, [0, 1]], Fs[:, [1, 2]], Fs[:, [2, 0]]]); E.sort(1)
    fid = np.tile(np.arange(len(Fs)), 3)
    key = E[:, 0].astype(np.int64) * (len(V) + 1) + E[:, 1]; order = np.argsort(key); k = key[order]; f = fid[order]
    same = k[1:] == k[:-1]; A = sparse.coo_matrix((np.ones(same.sum()), (f[:-1][same], f[1:][same])), shape=(len(Fs), len(Fs)))
    return connected_components(A, directed=False)[1]

# The hair is a thick mass whose edge tapers off within a few millimetres; the generated skin around it is
# thin but spreads over centimetres. So: a core that stands CORE clear, grown at most GROW along the surface
# into faces that still stand CUT clear.
_, CKf, CK = igl.signed_distance(V, KV, HT, sign_type=igl.SIGNED_DISTANCE_TYPE_PSEUDONORMAL)[:3]   # closest kit point
CK = reference_points(CK, HT, CKf, KV)                                     # ... on the reference head
zone = face_zone(CK); above = (V[:, 2] > ZMIN) & ~no_hair(CK)
core_v = (sd > np.where(zone, FACE_CUT, CORE)) & above; thin_v = (sd > np.where(zone, FACE_CUT, CUT)) & above
Eg = np.concatenate([F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]]); Eg = Eg[thin_v[Eg].all(1)]
G = sparse.coo_matrix((np.linalg.norm(V[Eg[:, 0]] - V[Eg[:, 1]], axis=1), (Eg[:, 0], Eg[:, 1])), shape=(len(V), len(V))).tocsr()
from scipy.sparse.csgraph import dijkstra
reach = np.isfinite(dijkstra(G, directed=False, indices=np.where(core_v)[0], limit=GROW, min_only=True))
outside = (reach & thin_v)[F].all(1)
# --hang: hair hanging below the head over the neck and back (a braid). Below the back hairline and the jaw there
# is otherwise no hair. With --hang, a face whose closest kit point (head, neck, chest, shoulders, arms) is not on the
# head also counts as hair where it stands at least HANG clear of that skin, behind it (on the back of the body),
# below ZMIN too: the generated neck, shoulders and clothing lie closer than that, and the front of the bust never
# counts. Other faces must lie by the head or neck (no clothing at the shoulders).
HANG = opt('--hang', 0.0) / 1e3
if HANG:
    ext_q = np.isin(region, [RN.index(r) for r in ('Head', 'Neck', 'Chest', 'Abdomen', 'Shoulders', 'UpperArms')])
    HX = quads_to_tris(KQ[ext_q]); HXr = np.tile(region[ext_q], 2)
    sx, fx, Cx = igl.signed_distance(V, KV, HX, sign_type=igl.SIGNED_DISTANCE_TYPE_PSEUDONORMAL)[:3]
    behind = (V - Cx)[:, 1] / np.maximum(np.linalg.norm(V - Cx, axis=1), 1e-9) > 0.3
    near_head_f = np.isin(HXr[fx], [RN.index('Head'), RN.index('Neck')])[F].all(1)
    hang_f = ((HXr[fx] != RN.index('Head')) & (sx > HANG) & behind)[F].all(1)
    outside = (outside & near_head_f) | hang_f
geo_outside = outside.copy()
if '--paint' in a:
    # Hair and skin by their painted luminance, smoothed over neighbouring faces (a highlight on a lock is still
    # hair, and the edge follows the painted line rather than single triangles), split at the Otsu threshold of this bust. Lashes, brows and other dark specks are small parts and
    # are dropped below; for hair the brow and eye box is excluded, for a beard everything above the cheekbones
    # and behind the front of the ears.
    from PIL import Image
    tex = np.asarray(Image.open(a[a.index('--paint') + 1]).convert('RGB'), np.float64) / 255
    lum = (bilinear(tex, CUV.reshape(-1, 2)) @ np.array([0.2126, 0.7152, 0.0722])).reshape(-1, 3).mean(1)
    cnt = np.bincount(F.ravel(), minlength=len(V))
    for it in range(int(opt('--paint-smooth', 8))):
        vl = np.bincount(F.ravel(), np.repeat(lum, 3), minlength=len(V)) / np.maximum(cnt, 1); lum = vl[F].mean(1)
    region_f = (V[F][:, :, 2] > ZMIN).all(1)
    hist, edges = np.histogram(lum[region_f], 256, (0, 1)); w0 = np.cumsum(hist); w1 = w0[-1] - w0
    m0 = np.cumsum(hist * edges[:-1]) / np.maximum(w0, 1); m1 = (np.sum(hist * edges[:-1]) - np.cumsum(hist * edges[:-1])) / np.maximum(w1, 1)
    thr = edges[np.argmax(w0 * w1 * (m0 - m1) ** 2)]
    CF = CK[F].mean(1)
    if '--beard' in a:
        nose = (CF[:, 2] > 1.667) & (np.abs(CF[:, 0]) < 0.025) & (CF[:, 1] < -0.08) & ('--no-nose' not in a)   # the moustache stops under the nose
        allowed = (CF[:, 2] < 1.70) & (CF[:, 1] < -0.003) & ~nose
    else:
        allowed = ~((CF[:, 1] < -0.03) & (CF[:, 2] > 1.675) & (CF[:, 2] < 1.757) & (np.abs(CF[:, 0]) < 0.068))
    outside = (lum < thr) & region_f & allowed
    if HANG: outside = (lum < thr) & ((outside & near_head_f) | hang_f)
    if '--union' in a: outside |= geo_outside                                  # the geometry's hair too (thick locks over the brows)
    print('paint: hair below luminance %.3f; %.1f%% of the head painted as hair' % (thr, 100 * outside.sum() / region_f.sum()))
lab = face_components(F)                                                    # the raw mesh may have loose parts
lab_hair = -np.ones(len(F), int); idx = np.where(outside)[0]; lab_hair[idx] = face_components(F[idx])
sizes = np.bincount(lab_hair[idx])
piece = np.isin(lab_hair, np.where(sizes >= 0.05 * sizes.max())[0]) if '--paint' in a else lab_hair == np.argmax(sizes)
if HANG: print('hang: %d faces hang clear of the neck and back' % (outside & hang_f).sum())
print('outside faces %d in %d parts; largest %d (%.1f%%)' % (len(idx), len(sizes), sizes.max(), 100 * sizes.max() / len(idx)))
# fill holes: parts of the rest of the head that the piece encloses (every part but the biggest)
rest = np.where(~piece & (V[F][:, :, 2] > ZMIN - 0.05).all(1))[0]; lr = face_components(F[rest]); rs = np.bincount(lr)
small = rs < 2000 if '--paint' in a else np.ones(len(rs), bool)            # with paint, a bare mouth inside a beard stays open
small[np.argmax(rs)] = False; holes = rest[small[lr]]; piece[holes] = True
print('filled %d holes (%d faces)' % (small.sum(), len(holes)))

# The generated ears are not where the kit's are, so hair that wrapped behind the generated ear runs through the
# kit's. Carve the hair EAR_CLEAR around the kit ears; the new edge sinks into the skull beside the ear (below).
def kit_ears():
    """Kit ear vertices: the flap a ray from the vertex in towards the head's axis leaves through the skull behind."""
    A_, B_, C_ = KV[HT[:, 0]], KV[HT[:, 1]], KV[HT[:, 2]]; e1, e2 = B_ - A_, C_ - A_
    def hit_t(o, dvec):                                                     # Moller-Trumbore against every triangle
        p_ = np.cross(dvec, e2); det = (e1 * p_).sum(1); ok_ = np.abs(det) > 1e-12; inv_ = np.where(ok_, 1 / np.where(ok_, det, 1), 0)
        s_ = o - A_; u = (s_ * p_).sum(1) * inv_; q_ = np.cross(s_, e1); v = (dvec * q_).sum(1) * inv_; t = (e2 * q_).sum(1) * inv_
        return t[ok_ & (u >= 0) & (v >= 0) & (u + v <= 1) & (t > 0)]
    head = np.unique(KQ[region == RN.index('Head')]); KR = KV if Vref is None else Vref   # the box is on the reference head
    box = head[(KR[head, 0] > 0.045) & (KR[head, 2] > 1.62) & (KR[head, 2] < 1.78) & (KR[head, 1] > -0.025) & (KR[head, 1] < 0.07)]
    ear = []
    for v in box:                                                           # left side; the kit is symmetric
        o = KV[v]; dvec = np.array([0.0, 0.01, o[2]]) - o; L0 = np.linalg.norm(dvec); dvec /= L0
        t = hit_t(o + dvec * 2e-4, dvec)
        if np.any((t > 0.0015) & (t < L0 - 0.01)): ear.append(v)
    body = np.where(mh.body)[0]; loc = -np.ones(len(mh.V), int); loc[body] = np.arange(len(body))
    ear = np.array(ear); ear = np.unique(np.r_[ear, loc[mh.mirror[body]][ear]])
    ring = KQ[np.isin(KQ, ear).any(1) & ((region == RN.index('Head')))]          # one ring more: the helix rim and the root
    return np.unique(ring)
EAR_CLEAR = 0.006
ears = kit_ears(); ear_face = np.isin(HT, ears).all(1); HT_skull = HT[~np.isin(HT, ears).any(1)]
COVER = opt('--cover-ears', 0.0) / 1e3                                     # a style over the ears is not carved (below)
covered = []                                                                # with --cover-ears: the sides whose ear the hair covers
if COVER:
    # An ear is covered when most of its vertices look out sideways onto the hair (a ray straight out hits the piece);
    # a style may cover one ear and tuck the other behind it. A covered ear is not carved; an uncovered one is.
    Fh = F[piece]; A_, e1_, e2_ = V[Fh[:, 0]], V[Fh[:, 1]] - V[Fh[:, 0]], V[Fh[:, 2]] - V[Fh[:, 0]]
    def ray_hits(o, dv):
        p_ = np.cross(dv, e2_); det = (e1_ * p_).sum(1); ok_ = np.abs(det) > 1e-14; inv_ = np.where(ok_, 1 / np.where(ok_, det, 1), 0)
        s_ = o - A_; u = (s_ * p_).sum(1) * inv_; q_ = np.cross(s_, e1_); v = (dv * q_).sum(1) * inv_; t = (e2_ * q_).sum(1) * inv_
        return np.any(ok_ & (u >= 0) & (v >= 0) & (u + v <= 1) & (t > 1e-4))
    for sx in (1, -1):
        ev = ears[np.sign(KV[ears, 0]) == sx]; dv = np.array([sx, 0.02, 0.03]); dv /= np.linalg.norm(dv)
        frac = np.mean([ray_hits(KV[v], dv) for v in ev])
        if frac > 0.5: covered.append(sx)
        print('ears: the %s ear is %.0f%% under the hair: %s' % ('left' if sx > 0 else 'right', 100 * frac, 'covered' if frac > 0.5 else 'carved'))
# --tuck: hair tucked behind an ear the hair does not cover. Carving the hair 6 mm clear of the ear leaves locks of
# the generated hair passing over and through it (the generated ear was elsewhere) and a ragged hole around it that
# looks into the hair. With --tuck, that side is not carved: the ear lies on the hair instead. On that side the head is
# taken without the ear (ears.py: the ear zone replaced by a membrane joining the skin around it), so the hair is
# lifted off and sunk into that, never off the ear. Seen from the side, within the ear's outline, hair standing in
# front of the ear goes (TUCK_FRONT over its front), and so does hair where the ear is too low to pass under (near
# its root); the rest is pressed down to pass TUCK_UNDER under the ear's back, the press spreading smoothly over
# TUCK_MARGIN around it. With --feather both cuts follow exact lines through the triangles.
TUCK, TUCK_IN, TUCK_FRONT, TUCK_UNDER, TUCK_MARGIN = '--tuck' in a, 0.0025, 0.0005, 0.0015, 0.010
tuck_sides = [sx for sx in (1, -1) if sx not in covered] if TUCK and '--no-ears' not in a else []
tuck_field = np.ones(len(V))                                                # below 0: hair the tuck removes
if tuck_sides:
    from scipy.spatial import cKDTree
    from ears import ear_heights
    eh = ear_heights(KV, KQ, region, RN); side_R = np.isin(np.sign(KV[eh['R'], 0]), tuck_sides)
    KVm = KV.copy(); KVm[eh['R'][side_R]] = eh['M'][eh['R'][side_R]]        # the head without the tucked ear
    rel = side_R & (eh['h'] > 0.001)
    EVt, EHt, EMx = KV[eh['R'][rel]], eh['h'][rel], np.abs(eh['C'][rel, 0])
    ear_t = cKDTree(EVt[:, 1:])
    near_e = ear_t.query_ball_point(EVt[:, 1:], TUCK_IN)                    # the ear's front and back at each ear vertex
    E_front = np.array([EHt[j].max() for j in near_e]); E_back = np.array([EHt[j].min() for j in near_e])
    def tuck_at(X):                                                         # yz distance, nearest ear vertex, its side, height
        d, k = ear_t.query(X[:, 1:]); return d, k, np.sign(X[:, 0]) == np.sign(EVt[k, 0]), np.abs(X[:, 0]) - EMx[k]
    d_, k_, same_, hv = tuck_at(V)
    inside = same_ & (d_ < TUCK_IN)
    f_front = (E_front[k_] + TUCK_FRONT - hv) / 0.001
    f_root = (E_back[k_] - TUCK_UNDER - MIN_GAP) / 0.001
    tuck_field = np.where(inside, np.clip(np.minimum(f_front, f_root), -1, 1), 1.0)
    tucked = piece & (tuck_field[F].mean(1) < 0); piece &= ~tucked
    print('tuck: the %s ear: removed %d faces in front of it or by its root'
          % ('/'.join('left' if sx > 0 else 'right' for sx in tuck_sides), tucked.sum()))
carve_face = ear_face & ~np.isin(np.sign(KV[HT[:, 0], 0]), covered + tuck_sides)
near_ear = ((np.sqrt(igl.point_mesh_squared_distance(V, KV, HT[carve_face])[0]) < EAR_CLEAR) if carve_face.any() else np.zeros(len(V), bool)) & ('--no-ears' not in a)
carved = piece & near_ear[F].any(1); piece &= ~carved
print('ears: %d kit vertices; carved %d faces from around them' % (len(ears), carved.sum()))
lab_p = -np.ones(len(F), int); ip = np.where(piece)[0]; lab_p[ip] = face_components(F[ip])   # drop slivers the carve cut off
sz = np.bincount(lab_p[ip]); piece &= np.isin(lab_p, np.where(sz >= 0.01 * sz.max())[0])
# --feather MM: the cut follows whole triangles and the paint's own noise, so at close range the hairline is a
# ragged line of notches. Feathering makes it a clean line: the piece's mask (1 inside, -1 outside, per vertex) is
# blurred over the surface (a Gaussian of MM), and the piece is cut again exactly along the blurred mask's zero line,
# through the triangles. Only the hairline is feathered, where the hair lies on the skin (within FEATHER_NEAR of it);
# free ends standing off the head and hanging hair keep their cut. Hair never moves into skin that was left bare on
# purpose (around a carved ear, below the back hairline or ZMIN), nor onto the neck, whose skin moves under it in the
# clips (there the hairline is only trimmed).
FEATHER = opt('--feather', 0.0) / 1e3
if FEATHER:
    FEATHER_NEAR = 0.004
    vin = np.zeros(len(V)); vcnt = np.zeros(len(V))
    np.add.at(vin, F.ravel(), np.repeat(piece.astype(float), 3)); np.add.at(vcnt, F.ravel(), 1.0)
    f0 = 2 * vin / np.maximum(vcnt, 1) - 1
    hang_v = np.zeros(len(V), bool)
    if HANG: hang_v[F[hang_f].ravel()] = True
    bare = ~(vin > 0) & (near_ear | no_hair(CK) | (V[:, 2] <= ZMIN))       # bare on purpose
    bare |= ~(vin > 0) & HT_neck[CKf]                                       # the neck bends under the hair: never grown onto it
    free_v = (sd < FEATHER_NEAR) & ~hang_v & ~bare
    Eu = np.unique(np.sort(np.concatenate([F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]]), 1), axis=0)
    h = np.median(np.linalg.norm(V[Eu[:, 0]] - V[Eu[:, 1]], axis=1))
    Ad = sparse.coo_matrix((np.ones(2 * len(Eu)), (np.r_[Eu[:, 0], Eu[:, 1]], np.r_[Eu[:, 1], Eu[:, 0]])), shape=(len(V), len(V))).tocsr()
    deg = np.maximum(np.asarray(Ad.sum(1)).ravel(), 1)
    steps = int(np.ceil(FEATHER ** 2 / (0.5 * h * h)))                       # each half step spreads by about h^2 / 2
    fixed = np.where(vin > 0, 1.0, -1.0)                                     # off the hairline the cut stays where it was
    f = np.where(free_v, f0, fixed)
    for it in range(steps): f = np.where(free_v, 0.5 * f + 0.5 * (Ad @ f) / deg, fixed)
    f[bare] = -1.0; f = np.minimum(f, tuck_field)                              # the tuck's line is cut exactly too
    # cut every triangle along f = 0 (corners exactly on it are nudged inside, so no triangle collapses)
    f = np.where(np.abs(f) < 1e-6, 1e-6, f)
    pos = f > 0; npos = pos[F].sum(1)
    keep_f = np.where(npos == 3)[0]; cut_f = np.where((npos == 1) | (npos == 2))[0]
    newV, edge_id = [], {}
    def cross(i, j):
        k = (min(i, j), max(i, j))
        if k not in edge_id:
            t = np.clip(f[k[0]] / (f[k[0]] - f[k[1]]), 0.02, 0.98); edge_id[k] = (len(V) + len(newV), t, k[0]); newV.append(V[k[0]] + t * (V[k[1]] - V[k[0]]))
        n, t, a0 = edge_id[k]; return n, (t if a0 == i else 1 - t)                # t measured from i
    NF, NC, parent = [F[keep_f]], [CUV[keep_f]], [keep_f]
    for fi in cut_f:
        tri, uv = F[fi], CUV[fi]
        r = int(np.where(pos[tri] != (npos[fi] == 2))[0][0])                     # the corner on its own side
        a_, b_, c_ = r, (r + 1) % 3, (r + 2) % 3
        nab, tab = cross(tri[a_], tri[b_]); nac, tac = cross(tri[a_], tri[c_])
        uab = uv[a_] + tab * (uv[b_] - uv[a_]); uac = uv[a_] + tac * (uv[c_] - uv[a_])
        if npos[fi] == 1:                                                        # the lone corner is inside: one triangle
            NF.append([[tri[a_], nab, nac]]); NC.append([[uv[a_], uab, uac]]); parent.append([fi])
        else:                                                                    # the lone corner is outside: a quad, two triangles
            NF.append([[nab, tri[b_], tri[c_]], [nab, tri[c_], nac]]); NC.append([[uab, uv[b_], uv[c_]], [uab, uv[c_], uac]]); parent.append([fi, fi])
    F = np.concatenate([np.asarray(x, np.int64).reshape(-1, 3) for x in NF]); CUV = np.concatenate([np.asarray(x).reshape(-1, 3, 2) for x in NC])
    parent = np.concatenate([np.asarray(x).ravel() for x in parent]).astype(int)
    V = np.concatenate([V, np.array(newV).reshape(-1, 3)])
    if HANG: hang_f = hang_f[parent]
    lab_p = face_components(F); sz = np.bincount(lab_p); piece = np.isin(lab_p, np.where(sz >= 0.01 * sz.max())[0])   # drop islands
    print('feather: %.1f mm over %d steps (edges %.2f mm); %d vertices on the hairline free to move; %d triangles cut; piece %d -> %d faces'
          % (FEATHER * 1e3, steps, h * 1e3, free_v.sum(), len(cut_f), len(ip), piece.sum()))
Fp = F[piece]; used = np.unique(Fp); remap = -np.ones(len(V), int); remap[used] = np.arange(len(used))
P = V[used].copy(); T = remap[Fp]
E = np.concatenate([T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]); Es = np.sort(E, 1)
u, c = np.unique(Es, axis=0, return_counts=True); B = np.unique(u[c == 1].ravel())
sdp, fi, C = igl.signed_distance(P, KV, HT, sign_type=igl.SIGNED_DISTANCE_TYPE_PSEUDONORMAL)[:3]
fn = np.cross(KV[HT[:, 1]] - KV[HT[:, 0]], KV[HT[:, 2]] - KV[HT[:, 0]]); fn /= np.linalg.norm(fn, axis=1, keepdims=True)
far = np.abs(sdp) > 0.003                                                   # which way the kit's faces point
flip = 1.0 if np.mean(np.einsum('ij,ij->i', (P - C)[far], fn[fi][far]) * np.sign(sdp[far]) > 0) >= 0.5 else -1.0
edge = np.zeros(len(P), bool); edge[B] = True
# the cut follows triangles, so its line is ragged: smooth the edge along itself before sinking it
be = u[c == 1]; nb = [[] for _ in range(len(P))]
for i, j in be: nb[i].append(j); nb[j].append(i)
two = np.array([v for v in B if len(nb[v]) == 2]); n1 = np.array([nb[v][0] for v in two]); n2 = np.array([nb[v][1] for v in two])
for it in range(SMOOTH_EDGE): P[two] = 0.5 * P[two] + 0.25 * (P[n1] + P[n2])
sdp, fi, C = igl.signed_distance(P, KV, HT, sign_type=igl.SIGNED_DISTANCE_TYPE_PSEUDONORMAL)[:3]
Nk = fn[fi] * flip                                                          # outward kit normal at the closest point
# a hanging piece (--hang) lies below the head's open neck, where the sign of the distance means nothing: the
# vertices of its hanging faces are neither lifted nor sunk
hanging = np.zeros(len(P), bool)
if HANG: hanging[np.unique(T[hang_f[piece]])] = True
if tuck_sides:                                                              # the tucked side: the head without its ear
    sdp, fi, C = igl.signed_distance(P, KVm, HT, sign_type=igl.SIGNED_DISTANCE_TYPE_PSEUDONORMAL)[:3]
    fn_m = np.cross(KVm[HT[:, 1]] - KVm[HT[:, 0]], KVm[HT[:, 2]] - KVm[HT[:, 0]]); fn_m /= np.maximum(np.linalg.norm(fn_m, axis=1, keepdims=True), 1e-20)
    Nk = fn_m[fi] * flip
low = ~edge & (sdp < MIN_GAP) & ~hanging; P[low] = C[low] + Nk[low] * MIN_GAP
if tuck_sides:
    # hair behind the tucked ear passes under it: pressed in (sideways) to TUCK_UNDER under the ear's back, smoothed
    # over the surface so locks pressed by different amounts do not crumple, and never less than under the ear needs
    d_, k_, same_, hp = tuck_at(P)
    # the edge left by the hair cut away in front of the ear is pressed under the ear with the rest (hidden by it);
    # only where the ear is too low to pass under does it sink into the head
    under_e = edge & same_ & (d_ < TUCK_IN + 0.001) & (E_back[k_] - TUCK_UNDER >= MIN_GAP)
    t_ = np.clip(1 - np.maximum(d_ - TUCK_IN, 0) / TUCK_MARGIN, 0, 1); wf = t_ * t_ * (3 - 2 * t_) * same_ * (~edge | under_e)
    target = np.minimum(hp, np.maximum(E_back[k_] - TUCK_UNDER, MIN_GAP)); dx = wf * (target - hp)
    need = np.where(same_ & (d_ < TUCK_IN + 0.001) & (~edge | under_e), target - hp, 0.0)
    Et = np.concatenate([T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]])
    At = sparse.coo_matrix((np.ones(len(Et)), (Et[:, 0], Et[:, 1])), shape=(len(P), len(P))).tocsr(); At = ((At + At.T) > 0).astype(float)
    dg = np.maximum(np.asarray(At.sum(1)).ravel(), 1); zone = wf > 0
    for it in range(60): dx = np.where(zone, np.minimum(0.5 * dx + 0.5 * (At @ dx) / dg, 0), dx); dx = np.minimum(dx, need)
    P[:, 0] += np.sign(P[:, 0]) * dx
    print('tuck: pressed %d vertices under the ear, at most %.1f mm' % ((dx < -1e-5).sum(), -dx.min() * 1e3))
if COVER and covered:
    # --cover-ears: hair that covers the ears (a bob) is pushed out sideways where a kit ear would show through it, so
    # it passes at least COVER outside the ear (seen from the side, within 4 mm). The push spreads smoothly over
    # 15 mm of the surface around it (the largest push nearby, falling off), so the hair bulges over the ear.
    from scipy.spatial import cKDTree
    EV = KV[ears][np.isin(np.sign(KV[ears, 0]), covered)]; ear_yz = cKDTree(EV[:, 1:]); side = np.sign(EV[:, 0])
    need = np.zeros(len(P))
    for i, nb_ in enumerate(ear_yz.query_ball_point(P[:, 1:], 0.004)):
        nb_ = [j for j in nb_ if side[j] == np.sign(P[i, 0])]
        if nb_ and not hanging[i] and abs(P[i, 0]) > 0.03: need[i] = max(0.0, np.abs(EV[nb_, 0]).max() + COVER - abs(P[i, 0]))
    src = np.where(need > 0)[0]; push = np.zeros(len(P))
    if len(src):
        tree = cKDTree(P); R_ = 0.015
        for i, j in zip(src, tree.query_ball_point(P[src], R_)):
            j = np.array(j); t = np.linalg.norm(P[j] - P[i], axis=1) / R_; push[j] = np.maximum(push[j], need[i] * (1 - t * t * (3 - 2 * t)))
        P[:, 0] += np.sign(P[:, 0]) * push
    print('cover ears: %d verts within %.0f mm of showing an ear; pushed %d verts out, at most %.1f mm' % (len(src), COVER * 1e3, (push > 0).sum(), push.max() * 1e3))
fn_s = np.cross(KV[HT_skull[:, 1]] - KV[HT_skull[:, 0]], KV[HT_skull[:, 2]] - KV[HT_skull[:, 0]]); fn_s /= np.linalg.norm(fn_s, axis=1, keepdims=True)
sink = edge & ~hanging
if tuck_sides: sink &= ~under_e
_, fi_s, C_s = igl.point_mesh_squared_distance(P[sink], KV, HT_skull)       # the edge sinks into the skin, never into an ear
P[sink] = C_s - fn_s[fi_s] * flip * SINK
if tuck_sides:                                                              # beside a tucked ear: into the head without it
    st = sink & np.isin(np.sign(P[:, 0]), tuck_sides) & (ear_t.query(P[:, 1:])[0] < TUCK_IN + TUCK_MARGIN)
    _, fi_s, C_s = igl.point_mesh_squared_distance(P[st], KVm, HT); P[st] = C_s - fn_m[fi_s] * flip * SINK
print('piece: %d verts, %d tris, %d edge verts; lifted %d verts to %.1f mm' % (len(P), len(T), edge.sum(), low.sum(), MIN_GAP * 1e3))
print('thickness above the skin mm: p5 %.1f p50 %.1f p95 %.1f max %.1f' % tuple(np.quantile(sdp[~edge & ~hanging], [0.05, 0.5, 0.95, 1.0]) * 1e3))
if HANG: print('hanging: %d verts, lowest at z %.3f' % (hanging.sum(), P[hanging, 2].min()))
np.savez_compressed(out, V=P, F=T, CUV=CUV[piece], edge=edge, **(dict(hang=hanging) if HANG else {}))
print('wrote', out)
