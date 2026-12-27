"""Builds an arena map's models with the hub's building script.

    ~/dev/blender-5.3/blender -b --factory-startup \
        --python scripts/arenas/build_arena.py -- <map>/<part> ... [--fast]

A part is a design function and a spec, as in
`scripts/hub/build_procedural_building.py` (whose stonework, texture sets,
occlusion bake and coplanar check it uses), listed in `PARTS` of the map's
modules below. Blender axes: x east, y NORTH (the game's -z), z up; the
origin is the middle of the arena's floor, unless a part is placed many
times (a column), when it is the middle of its own foot. Writes
`assets/arenas/<map>/models/<part>.glb`, `models.json` beside it, and
textures to `assets/arenas/<map>/models/textures/`.

Beyond the hub's spec, a part may have `after`: a function (obj, rows) run
when the faces have their textures laid, to lay some of them otherwise (one
picture over a whole window, stone running on round a shaft).

A map's own texture sets are in `assets/arenas/<map>/textures/sets.json`,
in the format of the hub's library, and are named like the library's.
"""

import importlib
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path[:0] = [str(HERE), str(ROOT / "scripts/hub")]

import build_procedural_building as hub  # noqa: E402
import share_textures  # noqa: E402

MAP_SURFACES = hub.map_surfaces

# Each map's modules; every module has PARTS = {part: spec}.
MAPS = {"drowned-cathedral": ["cathedral_church", "cathedral_floor", "cathedral_bell"]}


def with_after(spec):
    """The hub's `map_surfaces`, followed by the part's own `after`."""
    def mapped(obj, rows, **options):
        MAP_SURFACES(obj, rows, **options)
        if "after" in spec:
            spec["after"](obj, rows)
    return mapped


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    wanted = [a for a in argv if not a.startswith("--")]
    for name, modules in MAPS.items():
        asked = [w.split("/", 1)[1] for w in wanted if w.startswith(f"{name}/")]
        if wanted and not asked:
            continue
        folder = ROOT / "assets/arenas" / name
        sets = folder / "textures/sets.json"
        if sets.exists():
            for key, entry in json.loads(sets.read_text()).items():
                # Joined onto the library's folder, an absolute path stands.
                paths = {k: str(folder / "textures" / entry[k]) for k in ("colour", "normal", "glow") if k in entry}
                hub.LIBRARY_SETS[key] = {**entry, **paths}
        hub.OUT = share_textures.MODELS = folder / "models"
        hub.INPUTS = hub.OUT / "build-inputs.json"
        hub.QA = folder / "source/qa"
        hub.OUT.mkdir(parents=True, exist_ok=True)
        manifest = hub.OUT / "models.json"
        if not manifest.exists():
            manifest.write_text("{}\n")
        parts = {}
        for module in modules:
            if (HERE / f"{module}.py").exists():
                parts.update(importlib.import_module(module).PARTS)
        for part in asked or parts:
            hub.map_surfaces = with_after(parts[part])
            hub.build(part, parts[part])


if __name__ == "__main__":
    main()
