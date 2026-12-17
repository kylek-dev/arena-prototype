"""Tile a gate run's renders: DIR/sheet.png (a row per body) and DIR/compare.png (a row
per view, the bodies side by side). python3 sheet.py DIR (needs Pillow)"""
import json, os, sys
from PIL import Image, ImageDraw
d = sys.argv[1]
t = json.load(open(os.path.join(d, "tiles.json")))
rows, bodies = t["rows"], t["bodies"]
labels = t.get("views", ["front", "three-quarter", "side", "back", "game distance", "worst clip frame"])


def tile(grid, names, path, S):
    im = Image.new("RGB", (S * max(len(r) for r in grid), S * len(grid)), (20, 22, 28))
    dr = ImageDraw.Draw(im)
    for y, r in enumerate(grid):
        for x, p in enumerate(r):
            im.paste(Image.open(p).convert("RGB").resize((S, S)), (x * S, y * S))
            dr.text((x * S + 6, y * S + 6), names[y][x], fill=(235, 235, 235))
    im.save(path)
    print(path)


tile(rows, [[f"{bodies[y]} - {labels[x]}" for x in range(len(r))] for y, r in enumerate(rows)], os.path.join(d, "sheet.png"), 300)
n = min(len(r) for r in rows)
views = [v for v in range(n) if labels[v] not in ("game distance", "worst clip frame")]
tile([[rows[b][v] for b in range(len(rows))] for v in views],
     [[f"{bodies[b]} - {labels[v]}" for b in range(len(rows))] for v in views], os.path.join(d, "compare.png"), 420)
