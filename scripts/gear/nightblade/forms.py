"""The shapes the set's parts are drawn on: her trunk, her hips as leather hangs from them, a leg, the boot's last."""
from functools import lru_cache

from leather import *
import belt as _belt
import boots as _boots

TOP = 1.60                                       # the trunk's heights count down from here
HIPS = _belt.TOP
JACKET = .0085                                   # the jacket's face off her outline


@lru_cache(None)
def body():
    return Body()


@lru_cache(None)
def trunk():
    """Her trunk's outline, from below the hips to the collarbones."""
    c = body().cloud(["Body_Chest", "Body_Abdomen", "Trunks"], lambda p: np.abs(p[:, 0]) < .185)
    return Round(Wrap(c, [[0, .055, TOP], [0, .055, .84]], hull=True, soft=(.010, .10)), .14, TOP)


@lru_cache(None)
def hips():
    return Round(_belt.wraps(body())[0], .16, HIPS), Round(_belt.wraps(body())[1], .19, HIPS)


@lru_cache(None)
def leg():
    """Her left leg from the crotch to the calf."""
    c = body().cloud(["Trunks", "Body_Knees", "Body_Calves"], lambda p: (p[:, 0] > .012) & (p[:, 2] < .92))
    m = [[.112, .045, .90], [.112, .045, .80], [.114, .036, .68], [.115, .024, .56], [.128, .036, .44], [.112, .045, .36]]
    return Round(Wrap(c, m, hull=True, soft=(.010, .09)), .085, .90)


@lru_cache(None)
def last():
    """The boot's last (gladiator/boots.py); u in metres round, 0 behind, growing towards her left; v = height."""
    toe = _boots.TOE                             # a softer, fuller toe than the Gladiator's
    _boots.TOE = np.array([(0, -.160, 1), (.012, -.164, 1), (.026, -.166, .99), (.038, -.163, .98), (.050, -.151, .95), (.061, -.130, .90), (.073, -.101, .83),
                           (.086, -.070, .75), (.101, -.038, .66), (.118, -.012, .57), (.132, .004, .5), (.150, .012, .45), (.17, .02, .4)])
    try:
        w = _boots.Last(body())
    finally:
        _boots.TOE = toe
    # evened over the instep and ankle: this boot has no hem there to hide a hollow, and the foot inside is not drawn
    from scipy.ndimage import gaussian_filter, spline_filter
    z = w.Z
    x = (smooth(z, .022, .05) * smooth(z, .20, .15))[:, None, None]
    G = w.G.copy()
    G[..., :2] = gaussian_filter(G[:, :-1, :2], (7, 11, 0), mode=("nearest", "wrap", "nearest"))[:, np.r_[0:w.nu, 0]] * x + G[..., :2] * (1 - x)
    f = smooth(-G[..., 1], .02, .11) * smooth(z, .15, .08)[:, None]                  # a slimmer toe
    m = .15
    G[..., 0] = m + .002 * f + (G[..., 0] - m) * (1 - .10 * f)
    c = G[:, :-1, :2].mean(1, keepdims=True)
    G[..., :2] = c + (G[..., :2] - c) * (1 + .045 * x)
    g = np.concatenate([G[:, -1 - w.pad:-1], G, G[:, 1:1 + w.pad]], 1)
    n = np.cross(np.gradient(g, axis=1), np.gradient(g, axis=0))
    n /= np.linalg.norm(n, axis=-1)[..., None]
    n *= -np.sign(n[len(z) // 2, w.pad + w.nu // 2, 1])
    w.S = [spline_filter(g[..., i], 3) for i in range(3)] + [spline_filter(n[..., i], 3) for i in range(3)]
    s = Surf(lambda u, v, off: w.at(v, u / .36, off))
    s.last = w
    return s
