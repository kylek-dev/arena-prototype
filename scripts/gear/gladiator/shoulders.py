"""The two shoulder guards, one item: the Pitwarden on her right, its smaller twin on her left (pitwarden/).

The strap over the chest comes twice, laid close over the body or the shirt ("strap_bare...") and over the chest plate
("strap_over..."); one of them is shown. Both use one place on the sheet: the second one's texture coordinates lie a
whole sheet further along, so nothing is baked twice, neither shades the other, and the sampler must repeat."""
import importlib.util

from common import *

PIT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "pitwarden")
sys.path.insert(1, PIT)
import design
import left

_spec = importlib.util.spec_from_file_location("pitwarden_build", os.path.join(PIT, "build.py"))   # not gladiator/build.py
pit = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(pit)

CLEAR = {"strap_bare": .0135, "strap_over": .028}
# "alone": hidden while no chest is worn; chest.py hides "strap_bare" itself
HIDES = {"alone": ["strap_over"]}
_lines = {}


def way(name):
    if name not in _lines:
        _lines[name] = design.strap_line(pit.torso(pit.SOURCE), CLEAR[name])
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
    return out["strap_bare"] + [Twin(p, o) for p, o in zip(out.get("strap_over", []), out["strap_bare"])]


def parts(dense, b):
    return [pit.mirrored(p) for p in design.guard(dense)] + straps(dense) + left.guard(dense, b)
