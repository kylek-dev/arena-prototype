"""A hub block's top, measured from triangles (ADR 0141)."""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "scripts/hub"))
import block_heights  # noqa: E402


def quad(x0, z0, x1, z1, y):
    """A flat rectangle at height `y`, as two triangles."""
    a, b, c, d = (x0, y, z0), (x1, y, z0), (x1, y, z1), (x0, y, z1)
    return [(a, b, c), (a, c, d)]


def wall(x0, x1, z, y0, y1):
    """An upright rectangle along x at `z`, from `y0` to `y1`."""
    a, b, c, d = (x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)
    return [(a, b, c), (a, c, d)]


class TopTests(unittest.TestCase):
    def test_a_counter_under_a_ceiling_is_the_counters_height(self):
        tris = (wall(0, 2, 0, 0, 0.95) + quad(0, 0, 2, 0.6, 0.95)
                # A ceiling over the whole room, above heads.
                + quad(-5, -5, 5, 5, 3.2))
        self.assertAlmostEqual(block_heights.top(tris, [-0.1, -0.1, 2.1, 0.7], None), 0.95)

    def test_geometry_reaching_down_from_above_head_height_counts_whole(self):
        # A shelf from the floor to 3 m is 3 m tall, not cut at head height.
        tris = wall(0, 1, 0, 0, 3.0)
        self.assertAlmostEqual(block_heights.top(tris, [0, -0.2, 1, 0.2], None), 3.0)

    def test_a_large_triangle_over_the_block_counts_without_a_corner_inside(self):
        # A table top much larger than the block's rectangle.
        tris = quad(-10, -10, 10, 10, 0.8)
        self.assertAlmostEqual(block_heights.top(tris, [0, 0, 1, 1], None), 0.8)

    def test_geometry_beside_the_block_does_not_count(self):
        tris = wall(5, 6, 5, 0, 4.0) + quad(0, 0, 1, 1, 0.5)
        self.assertAlmostEqual(block_heights.top(tris, [0, 0, 1, 1], None), 0.5)

    def test_nothing_over_the_block_gives_the_fallback(self):
        self.assertIsNone(block_heights.top(quad(5, 5, 6, 6, 1.0), [0, 0, 1, 1], None))
        self.assertEqual(block_heights.top([], [0, 0, 1, 1], 2.5), 2.5)

    def test_the_hand_cart_is_measured_from_the_committed_model(self):
        root = Path(__file__).resolve().parents[2] / "assets/hub/models"
        tris = block_heights.triangles(root / "hand-cart.glb")
        # Its wheels: 1.45 m, above a jump's 1.32 m.
        self.assertAlmostEqual(block_heights.top(tris, [-1.1, -1.15, 1.1, 1.15], None), 1.45, places=2)

    def test_a_low_block_is_cut_into_its_parts_heights(self):
        # A seat 0.5 m high in front of a 1 m back, and a bare margin.
        tris = quad(0, 0.2, 2, 0.6, 0.5) + quad(0, 0, 2, 0.2, 1.0)
        pieces = block_heights.surfaces(tris, [0, 0, 2, 0.8])
        self.assertEqual(sorted(top for _, top in pieces), [0.5, 1.0])
        for rect, top in pieces:
            self.assertEqual((rect[0], rect[2]), (0, 2), "a whole row merges")
            want = (0, 0.2) if top == 1.0 else (0.2, 0.6)
            self.assertAlmostEqual(rect[1], want[0])
            self.assertAlmostEqual(rect[3], want[1])

    def test_a_stone_bench_is_its_seat(self):
        root = Path(__file__).resolve().parents[2] / "assets/hub/models"
        tris = block_heights.triangles(root / "close-bench.glb")
        pieces = block_heights.surfaces(tris, [-1.86, -0.42, 1.86, 0.42])
        # The seat, and the carved ends rising past it.
        self.assertEqual({round(top, 2) for _, top in pieces}, {0.55, 0.8, 1.0})

    def test_uneven_leaves_level_into_one_surface(self):
        # Flowers 0.05 m above their box, and a step 0.4 m below it.
        tris = quad(0, 0, 0.4, 0.4, 0.45) + quad(0.4, 0, 0.8, 0.4, 0.5) + quad(0.8, 0, 1.2, 0.4, 0.1)
        pieces = block_heights.prop_surfaces(tris, [0, 0, 1.2, 0.4])
        self.assertEqual([(round(r[0], 2), round(r[2], 2), h) for r, h in pieces],
                         [(0, 0.8, 0.5), (0.8, 1.2, 0.1)])

    def test_planting_stands_as_high_as_it_looks_and_a_topiary_above_a_jump(self):
        root = Path(__file__).resolve().parents[2] / "assets/hub/models"
        for name, size, want in (("flower-box", (1.5, 0.566), [0.5]), ("hedge", (2.0, 0.833), [0.95])):
            tris = block_heights.triangles(root / f"{name}.glb")
            x, z = size[0] / 2, size[1] / 2
            pieces = block_heights.prop_surfaces(tris, [-x, -z, x, z])
            self.assertEqual([h for _, h in pieces], want, name)
        tris = block_heights.triangles(root / "topiary.glb")
        [(_, height)] = block_heights.prop_surfaces(tris, [-0.431, -0.384, 0.431, 0.384])
        self.assertAlmostEqual(height, 1.9, places=2)


if __name__ == "__main__":
    unittest.main()
