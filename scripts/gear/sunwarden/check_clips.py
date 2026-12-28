"""What comes through what over whole clips: nightblade/check_clips.py with this set's layers.

    blender -b --factory-startup -P sunwarden/check_clips.py -- WORK_ROOT [the same options]"""
import importlib.util
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
_s = importlib.util.spec_from_file_location("night_check", os.path.join(HERE, "../nightblade/check_clips.py"))
c = importlib.util.module_from_spec(_s)
_s.loader.exec_module(c)
c.HERE = HERE
sys.path.insert(0, HERE)
import played  # noqa: E402  (on the path since night_check)

c.Kit = played.Kit
c.PIECES = "tunic breeches highboots hauberk girdle splints handwraps cowl pauldrons".split()
# what lies over what, by the start of a part's name; the first that fits counts
c.ORDER = [("cowl:band_front", 6), ("cowl:band", 9), ("cowl:hood", 8), ("cowl:coif", 5), ("pauldrons:arm_strap", 2), ("pauldrons:dome", 9), ("pauldrons:plate_1", 8.5),
           ("pauldrons:", 8), ("girdle:rope", 7), ("girdle:knot", 7), ("girdle:", 6), ("hauberk:collar", 5), ("hauberk:tabard", 4), ("hauberk:", 3),
           ("splints:cuff", 3), ("splints:wrap", 4), ("splints:strap", 5), ("splints:", 6), ("handwraps:", 2), ("breeches:trousers", 1), ("breeches:knee_strap", 2), ("breeches:", 3),
           ("highboots:foot", 1.5), ("highboots:", 2), ("tunic:", 1)]
c.HIDES = {"tunic": ["Body_Chest", "Body_Abdomen", "Body_Shoulders", "Body_UpperArms"], "breeches": ["Trunks", "Body_Knees", "Body_Calves"],
           "highboots": ["Body_Feet", "Body_Shins"], "splints": ["Body_Forearms"], "cowl": ["Body_Neck"]}
c.UNDER = [("hauberk", ("tunic", 1)), ("cowl", ("tunic", 2)), ("hauberk", ("breeches", 1)), ("pauldrons", ("tunic", 3)), ("pauldrons", ("hauberk", 1))]
if __name__ == "__main__":
    c.main()
