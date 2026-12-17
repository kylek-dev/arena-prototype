"""Tile a gate run's renders into sheet.png (rows = bodies). python3 sheet.py DIR"""
import json, os, sys
from PIL import Image, ImageDraw
d = sys.argv[1]
t = json.load(open(os.path.join(d, "tiles.json")))
rows = t["rows"]
S = 300
im = Image.new("RGB", (S * max(len(r) for r in rows), S * len(rows) + 0), (20, 22, 28))
dr = ImageDraw.Draw(im)
labels = ["front", "three-quarter", "side", "back", "game distance", "worst clip frame"]
for y, r in enumerate(rows):
    for x, p in enumerate(r):
        im.paste(Image.open(p).convert("RGB").resize((S, S)), (x * S, y * S))
        dr.text((x * S + 6, y * S + 6), f"{t['bodies'][y]} - {labels[x]}", fill=(235, 235, 235))
im.save(os.path.join(d, "sheet.png"))
print(os.path.join(d, "sheet.png"))
