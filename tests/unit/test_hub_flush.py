"""No two faces of the hub flicker (ADR 0195): not within a model, not
between two that stand together. Needs NumPy (scripts/check.sh brings it
with uv); skipped without."""

import json
import sys
import unittest
from pathlib import Path

try:
    import numpy as np
except ImportError:
    np = None

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "scripts/hub"), str(ROOT / "tests/unit")]


def slab(x0, y0, x1, y1, z):
    """Two triangles looking up."""
    a, b, c, d = (x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)
    return [(a, b, c), (a, c, d)]


@unittest.skipIf(np is None, "NumPy is not installed")
class FlushTests(unittest.TestCase):
    maxDiff = None

    def test_faces_in_one_plane_are_found_and_others_are_not(self):
        import flush_faces

        def found(other, turned=False):
            tris = np.array(slab(0, 0, 2, 2, 1.0) + other, dtype=float)
            if turned:
                tris[2:] = tris[2:, ::-1]
            return len(flush_faces.pairs(tris, [0, 0] + [1] * len(other)))

        self.assertGreater(found(slab(1, 1, 3, 3, 1.0)), 0)
        self.assertGreater(found(slab(1, 1, 3, 3, 1.001)), 0)
        self.assertEqual(found(slab(1, 1, 3, 3, 1.0025)), 0, "a layer laid on it")
        self.assertEqual(found(slab(2, 0, 4, 2, 1.0)), 0, "edge to edge")
        self.assertEqual(found(slab(1, 1, 3, 3, 1.0), turned=True), 0, "back to back")

    def test_the_lesser_face_sinks_clear_of_all_it_lies_on(self):
        import flush_faces

        tris = np.array(slab(0, 0, 4, 4, 1.0) + slab(1, 1, 3, 3, 1.0) + slab(2, 2, 3.5, 3.5, 1.0), dtype=float)
        block = [0, 0, 1, 1, 2, 2]
        points, sunk = flush_faces.settle(tris.reshape(-1, 3), np.arange(18).reshape(-1, 3), block, [0, 0, 1, 1, 0, 0])
        heights = [points[k * 6:k * 6 + 6, 2] for k in range(3)]
        self.assertEqual(sunk, 2)
        self.assertTrue((heights[1] == 1.0).all(), "ornament stays in front of masonry")
        self.assertTrue(1.0 > heights[0].max() > heights[2].max() > 0.98)
        self.assertEqual(flush_faces.pairs(points.reshape(-1, 3, 3), block), [])

    def test_no_two_faces_of_the_hub_flicker(self):
        import flush_faces
        import test_hub_floor

        tris, model = [], []
        names = []
        for name, placed in test_hub_floor.placed():
            names.append(name)
            tris += placed
            model += [len(names) - 1] * len(placed)
        tris = np.array(tris)
        self.assertGreater(len(tris), 500_000)
        faults = {}
        for i, j, area, _, point in flush_faces.pairs(tris):
            # The undersides of what stands on the ground, or in it.
            if point[1] < 0.02 and tris[i][:, 1].max() - tris[i][:, 1].min() < 1e-3 and flush_faces.planes(tris[i:i + 1])[0][0][1] < 0:
                continue
            key = tuple(sorted((names[model[i]], names[model[j]])))
            total, spot = faults.get(key, (0.0, None))
            faults[key] = total + area, spot or [round(float(c), 2) for c in point]
        # What the builder parts within a model it checks itself; glTF's
        # rounding and hand-made props may leave a crumb.
        faults = {key: (round(area, 4), spot) for key, (area, spot) in faults.items() if area > 0.004}
        self.assertEqual(faults, {})


if __name__ == "__main__":
    unittest.main()
