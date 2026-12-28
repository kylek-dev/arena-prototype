"""The pictures make.sh takes of a piece: alone on the body from four sides, close, among the set, and in three clips."""
import importlib
import json
import os
import sys

root, piece, mode, tag = sys.argv[1:5]
HERE = os.path.dirname(os.path.abspath(__file__))
FOLLOW = os.path.join(HERE, "../pitwarden/follow.json")
SET = ["shirt", "pants", "boots", "chest", "belt", "bracers", "gloves", "helmet", "shoulders"]
# middle of the piece, width of the picture (metres), the close view's direction
sys.path[:0] = [HERE]
from ship import SLOT, TEX  # noqa: E402

AT = {"shirt": ([0, .05, 1.27], 1.0, (-.5, -1)), "pants": ([0, .05, .74], .75, (-.6, -1)), "boots": ([0, 0, .32], .72, (.8, -1)),
      "chest": ([0, .04, 1.33], .62, (-.6, -1)), "belt": ([0, .03, .88], .72, (.6, -1)), "bracers": ([.37, .08, 1.08], .42, (.9, -.7)),
      "gloves": ([.45, .02, .90], .36, (.9, -.6)), "helmet": ([0, .01, 1.63], .42, (-.7, -1)), "shoulders": ([0, .04, 1.40], .86, (.7, -1))}
at, wide, near = AT[piece]
one = lambda n: dict(mesh=f"{root}/{n}/low.npz", follow=FOLLOW, **(dict(maps=f"{root}/{n}/maps", tag=f"_{TEX.get(n, 1024)}") if os.path.exists(f"{root}/{n}/maps/color_{TEX.get(n, 1024)}.png") else {}))
# what a piece covers: HIDES = {"body": [kit nodes], "<piece>": [names its parts start with]} in the piece's file
hides = {n: getattr(importlib.import_module(n), "HIDES", {}) for n in SET if os.path.exists(f"{HERE}/{n}.py")}
def seen(names):
    """The pieces and the body's parts as the game would show them when exactly these pieces are worn."""
    off = lambda what: sorted({h for n in names for h in hides.get(n, {}).get(what, [])})
    alone = hides.get("shoulders", {}).get("alone", []) if "chest" not in names else []
    body = [h.partition(" with:") for h in off("body")]
    body = [h for h, _, w in body if not w or {SLOT[n] for n in names} >= set(w.split(","))]
    return [dict(one(n), hide=off(n) + (alone if n == "shoulders" else [])) for n in names], body


def view(d, w=wide, c=at, up=.15):
    far = 5.0
    n = (d[0] ** 2 + d[1] ** 2) ** .5
    return {"from": [c[0] + d[0] / n * far, c[1] + d[1] / n * far, c[2] + up * far], "at": c, "lens": 36 * far / w}


V = [("front", (0, -1), {}), ("side", (1, 0), {}), ("back", (0, 1), {}), ("close", near, dict(w=wide * .55)),
     ("set", near, {}), ("run", near, dict(clip="kit/Move_Forward", time=.21)), ("swing", near, dict(clip="kit/Attack", time=.35)),
     ("raised", near, dict(clip="casting/Cast_Throw_Release", time=.1))]
px = 900 if mode == "full" else 512
if "--tile" not in sys.argv:
    shots = []
    for n, d, x in V:
        worn = n in ("set", "run", "swing", "raised")
        wv = x.get("w", wide * (1.25 if worn else 1))
        shots.append(dict(name=f"{piece}-{tag}-{n}", view=view(d, wv), size=[px, px], body="human-female", piece=(q := seen([piece] + [n for n in SET if n != piece and os.path.exists(f"{root}/{n}/low.npz")] if worn else [piece]))[0][0], extra=q[0][1:], hide_body=q[1],
                          **{q: x[q] for q in ("clip", "time") if q in x}))
    L = [["key", [.9, -3, 3.2], 1.5, 170, [1, .97, .92]], ["fill", [-3, -2, 1.5], 2, 60, [.85, .92, 1]], ["rim", [-1.5, 3, 2.6], 1.5, 130, [.9, .95, 1]], ["b2", [1.8, 2.6, 1.2], 1.5, 50, [1, 1, 1]]]
    json.dump(dict(out=f"{root}/r", samples=48 if mode == "full" else 16, world=1.0, lights=L, shots=shots), open(f"{root}/{piece}/shots-{tag}.json", "w"))
else:
    from PIL import Image
    im = Image.new("RGB", (px * 4, px * 2), (118, 118, 118))
    for i, (n, *_) in enumerate(V):
        a = Image.open(f"{root}/r/{piece}-{tag}-{n}.png").convert("RGBA")
        im.paste(a, (i % 4 * px, i // 4 * px), a)
    im.save(f"{root}/r/{piece}-{tag}.png")
    print(f"{root}/r/{piece}-{tag}.png")
