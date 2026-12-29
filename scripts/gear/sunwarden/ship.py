"""Writes Ashen Penitent as the files the game wears: assets/gear/sunwarden/<kit>/<slot>.glb and textures/<slot>-*.jpg.

    python sunwarden/ship.py WORK_ROOT [--body human-female] [--no-textures] [PIECE...]        (numpy, Pillow)

Another body wears the same textures: ship its files with --no-textures. The gladiator's ship.py does the same for that
set (ADR 0208)."""
import argparse
import importlib
import os

import numpy as np

import base  # noqa: F401  (finds the shared tools)
import export
import json
from kitpose import KIT_ID, REPO, Kit

HERE = os.path.dirname(os.path.abspath(__file__))
SLOT = {"brow": "head", "pauldrons": "shoulders", "hauberk": "chest", "tunic": "shirt", "splints": "wrists", "handwraps": "hands",
        "girdle": "waist", "breeches": "legs", "highboots": "feet"}
# what a sheet ships at: 1024, or what keeps it over 10.24 px a cm; the mask is small, and so is the brow band
TEX = {"brow": 512, "tunic": 1808, "breeches": 1392, "hauberk": 2176, "handwraps": 1232, "highboots": 1552}


def faces(piece, low, hides):
    """The piece's quads by what decides whether they show: {"": always, "unless:<slot>": without that piece}. A piece's
    HIDES names what it covers of another by the number `covered` gave those quads (":1")."""
    out, left = {}, np.ones(len(low["f"]), bool)
    for other, h in hides.items():
        under = [int(w[1:]) for w in h.get(piece, [])]
        if under:
            out[f"unless:{SLOT[other]}"] = np.isin(low["under"], under) & left
            left = left & ~out[f"unless:{SLOT[other]}"]
    return {"": left, **out}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("root")
    ap.add_argument("pieces", nargs="*", default=list(SLOT))
    ap.add_argument("--body", default="human-female")
    ap.add_argument("--no-textures", action="store_true")
    a = ap.parse_args()
    out = os.path.join(REPO, "assets/gear/sunwarden")
    hides = {n: getattr(importlib.import_module(n), "HIDES", {}) for n in SLOT}
    own = os.path.join(a.root, "follow.json")                 # another body's, from carry_over.py
    follow = json.load(open(own if os.path.exists(own) else os.path.join(HERE, "follow.json")))["joints"]
    kit = Kit(a.body)
    for n in a.pieces:
        work, slot = os.path.join(a.root, n), SLOT[n]
        low = np.load(os.path.join(work, "low.npz"))
        if not a.no_textures:
            export.pictures(os.path.join(work, "maps"), TEX.get(n, 1024), os.path.join(out, "textures"), slot)
        export.write(low, np.load(os.path.join(work, "normals.npy")), kit, follow, os.path.join(out, KIT_ID[a.body], slot + ".glb"),
                     f"../textures/{slot}", faces(n, low, hides), hides[n].get("body", []), tells(a.body) if callable(tells := getattr(importlib.import_module(n), "TELLS", None)) else tells)


if __name__ == "__main__":
    main()
