"""The rules' fountain (`arena_sim::hub`) is as high as its model (ADR 0169,
0195), and its water (`water.rs`) meets that model's stone."""

import math
import re
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts/hub"))
import block_heights  # noqa: E402

HUB = (ROOT / "crates/arena-sim/src/hub.rs").read_text()


def constant(name):
    """A millimetre constant of hub.rs, in metres."""
    return int(re.search(rf"const {name}: i32 = ([\d_]+);", HUB)[1].replace("_", "")) / 1000


class FountainTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tris = block_heights.triangles(ROOT / "assets/hub/models/rose-fountain.glb")
        cls.outer = int(re.search(r"FOUNTAIN: Column = .*?radius: ([\d_]+)", HUB, re.S)[1].replace("_", "")) / 1000

    def height(self, radius, degrees, half=0.02, fallback=None):
        """The model's height at a spot, None over bare floor."""
        x, z = radius * math.cos(math.radians(degrees)), radius * math.sin(math.radians(degrees))
        return block_heights.top(self.tris, [x - half, z - half, x + half, z + half], fallback)

    ROUND = range(4, 360, 24)

    def test_the_rim_is_a_ring_at_its_height(self):
        inner = constant("RIM_INNER")
        for angle in self.ROUND:
            for radius in (inner + 0.1, (inner + self.outer) / 2, self.outer - 0.1):
                self.assertAlmostEqual(self.height(radius, angle), constant("RIM_TOP"), delta=0.03)
            self.assertIsNone(self.height(self.outer + 0.12, angle))

    def test_the_basins_floor_lies_inside_the_rim(self):
        for angle in self.ROUND:
            for radius in (1.0, 1.6, 2.3):
                self.assertAlmostEqual(self.height(radius, angle), constant("BASIN_FLOOR"), delta=0.02)

    def test_the_bowl_is_no_wider_or_higher_than_its_block(self):
        heart = constant("HEART_RADIUS")
        self.assertLessEqual(self.height(0.0, 0, half=heart), constant("HEART_TOP") + 0.01)
        for angle in self.ROUND:
            self.assertLess(self.height(heart + 0.05, angle), 0.2)

    def test_the_water_meets_the_stone_of_each_bowl(self):
        # The pools of `water.rs`: height, inside, outside, lands.
        water = (ROOT / "crates/arena-client/src/water.rs").read_text()
        table = re.search(r"const POOLS.*?= \[(.*?)\n\];", water, re.S)[1]
        pools = [[float(n) for n in re.findall(r": ([\d.]+)", pool)] for pool in table.split("Pool {")[1:]]
        self.assertEqual(len(pools), 2)
        for height, _inside, outside, _lands in pools:
            for angle in self.ROUND:
                self.assertLess(self.height(outside - 0.15, angle, 0.01, 0.0), height, f"open water at {height} {angle}")
                self.assertGreater(self.height(outside + 0.07, angle, 0.01, 0.0), height - 0.01, f"stone at {height} {angle}")


if __name__ == "__main__":
    unittest.main()
