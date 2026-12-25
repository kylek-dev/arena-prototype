#!/usr/bin/env python3
"""Write the hub's walkable plan for the rules (ADR 0081, 0195).

    python3 scripts/hub/build_town_plan.py [--check]

Reads `assets/hub/town.json` (the areas beyond the court and prop blocks, in
world metres), `assets/hub/buildings.json` (where each building stands) and each
building's collision plan in `assets/hub/models/models.json` (written by
`build_procedural_building.py`, in model space: x right, z toward the
front), places every plan as the client places the model, and writes:

- `crates/arena-sim/src/hub_plan.rs`: the walkable areas (the town's, then
  each building's interior and doorways) and blocks with their tops, in
  millimetres. A solid's top is its own; a plan block's is measured from the
  model (`block_heights.py`), and one below head height is cut into the
  parts of it that stand at different heights; street planting without a plan
  is measured the same way (ADR 0169); a building's whole footprint, and a town
  block without a `top`, is too tall to stand on (ADR 0141);
  A station (ADR 0193, `assets/hub/stations.json`) is measured like a prop,
  whichever way it faces, its parts above `STATION_STEP` too tall to stand on;
- `assets/hub/anchors.json`: each building's NPC and interaction anchors in
  world metres, for spawning vendors and interactables later.

`--check` writes nothing and fails if either file is out of date. The
client's tests recompute the same plan from the same files.
"""

import json
import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import block_heights  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
# The court itself (`arena_sim::hub`): doorways may open onto it.
COURT = {"name": "court", "rect": [-20, -21, 20, 21]}
TOWN = ROOT / "assets/hub/town.json"
BUILDINGS = ROOT / "assets/hub/buildings.json"
STATIONS = ROOT / "assets/hub/stations.json"
MODELS = ROOT / "assets/hub/models/models.json"
PLAN_RS = ROOT / "crates/arena-sim/src/hub_plan.rs"
ANCHORS = ROOT / "assets/hub/anchors.json"
# `hub.rs::RECESS`: a building stands this far behind its lot's front line.
RECESS = 0.8
# A doorway must reach this far into what it joins (the rules' step overlap
# is 1 m; a little more keeps rounding clear).
DOOR_REACH = 1.2
# Solids starting below this height (lintels, ceilings and roofs start
# above it) are obstacles: the designs' HEADROOM.
HEADROOM = 2.4
# What starts above this passes over a body beside it: a well's eaves (metres).
STANDING = 1.7
# A station's steps may be stood on; its coals and stones may not (metres).
STATION_STEP = 0.7
# Parts this close in height are one surface (metres).
STATION_LEVEL = 0.1
# The buildings the precinct's walls run into; they may share its ground.
JOINED = {"precinct", "black-minster", "forge-hall", "mirror-shrine", "crag-gatehouse"}


def placement(building, model):
    """(rotate, translate) taking model-space (x, z) to world (x, z), as
    `hub.rs::buildings` does: the model's +z front turned to `facing`."""
    facing = building["facing"]
    if facing % 90:
        raise SystemExit(f"{building['model']}: facing {facing} is not a multiple of 90 (a prop may `turn` besides)")
    angle = math.radians(180 - facing)
    cos, sin = round(math.cos(angle)), round(math.sin(angle))
    turn, scale = building.get("turn", 0.0), building.get("scale", 1.0)
    if (turn or scale != 1.0) and not building.get("centre"):
        raise SystemExit(f"{building['model']}: only a prop placed by its `centre` may turn or scale")
    if turn:
        cos, sin = math.cos(angle - math.radians(turn)), math.sin(angle - math.radians(turn))
    cos, sin = cos * scale, sin * scale

    def rotate(x, z):
        return x * cos + z * sin, -x * sin + z * cos

    aside = building.get("aside", 0.0)
    # Street furniture (`centre`) stands with its origin at `at`.
    ox, oz = (0.0, 0.0) if building.get("centre") else rotate(aside, -(model["front"] + RECESS))
    at = building["at"]
    return lambda x, z: (lambda rx, rz: (rx + at[0] + ox, rz + at[1] + oz))(*rotate(x, z))


def world_rect(place, rect):
    corners = [place(x, z) for x in (rect[0], rect[2]) for z in (rect[1], rect[3])]
    xs, zs = [c[0] for c in corners], [c[1] for c in corners]
    return [min(xs), min(zs), max(xs), max(zs)]


def foot_rects(place, rect):
    """`rect` in world metres: itself, or, turned aside so far that the
    rectangle round it would stop a body more than 10 cm before the thing,
    slices of what it really covers."""
    whole = world_rect(place, rect)
    ring = [place(x, z) for x, z in ((rect[0], rect[1]), (rect[2], rect[1]), (rect[2], rect[3]), (rect[0], rect[3]))]
    lean = min(abs(ring[1][0] - ring[0][0]), abs(ring[1][1] - ring[0][1])), min(abs(ring[2][0] - ring[1][0]), abs(ring[2][1] - ring[1][1]))
    if max(lean) <= 0.1:
        return [whole]
    # Slices across the longer way, each as deep as the shape is inside it.
    k = 0 if whole[2] - whole[0] >= whole[3] - whole[1] else 1
    count = math.ceil(max(lean) / 0.08)
    out = []
    for n in range(count):
        lo, hi = (whole[k] + (whole[k + 2] - whole[k]) * m / count for m in (n, n + 1))
        reach = [p[1 - k] for p in ring if lo <= p[k] <= hi]
        for p, q in zip(ring, ring[1:] + ring[:1]):
            for at in (lo, hi):
                if min(p[k], q[k]) < at < max(p[k], q[k]):
                    reach.append(p[1 - k] + (q[1 - k] - p[1 - k]) * (at - p[k]) / (q[k] - p[k]))
        a, b = min(reach), max(reach)
        out.append([lo, a, hi, b] if k == 0 else [a, lo, b, hi])
    return out


def within_town(rect, areas):
    """`rect` if an area holds it whole, else its overlaps with each area."""
    rects = [area["rect"] for area in areas]
    if any(r[0] <= rect[0] and r[1] <= rect[1] and rect[2] <= r[2] and rect[3] <= r[3] for r in rects):
        return [rect]
    pieces = []
    for r in rects:
        piece = [max(rect[0], r[0]), max(rect[1], r[1]), min(rect[2], r[2]), min(rect[3], r[3])]
        if piece[0] < piece[2] and piece[1] < piece[3] and piece not in pieces:
            pieces.append(piece)
    return pieces


def mm(rect):
    return [round(v * 1000) for v in rect]


def overlap(a, b):
    """The overlap of two rectangles along x and z (negative: apart)."""
    return min(a[2], b[2]) - max(a[0], b[0]), min(a[3], b[3]) - max(a[1], b[1])


def station_blocks(station, model):
    """A station's blocks: its model measured in small pieces, each the
    rectangle round the piece once turned to `facing` (any angle)."""
    angle = math.radians(180 - station["facing"])
    cos, sin = math.cos(angle), math.sin(angle)
    across, _, depth = model["size"]
    tris = block_heights.triangles(MODELS.parent / f"{station['model']}.glb")
    # What is too tall to stand on is all of one height, so it merges into
    # few blocks.
    cap = STATION_STEP + 0.05
    tris = [tuple((x, min(y, cap), z) for x, y, z in tri) for tri in tris
            if min(p[1] for p in tri) < HEADROOM]
    pieces = block_heights.surfaces(tris, [-across / 2, -depth / 2, across / 2, depth / 2], STATION_LEVEL)
    out = []
    for n, (rect, height) in enumerate(pieces):
        corners = [(x * cos + z * sin + station["at"][0], -x * sin + z * cos + station["at"][1])
                   for x in (rect[0], rect[2]) for z in (rect[1], rect[3])]
        xs, zs = zip(*corners)
        out.append((f"{station['id']} station part {n + 1}", [min(xs), min(zs), max(xs), max(zs)],
                    None if height > STATION_STEP else height))
    return out


def plan():
    town = json.loads(TOWN.read_text())
    buildings = json.loads(BUILDINGS.read_text())["buildings"]
    models = json.loads(MODELS.read_text())
    areas = [(area["name"], area["rect"]) for area in town["areas"]]
    # (name, rect, top in metres or None: too tall to stand on).
    blocks = [(block["name"], block["rect"], block.get("top")) for block in town.get("blocks", [])]
    measured = {}
    anchors = []
    errors = []
    footprints = []

    def clash(name, rects, joined=False):
        """Notes what else stands on the same ground."""
        for other, others, other_joined in footprints:
            if not (joined and other_joined) and any(min(overlap(a, b)) > 0 for a in rects for b in others):
                errors.append(f"{name} overlaps {other}")
        footprints.append((name, rects, joined))

    for building in buildings:
        model = models[building["model"]]
        collision = model.get("plan")
        place = placement(building, model)
        name = building.get("name", building["model"])
        # A prop hung `up` on a wall is out of everyone's way.
        if building.get("up"):
            continue
        scale = building.get("scale", 1.0)
        if collision is None:
            # A building without a plan (the Black Stone Hall, the cottage)
            # blocks its whole footprint: the town is walkable round it.
            across, _, depth = model["size"]
            footprint = world_rect(place, [-across / 2, -depth / 2, across / 2, depth / 2])
            clash(f"{name} at {building['at']}", [footprint])
            if building.get("centre"):
                # Planting and farm goods (a flower box, hay) stand
                # as high as they look (ADR 0169).
                # Measured where it stands: turned a little, its blocks still
                # run along the world's axes.
                if building["model"] not in measured:
                    measured[building["model"]] = block_heights.triangles(MODELS.parent / f"{building['model']}.glb")
                tris = [[(*(lambda q: (q[0], p[1] * scale, q[1]))(place(p[0], p[2])),) for p in triangle]
                        for triangle in measured[building["model"]]]
                pieces = block_heights.prop_surfaces(tris, footprint)
                if building.get("turn") and pieces and pieces[0][1] > block_heights.JUMP:
                    # Too tall to stand on, and turned: its foot, all of one height.
                    foot = [tuple((x, min(y, 1.0), z) for x, y, z in tri) for tri in tris if min(p[1] for p in tri) < STANDING]
                    pieces = [(piece, pieces[0][1]) for piece, _ in block_heights.surfaces(foot, footprint, 1.0)]
                for n, (piece, height) in enumerate(pieces):
                    blocks.append((f"{name} part {n + 1}", piece, height))
                continue
            blocks.append((f"{name} footprint", footprint, None))
            continue
        interiors = [world_rect(place, r) for r in collision.get("interior", [])]
        doors = [world_rect(place, r) for r in collision.get("doors", [])]
        for k, rect in enumerate(interiors):
            areas.append((f"{name} interior {k + 1}", rect))
        for k, door in enumerate(doors):
            areas.append((f"{name} door {k + 1}", door))
            # A doorway joins its building's inside to a street or square.
            joins_inside = any(min(overlap(door, r)) >= DOOR_REACH - 1e-6 for r in interiors)
            joins_town = any(min(overlap(door, area["rect"])) >= DOOR_REACH - 1e-6 for area in [COURT, *town["areas"]])
            if not (joins_inside and joins_town):
                errors.append(f"{name} door {k + 1} {door} must reach {DOOR_REACH} m into the building "
                              f"(joins: {joins_inside}) and into a street or square (joins: {joins_town})")
        # The ground plan of its solids standing on the ground (walls,
        # stacks): props may stand under eaves, awnings and jetties.
        solids = [world_rect(place, [s[0], s[2], s[3], s[5]]) for s in collision.get("solids", []) if s[1] < HEADROOM]
        if solids:
            clash(f"{name} at {building['at']}", solids, joined=building["model"] in JOINED)
        # Every solid below head height is an obstacle in the rules too: the
        # whole town is walkable (ADR 0084), so buildings themselves stop
        # bodies, where they stand.
        # A solid reaching past the town's areas (the palisade's logs stand
        # just outside the camp) blocks only where bodies could be.
        for k, s in enumerate(collision.get("solids", [])):
            if s[1] < HEADROOM:
                rect = world_rect(place, [s[0], s[2], s[3], s[5]])
                for piece in within_town(rect, [COURT, *town["areas"]]):
                    blocks.append((f"{name} solid {k + 1}", piece, s[4] * scale))
        if collision.get("blocks") and building["model"] not in measured:
            measured[building["model"]] = block_heights.triangles(MODELS.parent / f"{building['model']}.glb")
        for k, rect in enumerate(collision.get("blocks", [])):
            tris = measured.get(building["model"], [])
            top = block_heights.top(tris, rect, None)
            if top is None or top > block_heights.HEADROOM:
                blocks += [(f"{name} block {k + 1}", foot, top and top * scale) for foot in foot_rects(place, rect)]
                continue
            # Low furniture stands at the heights of its parts (a bench's
            # seat below its back), each a block of its own.
            for n, (piece, height) in enumerate(block_heights.surfaces(tris, rect)):
                blocks += [(f"{name} block {k + 1}.{n + 1}", foot, height * scale) for foot in foot_rects(place, piece)]
        for anchor in collision.get("anchors", []):
            x, z = place(*anchor["at"])
            anchors.append({"building": name, "kind": anchor["kind"], "at": [round(x, 3), round(z, 3)],
                            "facing": (anchor.get("facing", 0) + building["facing"] - 180) % 360,
                            **({"note": anchor["note"]} if "note" in anchor else {})})
    for station in json.loads(STATIONS.read_text())["stations"]:
        blocks += station_blocks(station, models[station["model"]])
    if errors:
        raise SystemExit("\n".join(errors))
    return areas, blocks, anchors


def rust(areas, blocks):
    def table(rows):
        return "".join(f"    // {name}\n    [{', '.join(str(v) for v in mm(rect))}],\n" for name, rect in rows)

    def top(metres):
        # Rounded up: a top is never lower than the model's.
        return "TALL" if metres is None else str(math.ceil(round(metres * 1000, 6)))

    def tops(rows):
        return "".join(f"    // {name}\n    [{', '.join(str(v) for v in mm(rect))}, {top(t)}],\n"
                       for name, rect, t in rows)

    return f"""//! The hub's walkable plan (ADR 0081, 0195). Generated by
//! `scripts/hub/build_town_plan.py` from `assets/hub/town.json`,
//! `assets/hub/buildings.json` and the buildings' collision plans in
//! `assets/hub/models/models.json`; do not edit by hand. Rectangles are
//! `[min x, min z, max x, max z]` in millimetres, x east and z south.

/// A block's top when nothing can stand on it (ADR 0141).
pub const TALL: i32 = i32::MAX;

/// Walkable areas beyond the court: the yard, the overlook, the causeway,
/// doorways and the insides of buildings.
pub const AREAS: [[i32; 4]; {len(areas)}] = [
{table(areas)}];

/// Rectangular obstacles in the walkable space: furniture, stalls, wells,
/// each `[min x, min z, max x, max z, top]`: the top is its height above the
/// floor, measured from its model, or [`TALL`].
pub static BLOCKS: [[i32; 5]; {len(blocks)}] = [
{tops(blocks)}];
""".replace("; 0] = [\n];", "; 0] = [];")


def main():
    areas, blocks, anchors = plan()
    outputs = {
        PLAN_RS: rust(areas, blocks),
        ANCHORS: json.dumps({"version": 1, "anchors": anchors}, indent=2) + "\n",
    }
    stale = [path for path, text in outputs.items() if not path.exists() or path.read_text() != text]
    if "--check" in sys.argv:
        if stale:
            raise SystemExit("out of date: " + ", ".join(str(p.relative_to(ROOT)) for p in stale))
        print("town plan up to date")
        return
    for path in stale:
        path.write_text(outputs[path])
        print("wrote", path.relative_to(ROOT))
    print(f"{len(areas)} areas, {len(blocks)} blocks, {len(anchors)} anchors")


if __name__ == "__main__":
    main()
