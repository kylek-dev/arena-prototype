"""The head: a slim dark iron circlet, level round the brow, with one small carved bone in its middle. Its band, and
how the game presses the hair under it, is the Sunwarden's (brow.py, ADR 0218), slimmer and without rivets."""
import importlib.util

from base import *
import wear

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
    # two rounded knuckles over a tapering shaft, as the end of a small bone, with a groove between them
    half = [(0, .0128), (.0030, .0165), (.0075, .0185), (.0118, .0165), (.0135, .0115), (.0118, .0060), (.0078, .0010), (.0058, -.0060), (.0048, -.0150), (.0030, -.0205), (0, -.0225)]
    q = np.array(half + [(-x, y) for x, y in half[-2:0:-1]])

    def dome(u, v):
        a = np.abs(u)
        knuckle = np.exp(-((a - .0070) / .0052) ** 2 - ((v - .0108) / .0066) ** 2)
        shaft = np.sqrt(np.clip(1 - (u / .0078) ** 2, 0, 1)) * smooth(v, .012, -.002) * (.75 + .25 * smooth(v, -.022, -.004))
        return _brow.THICK + .0022 + .0056 * knuckle + .0044 * shaft
    p = panel("bone", s, q, dense, BONE, dome, thick=.0050, r=.0012, step=.0040, fine=.0005, relief=wear.old_bone(711, .5))
    return [band, rigid(p, "Head")]
