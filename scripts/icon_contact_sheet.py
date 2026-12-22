#!/usr/bin/env python3
"""Contact sheet of prepared icons for review (docs/ART-PRODUCTION.md "Spell
icons", rejection checklist): each icon at 128 px and shrunk to 40 px, with
its id underneath. Reads the tracked WebPs in assets/icons/spells/, so it
needs no masters.

    uv run --no-project --with pillow python scripts/icon_contact_sheet.py OUT.png --class gladiator
    uv run --no-project --with pillow python scripts/icon_contact_sheet.py OUT.png break-free blight

``--class`` takes the manifest's icons of that class (in manifest order) that
are prepared; icon ids given after it are added. Write OUT outside the
repository unless it is meant to be committed.
"""

import argparse
import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parent.parent
MANIFEST = ROOT / "assets/icons/manifest.json"
SPELLS = ROOT / "assets/icons/spells"
INK = (0x0A, 0x11, 0x18)  # docs/palette.json "night-1"
TEXT = (0xC8, 0xD3, 0xDC)
COLUMNS = 6


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("out", type=Path)
    parser.add_argument("icons", nargs="*", help="icon ids to add")
    parser.add_argument("--class", dest="klass", help="every prepared icon of this class")
    args = parser.parse_intermixed_args(argv)
    from PIL import Image, ImageDraw, ImageFont

    ids = []
    if args.klass:
        listed = json.loads(MANIFEST.read_text())["icons"]
        ids += [e["icon"] for e in listed if e["class"] == args.klass]
    ids += [icon for icon in args.icons if icon not in ids]
    ids = [icon for icon in ids if (SPELLS / f"{icon}-128.webp").is_file()]
    if not ids:
        print("icon_contact_sheet: no prepared icons to show", file=sys.stderr)
        return 1
    cell_w, cell_h = 128 + 8 + 40 + 16, 128 + 22
    rows = (len(ids) + COLUMNS - 1) // COLUMNS
    sheet = Image.new("RGB", (COLUMNS * cell_w + 8, rows * cell_h + 8), INK)
    draw = ImageDraw.Draw(sheet)
    font = ImageFont.load_default()
    for n, icon in enumerate(ids):
        x, y = 8 + (n % COLUMNS) * cell_w, 8 + (n // COLUMNS) * cell_h
        tile = Image.open(SPELLS / f"{icon}-128.webp").convert("RGB")
        sheet.paste(tile, (x, y))
        sheet.paste(tile.resize((40, 40), Image.LANCZOS), (x + 128 + 8, y))
        draw.text((x, y + 130), icon, fill=TEXT, font=font)
    sheet.save(args.out, optimize=True)
    print(f"{args.out}: {len(ids)} icons, {sheet.size[0]}x{sheet.size[1]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
