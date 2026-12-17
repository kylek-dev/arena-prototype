"""The ears of a kit body, for the ear fold (ear_fold.py) and hair tucked behind an ear (hair_cut.py --tuck).
The zone is the gear gate's (scripts/gear/gearlib.py `ear_mask`), measured once on the reference (male) head and
carried to every body by vertex (the shared layout); heights are measured on the body's own shape."""
import numpy as np
import igl
from scipy import sparse
from scipy.sparse.linalg import spsolve
from kitlib import quads_to_tris, reference_vertices


def ear_mask(p):
    """The ear zone's weight (0..1) at points on the reference (male) head, in the kit's work space: the same function
    as gearlib.ear_mask, so the gear gate leaves out of a helmet's clearance exactly the skin the fold moves."""
    sm = lambda x, a, b: (lambda t: t * t * (3 - 2 * t))(np.clip((x - a) / (b - a), 0, 1))
    return (sm(np.abs(p[:, 0]), 0.0655, 0.0705) * sm(p[:, 1], -0.012, -0.004) * (1 - sm(p[:, 1], 0.056, 0.064))
            * sm(p[:, 2], 1.652, 1.66) * (1 - sm(p[:, 2], 1.732, 1.74)))


def ear_heights(V, Q, region, names):
    """The zone (vertex ids R and weights w) and how far each zone vertex stands off the head without ears: under the
    ears a membrane, the zone's vertices replaced by the smoothest surface (harmonic over the mesh) that joins the skin
    around it, bending as little as possible (biharmonic), so it carries the skull's own curve across. -> dict(R, w, h (height along n), C (the point under it on the membrane), n (outward), M (membrane
    positions of every vertex), HT (head triangles))"""
    Vr = reference_vertices(); Vr = V if Vr is None else Vr
    w = ear_mask(Vr); R = np.where(w > 0)[0]
    HT = quads_to_tris(Q[region == names.index('Head')])
    E = np.unique(np.sort(np.concatenate([Q[:, [0, 1]], Q[:, [1, 2]], Q[:, [2, 3]], Q[:, [3, 0]]]), 1), axis=0)
    A = sparse.coo_matrix((np.ones(2 * len(E)), (np.r_[E[:, 0], E[:, 1]], np.r_[E[:, 1], E[:, 0]])), shape=(len(V), len(V))).tocsr()
    Lap = sparse.diags(np.asarray(A.sum(1)).ravel()) - A
    inR = np.zeros(len(V), bool); inR[R] = True; B = np.where(~inR)[0]
    L2 = (Lap @ Lap).tocsr()
    M = V.copy(); M[R] = spsolve(L2[R][:, R].tocsc(), -(L2[R][:, B] @ V[B]))
    _, fi, C = igl.point_mesh_squared_distance(V[R], M, HT)
    fn = np.cross(M[HT[:, 1]] - M[HT[:, 0]], M[HT[:, 2]] - M[HT[:, 0]]); fn /= np.maximum(np.linalg.norm(fn, axis=1, keepdims=True), 1e-20)
    centre = np.array([0.0, V[R, 1].mean(), V[R, 2].mean()])
    n = fn[fi]; n *= np.sign(((C - centre) * n).sum(1))[:, None]           # outward: away from the head's middle
    return dict(R=R, w=w, h=((V[R] - C) * n).sum(1), C=C, n=n, M=M, HT=HT)
