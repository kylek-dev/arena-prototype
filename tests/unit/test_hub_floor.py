"""The close's ground (ADR 0195), measured from the models: it hangs over no
void, nothing that lies on it flickers or covers the game's ground markers,
and a body that stops before a wall stops at its stone."""

import json
import math
import re
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts/hub"))
import block_heights  # noqa: E402
import build_town_plan  # noqa: E402

CLIENT = ROOT / "crates/arena-client/src"
MODELS = ROOT / "assets/hub/models"
# `arena_sim::arena::BODY_RADIUS`.
RADIUS = int(re.search(r"pub const BODY_RADIUS: i32 = ([\d_]+)", (ROOT / "crates/arena-sim/src/arena.rs").read_text())[1].replace("_", "")) / 1000
CELL = 0.1


def placed(names=None):
    """(model, its triangles in the world) for what stands in the close."""
    models = json.loads((MODELS / "models.json").read_text())
    read = {}
    for building in json.loads((ROOT / "assets/hub/buildings.json").read_text())["buildings"]:
        name = building["model"]
        if building.get("up") or (names and name not in names):
            continue
        if name not in read:
            read[name] = block_heights.triangles(MODELS / f"{name}.glb")
        place, scale = build_town_plan.placement(building, models[name]), building.get("scale", 1.0)
        yield name, [tuple((x, p[1] * scale, z) for p in tri for x, z in [place(p[0], p[2])]) for tri in read[name]]
    for station in json.loads((ROOT / "assets/hub/stations.json").read_text())["stations"]:
        if names and station["model"] not in names:
            continue
        angle = math.radians(180 - station["facing"])
        cos, sin = math.cos(angle), math.sin(angle)
        yield station["id"], [tuple((p[0] * cos + p[2] * sin + station["at"][0], p[1], -p[0] * sin + p[2] * cos + station["at"][1]) for p in tri)
                              for tri in block_heights.triangles(MODELS / f"{station['model']}.glb")]


def cross(a, b, c):
    u, v = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
    return u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]


def covers(tri, cell=CELL):
    """The cells whose middles lie under a triangle, and its height there."""
    (ax, ay, az), (bx, by, bz), (cx, cy, cz) = tri
    d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
    if abs(d) < 1e-12:
        return
    for i in range(math.ceil(min(ax, bx, cx) / cell - 0.5), math.floor(max(ax, bx, cx) / cell - 0.5) + 1):
        for j in range(math.ceil(min(az, bz, cz) / cell - 0.5), math.floor(max(az, bz, cz) / cell - 0.5) + 1):
            x, z = (i + 0.5) * cell, (j + 0.5) * cell
            u = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / d
            v = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / d
            if u >= 0 and v >= 0 and u + v <= 1:
                yield (i, j), u * ay + v * by + (1 - u - v) * cy


def at_point(tri, x, z):
    """The height of a triangle over one spot, if it lies there."""
    (ax, ay, az), (bx, by, bz), (cx, cy, cz) = tri
    d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
    if abs(d) > 1e-12:
        u, v = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / d, ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / d
        if u >= 0 and v >= 0 and u + v <= 1:
            yield (x, z), u * ay + v * by + (1 - u - v) * cy


class Close(unittest.TestCase):
    maxDiff = None

    @classmethod
    def setUpClass(cls):
        areas, blocks, _ = Close.plan = getattr(Close, "plan", None) or build_town_plan.plan()
        cls.areas = [rect for _, rect in areas] + [build_town_plan.COURT["rect"]]
        # By the metre they reach a body in, for there are many.
        cls.blocks = {}
        for _, rect, _ in blocks:
            for i in range(math.floor(rect[0] - 1), math.floor(rect[2] + 1) + 1):
                for j in range(math.floor(rect[1] - 1), math.floor(rect[3] + 1) + 1):
                    cls.blocks.setdefault((i, j), []).append(rect)
        cls.props = [rect for name, rect, _ in blocks if not name.startswith(tuple(build_town_plan.JOINED))]

    def walked(self, x, z, pad=0.0):
        """Whether a body's middle may be here, `pad` from every block."""
        return any(a[0] + pad <= x <= a[2] - pad and a[1] + pad <= z <= a[3] - pad for a in self.areas) and not any(
            b[0] - pad < x < b[2] + pad and b[1] - pad < z < b[3] + pad for b in self.blocks.get((math.floor(x), math.floor(z)), ()))


class FloorTests(Close):
    """What lies flat where bodies walk: the ground's model, the nave's."""

    @classmethod
    def setUpClass(cls):
        super().setUpClass()
        cls.heights = {}
        for _, tris in placed({"close-ground", "black-minster"}):
            for tri in tris:
                if all(-0.12 < p[1] < 0.12 for p in tri):
                    n = cross(*tri)
                    if n[1] > 0.9 * math.hypot(*n) > 0:
                        for cell, y in covers(tri):
                            cls.heights.setdefault(cell, []).append(y)
        cls.heights = {(i, j): ys for (i, j), ys in cls.heights.items() if cls.walked(cls, (i + 0.5) * CELL, (j + 0.5) * CELL)}
        assert len(cls.heights) > 200_000, len(cls.heights)

    def test_every_ground_marker_lies_over_the_floor(self):
        lifts = {}
        for path, name in (("target_marker.rs", "LIFT"), ("ground_reticle.rs", "LIFT"), ("ground_areas.rs", "LIFT"),
                           ("anchor_markers.rs", "FLOOR_LIFT"), ("spell_vfx/drawing.rs", "GLYPH_LIFT"), ("proving/overlays.rs", "LIFT")):
            lifts[path] = float(re.search(rf"^(?:pub\S* )?const {name}: f32 = ([\d.]+);", (CLIENT / path).read_text(), re.M)[1])
        lowest = min(lifts.values())
        high = max(self.heights, key=lambda cell: max(self.heights[cell]))
        self.assertLessEqual(max(self.heights[high]), lowest - 0.0025, f"at {high[0] * CELL:.1f}, {high[1] * CELL:.1f}; markers {lifts}")

    def test_no_two_layers_of_the_floor_flicker(self):
        close = {cell: min(b - a for a, b in zip(ys, ys[1:])) for cell, ys in ((c, sorted(ys)) for c, ys in self.heights.items()) if len(ys) > 1}
        close = [(round(i * CELL, 1), round(j * CELL, 1), round(gap, 5)) for (i, j), gap in close.items() if gap < 0.0015]
        # A cell's middle may fall on the edge two faces share.
        close = [spot for spot in close if spot[2] > 1e-5]
        self.assertLess(len(close), 5, close[:20])


class WallTests(Close):
    def test_a_body_that_stops_before_a_wall_stops_at_its_stone(self):
        """From where a body stops, going each way, the first masonry at its
        height is within 40 cm of its skin, or there is none near (an open
        edge), or a prop stands between."""
        cell = 0.05
        stone = set()
        for _, tris in placed(build_town_plan.JOINED):
            for tri in tris:
                # Cut level at a few heights of a body: a face is a line there.
                for level in (0.16, 0.3, 0.5, 0.75, 1.0, 1.3, 1.6):
                    ends = [[p[k] + (q[k] - p[k]) * (level - p[1]) / (q[1] - p[1]) for k in (0, 2)]
                            for p, q in ((tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])) if min(p[1], q[1]) <= level < max(p[1], q[1])]
                    if len(ends) == 2:
                        (x0, z0), (x1, z1) = ends
                        n = max(1, math.ceil(math.hypot(x1 - x0, z1 - z0) / 0.04))
                        stone.update((math.floor((x0 + (x1 - x0) * k / n) / cell), math.floor((z0 + (z1 - z0) * k / n) / cell)) for k in range(n + 1))
        # Stone within a cell of its side counts as touched.
        reach = math.ceil(RADIUS / cell) + 1
        body = [(i, j) for i in range(-reach, reach + 1) for j in range(-reach, reach + 1) if math.hypot(i, j) * cell <= RADIUS + cell]
        far = []
        step = 0.25
        for i in range(math.floor(-39 / step), math.ceil(34 / step)):
            for j in range(math.floor(-45 / step), math.ceil(35 / step)):
                x, z = i * step, j * step
                if not self.walked(x, z, RADIUS):
                    continue
                for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                    if self.walked(x + dx * step, z + dz * step, RADIUS):
                        continue
                    at = next(s for s in range(1, 8) if not self.walked(x + dx * cell * s, z + dz * cell * s, RADIUS)) - 1
                    # How much farther it could go before stone touches it.
                    free = next((n for n in range(1, 40) if any(
                        (math.floor((x + dx * cell * (at + n)) / cell) + i, math.floor((z + dz * cell * (at + n)) / cell) + j) in stone
                        for i, j in body)), None)
                    x1, z1 = x + dx * cell * (at + 1), z + dz * cell * (at + 1)
                    if any(b[0] - RADIUS < x1 < b[2] + RADIUS and b[1] - RADIUS < z1 < b[3] + RADIUS for b in self.props):
                        continue
                    if free is not None and free * cell > 0.4:
                        far.append((round(x, 2), round(z, 2), (dx, dz), round(free * cell, 2)))
        self.assertEqual(far, [], "\n" + "\n".join(map(str, far)))


class CragTests(unittest.TestCase):
    """The rock and the footings alone close the close from below."""

    @classmethod
    def setUpClass(cls):
        cls.near = {}
        for _, tris in placed({"crag"}):
            for tri in tris:
                xs, zs = [p[0] for p in tri], [p[2] for p in tri]
                for i in range(math.floor(min(xs)), math.floor(max(xs)) + 1):
                    for j in range(math.floor(min(zs)), math.floor(max(zs)) + 1):
                        cls.near.setdefault((i, j), []).append(tri)

    def first(self, start, way, far=70.0):
        """(distance, looks at us) of the first face along a ray, or None."""
        best, seen = None, set()
        for s in range(int(far * 2)):
            x, z = start[0] + way[0] * s / 2, start[2] + way[2] * s / 2
            if best and best[0] < s / 2 - 1:
                break
            for cell in {(math.floor(x + dx), math.floor(z + dz)) for dx in (-0.5, 0.5) for dz in (-0.5, 0.5)} - seen:
                seen.add(cell)
                for a, b, c in self.near.get(cell, ()):
                    n = cross(a, b, c)
                    down = sum(n[k] * way[k] for k in range(3))
                    if abs(down) < 1e-12:
                        continue
                    t = sum(n[k] * (a[k] - start[k]) for k in range(3)) / down
                    if t <= 0 or t > far or (best and t >= best[0]):
                        continue
                    p = [start[k] + way[k] * t for k in range(3)]
                    if all(sum(q[k] * n[k] for k in range(3)) >= -1e-9 for q in (
                            cross(a, b, p), cross(b, c, p), cross(c, a, p))):
                        best = (t, down < 0)
        return best

    def test_no_look_over_the_edge_goes_under_the_floor(self):
        source = (ROOT / "scripts/hub/close_designs.py").read_text()
        rects = eval(re.search(r"^FOOTPRINT = (\[.*?\])\n", source, re.M | re.S)[1])
        inside = lambda x, z, pad=0.0: any(r[0] - pad < x < r[2] + pad and r[1] - pad < z < r[3] + pad for r in rects)
        faults, rays = [], 0
        for x0, z0, x1, z1 in rects:
            around = [(x0 + t, z, 0, s) for z, s in ((z0 - 0.12, -1), (z1 + 0.12, 1)) for t in _steps(x1 - x0)]
            around += [(x, z0 + t, s, 0) for x, s in ((x0 - 0.12, -1), (x1 + 0.12, 1)) for t in _steps(z1 - z0)]
            for x, z, dx, dz in around:
                if inside(x, z, 0.1):
                    continue
                # Straight down, and slanting back in under the floor.
                for lean in (0.0, 0.4, 1.0, 2.5):
                    size = math.hypot(lean, 1.0)
                    hit = self.first((x, -0.05, z), (-dx * lean / size, -1 / size, -dz * lean / size))
                    rays += 1
                    if hit is None or not hit[1]:
                        faults.append((round(x, 1), round(z, 1), lean, hit))
        self.assertGreater(rays, 800)
        self.assertEqual(faults, [])


    def test_the_footings_end_inside_the_rock(self):
        source = (ROOT / "scripts/hub/close_designs.py").read_text()
        foot = float(re.search(r"^FOOTING_FOOT = (-[\d.]+)", source, re.M)[1])
        rects = eval(re.search(r"^FOOTPRINT = (\[.*?\])\n", source, re.M | re.S)[1])
        bare = []
        for x0, z0, x1, z1 in rects:
            out = 1.35
            around = [(x0 + t, z, 0, s) for z, s in ((z0 - out, -1), (z1 + out, 1)) for t in _steps(x1 - x0)]
            around += [(x, z0 + t, s, 0) for x, s in ((x0 - out, -1), (x1 + out, 1)) for t in _steps(z1 - z0)]
            for x, z, dx, dz in around:
                if any(r[0] - out < x < r[2] + out and r[1] - out < z < r[3] + out for r in rects):
                    continue
                # Straight up from the footing's lowest edge, more surfaces
                # are left than entered: it lies inside the rock.
                deep = 0
                for tri in self.near.get((math.floor(x), math.floor(z)), ()):
                    for _, y in at_point(tri, x, z):
                        if y > foot + 0.1:
                            deep += 1 if cross(*tri)[1] > 0 else -1
                if deep < 1:
                    bare.append((round(x, 1), round(z, 1), deep))
        self.assertEqual(bare, [], bare)


def _steps(length):
    return [0.2 + k * 0.75 for k in range(int((length - 0.2) / 0.75) + 1)]


if __name__ == "__main__":
    unittest.main()
