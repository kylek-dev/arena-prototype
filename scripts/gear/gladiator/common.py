"""Shorthands every piece of the Gladiator's set uses: a steel plate with its bronze rim, rivets, a strap round a limb."""
import os
import sys

import numpy as np

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import marks
import smithkit as k
from bodywrap import Body, Shell, Wrap, mirrored, rigid, skinned, turned
from smithkit import smooth

lin = lambda n: np.linspace(0, 1, n)
CORNER = {False: [np.pi / 4], True: np.linspace(0, np.pi / 2, 10)}


def armor(name, sheet, rows, cols, dense, seed=1, marks_=12, sides=("back", "bottom", "front", "top"), mat=k.STEEL,
          pieces=2, fine=(260, 300)):
    """A steel plate and the bronze on its edges. `rows`, `cols`: the game mesh's stations (numbers or how many)."""
    r = lin(fine[0]) if dense else lin(rows) if np.isscalar(rows) else np.asarray(rows)
    c = lin(fine[1]) if dense else lin(cols) if np.isscalar(cols) else np.asarray(cols)
    ri = lin(40) if dense else r[[0, len(r) // 2, -1]] if len(r) > 2 else r
    out = [k.plate(name, sheet, r, c, mat=mat, inner_rows=ri, relief=marks.steel_relief(seed, marks_) if dense else None)]
    if sides:
        out.append(k.rim(name + "_rim", sheet, sides, r, c, CORNER[dense], around=40 if dense else None,
                         relief=marks.bronze_relief if dense else None, pieces=1 if dense else pieces))
    return out


def studs(name, sheet, places, dense, across=k.RIVET_SMALL, sides=8):
    out = []
    for i, (s, t) in enumerate(places):
        p, n, *_ = sheet.frame(s, t)
        out.append(k.rivet(f"{name}_{i}", p, n, across, sides=60 if dense else sides, rings=20 if dense else None,
                           relief=marks.rivet_relief if dense else None))
        out[-1].group = "rivets"
    return out


def leather(name, sheet, rows, cols, dense, mat=k.OXBLOOD, seam=None, thick=k.LEATHER, inner=.3):
    r, c = (lin(240), lin(300)) if dense else (lin(rows) if np.isscalar(rows) else rows, lin(cols) if np.isscalar(cols) else cols)
    ri = lin(40) if dense else r[[0, len(r) // 2, -1]] if len(r) > 2 else r
    return k.plate(name, sheet, r, c, thick=thick, mat=mat, inner_rows=ri, inner_scale=inner,
                   relief=(seam.relief if seam else marks.leather_relief) if dense else None)


def strap(name, line, dense, at=None, low=20, pieces=2):
    return marks.buckled(line, dense, at, low, name, pieces)


def carried(parts, joints):
    return [rigid(p, joints) for p in parts]
