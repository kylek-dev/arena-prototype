"""Pictures of the Sunwarden's set: nightblade/pictures.py with this set's pieces, joints and rough colors.

    python sunwarden/pictures.py WORK_ROOT job|tile NAME VIEW[;VIEW...] [the same options] [--hammer] [--male]

--hammer hangs the Sunface Hammer on her back as this set holds it (hammer.py writes it first).
--male shows what carry_over.py wrote into WORK_ROOT on his."""
import importlib.util
import json
import os
import sys

import base


_s = importlib.util.spec_from_file_location("night_pictures", os.path.join(base.HERE, "../nightblade/pictures.py"))
night = importlib.util.module_from_spec(_s)
_s.loader.exec_module(night)
night.HERE = base.HERE
#            steel              rim                cloth              leather            iron               rope               tabard             mail
night.CLAY = [(.16, .16, .165), (.20, .20, .205), (.115, .125, .130), (.075, .046, .030), (.10, .10, .10), (.22, .17, .105), (.36, .085, .030), (.050, .050, .052)]
if __name__ == "__main__":
    hammer, male = "--hammer" in sys.argv, "--male" in sys.argv
    sys.argv = [x for x in sys.argv if x not in ("--hammer", "--male")]
    night.main()
    path = f"{sys.argv[1]}/{sys.argv[3]}.json"
    if sys.argv[2] == "job":                                          # thin hair goes under the brow band, the collar holds one cut
        import brow
        job = json.load(open(path))
        for s in job["shots"]:
            if s.get("tuck") and not s.get("hair", "").startswith(s["tuck"]["what"].rstrip("*")):
                del s["tuck"]
            if any("/brow/" in p["mesh"] for p in [s["piece"], *s["extra"]]):
                s["tuck"] = {**s.get("tuck", {}), **brow.tells("human-male" if male else "human-female")}
        json.dump(job, open(path, "w"))
    if male and sys.argv[2] == "job":
        job = json.load(open(path))
        for s in job["shots"]:
            s["body"] = "human-male"
            for p in [s["piece"], *s["extra"]]:
                if "follow" in p:
                    p["follow"] = f"{sys.argv[1]}/follow.json"
        json.dump(job, open(path, "w"))
    if hammer and sys.argv[2] == "job":
        job = json.load(open(path))
        for s in job["shots"]:
            s["view"]["from"][2] += .13                              # its haft stands over her head
            s["view"]["at"][2] += .13
            s["view"]["lens"] *= .88
            s["extra"].append(dict(mesh=f"{sys.argv[1]}/hammer_back/over.npz", maps=f"{sys.argv[1]}/hammer_back/maps"))
        json.dump(job, open(path, "w"))
