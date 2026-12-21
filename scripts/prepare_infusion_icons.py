#!/usr/bin/env python3
"""Prepare the infusions' icons (weapon glows, ADR 0150) from their masters.

Every `weapon_glow` item of the economy's catalogue
(crates/arena-world/src/economy/catalogue.json) names its icon as
`infusions/<id>`; its master is the gitignored
`assets/icons/source/infusions/<id>.png` (or `.jpg`), and this writes the
tracked `assets/icons/infusions/<id>-{128,256}.webp` the page shows by id,
the same way as the spell icons (`scripts/prepare_icons.py`: a linear-light
downscale, blacks lifted to the palette's night-1):

    uv run --no-project --with pillow --with numpy python scripts/prepare_infusion_icons.py [ID...]
    python3 scripts/prepare_infusion_icons.py --check     # masters present?
"""

import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import prepare_icons  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
CATALOGUE = ROOT / "crates/arena-world/src/economy/catalogue.json"
SOURCE = ROOT / "assets/icons/source/infusions"
OUT = ROOT / "assets/icons/infusions"

# A hand-picked square (centre x, centre y, side in master pixels) where the
# master is not used whole: Rime Whisper's came with a thin pale border.
FRAMING = {
    "glow-rime-whisper": (512, 512, 930),
}


def infusions(path=CATALOGUE):
    """The catalogue's weapon glows: (id, icon) pairs, in catalogue order."""
    items = json.loads(Path(path).read_text())["items"]
    found = []
    for item in items:
        if item["kind"] != "weapon_glow":
            continue
        icon = item.get("icon")
        if icon != f"infusions/{item['id']}":
            raise prepare_icons.IconError(
                f"{path}: `{item['id']}` names icon {icon!r}, not `infusions/{item['id']}`"
            )
        found.append(item["id"])
    return found


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("ids", nargs="*", help="glow ids to prepare (default: every one)")
    parser.add_argument("--check", action="store_true", help="only check that every master exists")
    args = parser.parse_args(argv)
    try:
        ids = infusions()
        unknown = [id for id in args.ids if id not in ids]
        if unknown:
            raise prepare_icons.IconError("not a weapon glow of the catalogue: " + ", ".join(unknown))
        wanted = args.ids or ids
        entries = [{"icon": id, "class": ".", "kind": "infusion", "id": id, "name": id} for id in wanted]
        found = prepare_icons.masters(entries, SOURCE)
        if args.check:
            print(f"all {len(entries)} infusion icon masters are present")
            return 0
        OUT.mkdir(parents=True, exist_ok=True)
        prepare_icons.FRAMING.update(FRAMING)
        for id in wanted:
            prepare_icons.prepare(id, found[id], OUT)
    except prepare_icons.IconError as error:
        print(f"prepare_infusion_icons: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
