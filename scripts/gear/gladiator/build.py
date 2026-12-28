"""Builds one piece of the Gladiator's set (or all of them) for the source body.

    python gladiator/build.py WORK_ROOT PIECE[,PIECE...]|all [--size 2048] [--low-only]        (numpy, scipy)

Writes WORK_ROOT/<piece>/low.npz, and without --low-only the dense twins, for bake.py, paint.py and export.py."""
import argparse
import importlib
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import Body

import forge

PIECES = ["shirt", "pants", "boots", "chest", "belt", "bracers", "gloves", "helmet", "shoulders"]
if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("root")
    ap.add_argument("pieces")
    ap.add_argument("--size", type=int, default=2048)
    ap.add_argument("--low-only", action="store_true")
    a = ap.parse_args()
    b = Body()
    for n in PIECES if a.pieces == "all" else a.pieces.split(","):
        t0 = time.time()
        m = importlib.import_module(n)
        work = os.path.join(a.root, n)
        forge.save_low(m.parts(False, b), work, a.size, getattr(m, "line", lambda b: None)(b), getattr(m, "CALM", 0.0), getattr(m, "OPEN", {}))
        if not a.low_only:
            forge.save_dense(m.parts(True, b), work)
        print(n, round(time.time() - t0, 1), "s", flush=True)
