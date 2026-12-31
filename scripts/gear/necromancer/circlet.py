"""The head: a slim dark iron circlet, level round the brow, with one small smooth piece of bone in its middle. Its band, and
how the game presses the hair under it, is the Sunwarden's (brow.py, ADR 0218), slimmer and without rivets."""
import importlib.util

from base import *

_s = importlib.util.spec_from_file_location("sun_brow", os.path.join(HERE, "../sunwarden/brow.py"))
sys.path.append(os.path.join(HERE, "../sunwarden"))
_brow = importlib.util.module_from_spec(_s)
_s.loader.exec_module(_brow)
_brow.HIGH, _brow.THICK, _brow.STEEL, _brow.RIVETS = .0165, .0026, DARK_IRON, ()
HIDES = {}
TELLS = tells = _brow.tells


def parts(dense, b):
    name = b.kit.name
    band = _brow.parts(dense, b)[0]
    z0, y0 = _brow.PLACE[name]
    R0 = .09
    s = Surf(lambda u, v, o: _brow.face(name, u / R0, np.clip(v / _brow.HIGH * 2, -1, 1), o) + np.stack([0 * u, 0 * u, np.where(np.abs(v) > _brow.HIGH / 2, v - np.sign(v) * _brow.HIGH / 2, 0)], -1))
    q = np.array([(0, .0185), (.0075, .0150), (.0125, .0065), (.0110, -.0035), (.0060, -.0125), (0, -.0185), (-.0060, -.0125), (-.0110, -.0035), (-.0125, .0065), (-.0075, .0150)])
    dome = lambda u, v: _brow.THICK + .0012 + .0052 * np.sqrt(np.clip(1 - (u / .0140) ** 2 - (v / .0205) ** 2, 0, 1))
    p = panel("bone", s, q, dense, BONE, dome, thick=.0040, r=.004, step=.0055, fine=.0006, relief=old_bone(711, .3))
    return [band, rigid(p, "Head")]
