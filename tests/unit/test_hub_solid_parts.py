"""The hub's list of solid parts, which are drawn one-sided, fits its models."""

import subprocess
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


class SolidParts(unittest.TestCase):
    def test_the_list_fits_the_models(self):
        run = subprocess.run(
            [sys.executable, str(ROOT / "scripts/hub/solid_parts.py")],
            capture_output=True,
            text=True,
        )
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)


if __name__ == "__main__":
    unittest.main()
