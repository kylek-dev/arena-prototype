"""The Candle Crypt's models keep to the rules' shapes (ADR 0235): a player
meets what is drawn, and stands on it. Placed as `scene.json` says."""

import json
import math
import struct
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "scripts/hub")]
import share_textures  # noqa: E402

MODELS = ROOT / "assets/arenas/candle-crypt/models"
SCENE = json.loads((MODELS.parent / "scene.json").read_text(encoding="utf8"))
MAP = json.loads((ROOT / "assets/maps/candle-crypt.json").read_text(encoding="utf8"))
# How far a part may stand out of its shape: a hand over a sill, a chain.
MARGIN = 0.2
MOST_DRAWN = 320_000
# What a player can walk into or stand on; the rest is the hall round it.
COVER = ("wall", "niches-1", "niches-2", "niches-3", "niches-4", "tomb", "coffin")


def read(name):
    """A model's points, in the game's axes, and how many triangles it has."""
    doc, binary = share_textures.read_glb((MODELS / f"{name}.glb").read_bytes())
    points, count = [], 0
    for mesh in doc["meshes"]:
        for primitive in mesh["primitives"]:
            accessor = doc["accessors"][primitive["attributes"]["POSITION"]]
            view = doc["bufferViews"][accessor["bufferView"]]
            start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
            points += struct.iter_unpack("<3f", binary[start:start + 12 * accessor["count"]])
            count += doc["accessors"][primitive["indices"]]["count"] // 3
    return points, count


def standing(placed, points):
    """Where the points are once the model stands in the arena."""
    a, (x, y, z) = math.radians(placed.get("turn", 0)), placed.get("at", [0, 0, 0])
    c, s = math.cos(a), math.sin(a)
    return [(x + c * p[0] + s * p[2], y + p[1], z - s * p[0] + c * p[2]) for p in points]


class CryptModels(unittest.TestCase):
    def test_the_scene_names_every_model_and_no_other(self):
        self.assertEqual({placed["file"] for placed in SCENE["models"]}, {path.stem for path in MODELS.glob("*.glb")})

    def test_every_texture_is_there_and_used(self):
        used = set()
        for path in sorted(MODELS.glob("*.glb")):
            embedded, uris = share_textures.referenced(path)
            self.assertEqual(embedded, [], path.name)
            used |= {Path(uri).name for uri in uris}
        self.assertEqual(used, {path.name for path in (MODELS / "textures").iterdir()})

    def test_every_model_fills_its_shape_and_no_more(self):
        """Each block and the tomb is covered to its edges and its top."""
        shapes = [(b["x"], b["z"], b["width"] / 2, b["depth"] / 2, b["height"]) for b in MAP["blocks"]]
        shapes += [(r["x"], r["z"], r["radius"], r["radius"], r["height"]) for r in MAP["rounds"]]
        left = {shape: [] for shape in shapes}
        for placed in SCENE["models"]:
            if placed["file"] not in COVER:
                continue
            x, _, z = placed.get("at", [0, 0, 0])
            shape = next(s for s in shapes if s[:2] == (x, z))
            left[shape] += standing(placed, read(placed["file"])[0])
        for (x, z, half_x, half_z, height), points in left.items():
            with self.subTest(x=x, z=z):
                for axis, middle, half in ((0, x, half_x), (2, z, half_z)):
                    for side in (-1, 1):
                        reach = max(side * (p[axis] - middle) for p in points)
                        self.assertGreater(reach, half - 0.05)
                        self.assertLess(reach, half + MARGIN)
                top = max(p[1] for p in points)
                self.assertGreater(top, height - 0.01)
                self.assertLess(top, height + 0.3)
                self.assertGreater(min(p[1] for p in points), -0.05)

    def test_the_hall_leaves_the_way_free(self):
        """Nothing of the walls, sealed gates and rooms stands out into the
        arena further than a fighter's shoulder, and nothing on the floor is
        high enough to look like cover."""
        opening = MAP["rooms"][0]["width"] / 2
        edge_x, edge_z = MAP["floor"]["width"] / 2, MAP["floor"]["depth"] / 2
        for placed in SCENE["models"]:
            if placed["file"] not in ("hall-north", "hall-side", "gate"):
                continue
            with self.subTest(**{k: placed.get(k) for k in ("file", "at")}):
                for x, y, z in standing(placed, read(placed["file"])[0]):
                    if y < 3:
                        # The posts in the corners are the widest.
                        corner = abs(x) > edge_x - 1 and abs(z) > edge_z - 1
                        self.assertTrue(corner or abs(x) > edge_x - 0.4 or abs(z) > edge_z - 0.4, (x, y, z))
                        if abs(z) > edge_z and placed["file"] == "hall-north":
                            self.assertGreater(abs(x), opening, (x, y, z))
        for name, highest in (("floor", 0.05), ("candles", 0.8), ("fallen", 1.2)):
            self.assertLess(max(p[1] for p in read(name)[0]), highest, name)

    def test_the_budget_holds(self):
        self.assertLess(sum(read(placed["file"])[1] for placed in SCENE["models"]), MOST_DRAWN)


if __name__ == "__main__":
    unittest.main()
