#!/usr/bin/env python3
"""Prepare HUD spell icons from generated masters (ADR 0120).

The list of icons comes from the combat data: every ability's and
passive's ``icon_id``, a weapon attack's ``attack.icon_id`` and a class's
``emblem``, gathered into ``assets/icons/manifest.json`` by the spell table
generator (``ARENA_WRITE_GENERATED=1 cargo test -p arena-sim --test
spell_tables``). Each icon's master lives in the gitignored
``assets/icons/source/<class>/`` as ``<icon_id>.png`` or ``<icon_id>.jpg``
(``shared/`` for an ability every class has); ``scripts/gen-image.sh``
writes them there, following the style brief in docs/ART-PRODUCTION.md. The prepared WebP files in
``assets/icons/spells/<icon_id>-{128,256}.webp`` are tracked and imported by
the web UI, so the build never runs this script. Rerun it after adding or
replacing a master:

    uv run --no-project --with pillow --with numpy python scripts/prepare_icons.py [ICON_ID...]
    python3 scripts/prepare_icons.py --check     # masters present? (no Pillow needed)

With no icon ids it prepares every icon of the manifest. It fails (exit 1,
nothing written) when an icon's master is missing or ambiguous, naming the
file to make.

Each icon is an opaque square tile, downscaled in linear light to 128 px
(1x) and 256 px (2x) for the 64 px action slot. Masters painted to the brief
fill their square and are used whole; the four first icons (painted on black
before the brief) are cropped square around their bright core. The darkest
tones are lifted to the palette's ``night-1`` ink (a screen blend, so
highlights are untouched).
"""

import argparse
import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parent.parent
MANIFEST = ROOT / "assets/icons/manifest.json"
SOURCE = ROOT / "assets/icons/source"
OUT = ROOT / "assets/icons/spells"
SIZES = (128, 256)
MASTER_SUFFIXES = (".png", ".jpg")
NIGHT_1 = (0x0A, 0x11, 0x18)  # docs/palette.json "night-1"
CORE = 0.25  # linear luminance that counts as subject, not glow
MARGIN = 0.03  # fraction of the crop kept around the core on each side
QUALITY = 90

# Framing by icon id: "full" (the default: the master's centred square,
# for masters painted to the brief), "core" (the square around the bright
# subject, for the first icons, painted small on black), or a hand-picked
# square (centre x, centre y, side in master pixels): Mend's hands run off
# the frame and leave the healing orb small at slot size.
FRAMING = {
    "pulse": "core",
    "rift-bolt": "core",
    "quell": "core",
    "mend": (1060, 1000, 1500),
}


class IconError(Exception):
    """A problem with the manifest or the masters; the message says what."""


def load_manifest(path=MANIFEST):
    """The manifest's icons: dicts with ``icon``, ``class``, ``kind`` (``ability``,
    ``attack``, ``passive`` or ``emblem``), ``id`` (what it paints) and ``name``."""
    try:
        icons = json.loads(Path(path).read_text())["icons"]
    except (OSError, ValueError, KeyError) as error:
        raise IconError(
            f"cannot read the icon manifest {path}: {error}; regenerate it with "
            "`ARENA_WRITE_GENERATED=1 cargo test -p arena-sim --test spell_tables`"
        ) from error
    seen = set()
    for entry in icons:
        if entry["icon"] in seen:
            raise IconError(f"{path}: icon `{entry['icon']}` is listed twice")
        seen.add(entry["icon"])
    return icons


def select(icons, wanted):
    """The manifest entries named by ``wanted`` (all when empty), in manifest order."""
    if not wanted:
        return list(icons)
    known = {entry["icon"] for entry in icons}
    unknown = [icon for icon in wanted if icon not in known]
    if unknown:
        raise IconError(
            "not an icon of the manifest: " + ", ".join(unknown)
            + " (an ability or passive names its icon with `icon_id` in assets/data,"
            " a weapon attack with `attack.icon_id`, a class with `emblem`)"
        )
    return [entry for entry in icons if entry["icon"] in wanted]


def master_path(entry, source=SOURCE):
    """The one master of an icon: ``<source>/<class>/<icon>.png`` or ``.jpg``.

    Raises IconError naming the file to make when there is none, or the files
    when there are several.
    """
    folder = Path(source) / entry["class"]
    found = [folder / f"{entry['icon']}{suffix}" for suffix in MASTER_SUFFIXES]
    found = [path for path in found if path.is_file()]
    if len(found) > 1:
        names = ", ".join(str(path) for path in found)
        raise IconError(f"icon `{entry['icon']}` has several masters ({names}): keep one")
    if not found:
        raise IconError(
            f"icon `{entry['icon']}` ({entry['name']}, {entry['kind']} `{entry['id']}`) "
            f"has no master: make {folder / entry['icon']}.png or .jpg "
            "(scripts/gen-image.sh, style brief in docs/ART-PRODUCTION.md)"
        )
    return found[0]


def masters(entries, source=SOURCE):
    """Each entry's master, or IconError listing every missing or ambiguous one."""
    found, problems = {}, []
    for entry in entries:
        try:
            found[entry["icon"]] = master_path(entry, source)
        except IconError as error:
            problems.append(str(error))
    if problems:
        raise IconError(
            f"{len(problems)} of {len(entries)} icons cannot be prepared:\n  "
            + "\n  ".join(problems)
        )
    return found


def orphans(icons, out=OUT):
    """Prepared files in ``out`` whose icon the manifest no longer lists."""
    known = {f"{entry['icon']}-{size}.webp" for entry in icons for size in SIZES}
    return sorted(path for path in Path(out).glob("*.webp") if path.name not in known)


def to_linear(srgb):
    import numpy as np

    return np.where(srgb <= 0.04045, srgb / 12.92, ((srgb + 0.055) / 1.055) ** 2.4)


def to_srgb(linear):
    import numpy as np

    linear = np.clip(linear, 0, 1)
    return np.where(linear <= 0.0031308, linear * 12.92, 1.055 * linear ** (1 / 2.4) - 0.055)


def core_crop(linear):
    """Smallest centred square that holds the bright core plus a margin."""
    import numpy as np

    h, w, _ = linear.shape
    lum = linear @ np.array([0.2126, 0.7152, 0.0722])
    ys, xs = np.nonzero(lum > CORE)
    if not len(xs):
        raise IconError("no subject found above the core threshold")
    cx, cy = (xs.min() + xs.max()) / 2, (ys.min() + ys.max()) / 2
    side = max(xs.max() - xs.min(), ys.max() - ys.min()) / (1 - 2 * MARGIN)
    side = min(side, w, h)
    x0 = int(round(min(max(cx - side / 2, 0), w - side)))
    y0 = int(round(min(max(cy - side / 2, 0), h - side)))
    s = int(round(side))
    return linear[y0 : y0 + s, x0 : x0 + s]


def frame(srgb, framing):
    """The square tile of a master (sRGB, 0–1), in linear light."""
    h, w, _ = srgb.shape
    if framing == "core":
        return core_crop(to_linear(srgb))
    if framing == "full":
        side = min(w, h)
        cx, cy = w // 2, h // 2
    else:
        cx, cy, side = framing
    x0, y0 = cx - side // 2, cy - side // 2
    if x0 < 0 or y0 < 0 or x0 + side > w or y0 + side > h:
        raise IconError(f"crop {framing} falls outside the {w}x{h} master")
    return to_linear(srgb[y0 : y0 + side, x0 : x0 + side])


def resize_linear(linear, size):
    import numpy as np
    from PIL import Image

    channels = [
        np.asarray(Image.fromarray(linear[..., c].astype(np.float32), "F").resize((size, size), Image.LANCZOS))
        for c in range(3)
    ]
    return np.stack(channels, axis=-1)


def prepare(icon, master, out=OUT):
    """Writes ``<out>/<icon>-{128,256}.webp`` from ``master``; returns the paths."""
    import numpy as np
    from PIL import Image

    srgb = np.asarray(Image.open(master).convert("RGB"), dtype=np.float64) / 255
    tile = frame(srgb, FRAMING.get(icon, "full"))
    ink = np.array(NIGHT_1) / 255
    written = []
    for size in SIZES:
        pixels = to_srgb(resize_linear(tile, size))
        pixels = 1 - (1 - pixels) * (1 - ink)  # lift black to night-1, keep highlights
        path = Path(out) / f"{icon}-{size}.webp"
        Image.fromarray(np.round(pixels * 255).astype(np.uint8), "RGB").save(
            path, "WEBP", quality=QUALITY, method=6
        )
        written.append(path)
        print(f"{path}: {path.stat().st_size:,} bytes (crop {tile.shape[0]} px)")
    return written


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("icons", nargs="*", help="icon ids to prepare (default: every icon)")
    parser.add_argument("--check", action="store_true", help="only check that every master exists")
    parser.add_argument("--manifest", type=Path, default=MANIFEST)
    parser.add_argument("--source", type=Path, default=SOURCE)
    parser.add_argument("--out", type=Path, default=OUT)
    args = parser.parse_args(argv)
    try:
        icons = load_manifest(args.manifest)
        entries = select(icons, args.icons)
        found = masters(entries, args.source)
        if args.check:
            print(f"all {len(entries)} icon masters are present")
        else:
            args.out.mkdir(parents=True, exist_ok=True)
            for entry in entries:
                prepare(entry["icon"], found[entry["icon"]], args.out)
        for path in orphans(icons, args.out):
            print(f"note: {path} belongs to no icon of the manifest", file=sys.stderr)
    except IconError as error:
        print(f"prepare_icons: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
