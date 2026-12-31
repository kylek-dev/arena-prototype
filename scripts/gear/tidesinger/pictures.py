"""Pictures of the Tidesinger's set: nightblade/pictures.py with this set's pieces, joints and rough colors.

    python tidesinger/pictures.py WORK_ROOT job|tile NAME VIEW[;VIEW...] [the same options] [--staff] [--male]

--staff hangs the bell staff on her back (staff.py writes it first). --male: WORK_ROOT is carry_over.py's OUT_ROOT."""
import importlib.util
import json
import os
import sys

import tide

_s = importlib.util.spec_from_file_location("night_pictures", os.path.join(tide.HERE, "../nightblade/pictures.py"))
night = importlib.util.module_from_spec(_s)
_s.loader.exec_module(night)
night.HERE = tide.HERE
#            bronze            bright rim         navy                brown edging       fittings          near-black         sea-dark wool       mail
night.CLAY = [(.190, .105, .052), (.42, .26, .13), (.009, .014, .046), (.070, .046, .032), (.42, .26, .12), (.024, .021, .018), (.011, .026, .026), (.085, .066, .038)]
night.METAL = [0, 1, 4, 7]
plain = night.view


def view(v, posed):
    """Also game (behind and above her, about as the game's camera stands) and run-WAY (room for a whole running step)."""
    if v == "game":
        return {"from": [.9, 4.3, 3.0], "at": [0, 0, 1.0], "lens": 48}
    if v.startswith("run-"):
        x = plain(v[4:], True)
        return x | {"from": [*x["from"][:2], x["from"][2] + .08], "at": [0, 0, .88], "lens": 180}
    return plain(v, posed)


night.view = view
PITCH, ROW, RING, WIRE = .0096, .0065, .0046, .0012              # finer than the Sunwarden's (sunwarden/rings.py)


def rings(path, px=96):
    """The rough pictures' mail: one repeat of the rings as a height picture, 8 rings by 6 rows."""
    import numpy as np
    from PIL import Image
    w, h = 8, 6
    x, y = np.meshgrid((np.arange(w * px) + .5) / px * PITCH, (np.arange(int(h * px * ROW / PITCH)) + .5) / int(h * px * ROW / PITCH) * h * ROW)
    z = np.full(x.shape, -1.)
    for r in range(-2, h + 2):
        for i in range(-2, w + 2):
            dx, dy = x - (i + .5 * (r % 2)) * PITCH, y - (r + .5) * ROW
            d = np.abs(np.hypot(dx, dy) - RING)
            z = np.maximum(z, np.where(d < WIRE, np.sqrt(np.clip(1 - (d / WIRE) ** 2, 0, 1)) + .22 * np.where(r % 2, 1, -1) * dy / RING, -1.))
    Image.fromarray((np.clip((z[::-1] + .3) / 1.5, 0, 1) * 255).astype(np.uint8)).save(path)
    return dict(image=path, size=[w * PITCH, h * ROW])


if __name__ == "__main__":
    staff, male = "--staff" in sys.argv, "--male" in sys.argv
    sys.argv = [x for x in sys.argv if x not in ("--staff", "--male")]
    night.main()
    path = f"{sys.argv[1]}/{sys.argv[3]}.json"
    if sys.argv[2] == "job":
        import circlet
        job = json.load(open(path))
        job["clay_metal"] = night.METAL
        job["clay_hollows"] = {"0": [.035, .110, .088]}
        job["clay_tiles"] = {"7": rings(f"{sys.argv[1]}/rings.png")}
        for s in job["shots"]:
            if any("/circlet/" in p["mesh"] for p in [s["piece"], *s["extra"]]):
                s["tuck"] = circlet.tells("human-male" if male else "human-female")
            if male:
                s["body"] = "human-male"
                for p in [s["piece"], *s["extra"]]:
                    if "follow" in p:
                        p["follow"] = f"{sys.argv[1]}/follow.json"
            if staff:
                s["extra"].append(dict(mesh=f"{sys.argv[1]}/staff_back/low.npz", maps=f"{sys.argv[1]}/staff_back/maps"))
        json.dump(job, open(path, "w"))
