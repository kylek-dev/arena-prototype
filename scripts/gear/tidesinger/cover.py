"""Marks the coat that lies well inside the mail's edges, so it is not drawn and cannot come through (`under` 2, the number the
mail's HIDES names). Run it after make_set.py; ship.py writes what it marks as "unless:chest".

    python tidesinger/cover.py WORK_ROOT        (numpy, scipy)

Nothing is left out under the shoulder guards, unlike in the other sets: nightblade/cover.py also took the sleeve's top there,
which stands out beside a guard when the arm is raised and looks to it like cloth come through."""
import sys

import numpy as np
from scipy.spatial import cKDTree

INSIDE, NEAR = .030, .022                                        # from the mail's nearest edge; from the mail itself


def main(root):
    coat, mail = (dict(np.load(f"{root}/{p}/low.npz")) for p in ("seacoat", "mailcoat"))
    names = [str(n) for n in mail["names"]]
    pick = lambda *starts: cKDTree(mail["v"][np.isin(mail["part"], [i for i, n in enumerate(names) if n.startswith(starts)])])
    far = lambda p, tree: tree.query(p)[0]
    mid = coat["v"][coat["f"]].mean(1)
    cloth = coat["part"][coat["f"][:, 0]] == [str(n) for n in coat["names"]].index("coat")
    coat["under"] = np.where(cloth & (far(mid, pick("armhole", "neckline", "hem_edge")) > INSIDE) & (far(mid, pick("mail")) < NEAR), 2, 0)
    mail["under"] = np.zeros_like(mail["under"])
    for n, d in (("seacoat", coat), ("mailcoat", mail)):
        np.savez(f"{root}/{n}/low.npz", **d)
    print("coat left out under the mail:", int((coat["under"] == 2).sum()), "of", int(cloth.sum()), "faces")


if __name__ == "__main__":
    main(sys.argv[1])
