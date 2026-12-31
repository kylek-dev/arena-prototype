"""Builds pieces of the Necromancer's set for the source body.

    python necromancer/make_set.py WORK_ROOT PIECE[,PIECE...]|all [--size N] [--low-only]        (numpy, scipy, matplotlib)

Writes WORK_ROOT/<piece>/low.npz and WORK_ROOT/follow.json (the guards' joints and the coat's), and without --low-only the
dense twins for the bake."""
import argparse
import importlib
import json
import os
import time

import base
from base import body
import forge
from ship import TEX

forge.REACH = {base.IRON: .0030, base.EDGING: .0040, base.LEATHER: .0055, base.CLOTH: .0065, base.DARK_IRON: .0034, base.BONE: .0060, base.PURPLE: .0045, base.WOOL: .0065}
PIECES = ["undercoat", "leggings", "tallboots", "coat", "waistbelt", "blackgloves", "forearms", "circlet", "boneguards"]

if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("root")
    ap.add_argument("pieces")
    ap.add_argument("--size", type=int, help="default: the largest it is painted at")
    ap.add_argument("--low-only", action="store_true")
    a = ap.parse_args()
    for n in PIECES if a.pieces == "all" else a.pieces.split(","):
        t0 = time.time()
        m = importlib.import_module(n)
        work = os.path.join(a.root, n)
        forge.save_low(m.parts(False, body()), work, a.size or max(2048, TEX.get(n, 0)), None, 0.0, getattr(m, "OPEN", {}))
        if not a.low_only:
            forge.save_dense(m.parts(True, body()), work)
        print(n, round(time.time() - t0, 1), "s", flush=True)
    import coat
    own = json.load(open(os.path.join(base.HERE, "follow.json")))["joints"]
    json.dump({"joints": own + coat.follow(), "drape": coat.net_points().tolist()}, open(os.path.join(a.root, "follow.json"), "w"))
