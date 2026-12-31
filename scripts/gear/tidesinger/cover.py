"""Marks the cloth and mail that the shoulders and the mail hide through every clip a Tidesinger plays: nightblade/cover.py with
this set's layers.

    blender -b --factory-startup -P tidesinger/cover.py -- WORK_ROOT [--fps 12]"""
import importlib.util
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
_s = importlib.util.spec_from_file_location("night_cover", os.path.join(HERE, "../nightblade/cover.py"))
c = importlib.util.module_from_spec(_s)
_s.loader.exec_module(c)
c.HERE = HERE
sys.path.insert(0, HERE)
c.PAIRS = [("seacoat", "coat", "shellguards", 1), ("seacoat", "coat", "mailcoat", 2)] + [("mailcoat", p, "shellguards", 1) for p in ("mail", "armhole", "neckline")]
# looked at from up to 50 degrees off straight; further under a plate's edge it is dark
_z, _a = 1 - .36 * (c.np.arange(12) + .5) / 12, 2.39996 * (c.np.arange(12) + .5)
c.RAYS = c.np.c_[c.np.sqrt(1 - _z ** 2) * c.np.cos(_a), c.np.sqrt(1 - _z ** 2) * c.np.sin(_a), _z]

import played  # noqa: E402  (on the path since night_cover)

c.Kit = played.Kit
if __name__ == "__main__":
    c.main()
