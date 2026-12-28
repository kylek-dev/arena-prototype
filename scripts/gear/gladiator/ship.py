"""Writes the finished set as the files the game wears: assets/gear/gladiator/<kit>/<slot>.glb and textures/<slot>-*.jpg.

    python gladiator/ship.py WORK_ROOT [--body human-female] [--no-textures] [PIECE...]        (numpy, Pillow)

Another body wears the same textures: ship its files with --no-textures."""
import argparse
import importlib
import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.dirname(HERE)]
import export
from kitpose import KIT_ID, REPO, Kit

SLOT = {"helmet": "head", "shoulders": "shoulders", "chest": "chest", "shirt": "shirt", "bracers": "wrists", "gloves": "hands",
        "belt": "waist", "pants": "legs", "boots": "feet"}
# what a sheet ships at: 1024, or what keeps it over 10.24 px a cm
TEX = {"shirt": 1696, "pants": 1472, "belt": 1344, "boots": 1280}


def faces(piece, low, hides):
    """The piece's quads by what decides whether they show: {"": always, "unless:<slot>", "when:<slot>"}."""
    names, part = [str(n) for n in low["names"]], low["part"][low["f"][:, 0]]
    named = lambda heads: np.isin(part, [i for i, n in enumerate(names) if n.startswith(tuple(heads))])
    out, left = {}, np.ones(len(part), bool)
    for other, h in hides.items():
        what = h.get(piece, [])
        keep = np.isin(low["under"], [int(w[1:]) for w in what if w.startswith(":")] or [-1])
        if heads := [w for w in what if not w.startswith(":")]:
            keep |= named(heads)
        if what:
            out[f"unless:{SLOT[other]}"] = keep & left
            left = left & ~keep
    if heads := hides[piece].get("alone"):                      # there only over a chest
        out["when:chest"] = named(heads) & left
        left = left & ~out["when:chest"]
    return {"": left, **out}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("root")
    ap.add_argument("pieces", nargs="*", default=list(SLOT))
    ap.add_argument("--body", default="human-female")
    ap.add_argument("--no-textures", action="store_true")
    a = ap.parse_args()
    out = os.path.join(REPO, "assets/gear/gladiator")
    hides = {n: getattr(importlib.import_module(n), "HIDES", {}) for n in SLOT}
    own = os.path.join(a.root, "follow.json")                 # another body's, from carry_over.py
    follow = json.load(open(own if os.path.exists(own) else os.path.join(HERE, "../pitwarden/follow.json")))["joints"]
    kit = Kit(a.body)
    for n in a.pieces:
        work, slot = os.path.join(a.root, n), SLOT[n]
        low = np.load(os.path.join(work, "low.npz"))
        if not a.no_textures:
            export.pictures(os.path.join(work, "maps"), TEX.get(n, 1024), os.path.join(out, "textures"), slot)
        export.write(low, np.load(os.path.join(work, "normals.npy")), kit, follow, os.path.join(out, KIT_ID[a.body], slot + ".glb"),
                     f"../textures/{slot}", faces(n, low, hides), hides[n].get("body", []))


if __name__ == "__main__":
    main()
