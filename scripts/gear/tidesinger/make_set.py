"""Builds pieces of the Tidesinger's set for the source body.

    python tidesinger/make_set.py WORK_ROOT PIECE[,PIECE...]|all [--size 2048] [--low-only]        (numpy, scipy)

Writes WORK_ROOT/<piece>/low.npz, and without --low-only the dense twins, for bake.py and the painter."""
import argparse
import importlib
import os
import time

import tide
from tide import body
import forge

forge.REACH = {tide.BRONZE: .0060, tide.BRIGHT: .0036, tide.NAVY: .0070, tide.EDGE: .0050, tide.FITTING: .0024, tide.DARK: .0055, tide.WOOL: .0070, tide.RINGS: .0060}
# outermost last: a piece may ask an earlier one for its shape
PIECES = ["seacoat", "seatrousers", "seaboots", "mailcoat", "seabelt", "armguards", "seagloves", "circlet", "shellguards"]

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
        work = os.path.join(a.root, n)
        forge.save_low(m.parts(False, body()), work, a.size, None, 0.0, getattr(m, "OPEN", {}))
        if not a.low_only:
            forge.save_dense(m.parts(True, body()), work)
        print(n, round(time.time() - t0, 1), "s", flush=True)
