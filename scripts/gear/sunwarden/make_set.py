"""Builds pieces of the Sunwarden's set for the source body.

    python sunwarden/make_set.py WORK_ROOT PIECE[,PIECE...]|all [--size 2048] [--low-only]        (numpy, scipy)

Writes WORK_ROOT/<piece>/low.npz, and without --low-only the dense twins, for bake.py and paint_ash.py."""
import argparse
import importlib
import os
import time

import base
from base import body
import forge

forge.REACH = {base.STEEL: .0052, base.RIM: .0036, base.CLOTH: .0070, base.LEATHER: .0055, base.IRON: .0020, base.ROPE: .0040, base.TABARD: .0060, base.MAIL: .0060}
# outermost last: a piece may ask an earlier one for its shape
PIECES = ["tunic", "breeches", "highboots", "hauberk", "girdle", "splints", "handwraps", "cowl", "pauldrons"]

if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("root")
    ap.add_argument("pieces")
    ap.add_argument("--size", type=int, default=2048)
    ap.add_argument("--low-only", action="store_true")
    a = ap.parse_args()
    for n in PIECES if a.pieces == "all" else a.pieces.split(","):
        t0 = time.time()
        m = importlib.import_module(n)
        forge.REACH[base.CLOTH] = .0105 if n == "cowl" else .0070        # the hood's folds stand farther off
        work = os.path.join(a.root, n)
        forge.save_low(m.parts(False, body()), work, a.size, None, 0.0, getattr(m, "OPEN", {}))
        if not a.low_only:
            forge.save_dense(m.parts(True, body()), work)
        print(n, round(time.time() - t0, 1), "s", flush=True)
