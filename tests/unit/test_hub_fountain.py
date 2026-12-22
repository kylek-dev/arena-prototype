"""The rules' fountain (`arena_sim::hub`) is as high as its model (ADR 0169)."""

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
        cls.tris = block_heights.triangles(ROOT / "assets/hub/models/fountain.glb")

    def height(self, radius, degrees, half=0.02):
        """The model's height (below heads) at a spot, None over bare floor."""
        x, z = radius * math.cos(math.radians(degrees)), radius * math.sin(math.radians(degrees))
        return block_heights.top(self.tris, [x - half, z - half, x + half, z + half], None)

    # Between the pedestals, which stand on the four axes.
    BETWEEN = (20, 45, 70, 110, 135, 160, 200, 225, 250, 290, 315, 340)

    def test_the_rim_is_a_ring_at_its_height(self):
        inner, outer = constant("RIM_INNER"), constant("RIM_OUTER")
        for angle in self.BETWEEN:
            for radius in (inner + 0.1, (inner + outer) / 2, outer - 0.15):
                self.assertAlmostEqual(self.height(radius, angle), constant("RIM_TOP"), delta=0.03)
            # Outside it only the ankle-high step is left, then bare floor.
            self.assertLess(self.height(outer + 0.08, angle) or 0, 0.35)
            self.assertIsNone(self.height(outer + 0.25, angle))

    def test_the_water_lies_inside_the_rim(self):
        for angle in self.BETWEEN:
            for radius in (1.7, 2.1, 2.5):
                self.assertAlmostEqual(self.height(radius, angle), constant("WATER_TOP"), delta=0.04)

    def test_the_pedestals_stand_on_the_four_sides(self):
        rows = re.search(r"PEDESTALS: .*?= \[(.*?)\n\];", HUB, re.S)[1]
        rows = [[int(n.replace("_", "")) / 1000 for n in re.findall(r"[\d_]+", row)]
                for row in rows.strip().splitlines()]
        self.assertEqual(len(rows), 3)
        for start, end, _half, top in rows:
            middle = (start + end) / 2
            for angle in (0, 90, 180, 270):
                # The scrolls beside the middle stand higher than it.
                highest = max(self.height(middle, angle + turn / middle) for turn in (-17, 0, 17))
                self.assertAlmostEqual(highest, top, delta=0.12)
                self.assertLessEqual(highest, top + 0.02)

    def test_the_water_meets_the_stone_of_each_bowl(self):
        # The pools of `water.rs`: height, inside, outside, lands.
        water = (ROOT / "crates/arena-client/src/water.rs").read_text()
        table = re.search(r"const POOLS.*?= \[(.*?)\n\];", water, re.S)[1]
        pools = [[float(n) for n in re.findall(r": ([\d.]+)", pool)] for pool in table.split("Pool {")[1:]]
        self.assertEqual(len(pools), 3)
        # Every triangle counts here: the bowls stand above head height.
        headroom, block_heights.HEADROOM = block_heights.HEADROOM, 99.0
        self.addCleanup(setattr, block_heights, "HEADROOM", headroom)
        for (height, _inside, outside, _lands), roof in zip(pools, (2.0, 3.0, 4.4)):
            # Only this bowl's stone, not a bowl or the griffin's wings over it.
            tris = [t for t in self.tris if min(p[1] for p in t) < roof]
            for angle in self.BETWEEN:
                def stone(radius):
                    x, z = (radius * f(math.radians(angle)) for f in (math.cos, math.sin))
                    return block_heights.top(tris, [x - 0.01, z - 0.01, x + 0.01, z + 0.01], 0.0)
                self.assertLess(stone(outside - 0.15), height, f"open water at {height} {angle}")
                self.assertGreater(stone(outside + 0.07), height - 0.01, f"stone at {height} {angle}")


if __name__ == "__main__":
    unittest.main()
