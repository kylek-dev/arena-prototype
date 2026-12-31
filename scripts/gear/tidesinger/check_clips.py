"""What comes through what over whole clips: nightblade/check_clips.py with this set's layers.

    blender -b --factory-startup -P tidesinger/check_clips.py -- WORK_ROOT [the same options]"""
import importlib.util
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
_s = importlib.util.spec_from_file_location("night_check", os.path.join(HERE, "../nightblade/check_clips.py"))
c = importlib.util.module_from_spec(_s)
_s.loader.exec_module(c)
c.HERE = HERE
sys.path.insert(0, HERE)

c.PIECES = "seacoat seatrousers seaboots mailcoat seabelt armguards seagloves circlet shellguards".split()
# what lies over what, by the start of a part's name; the first that fits counts
c.ORDER = [("shellguards:arm_strap", 2), ("shellguards:dome", 9), ("shellguards:plate_1", 8.5), ("shellguards:", 8), ("seabelt:tail", 7), ("seabelt:", 6),
           ("mailcoat:clasp", 5), ("mailcoat:mail", 3), ("mailcoat:", 4), ("seacoat:pennant", 2.5), ("seacoat:skirt", 2), ("seacoat:", 1),
           ("armguards:cuff", 3), ("armguards:", 4), ("seagloves:", 2), ("seatrousers:trousers", 1), ("seatrousers:knee_strap", 2), ("seatrousers:", 3),
           ("seaboots:foot", 1.5), ("seaboots:", 2), ("circlet:", 9)]
c.HIDES = {"seacoat": ["Body_Chest", "Body_Abdomen", "Body_Shoulders", "Body_UpperArms"], "seatrousers": ["Trunks", "Body_Knees", "Body_Calves"],
           "seaboots": ["Body_Feet", "Body_Shins"], "armguards": ["Body_Forearms"], "seagloves": ["Body_Hands"]}
c.UNDER = []
if __name__ == "__main__":
    c.main()
