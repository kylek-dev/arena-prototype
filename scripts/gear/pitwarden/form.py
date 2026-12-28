"""The Pitwarden's form: a row of bows (front to back over the shoulder), from the neck ridge down to the last plate.

A bow is a flat curve C + H cos(t)^p e + W sin(t)^p f: `e` points out of the shoulder, `f` to the front.
Its numbers are in form.json, found by `fit_concept.py`: the concept's own drawn lines, seen by the concept's own
camera, with the body's size holding the scale. Space: the wearer's right shoulder mirrored to +X (outward), -Y
front, Z up, metres; `build.py` mirrors it back. Needs only numpy."""
import json
import os

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROWS = ["ridge_top", "valley", "crown", "dome_rim", "plate_1", "plate_2", "plate_3"]
# the arm hangs a little back from the shoulder: so far behind the first bow each one sits (metres)
BEHIND = [0, 0, 0, .004, .011, .018, .024]
KEYS = ["cx", "cz", "alpha", "h", "w", "front", "back"]     # per bow; alpha: e's angle from up towards outward


def load(path=os.path.join(HERE, "form.json")):
    d = json.load(open(path))
    return np.array(d["bows"], float), np.array(d["shared"], float), d["camera"]


def bow(row, shared, t, behind=0.0):
    """Points of one bow at t in [-1, 1] (back end to front end), `behind` metres further back."""
    cx, cz, alpha, h, w, front, back = row
    cy, p, yaw, droop = shared
    t = np.asarray(t, float)
    a = np.where(t >= 0, t * front, t * back)
    e = np.array([np.sin(alpha), 0, np.cos(alpha)])
    f = np.array([yaw, -1.0, droop])
    f /= np.linalg.norm(f)
    c, s = np.cos(a), np.sin(a)
    q = lambda v: np.sign(v) * np.abs(v) ** p
    return np.array([cx, cy + behind, cz]) + h * q(c)[..., None] * e + w * q(s)[..., None] * f


def project(P, cam):
    """Concept pixels (1024 square) of points in the true world (the wearer's right shoulder at -X)."""
    az, el, roll, dist, foc, u0, v0, tx, ty, tz = cam
    d = np.array([-np.sin(az) * np.cos(el), -np.cos(az) * np.cos(el), np.sin(el)])     # from target to camera
    right = np.array([np.cos(az), -np.sin(az), 0])
    up = np.cross(d, right)
    up = up if up[2] > 0 else -up
    r2 = np.cos(roll) * right + np.sin(roll) * up
    u2 = -np.sin(roll) * right + np.cos(roll) * up
    Q = P * np.array([-1, 1, 1]) - (np.array([tx, ty, tz]) + d * dist)
    z = -(Q @ d)
    return np.stack([u0 + foc * (Q @ r2) / z, v0 - foc * (Q @ u2) / z], -1)
