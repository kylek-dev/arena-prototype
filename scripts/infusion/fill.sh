#!/usr/bin/env bash
# How much of the air round the blade an infusion fills, beside Hoarfrost
# Creep, which the user named as the measure (2026-12-26).
#   PORT=8031 [ON=pitborn-mac] scripts/infusion/fill.sh OUTDIR GLOW [GLOW ...]
# A greatsword held still on stone, and the same view with plain steel: what
# differs is the infusion. Prints the share of Hoarfrost Creep's area, faint
# (over 10 of 255) and plain to see (over 28), and writes OUTDIR/fill.jpg.
source "$(dirname "$0")/lab.sh"
out="${1:?OUTDIR}"; shift
[[ $# -gt 0 ]] || { echo "Which infusions?" >&2; exit 2; }
mkdir -p "$out"
list="$(python3 -I -c '
import json, sys
glows = ["", "glow-hoarfrost-creep"] + [g for g in sys.argv[2:] if g != "glow-hoarfrost-creep"]
print(json.dumps({"wait": 16000, "atOnce": int(sys.argv[1]), "shots": [
    {"name": g or "plain", "glow": g, "weapon": "G", "background": "stone", "view": "0.35,0.15,2.4"} for g in glows]}))' "${AT_ONCE:-3}" "$@")"
drive shots.mjs 400 "$list"
py "pillow numpy" - "$work" "$out/fill.jpg" "$@" <<'PY'
import sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw
work, out = Path(sys.argv[1]), sys.argv[2]
names = ["glow-hoarfrost-creep"] + [g for g in sys.argv[3:] if g != "glow-hoarfrost-creep"]
read = lambda n: Image.open(work / f"{n}.png").convert("RGB")
plain = np.asarray(read("plain"), np.int16)
area, page = {}, Image.new("RGB", (len(names) * 360, 1130))
for k, name in enumerate(names):
    picture = read(name)
    off = np.abs(np.asarray(picture, np.int16) - plain).max(2)
    off[:60] = 0  # the lab's own label
    area[name] = [int((off > level).sum()) for level in (10, 28)]
    share = [100 * a / max(b, 1) for a, b in zip(area[name], area[names[0]])]
    print(f"{name:24} faint {share[0]:4.0f} %   plain to see {share[1]:4.0f} %")
    page.paste(picture.resize((360, 550)), (k * 360, 28))
    page.paste(Image.fromarray(((off > 10) * 90 + (off > 28) * 165).astype(np.uint8)).resize((360, 550)), (k * 360, 580))
    ImageDraw.Draw(page).text((k * 360 + 6, 8), f"{name[5:]}  {share[0]:.0f} / {share[1]:.0f} %", fill="white")
page.save(out, quality=90)
PY
