"""Builds pieces of the Nightblade's set for the source body.

    python nightblade/make_set.py WORK_ROOT PIECE[,PIECE...]|all [--size 2048] [--low-only]        (numpy, scipy)

Writes WORK_ROOT/<piece>/low.npz, and without --low-only the dense twins, for bake.py and paint_hide.py."""
import argparse
import importlib
import json
import os
import time

import leather
from forms import body
import forge

forge.REACH = {leather.SILVER: .0014, leather.BINDING: .0032, leather.CHARCOAL: .0060, leather.PLUM: .0055, leather.BLACK: .0020,
               leather.THREAD: .0012, leather.SASH: .0065, leather.TROUSER: .0070}
# outermost last: a piece may ask an earlier one for its shape
PIECES = ["undershirt", "trousers", "footwear", "jacket", "sash", "vambraces", "wraps", "mask", "mantle"]

if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("root")
    ap.add_argument("pieces")
    ap.add_argument("--size", type=int, default=2048)
    ap.add_argument("--low-only", action="store_true")
    a = ap.parse_args()
    spent = os.path.join(a.root, "minutes.json")
    for n in PIECES if a.pieces == "all" else a.pieces.split(","):
        t0 = time.time()
        m = importlib.import_module(n)
        work = os.path.join(a.root, n)
        forge.save_low(m.parts(False, body()), work, a.size, None, 0.0, getattr(m, "OPEN", {}))
        if not a.low_only:
            forge.save_dense(m.parts(True, body()), work)
        print(n, round(time.time() - t0, 1), "s", flush=True)
