"""Hair keeps its shape over a brow band (ADR 0228): only hair too thin to
cover the band is laid under it. The rule is `bound` in scripts/gear/kitpose.py
and `Bind` in the client's worn_gear.rs; both tests hold the same numbers.
Needs NumPy (scripts/check.sh brings it with uv); skipped without."""

import sys
import unittest
from pathlib import Path

try:
    import numpy as np
except ImportError:
    np = None

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "scripts/gear")]


@unittest.skipIf(np is None, "NumPy is not installed")
class BrowBand(unittest.TestCase):
    def test_thin_hair_goes_under_and_all_other_hair_stays(self):
        from kitpose import bound

        bind = {"what": "Hair_*", "middle": [1.72, -0.01], "half": 0.01, "room": 0.004, "inner": [[0.1] * 8, [0.09] * 8],
                "skin": [[0.095] * 8, [0.1] * 8], "deep": 0.05,
                "thin": [["Hair_CloseCrop", [0.6] * 8, [0.01] * 8]]}
        points = np.array([[0.093, 1.72, -0.01], [0.099, 1.72, -0.01], [0.103, 1.72, -0.01], [0, 1.745, -0.107],
                           [0, 1.7, -0.114], [0, 1.765, -0.112], [0, 1.72, -0.131]])
        np.testing.assert_array_equal(bound(points, bind, "Hair_Waves"), points)
        now = bound(points, bind, "Hair_CloseCrop")
        np.testing.assert_allclose(np.hypot(now[:, 0], now[:, 2] + 0.01), [0.093, 0.095, 0.0958, 0.0937, 0.1004, 0.102, 0.121], atol=1e-4)

    def test_no_shipped_band_squeezes_a_hairstyle(self):
        """Where hair stands well off the band, its outline is the same with and
        without it; only the short crop goes under it all round."""
        from kitpose import KIT_ID, Kit, bound, read_glb

        for body in ("human-female", "human-male"):
            kit = Kit(body)
            for path in sorted((ROOT / "assets/gear").glob(f"*/{KIT_ID[body]}/head.glb")):
                worn = path.parts[-3]
                doc, _ = read_glb(str(path))
                bind = next((n["extras"]["bind"] for n in doc["nodes"] if "bind" in n.get("extras", {})), None)
                if bind is None:
                    continue
                self.assertIn("thin", bind, f"{worn}, {body}: tell it anew with scripts/gear/retell.py")
                height, ahead = bind["middle"]
                inner = np.array(bind["inner"]).mean(0)
                for hair in (n for n in kit.at if n.startswith("Hair_")):
                    points = kit.mesh(hair)[0]
                    out = lambda v: np.hypot(v[:, 0], v[:, 2] - ahead)
                    turn = (np.arctan2(points[:, 0], points[:, 2] - ahead) + np.pi) / (2 * np.pi) * len(inner)
                    thick = out(points) - inner[turn.astype(int) % len(inner)]
                    near = np.abs(points[:, 1] - height) < 0.08
                    moved = out(points) - out(bound(points, bind, hair))
                    with self.subTest(body=body, set=worn, hair=hair):
                        self.assertLess(moved[near & (thick > 0.018)].max(initial=0), 0.002)
                        self.assertLess(moved.max(), 0.015 if hair == "Hair_CloseCrop" else 0.007)
                        self.assertGreater(moved.min(), -1e-6)


if __name__ == "__main__":
    unittest.main()
