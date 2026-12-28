"""Writes Hushed Hide as the files the game wears: assets/gear/nightblade/<kit>/<slot>.glb and textures/<slot>-*.jpg.

    python nightblade/ship.py WORK_ROOT [--no-textures] [PIECE...]        (numpy, Pillow)

Only for the human female so far. The gladiator's ship.py does the same for that set (ADR 0208)."""
import argparse
import importlib
import os

import numpy as np

import leather  # noqa: F401  (finds the shared tools)
import export
import json
from kitpose import KIT_ID, REPO, Kit

HERE = os.path.dirname(os.path.abspath(__file__))
SLOT = {"mask": "head", "mantle": "shoulders", "jacket": "chest", "undershirt": "shirt", "vambraces": "wrists", "wraps": "hands",
        "sash": "waist", "trousers": "legs", "footwear": "feet"}
# what a sheet ships at: 1024, or what keeps it over 10.24 px a cm; the mask is small
TEX = {"undershirt": 1792, "trousers": 1408, "footwear": 1568, "jacket": 1344, "mask": 512}
BODY = "human-female"


def faces(piece, low, hides):
    """The piece's quads by what decides whether they show: {"": always, "unless:<slot>": without that piece}. A piece's
    HIDES names what it covers of another by the number `covered` gave those quads (":1")."""
    out, left = {}, np.ones(len(low["f"]), bool)
    for other, h in hides.items():
        under = [int(w[1:]) for w in h.get({"undershirt": "shirt"}.get(piece, piece), [])]
        if under:
            out[f"unless:{SLOT[other]}"] = np.isin(low["under"], under) & left
            left = left & ~out[f"unless:{SLOT[other]}"]
    return {"": left, **out}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("root")
    ap.add_argument("pieces", nargs="*", default=list(SLOT))
    ap.add_argument("--no-textures", action="store_true")
    a = ap.parse_args()
    out = os.path.join(REPO, "assets/gear/nightblade")
    hides = {n: getattr(importlib.import_module(n), "HIDES", {}) for n in SLOT}
    follow = json.load(open(os.path.join(HERE, "follow.json")))["joints"]
    kit = Kit(BODY)
    for n in a.pieces:
        work, slot = os.path.join(a.root, n), SLOT[n]
        low = np.load(os.path.join(work, "low.npz"))
        if not a.no_textures:
            export.pictures(os.path.join(work, "maps"), TEX.get(n, 1024), os.path.join(out, "textures"), slot)
        export.write(low, np.load(os.path.join(work, "normals.npy")), kit, follow, os.path.join(out, KIT_ID[BODY], slot + ".glb"),
                     f"../textures/{slot}", faces(n, low, hides), hides[n].get("body", []), getattr(importlib.import_module(n), "TELLS", None))


if __name__ == "__main__":
    main()
