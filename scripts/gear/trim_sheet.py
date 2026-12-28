"""Turn a generated trim sheet into the shared trim texture set (ADR 0129).

python3 trim_sheet.py SOURCE.png OUTDIR [--size 2048]   (needs numpy and Pillow)

Each horizontal band is made seamless left to right (cut where the band repeats
best, then a short cross-fade), and the set is written as:
  T_Trim_BC.png   colour
  T_Trim_N.png    normal map (OpenGL), from a height derived from the colour (gold raised)
  T_Trim_ORM.png  R occlusion 1, G roughness, B metallic (glTF packing)
  trim.json       bands with their V ranges (glTF UV space, V down from the top)
The band list below matches trim_gemini_v1.png; a new sheet needs its own."""
import argparse, json, os
import numpy as np
from PIL import Image, ImageFilter

BANDS = [  # source rows (top, bottom) and names, trim_gemini_v1.png (1932 px)
    (0, 24, "gold_edge"), (24, 235, "filigree"), (235, 271, "gold_line_a"), (271, 366, "gold_bar"),
    (366, 574, "rivets"), (574, 592, "gold_line_b"), (592, 695, "crimson_enamel"), (695, 726, "gold_line_c"),
    (726, 937, "knotwork"), (937, 971, "gold_line_d"), (971, 1077, "rope"), (1077, 1321, "hammered_steel"),
    (1321, 1504, "engraved_steel"), (1504, 1573, "steel_line"), (1573, 1644, "pinstripe"), (1644, 1660, "gold_line_e"),
    (1660, 1932, "crimson_leather")]

ap = argparse.ArgumentParser()
ap.add_argument("source")
ap.add_argument("out")
ap.add_argument("--size", type=int, default=2048)
ap.add_argument("--overlap", type=int, default=64)
a = ap.parse_args()
os.makedirs(a.out, exist_ok=True)
src = np.asarray(Image.open(a.source).convert("RGB")).astype(np.float32) / 255
H, W, _ = src.shape
assert BANDS[-1][1] == H, f"band list is for a {BANDS[-1][1]} px sheet, this one is {H}"


def seamless(b, o):
    """Pick the window [s, c) of the band whose end best continues into its start,
    join the ends along the lowest-difference line (no blending, so no ghosts),
    and stretch the window back to full width (at most about 16%)."""
    h, w = b.shape[:2]
    small = b[::2, ::2]
    best, bs, bc = None, 0, w - o
    for s0 in range(0, int(w * 0.12), 4):
        for c in range(s0 + int(w * 0.86), w - o + 1, 4):
            d = float(((small[:, c // 2:(c + o) // 2] - small[:, s0 // 2:(s0 + o) // 2]) ** 2).mean())
            if best is None or d < best:
                best, bs, bc = d, s0, c
    A = b[:, bc:bc + o]          # what follows the window's end
    B = b[:, bs:bs + o]          # the window's start
    cost = ((A - B) ** 2).sum(2)
    acc = cost.copy()
    for y in range(1, h):        # cheapest top-to-bottom path through the overlap
        prev = acc[y - 1]
        m = np.minimum(prev, np.minimum(np.r_[np.inf, prev[:-1]], np.r_[prev[1:], np.inf]))
        acc[y] += m
    path = np.zeros(h, int)
    path[-1] = int(np.argmin(acc[-1]))
    for y in range(h - 2, -1, -1):
        x = path[y + 1]
        lo, hi = max(x - 1, 0), min(x + 2, o)
        path[y] = lo + int(np.argmin(acc[y, lo:hi]))
    left = np.arange(o)[None, :] < path[:, None]
    joint = np.where(left[..., None], A, B)
    t = np.concatenate([joint, b[:, bs + o:bc]], 1)
    img = Image.fromarray((np.clip(t, 0, 1) * 255 + 0.5).astype(np.uint8))
    return np.asarray(img.resize((w, h), Image.LANCZOS)).astype(np.float32) / 255, (bs, bc), best


rows, info = [], []
for top, bot, name in BANDS:
    b, cut, err = seamless(src[top:bot], a.overlap)
    rows.append(b)
    info.append((name, top, bot, cut, err))
tile = np.concatenate(rows, 0)
bc_img = Image.fromarray((np.clip(tile, 0, 1) * 255 + 0.5).astype(np.uint8)).resize((a.size, a.size), Image.LANCZOS)
bc_img.save(os.path.join(a.out, "T_Trim_BC.png"))
c = np.asarray(bc_img).astype(np.float32) / 255

# materials by colour: gold (warm, saturated, bright), crimson (red), everything else steel
r, g, bl = c[..., 0], c[..., 1], c[..., 2]
mx, mn = c.max(2), c.min(2)
sat = (mx - mn) / np.maximum(mx, 1e-4)
gold = ((r > g) & (g > bl) & (sat > 0.28) & (mx > 0.32) & ((r - g) < 0.35)).astype(np.float32)
red = ((r > 0.25) & (r > 1.8 * g) & (r > 1.8 * bl)).astype(np.float32)
blur = lambda x, s: np.asarray(Image.fromarray((np.clip(x, 0, 1) * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(s))).astype(np.float32) / 255
lum = c @ np.array([0.299, 0.587, 0.114], np.float32)
height = 0.55 * blur(gold, 1.6) + 0.45 * np.clip(0.5 + 2.0 * (blur(lum, 1.0) - blur(lum, 18)), 0, 1)
height = blur(height, 0.8)
# normal from the height (tangent space, OpenGL: +Y up the image)
k = 6.0
dx = np.gradient(height, axis=1) * k * a.size / 1024
dy = np.gradient(height, axis=0) * k * a.size / 1024
n = np.stack([-dx, dy, np.ones_like(height)], -1)
n /= np.linalg.norm(n, axis=-1, keepdims=True)
Image.fromarray(((n * 0.5 + 0.5) * 255 + 0.5).astype(np.uint8)).save(os.path.join(a.out, "T_Trim_N.png"))
metal = np.clip(1.0 - blur(red, 1.0), 0, 1)
rough = np.clip(0.34 * gold + 0.5 * (1 - gold) * (1 - red) + 0.62 * red - 0.08 * (blur(lum, 1) - 0.4), 0.2, 0.9)
orm = np.stack([np.ones_like(rough), rough, metal], -1)
Image.fromarray((orm * 255 + 0.5).astype(np.uint8)).save(os.path.join(a.out, "T_Trim_ORM.png"))
scale = a.size / H
json.dump({"source": os.path.basename(a.source), "size": a.size,
           "bands": [{"name": nme, "v0": round(t / H, 5), "v1": round(bt / H, 5), "px": [round(t * scale), round(bt * scale)],
                      "cut": cut, "seam_error": round(err, 5)} for nme, t, bt, cut, err in info]},
          open(os.path.join(a.out, "trim.json"), "w"), indent=1)
for nme, t, bt, cut, err in info:
    print(f"{nme:16s} rows {t:4d}-{bt:4d} cut {cut} seam {err:.4f}")
print("gold", round(float(gold.mean()), 3), "crimson", round(float(red.mean()), 3))
