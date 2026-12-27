"""The Drowned Cathedral's church keeps to the rules' shapes (ADR 0203):
what stops a body is what is drawn, and nothing else stands in the way.
Needs NumPy (scripts/check.sh brings it with uv); skipped without."""

import json
import math
import sys
import unittest
from pathlib import Path

try:
    import numpy as np
except ImportError:
    np = None

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "scripts/hub")]
MODELS = ROOT / "assets/arenas/drowned-cathedral/models"

COLUMNS = [(x, z) for z in (-15, 15) for x in (-30, -12, 12, 30)]
INNER = [(x, z) for x, z in COLUMNS if abs(x) == 12]
# file: (at, turn), as `scene.json` is to place them.
PLACED = [("column", (x, 0, z), 180 * ((k + k // 4) % 2)) for k, (x, z) in enumerate(COLUMNS)]
PLACED += [("basket", (x, 0, math.copysign(12.83, z)), 180 if z > 0 else 0) for x, z in INNER]
PLACED += [(name, (0, 0, 0), 0) for name in ("arches", "aisles", "window-wall", "west", "ruins", "horizon")]
# Triangles in the file, and how often each is drawn.
MOST = {"column": 7_500, "basket": 2_500, "arches": 16_000, "arches-shadow": 1_500, "aisles": 91_000, "aisles-shadow": 1_000, "window-wall": 56_000,
        "west": 16_000, "ruins": 24_000, "horizon": 2_500}


def triangles(name):
    """A model's triangles (n, 3, 3) in the game's axes."""
    import share_textures

    doc, binary = share_textures.read_glb((MODELS / f"{name}.glb").read_bytes())
    kinds = {5126: "<f4", 5123: "<u2", 5125: "<u4", 5121: "<u1"}

    def values(index, width):
        accessor = doc["accessors"][index]
        view = doc["bufferViews"][accessor["bufferView"]]
        start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
        return np.frombuffer(binary, kinds[accessor["componentType"]], accessor["count"] * width, start).reshape(-1, width)

    out = []
    for node in doc["nodes"]:
        if "mesh" in node:
            for primitive in doc["meshes"][node["mesh"]]["primitives"]:
                points = values(primitive["attributes"]["POSITION"], 3)
                out.append(points[values(primitive["indices"], 1)[:, 0]].reshape(-1, 3, 3))
    return np.concatenate(out).astype(np.float64)


def turned(tris, at, turn):
    c, s = math.cos(math.radians(turn)), math.sin(math.radians(turn))
    # Counter-clockwise from above, with z toward the viewer.
    return tris @ np.array([[c, 0, s], [0, 1, 0], [-s, 0, c]]).T + np.array(at)


def cut_level(tris, y):
    """The points where edges of `tris` pass the height `y`."""
    points = []
    for a, b in ((0, 1), (1, 2), (2, 0)):
        p, q = tris[:, a], tris[:, b]
        through = (p[:, 1] - y) * (q[:, 1] - y) < 0
        p, q = p[through], q[through]
        points.append(p + (q - p) * ((y - p[:, 1]) / (q[:, 1] - p[:, 1]))[:, None])
    return np.concatenate(points)


def reach(x, z):
    """How far a point lies from the middle of the rules' hexagon (corners
    on x), as a distance across its flats: the hexagon itself is at 2.165."""
    s = math.sqrt(3) / 2
    return np.maximum(np.abs(z), np.maximum(np.abs(s * x + z / 2), np.abs(s * x - z / 2)))


FLAT = 5 * math.sqrt(3) / 4


BELL_FLAT = 3.3


@unittest.skipIf(np is None, "NumPy is not installed")
class CathedralBell(unittest.TestCase):
    """The bell and the slabs round it stand in the rules' hexagon, 7.6 m
    across its corners and 6.6 across its flats."""

    @classmethod
    def setUpClass(cls):
        cls.bell = triangles("bell")

    def cut(self, y):
        """The lines (n, 2, 3) in which the level at `y` cuts the model."""
        # Not through corners, whose edges would then not count as cut.
        y += 0.00137
        edges = [self.bell[:, [a, b]] for a, b in ((0, 1), (1, 2), (2, 0))]
        through = np.stack([(e[:, 0, 1] - y) * (e[:, 1, 1] - y) < 0 for e in edges], axis=1)
        crossed = through.sum(axis=1) == 2
        ends = np.stack([e[:, 0] + (e[:, 1] - e[:, 0]) * ((y - e[:, 0, 1]) / np.where(t, e[:, 1, 1] - e[:, 0, 1], 1))[:, None]
                         for e, t in zip(edges, through.T)], axis=1)[crossed]
        return ends[through[crossed]].reshape(-1, 2, 3)

    def far(self, y):
        """At a height, how far out the model comes in each five degrees,
        as a distance across the hexagon's flats."""
        ends = self.cut(y)
        # Along each face's cut, not only where it ends.
        points = np.concatenate([ends[:, 0] + (ends[:, 1] - ends[:, 0]) * t for t in np.linspace(0, 1, 25)])
        out, angle = reach(points[:, 0], points[:, 2]), np.degrees(np.arctan2(points[:, 2], points[:, 0]))
        return np.array([out[np.abs((angle - a + 180) % 360 - 180) < 4].max(initial=0) for a in range(0, 360, 5)])

    def test_it_never_stands_out_of_the_hexagon(self):
        for y in np.arange(-0.02, 1.99, 0.07):
            self.assertLess(self.far(y).max(), BELL_FLAT + 0.1, f"at {y:.2f} m")
        # Over heads, a slab that leans out may hang a little further.
        for y in np.arange(2.0, 3.6, 0.07):
            self.assertLess(self.far(y).max(initial=0), BELL_FLAT + 0.45, f"at {y:.2f} m")

    def test_nobody_sees_through_what_blocks_sight(self):
        """Level rays from all round: each that passes more than 15 cm inside
        the hexagon meets stone or bronze, nearly all of them near its edge."""
        corners = np.radians(np.arange(0, 360, 60))
        corners = np.stack([np.cos(corners), np.sin(corners)], axis=1) * (BELL_FLAT - 0.15) * 2 / math.sqrt(3)
        for y in (0.5, 0.8, 1.2, 1.5, 1.7, 1.9):
            ends, first = self.cut(y)[:, :, [0, 2]], []
            for degrees in range(0, 360, 3):
                a = math.radians(degrees)
                along, across = np.array([math.cos(a), math.sin(a)]), np.array([-math.sin(a), math.cos(a)])
                side, depth = ends @ across, ends @ along
                most = (corners @ across).max()
                for d in np.arange(-most + 0.01, most, 0.05):
                    met = (side[:, 0] - d) * (side[:, 1] - d) < 0
                    self.assertTrue(met.any(), f"at {y} m, toward {degrees} degrees, {d:.2f} m aside")
                    (p, q), (s, t) = side[met].T, depth[met].T
                    first.append(reach(*(along * (s + (t - s) * (d - p) / (q - p)).min() + across * d)))
            self.assertGreater(np.quantile(first, 0.08), BELL_FLAT - 0.6, f"at {y} m")

    def test_it_is_about_six_metres_high_and_within_its_budget(self):
        self.assertAlmostEqual(self.bell[:, :, 1].max(), 6.0, delta=0.25)
        self.assertLessEqual(len(self.bell), 18_000)
        self.assertEqual(json.loads((MODELS / "models.json").read_text())["bell"]["triangles"], len(self.bell))

    def test_neither_it_nor_the_floor_under_it_flickers(self):
        import flush_faces

        floor = triangles("floor")
        floor = floor[np.abs(floor[:, :, [0, 2]]).min(axis=1).max(axis=1) < 5]
        both = np.concatenate([self.bell, floor])
        group = np.r_[np.zeros(len(self.bell)), np.ones(len(floor))]
        self.assertEqual(sum(p[2] for p in flush_faces.pairs(both, group)), 0)


@unittest.skipIf(np is None, "NumPy is not installed")
class CathedralModels(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.models = {name: triangles(name) for name in MOST}
        cls.scene = [(name, turned(cls.models[name], at, turn)) for name, at, turn in PLACED]

    def test_a_column_is_the_rules_hexagon_where_bodies_meet_it(self):
        column = self.models["column"]
        for y in np.arange(0.05, 2.01, 0.13):
            points = cut_level(column, y)
            far = reach(points[:, 0], points[:, 2])
            self.assertLess(far.max(), FLAT + 0.1, f"at {y:.2f} m")
            # All the way round: in every direction it comes to within 10 cm.
            angle = np.degrees(np.arctan2(points[:, 2], points[:, 0]))
            corners = [far[np.abs((angle - 60 * k + 180) % 360 - 180) < 4].max(initial=0) for k in range(6)]
            self.assertGreater(min(corners), FLAT - 0.1, f"at {y:.2f} m")

    def test_nothing_between_the_columns_is_lower_than_their_arches(self):
        for name, tris in self.scene:
            if name in ("basket", "aisles", "window-wall", "west", "ruins", "horizon"):
                continue
            low = tris[tris[:, :, 1].min(axis=1) < 25.0]
            at = low.reshape(-1, 3)
            clear = np.min([reach(at[:, 0] - x, at[:, 2] - z) for x, z in COLUMNS], axis=0)
            self.assertLess(clear.max(initial=0), FLAT + 0.1, name)

    def test_a_basket_hangs_over_heads_and_near_its_column(self):
        basket = self.models["basket"].reshape(-1, 3)
        self.assertGreater(basket[:, 1].min(), 2.6)
        self.assertLess(np.abs(basket[:, [0, 2]]).max(), 1.35)

    def test_nothing_stands_on_the_open_floor(self):
        for name, tris in self.scene:
            if name in ("column", "basket", "arches"):
                continue
            low, high = tris.min(axis=1), tris.max(axis=1)
            over = ((high[:, 1] > 0.05) & (low[:, 1] < 4.5) & (low[:, 0] < 43.995) & (high[:, 0] > -43.995)
                    & (low[:, 2] < 31.995) & (high[:, 2] > -31.995))
            self.assertFalse(over.any(), f"{name} at {tris[over][:3].mean(axis=1).round(2).tolist()}")

    def test_the_start_rooms_are_clear(self):
        """Straight rooms, but for the candle racks nobody's middle reaches."""
        for middle, side in ((-21, 1), (21, -1)):
            for name, tris in self.scene:
                t = tris * np.array([1, 1, side]) - np.array([middle, 0, 0])
                low, high = t.min(axis=1), t.max(axis=1)
                over = ((high[:, 1] > 0.05) & (low[:, 1] < 7.0) & (np.abs(t[:, :, 0]).min(axis=1) < 4.98) & (low[:, 0] < 4.98)
                        & (high[:, 0] > -4.98) & (low[:, 2] < 42.55) & (high[:, 2] > 31.995))
                self.assertFalse(over.any(), f"{name} at {t[over][:3].mean(axis=1).round(2).tolist()}")

    def test_the_west_end_is_closed(self):
        west = next(t for name, t in self.scene if name == "west").reshape(-1, 3)
        for z in np.arange(-31, 31.5, 1.0):
            near = west[np.abs(west[:, 2] - z) < 0.75]
            self.assertGreater(near[:, 1].max(), 2.0, f"at z {z}")

    def test_no_two_faces_flicker(self):
        import flush_faces

        tris = np.concatenate([t for _, t in self.scene])
        model = np.concatenate([np.full(len(t), k) for k, (_, t) in enumerate(self.scene)])
        faults = {}
        for i, j, area, _, point in flush_faces.pairs(tris):
            key = tuple(sorted((self.scene[model[i]][0], self.scene[model[j]][0])))
            total, spot = faults.get(key, (0.0, None))
            faults[key] = total + area, spot or [round(float(c), 2) for c in point]
        self.assertEqual({k: (round(a, 4), s) for k, (a, s) in faults.items() if a > 0.004}, {})

    def test_the_budget_holds(self):
        count = {name: len(t) for name, t in self.models.items()}
        for name, most in MOST.items():
            self.assertLessEqual(count[name], most, name)
        # The plan's share: all but the bell's 14,000 and the floor's 50,000.
        self.assertLess(sum(count.values()), 215_000)
        self.assertLess(sum(count[name] for name, *_ in PLACED), 256_000)

        # What the shadow map draws.
        self.assertLess(8 * count["column"] + count["arches-shadow"] + count["aisles-shadow"], 65_000)

    def test_every_texture_is_there(self):
        """Some are the hub's, which may be rebuilt and leave others."""
        import share_textures

        for name in MOST:
            doc, _ = share_textures.read_glb((MODELS / f"{name}.glb").read_bytes())
            for image in doc["images"]:
                self.assertTrue((MODELS / image["uri"]).is_file(), f"{name}: {image['uri']}")

    def test_a_chapel_has_few_flames(self):
        import share_textures

        doc, _ = share_textures.read_glb((MODELS / "aisles.glb").read_bytes())
        names = [node["name"].split(".")[0] for node in doc["nodes"]]
        self.assertEqual((names.count("fx-candle"), names.count("fx-lamp")), (8, 2))


if __name__ == "__main__":
    unittest.main()
