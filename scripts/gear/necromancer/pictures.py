"""Pictures of the Necromancer's set: nightblade/pictures.py with this set's pieces, joints and rough colors.

    python necromancer/pictures.py WORK_ROOT job|tile NAME VIEW[;VIEW...] [the same options] [--male]

--male shows what carry_over.py wrote into WORK_ROOT on his."""
import importlib.util
import json
import os
import sys

import base

_s = importlib.util.spec_from_file_location("night_pictures", os.path.join(base.HERE, "../nightblade/pictures.py"))
night = importlib.util.module_from_spec(_s)
_s.loader.exec_module(night)
#            iron            edging              leather             cloth               dark iron        bone             purple              wool
night.CLAY = [(.11, .11, .115), (.030, .028, .027), (.026, .024, .023), (.022, .021, .021), (.13, .13, .135), (.52, .40, .21), (.085, .042, .100), (.017, .017, .018)]
if __name__ == "__main__":
    male = "--male" in sys.argv
    sys.argv = [x for x in sys.argv if x != "--male"]
    night.main()
    if sys.argv[2] == "job":
        import circlet
        import coat
        path = f"{sys.argv[1]}/{sys.argv[3]}.json"
        job = json.load(open(path))
        job["clay_metal"] = [0, 4]
        for s in job["shots"]:
            for p in [s["piece"], *s["extra"]]:
                p["follow"] = f"{sys.argv[1]}/follow.json"
            if any("/circlet/" in p["mesh"] for p in [s["piece"], *s["extra"]]):
                s["tuck"] = {**s.get("tuck", {}), **circlet.tells("human-male" if male else "human-female")}
            if s.get("hair", "").startswith("Hair_Shag") and any("/coat/" in p["mesh"] for p in [s["piece"], *s["extra"]]):
                s["tuck"] = {**s.get("tuck", {}), **coat.tells()["tuck"]}
            if male:
                s["body"] = "human-male"
        json.dump(job, open(path, "w"))
