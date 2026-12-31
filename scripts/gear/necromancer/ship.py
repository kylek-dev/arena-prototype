"""Writes the Gravekeeper as the files the game wears: assets/gear/necromancer/<kit>/<slot>.glb and textures/<slot>-*.jpg.

    python necromancer/ship.py WORK_ROOT [--body human-female] [--no-textures] [PIECE...]        (numpy, Pillow)

Another body wears the same textures: ship its files with --no-textures. The joints of the coat's net are measured on the
body, so they come from WORK_ROOT/follow.json (make_set.py, carry_over.py), not from this folder's."""
import argparse
import importlib
import json
import os

import numpy as np

import base  # noqa: F401  (finds the shared tools)
import export
from kitpose import KIT_ID, REPO, Kit

SLOT = {"circlet": "head", "boneguards": "shoulders", "coat": "chest", "undercoat": "shirt", "forearms": "wrists", "blackgloves": "hands",
        "waistbelt": "waist", "leggings": "legs", "tallboots": "feet"}
# what a sheet ships at: 1024, or what keeps it over 10.24 px a cm
TEX = {"circlet": 512, "undercoat": 1904, "leggings": 1408, "tallboots": 1616, "coat": 2304, "blackgloves": 1232}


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
    out = os.path.join(REPO, "assets/gear/necromancer")
    mods = {n: importlib.import_module(n) for n in SLOT}
    hides = {n: getattr(m, "HIDES", {}) for n, m in mods.items()}
    follow = json.load(open(os.path.join(a.root, "follow.json")))
    kit = Kit(a.body)
    for n in a.pieces:
        work, slot = os.path.join(a.root, n), SLOT[n]
        low = np.load(os.path.join(work, "low.npz"))
        if not a.no_textures:
            export.pictures(os.path.join(work, "maps"), TEX.get(n, 1024), os.path.join(out, "textures"), slot)
        tells = getattr(mods[n], "TELLS", None)
        export.write(low, np.load(os.path.join(work, "normals.npy")), kit, follow["joints"], os.path.join(out, KIT_ID[a.body], slot + ".glb"),
                     f"../textures/{slot}", faces(n, low, hides), hides[n].get("body", []), tells(a.body, *([follow["drape"]] if n == "coat" else [])) if callable(tells) else tells)


if __name__ == "__main__":
    main()
