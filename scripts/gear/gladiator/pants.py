"""The pants: dark blue-gray wool, close under the skirt, loose from mid-thigh and bunched above the knee, into the boots."""
from common import *
from smithkit import fbm, noise

HIDES = {"body": ["Trunks", "Body_Knees"]}


def shell(b):
    keep = lambda p: np.minimum(p[:, 2] - .375, 1.070 - p[:, 2])
    off = lambda p: .0030 + .0025 * smooth(p[:, 2], .52, .46) + .024 * smooth(p[:, 2], .555, .62) * (1 - smooth(p[:, 2], .72, .85)) + .006 * smooth(p[:, 2], .60, .54) * smooth(p[:, 2], .43, .50)
    s = Shell(b, ["Trunks", "Body_Abdomen", "Body_Knees", "Body_Calves"], keep, off, ease=2)
    return s.fold(lambda p: .0055 * wave(p)[0])


def wave(p):
    """The big folds: cloth sagging over the knee, slanting round the leg."""
    x, y, z = np.abs(p[:, 0]) - .112, p[:, 1] - .04, p[:, 2]
    a = np.arctan2(x, -y)
    band = np.exp(-((z - .645) / .050) ** 2)
    u = (z + .016 * np.sin(a + .6) + .010 * noise(p, .06, 811)) / .036 * np.pi * 2
    return band * np.sin(u), band


def relief(p, n):
    w, band = wave(p)
    low = np.exp(-((p[:, 2] - .55) / .03) ** 2)
    t = np.stack([p[:, 0] * .8, p[:, 1] * .8, p[:, 2] * 1.6 + .5 * p[:, 1]], -1)
    m = noise(t + .010 * noise(p, .04, 812)[:, None], .042, 813) + .45 * noise(t, .020, 814)
    r = np.clip(1 - np.abs(m) * 2.0, 0, 1) ** 2 * smooth(noise(p, .09, 815), -.45, .35)
    r = r * (.30 + .7 * band + .6 * low)
    seam = np.exp(-((p[:, 1] - .052) / .0015) ** 2) * (np.abs(np.abs(p[:, 0]) - .11) > .035) * (p[:, 2] < .95)
    h = .0030 * r + .0012 * band * np.abs(w) - .0011 * seam + .0007 * fbm(p, .02, 816, 3)
    return h, dict(edge=np.clip(.8 * r + .5 * np.clip(w, 0, 1), 0, 1), pull=np.clip(.9 * np.clip(-w, 0, 1) + .5 * seam, 0, 1))


def parts(dense, b):
    s = shell(b)
    if dense:
        return [s.dense("pants", k.CLOTH, relief, 4)]
    return [covered(s.part("pants", k.CLOTH), {1: lambda p: p[:, 2] < .425, 2: lambda p: p[:, 2] > .915 - .043 * (np.abs(p[:, 0]) > .105)})]
