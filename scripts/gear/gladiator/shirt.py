"""The red shirt under the armor: high collar, sleeves down into the bracers."""
from common import *


def parts(dense, b):
    down = b.rest["hand_l"] - b.rest["lowerarm_l"]
    def keep(p):
        x = np.abs(p[:, 0]) * [1]
        f = (np.c_[np.abs(p[:, 0]), p[:, 1:]] - b.rest["lowerarm_l"]) @ down / (down @ down)
        return (p[:, 2] < 1.575) & (p[:, 2] > 1.03) & ((f < .55) | (x < .2))
    off = lambda p: .0050 + .0035 * smooth(np.abs(p[:, 0]), .24, .30) - .0025 * smooth(p[:, 2], 1.26, 1.19)
    s = Shell(b, ["Body_Neck", "Body_Chest", "Body_Abdomen", "Body_Shoulders", "Body_UpperArms", "Body_Forearms", "Trunks"], keep, off, ease=2)
    return [s.part("shirt", k.OXBLOOD)]
