#!/usr/bin/env bash
# What an infusion costs in a frame: the lab at 1920x1080 without a frame cap,
# plain steel beside it, both renderers, five takes each after the flipbook
# sheets are in. Close up and swinging, the dearest view, or as asked.
#   PORT=8031 GLOW=glow-thunder-vein scripts/infusion/perf.sh OUTDIR [CASE ...]
# CASE is NAME:WEAPON:MOTION:far (far: the game's camera; may be left out).
# Prints mean/95% ms a take, writes perf.jpg (then held still) and how much of
# the picture the infusion changed: a cheap number with nothing on the screen proves nothing.
[[ "${INFUSION_ON_CARD:-}" == 1 ]] || { source "$(dirname "$0")/lab.sh"; rm -rf "$work"; trap - EXIT; INFUSION_ON_CARD=1 on_card "$0" "$@"; exit; }
source "$(dirname "$0")/lab.sh"
out="${1:?OUTDIR}"; shift
mkdir -p "$out"
[[ $# -gt 0 ]] || set -- swing:G:swing
list="$(python3 -I -c '
import json, sys
print(json.dumps({"cases": [dict(zip(["name", "weapon", "motion", "far"], c.split(":"))) for c in sys.argv[1:]]}))' "$@")"
drive perf.mjs 400 "$list"
py "pillow numpy" - "$work" "$out/perf.jpg" <<'PY'
import sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw
work, out = Path(sys.argv[1]), sys.argv[2]
with_it = sorted(work.glob("p-*-with.png"))
page = Image.new("RGB", (2 * 640, len(with_it) * 380))
for row, path in enumerate(with_it):
    pair = [Image.open(p).convert("RGB") for p in (path, Path(str(path).replace("-with.png", "-plain.png")))]
    a, b = (np.asarray(p, np.int16)[:, 300:] for p in pair)
    changed = np.abs(a - b).max(2) > 24
    part, pixels = changed.mean() * 100, int(changed.sum())
    label = f"{path.stem[2:-5]}: {pixels} pixels ({part:.2f}% of the picture) differ from plain steel"
    print(label, "" if pixels > 60 else "  <- NOTHING TO SEE, do not trust the numbers")
    for k, p in enumerate(pair):
        page.paste(p.resize((640, 360)), (k * 640, row * 380 + 20))
    ImageDraw.Draw(page).text((6, row * 380 + 4), label, fill="white")
page.save(out, quality=90)
PY
