"""Writes shoot.py's job for the set and tiles what it took.

    python nightblade/pictures.py WORK_ROOT job NAME VIEW[,VIEW...] [--clay] [--only P,P] [--without P,P] [--hair Hair_Waves|none] [--px 900] [--samples 24] [--tag 1024] [--daggers hand|back]
    python nightblade/pictures.py WORK_ROOT tile NAME [--cols 4]

A VIEW is front, side, back, left, close:x,y,z,width,dx,dy(,up) or CLIP@TIME@VIEW (runs/Dagger_Run_Forward@.3@front)."""
import argparse
import importlib
import json
import os

import numpy as np

import leather
import ship
from make_set import PIECES

HERE = os.path.dirname(os.path.abspath(__file__))
CLAY = [(.45, .45, .46), (.115, .110, .095), (.020, .021, .022), (.040, .018, .022), (.015, .015, .016), (.1, .1, .1), (.075, .068, .085), (.014, .012, .015)]
LIGHTS = [["key", [.9, -3, 3.2], 1.5, 170, [1, .97, .92]], ["fill", [-3, -2, 1.5], 2, 60, [.85, .92, 1]], ["rim", [-1.5, 3, 2.6], 1.5, 130, [.9, .95, 1]], ["b2", [1.8, 2.6, 1.2], 1.5, 50, [1, 1, 1]]]
WAYS = {"front": (0, -1), "back": (0, 1), "side": (1, 0), "left": (1, 0), "right": (-1, 0), "three": (.7, -1), "threer": (-.7, -1), "rear": (.7, 1), "rearr": (-.7, 1)}


def view(v, posed):
    if v.startswith("close:"):
        x = [float(q) for q in v[6:].split(",")]
        c, w, d, up = x[:3], x[3], x[4:6], x[6] if len(x) > 6 else .1
        n = float(np.hypot(*d))
        return {"from": [c[0] + d[0] / n * 6, c[1] + d[1] / n * 6, c[2] + up * 6], "at": c, "lens": 36 * 6 / w}
    if v.startswith("near-"):                        # near-back-upper: a posed view, half as wide, on her upper or lower half
        _, w, h = v.split("-")
        d = np.array(WAYS[w]) / np.hypot(*WAYS[w])
        c = [0, 0, 1.28 if h == "upper" else .60]
        return {"from": [d[0] * 12, d[1] * 12, c[2] + 1.6], "at": c, "lens": 370}
    d = np.array(WAYS[v]) / np.hypot(*WAYS[v])
    c = [0, 0, .78 if posed else .9]
    return {"from": [d[0] * 12, d[1] * 12, c[2] + (1.6 if posed else 0)], "at": c, "lens": 216}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("root"); ap.add_argument("what"); ap.add_argument("name"); ap.add_argument("views", nargs="?")
    ap.add_argument("--clay", action="store_true"); ap.add_argument("--only"); ap.add_argument("--without", default="")
    ap.add_argument("--hair", default="Hair_Waves"); ap.add_argument("--px", type=int, default=900); ap.add_argument("--samples", type=int, default=24)
    ap.add_argument("--cols", type=int, default=4); ap.add_argument("--tag", default="1024"); ap.add_argument("--daggers", choices=["hand", "back"])
    a = ap.parse_args()
    job = f"{a.root}/{a.name}.json"
    if a.what == "tile":
        from PIL import Image
        s = json.load(open(job))["shots"]
        n = s[0]["size"][0]
        c = min(a.cols, len(s))
        im = Image.new("RGB", (n * c, n * -(-len(s) // c)), (118, 118, 118))
        for i, x in enumerate(s):
            q = Image.open(f"{a.root}/r/{x['name']}.png").convert("RGBA")
            im.paste(q, (i % c * n, i // c * n), q)
        im.save(f"{a.root}/r/{a.name}.png")
        print(f"{a.root}/r/{a.name}.png")
        return
    worn = [p for p in (a.only.split(",") if a.only else PIECES) if p not in a.without.split(",") and os.path.exists(f"{a.root}/{p}/low.npz")]
    hides = {p: getattr(importlib.import_module(p), "HIDES", {}) for p in worn}
    off = lambda what: sorted({h for p in worn for h in hides[p].get(what, [])})
    slots = {ship.SLOT[p] for p in worn}
    skin = [h.partition(" with:") for h in off("body")]
    skin = [h for h, _, w in skin if not w or slots >= set(w.split(","))]
    piece = []
    names = {"undershirt": "shirt"}
    for p in worn:
        q = dict(mesh=f"{a.root}/{p}/low.npz", follow=f"{HERE}/follow.json", hide=off(names.get(p, p)))
        if not a.clay and os.path.exists(f"{a.root}/{p}/maps/color.png"):
            t = next((t for t in (f"_{x}" for x in a.tag.split(",")) if os.path.exists(f"{a.root}/{p}/maps/color{t}.png")), "")
            q.update(maps=f"{a.root}/{p}/maps", tag=t)
        piece.append(q)
    knives = lambda w: dict(mesh=f"{a.root}/dagger_{w}/{'over' if w == 'back' and 'jacket' in worn else 'low'}.npz", **({} if a.clay else {"maps": f"{a.root}/dagger_{w}/maps"}))
    shots = []
    for i, v in enumerate(a.views.split(";")):
        clip = v.split("@")
        s = dict(name=f"{a.name}-{i}", size=[a.px, a.px], body="human-female", piece=piece[0], extra=piece[1:], hide_body=skin, view=view(clip[-1], len(clip) > 1))
        if len(clip) > 1:
            s.update(clip=clip[0], time=float(clip[1]))
        if a.daggers:
            s["extra"] = s["extra"] + [knives(a.daggers)]
        if a.hair != "none":
            s["hair"] = a.hair
        for p in worn:
            tells = getattr(importlib.import_module(p), "TELLS", None) or {}
            s.update({x: y for x, y in ({} if callable(tells) else tells).items() if x == "tuck"})
        shots.append(s)
    json.dump(dict(out=f"{a.root}/r", samples=a.samples, world=1.0, clay=CLAY, clay_metal=[0, 4], hair_color=[.75, .75, .77], lights=LIGHTS, shots=shots), open(job, "w"))
    print(job)


if __name__ == "__main__":
    main()
