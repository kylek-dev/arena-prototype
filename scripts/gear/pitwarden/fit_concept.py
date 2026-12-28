"""Finds form.json: the bows and the camera that draw the concept's own lines (traced by hand below).

    python fit_concept.py [overlay.png concept.png]        (numpy, scipy, Pillow)"""
import json
import os
import sys

import numpy as np
from scipy.interpolate import PchipInterpolator
from scipy.optimize import least_squares

from form import BEHIND, HERE, KEYS, ROWS, bow, project

# drawn lines, concept pixels: a bow's visible run from its silhouette end to its front end
RUNS = {
    "dome_rim": [(200, 413), (250, 423), (300, 440), (350, 459), (400, 480), (450, 504), (500, 530), (550, 556),
                 (600, 589), (645, 612)],
    "plate_1": [(152, 541), (200, 552), (250, 568), (300, 585), (350, 603), (400, 622), (450, 641), (500, 660),
                (545, 674)],
    "plate_2": [(118, 676), (150, 692), (200, 710), (250, 723), (300, 735), (350, 747), (400, 758), (468, 773)],
    "plate_3": [(95, 815), (120, 836), (150, 850), (200, 864), (250, 873), (300, 880), (350, 885), (425, 887)],
    "ridge_top": [(490, 150), (515, 108), (550, 82), (590, 74), (640, 85), (690, 120), (730, 166), (765, 226),
                  (800, 306), (825, 386), (842, 460), (843, 485)],
    "valley": [(560, 186), (620, 195), (660, 221), (700, 257), (735, 302), (765, 360), (790, 420), (822, 480)],
}
CORNERS = {"dome_rim": (645, 612), "plate_1": (545, 674), "plate_2": (468, 773), "plate_3": (425, 887),
           "ridge_top": (843, 485), "valley": (822, 490)}
# outline against the background: the form just touches these (point, outward normal by neighbours)
DOME = [(205, 385), (222, 350), (250, 310), (300, 260), (350, 226), (400, 204), (450, 193), (490, 188)]
# the scale and place on her: the set picture and her own arm (metres): bow, key, value, tolerance
PRIOR = [("ridge_top", "cx", .165, .012), ("valley", "cx", .180, .012), ("crown", "cx", .205, .012),
         ("ridge_top", "alpha", -.10, .15), ("valley", "alpha", .05, .2), ("crown", "alpha", .6, .25),
         ("dome_rim", "alpha", 1.0, .2), ("plate_1", "alpha", 1.12, .15), ("plate_2", "alpha", 1.2, .1),
         ("plate_3", "alpha", 1.22, .08)]
PRIOR += [(r, "back", 1.75, .15) for r in ROWS] + [(r, "front", 1.6, .35) for r in ROWS]
PRIOR += [(r, "w", v, .012) for r, v in zip(ROWS, (.093, .09, .096, .100, .097, .093, .090))]
START = [[.165, 1.46, -.1, .11, .093, 1.6, 1.75], [.18, 1.45, .05, .08, .09, 1.6, 1.75],
         [.205, 1.42, .6, .10, .096, 1.6, 1.75], [.215, 1.385, 1.0, .10, .098, 1.6, 1.75],
         [.225, 1.355, 1.12, .09, .092, 1.6, 1.75], [.235, 1.32, 1.2, .085, .088, 1.6, 1.75],
         [.245, 1.285, 1.22, .08, .085, 1.6, 1.75]]
SHARED = [.065, .85, 0., 0.]
CAM = [np.radians(40), np.radians(22), 0., 1.3, 1024 * 3.6, 470., 500., -.24, .03, 1.42]


def unpack(x):
    n = len(ROWS) * len(KEYS)
    return x[:n].reshape(len(ROWS), -1), x[n:n + 4], x[n + 4:]


def near(points, line):
    """Distance from each point to a polyline."""
    a, b = line[:-1], line[1:]
    p = np.asarray(points, float)[:, None]
    ab = b - a
    s = np.clip(((p - a) * ab).sum(-1) / np.maximum((ab ** 2).sum(-1), 1e-9), 0, 1)
    d = np.linalg.norm(p - (a + s[..., None] * ab), axis=-1)
    return d.min(1)


def dome(B, sh, n=9, m=25):
    """The dome's skin between valley and rim, as a grid."""
    s = PchipInterpolator([0, .45, 1.], B[1:4], axis=0)(np.linspace(0, 1, n))
    b = np.interp(np.linspace(0, 1, n), [0, .45, 1], BEHIND[1:4])
    return np.array([bow(r, sh, np.linspace(-1, 1, m), y) for r, y in zip(s, b)])


def residuals(x):
    B, sh, cam = unpack(x)
    out = []
    t = np.linspace(-1, 1, 81)
    for name, pts in RUNS.items():
        L = project(bow(B[ROWS.index(name)], sh, t, BEHIND[ROWS.index(name)]), cam)
        out.append(near(pts, L) / 3)
        out.append((L[-1] - CORNERS[name]) / 4)
    G = project(dome(B, sh), cam).reshape(-1, 2)
    D = np.array(DOME, float)
    g = np.gradient(D, axis=0)
    nrm = np.c_[g[:, 1], -g[:, 0]]
    nrm /= np.linalg.norm(nrm, axis=1)[:, None]
    ctr = np.array([500, 450.])
    nrm *= np.sign(((D - ctr) * nrm).sum(1))[:, None]
    over = (G @ nrm.T)
    out.append((over.max(0) - (D * nrm).sum(1)) / 4)
    # each lower plate's silhouette end: the run's first point is where that bow is leftmost
    for name in ("dome_rim", "plate_1", "plate_2", "plate_3"):
        L = project(bow(B[ROWS.index(name)], sh, t, BEHIND[ROWS.index(name)]), cam)
        out.append([(L[:, 0].min() - RUNS[name][0][0] + 8) / 4])
    for r, k, v, tol in PRIOR:
        out.append([(B[ROWS.index(r), KEYS.index(k)] - v) / tol])
    out.append(np.diff(B[3:, 3]) / .01)
    out.append([(sh[0] - .065) / .006, (sh[1] - .85) / .1, sh[2] / .12, sh[3] / .03, (cam[2]) / .1,
                (cam[4] / 1024 - 3.6) / .6, (cam[5] - 512) / 60, (cam[6] - 512) / 60,
                (cam[7] + .24) / .05, (cam[8] - .03) / .05, (cam[9] - 1.42) / .05])
    top = bow(B[0], sh, [0.])[0, 2]
    low = bow(B[6], sh, t, BEHIND[6])[:, 2].min()
    out.append([(top - 1.585) / .006, (low - 1.275) / .006, (bow(B[3], sh, [0.])[0, 0] - .309) / .006,
                (bow(B[6], sh, [0.])[0, 0] - .345) / .005])
    return np.concatenate([np.ravel(o) for o in out])


if __name__ == "__main__":
    x0 = np.concatenate([np.ravel(START), SHARED, CAM])
    r = least_squares(residuals, x0, x_scale=np.maximum(np.abs(x0), .05), loss="soft_l1", max_nfev=400)
    B, sh, cam = unpack(r.x)
    json.dump({"rows": ROWS, "keys": KEYS, "bows": np.round(B, 5).tolist(), "shared": np.round(sh, 5).tolist(),
               "camera": np.round(cam, 5).tolist()}, open(os.path.join(HERE, "form.json"), "w"), indent=1)
    t = np.linspace(-1, 1, 81)
    for name, pts in RUNS.items():
        L = project(bow(B[ROWS.index(name)], sh, t, BEHIND[ROWS.index(name)]), cam)
        print(name, "mean", near(pts, L).mean().round(1), "max", near(pts, L).max().round(1), "corner off",
              np.linalg.norm(L[-1] - CORNERS[name]).round(1))
    print(np.round(B, 3)); print("shared", np.round(sh, 3)); print("cam deg", np.round(np.degrees(cam[:3]), 1), cam[3:])
    if len(sys.argv) > 2:
        from PIL import Image, ImageDraw
        im = Image.open(sys.argv[2]).convert("RGB")
        d = ImageDraw.Draw(im)
        for q in project(dome(B, sh, 11, 41), cam):
            d.line([tuple(p) for p in q], fill=(0, 160, 255))
        for name in RUNS:
            d.line([tuple(p) for p in project(bow(B[ROWS.index(name)], sh, t, BEHIND[ROWS.index(name)]), cam)], fill=(0, 255, 0), width=3)
        im.save(sys.argv[1])
