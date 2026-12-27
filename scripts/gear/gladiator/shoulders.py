"""The two shoulder guards, one item: the Pitwarden on her right, its smaller twin on her left (pitwarden/).

The strap over the chest comes twice, laid close over the body or the shirt ("strap_bare...") and over the chest plate
("strap_over..."); one of them is shown. Both use one place on the sheet: the second one's texture coordinates lie a
whole sheet further along, so nothing is baked twice, neither shades the other, and the sampler must repeat."""
import importlib.util

from scipy.spatial import cKDTree

from common import *

PIT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "pitwarden")
sys.path.insert(1, PIT)
import design
import left

_spec = importlib.util.spec_from_file_location("pitwarden_build", os.path.join(PIT, "build.py"))   # not gladiator/build.py
pit = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(pit)

CLEAR = {"strap_bare": .0135, "strap_over": .028}
# what comes out from under the dome as the arm rises (the strap's end, the first plate, the lining): no shade of it painted on
OPEN = {"strap": ["dome", "plate", "rivets"], "plate_1": ["dome"], "plate_l_1": ["dome"], "backing": ["dome", "plate"]}
# "alone": hidden while no chest is worn; chest.py hides "strap_bare" itself
HIDES = {"alone": ["strap_over"]}
_lines = {}


def steel():
    """Points all over the chest piece's two plates."""
    import chest
    w = chest.trunk(Body())
    g = np.stack(np.meshgrid(lin(110), lin(180)), -1).reshape(-1, 2)
    return np.concatenate([chest.half(w, x).at(g[:, 0], g[:, 1]) for x in (True, False)])


def over_steel(p, o):
    """The strap's line lifted to where it lies on the plates."""
    q = steel()
    lift = np.zeros(len(p))
    for i in range(len(p)):
        d = q - p[i]
        h = d @ o[i]
        near = (np.linalg.norm(d - h[:, None] * o[i], axis=1) < .017) & (np.abs(h) < .05)
        lift[i] = max(h[near].max(initial=-1) + .0062, 0)
    wide = np.array([lift[max(i - 5, 0):i + 6].max() for i in range(len(p))])
    lift = np.convolve(np.pad(wide, 5, mode="edge"), np.ones(11) / 11, "valid")
    return p + o * lift[:, None], o


def way(name):
    if name not in _lines:
        _lines[name] = design.strap_line(pit.torso(pit.SOURCE), CLEAR[name])
        if name == "strap_over":
            _lines[name] = over_steel(*_lines[name])
    return _lines[name]


def line(b):
    return way("strap_bare")


class Twin(k.Part):
    """A part that wears another's place on the sheet: the same faces, moved a whole sheet along."""

    def __init__(self, p, of):
        assert np.array_equal(p.chart, of.chart), p.name
        super().__init__(p.name, p.mat, p.v, p.f, p.uv, np.zeros(0, int), None, p.carry, p.attr, of.group)
        self.of = of

    st = property(lambda self: self.of.st + [1., 0.], lambda self, x: None)


def straps(dense):
    out = {}
    for name in ["strap_bare"] if dense else CLEAR:
        q = marks.buckled(way(name), dense, design.BUCKLE_AT, name=name)
        out[name] = [pit.mirrored(p) for p in pit.ride_the_body(q, way(name), pit.SOURCE)]
        if name == "strap_over":                                                  # on the plates it goes with them
            import chest
            ride, near = chest.plate_ride(Body()), cKDTree(steel())
            for p in out[name]:
                held(p, ride, lambda v: smooth(near.query(v)[0], .035, .012))
    return out["strap_bare"] + [Twin(p, o) for p, o in zip(out.get("strap_over", []), out["strap_bare"])]


def parts(dense, b):
    return [pit.mirrored(p) for p in design.guard(dense)] + straps(dense) + left.guard(dense, b)
