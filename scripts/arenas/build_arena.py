"""Builds an arena map's models with the hub's building script.

    ~/dev/blender-5.3/blender -b --factory-startup \
        --python scripts/arenas/build_arena.py -- <map>/<part> ... [--fast] [--no-review]

A part is a design function and a spec, as in
`scripts/hub/build_procedural_building.py` (whose stonework, texture sets,
occlusion bake and coplanar check it uses), listed in `PARTS` of the map's
modules below. Blender axes: x east, y NORTH (the game's -z), z up; the
origin is the middle of the arena's floor, unless a part is placed many
times (a column), when it is the middle of its own foot. Writes
`assets/arenas/<map>/models/<part>.glb`, `models.json` beside it, and
textures to `assets/arenas/<map>/models/textures/`, but for those the hub's
models wear too: these are read from the hub's folder.

Beyond the hub's spec, a part may have `after`: a function (obj, rows) run
when the faces have their textures laid, to lay some of them otherwise (one
picture over a whole window, stone running on round a shaft).

`--no-review` bakes at full size without the hub's review pictures.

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
SHARE = share_textures.share
HUB_TEXTURES = ROOT / "assets/hub/models/textures"


def share(path):
    """Moves a model's images out of it as the hub's are, and points those
    the hub has too at the hub's file, so each is in memory once. The hub's
    script then deletes the copy, as one no model uses."""
    names = SHARE(path)
    doc, binary = share_textures.read_glb(path.read_bytes())
    for image in doc.get("images", []):
        name = Path(image["uri"]).name
        if (HUB_TEXTURES / name).exists():
            image["uri"] = f"../../../hub/models/textures/{name}"
    path.write_bytes(share_textures.write_glb(doc, binary))
    return names


share_textures.share = share

# Each map's modules; every module has PARTS = {part: spec}.
MAPS = {"drowned-cathedral": ["cathedral_church", "cathedral_floor", "cathedral_bell"]}


def with_after(spec):
    """The hub's `map_surfaces`, followed by the part's own `after`."""
    def mapped(obj, rows, **options):
        MAP_SURFACES(obj, rows, **options)
        if "after" in spec:
            spec["after"](obj, rows)
    return mapped


hub_materials = hub.make_materials


def make_materials(model_id, palette, rows, glows=None):
    """The hub's materials, with a set's `data` map (green roughness, blue
    metal) where it has one."""
    materials = hub_materials(model_id, palette, rows, glows)
    for row, material in zip(rows, materials):
        data = hub.LIBRARY_SETS.get(row[7], {}).get("data")
        if data is None:
            continue
        tree = material.node_tree
        bsdf = next(n for n in tree.nodes if n.type == "BSDF_PRINCIPLED")
        packed = tree.nodes.new("ShaderNodeTexImage")
        packed.image = hub.new_image(f"{material.name}-data", hub.load_pixels(hub.LIBRARY / data), colour=False)
        split = tree.nodes.new("ShaderNodeSeparateColor")
        tree.links.new(packed.outputs["Color"], split.inputs["Color"])
        tree.links.new(split.outputs["Green"], bsdf.inputs["Roughness"])
        tree.links.new(split.outputs["Blue"], bsdf.inputs["Metallic"])
    return materials


hub.make_materials = make_materials


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    wanted = [a for a in argv if not a.startswith("--")]
    if "--no-review" in argv:
        hub.review = lambda *_, **__: None
    for name, modules in MAPS.items():
        asked = [w.split("/", 1)[1] for w in wanted if w.startswith(f"{name}/")]
        if wanted and not asked:
            continue
        folder = ROOT / "assets/arenas" / name
        sets = folder / "textures/sets.json"
        if sets.exists():
            for key, entry in json.loads(sets.read_text()).items():
                # Joined onto the library's folder, an absolute path stands.
                paths = {k: str(folder / "textures" / entry[k]) for k in ("colour", "normal", "glow", "data") if k in entry}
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
