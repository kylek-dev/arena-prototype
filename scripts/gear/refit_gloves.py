"""Takes a set's finished gloves along when the hands of the body they were made on change shape (`finished_kit/fingers.py`).

    python refit_gloves.py SET MODULE WORK_ROOT KITS_BEFORE        (numpy, scipy), e.g. gladiator gloves WORK_ROOT DIR

KITS_BEFORE holds `<kit>/<kit>.glb` as it was when the gloves were made. Every point keeps its place on the skin it was
made from (`under` in the piece's own script) and its height over it; charts, painted maps, weights and faces stay.
Rewrites WORK_ROOT/MODULE/{low.npz,normals.npy}, with the skin points now (`skin`) for carry_over.py; then run ship.py
with --no-textures. A second run is refused. Gloves built anew from the changed body do not need this."""
import importlib
import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))


def main():
    of, module, root, before = sys.argv[1:]
    sys.path[:0] = [os.path.join(HERE, of), HERE]
    import kitpose
    from on_hands import moved_with
    now, kitpose.KITS = kitpose.KITS, os.path.abspath(before)
    piece = importlib.import_module(module)                       # some scripts read the body while they are loaded
    from bodywrap import Body
    old = Body()
    made = np.concatenate([p.v for p in piece.parts(False, old)])
    under = piece.under(old)
    kitpose.KITS = now
    new = Body()
    work = os.path.join(root, module)
    low = dict(np.load(os.path.join(work, "low.npz")))
    if "skin" in low:
        raise SystemExit(f"{work} is refitted already")
    v = low["v"]
    assert v.shape == made.shape and np.abs(v - made).max() < 1e-5, "the finished piece is not what its script makes of that body"
    q, skin = moved_with(v, under, old, new)
    sys.path.append(os.path.join(HERE, "pitwarden"))
    from carry import normals
    n0 = np.load(os.path.join(work, "normals.npy"))
    n = n0 + normals(q, low["f"]) - normals(v, low["f"])
    n /= np.linalg.norm(n, axis=1)[:, None]
    n = np.where((np.abs(normals(q, low["f"]) - normals(v, low["f"])) < 1e-7).all(1)[:, None], n0, n)
    np.savez(os.path.join(work, "low.npz"), **{**low, "v": q, "skin": skin})
    np.save(os.path.join(work, "normals.npy"), n.astype(np.float32))
    d = np.linalg.norm(q - v, axis=1) * 1000
    print(of, module, json.dumps(dict(points=len(v), moved=int((d > .01).sum()), most_mm=round(float(d.max()), 1))))


if __name__ == "__main__":
    main()
