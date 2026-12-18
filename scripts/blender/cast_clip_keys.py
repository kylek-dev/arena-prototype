"""The performances of scripts/blender/cast_clips.py: what each control does, and when.

A key is (milliseconds, value) or (milliseconds, value, ease to the next key); 'idle' is the value at the
first frame of Idle. Positions are metres right, up and forward of the caster's feet; hips and feet are
offsets from Idle. Turns are degrees (to the right, forward, leaning right). `point` is where the fingers
point and `palm` where the palm faces; `elbow` is the way the elbow points. `fingers` are (knuckles, outer
joints, thumb): 0 straight, 1 Idle's loose fist, 1.25 clenched. `step` is (foot turned out to the right,
heel lift) in degrees; `tremor` is (shiver in mm, breath).

A charge plays its gathering once, then loops `hold` for as long as the cast lasts; what follows the hold is
a tail the game never shows. A release starts in that hold and strikes by `strike`. The game's copy of these
times is `SPELL_CLIPS` in crates/arena-client/src/spell_clips.rs; a test there compares them.
"""

# Every kit is drawn at this one scale (scripts/character_kits.py SCALE).
SCALE = 1.9 / (1.7791516 + 0.0039672535)

# ---- Rift Bolt: a fire cupped low at the right side, then flung from hip and shoulder ----

THROW = {                                                  # the coil the charge holds and the throw leaves
    'hips': (0.055, -0.065, -0.055), 'hips_turn': (14, 0, 3), 'chest_turn': (16, 7, 5),
    'head_turn': (-3, 7, 4),
    'hand_r': (0.46, 1.06, 0.05), 'point_r': (0.42, 0.14, 0.90), 'palm_r': (-0.50, 0.86, 0.1),
    'elbow_r': (0.15, -0.80, -0.60), 'fingers_r': (0.25, 0.42, 0.35), 'shoulder_r': (-8, -2),
    'hand_l': (-0.33, 1.02, 0.20), 'point_l': (0.25, -0.15, 0.95), 'palm_l': (0.70, -0.70, 0.0),
    'elbow_l': (-0.70, -0.45, -0.55), 'fingers_l': (0.45, 0.55, 0.5), 'shoulder_l': (8, 0),
}
T = THROW
throw_charge = {
    'fps': 30, 'length': 2000, 'hold': (600, 1800),
    'shots': (0, 130, 260, 380, 500, 600, 900, 1200, 1500, 1800),
    'keys': {
        'hips': [(0, 'idle'), (260, (0.03, -0.085, -0.02)), (560, T['hips'])],
        'hips_turn': [(0, 'idle'), (280, (9, 2, 2)), (560, T['hips_turn'])],
        'chest_turn': [(0, 'idle'), (330, (17, 13, 9)), (600, T['chest_turn'])],
        'head_turn': [(0, 'idle'), (260, (12, 16, 6)), (600, T['head_turn'])],
        'shoulder_r': [(0, 'idle'), (300, (-10, -5)), (600, T['shoulder_r'])],
        'hand_r': [(0, 'idle'), (170, (0.39, 0.90, -0.17)), (330, (0.50, 0.93, -0.02)), (600, T['hand_r'])],
        'elbow_r': [(0, 'idle'), (330, (0.45, -0.4, -0.8)), (600, T['elbow_r'])],
        'point_r': [(0, 'idle'), (200, (0.35, -0.65, 0.55)), (380, (0.55, -0.1, 0.8)), (560, T['point_r'])],
        'palm_r': [(0, 'idle'), (200, (-0.55, 0.35, 0.65)), (380, (-0.55, 0.75, 0.35)), (560, T['palm_r'])],
        'fingers_r': [(0, 'idle'), (220, (0.1, 0.15, 0.1)), (420, (0.05, 0.25, 0.1)), (600, T['fingers_r'])],
        'hand_l': [(0, 'idle'), (340, (-0.36, 0.96, 0.15)), (600, T['hand_l'])],
        'elbow_l': [(0, 'idle'), (600, T['elbow_l'])],
        'point_l': [(0, 'idle'), (560, T['point_l'])],
        'palm_l': [(0, 'idle'), (560, T['palm_l'])],
        'fingers_l': [(0, 'idle'), (560, T['fingers_l'])],
        'shoulder_l': [(0, 'idle'), (560, T['shoulder_l'])],
        'tremor': [(0, (0, 0)), (420, (0, 0)), (600, (2.2, 1))],
        'step_r': [(0, 'idle')],
    },
}
throw_release = {
    'fps': 60, 'length': 700, 'strike': 67,
    'shots': (0, 17, 33, 50, 67, 117, 200, 300, 400, 500, 600, 700),
    'keys': {
        # the hip leads, the shoulder follows, the hand cracks last
        'hips': [(0, T['hips'], 'whip'), (70, (-0.02, -0.075, 0.10)), (150, (-0.035, -0.07, 0.125)),
                 (330, (-0.015, -0.05, 0.07)), (700, 'idle')],
        'hips_turn': [(0, T['hips_turn'], 'whip'), (60, (-20, 4, -2)), (150, (-24, 5, -3)),
                      (340, (-12, 3, -1)), (680, 'idle')],
        'chest_turn': [(0, T['chest_turn'], 'whip'), (67, (-20, 12, -5)), (150, (-25, 14, -6)),
                       (360, (-12, 10, -2)), (700, 'idle')],
        'head_turn': [(0, T['head_turn']), (80, (0, 5, 0)), (300, (0, 6, 0)), (680, 'idle')],
        'shoulder_r': [(0, T['shoulder_r'], 'whip'), (67, (16, 5)), (170, (14, 4)), (400, (3, 0)), (680, 'idle')],
        'hand_r': [(0, T['hand_r']), (33, (0.43, 1.24, 0.28)), (67, (0.21, 1.40, 0.74)), (120, (0.15, 1.39, 0.78)),
                   (210, (0.17, 1.34, 0.72)), (380, (0.33, 1.09, 0.38)), (540, (0.37, 0.96, 0.0)), (700, 'idle')],
        'elbow_r': [(0, T['elbow_r']), (40, (0.85, 0.1, -0.5)), (67, (0.75, -0.65, 0.1)), (220, (0.7, -0.7, 0)),
                    (440, (0.5, -0.5, -0.7)), (700, 'idle')],
        'point_r': [(0, T['point_r']), (33, (0.35, 0.75, 0.5)), (67, (-0.05, 0.22, 0.97)), (130, (-0.08, -0.10, 0.99)),
                    (260, (0.0, -0.35, 0.93)), (420, (0.2, -0.75, 0.6)), (700, 'idle')],
        'palm_r': [(0, T['palm_r']), (33, (-0.25, 0.10, 0.95)), (67, (-0.10, -0.95, 0.25)), (130, (-0.12, -0.99, -0.1)),
                   (300, (-0.35, -0.85, -0.3)), (460, (-0.8, -0.3, -0.2)), (700, 'idle')],
        'fingers_r': [(0, T['fingers_r']), (33, (0.35, 0.5, 0.4)), (67, (-0.12, 0.05, 0.0)), (200, (0.05, 0.12, 0.1)),
                      (420, (0.5, 0.5, 0.5)), (680, 'idle')],
        # the left arm rips back against the throw
        'hand_l': [(0, T['hand_l']), (80, (-0.46, 1.02, -0.02)), (160, (-0.48, 1.00, -0.10)),
                   (380, (-0.42, 0.95, -0.02)), (700, 'idle')],
        'elbow_l': [(0, T['elbow_l']), (80, (-0.6, -0.1, -0.8)), (400, (-0.6, -0.3, -0.7)), (700, 'idle')],
        'point_l': [(0, T['point_l']), (90, (-0.35, -0.45, 0.8)), (400, (-0.2, -0.6, 0.75)), (700, 'idle')],
        'palm_l': [(0, T['palm_l']), (90, (0.75, -0.6, 0.0)), (400, (0.85, -0.4, 0.0)), (700, 'idle')],
        'fingers_l': [(0, T['fingers_l']), (90, (0.7, 0.8, 0.7)), (500, 'idle')],
        'shoulder_l': [(0, T['shoulder_l']), (90, (-12, 0)), (450, (-3, 0)), (700, 'idle')],
        # the back heel comes up with the drive and settles
        'step_r': [(0, (0, 0)), (70, (0, 22)), (150, (0, 30)), (330, (0, 16)), (520, (0, 0))],
        'knee_r': [(0, (0,)), (110, (-14,)), (520, (0,))],
    },
}

# ---- Sundering Lance: pry a rip open at chest height, sink, then drive it through with both arms ----

HEAVY_FEET = {'foot_r': (0.09, 0, -0.13), 'foot_l': (-0.13, 0, 0.07)}
HEAVY = {
    'hips': (0.055, -0.185, -0.125), 'hips_turn': (10, 1, 2), 'chest_turn': (5, 1, 3), 'head_turn': (0, 12, 3),
    'hand_r': (0.43, 1.19, 0.15), 'hand_l': (-0.35, 1.04, 0.26),
    'point_r': (-0.30, 0.35, 0.88), 'point_l': (0.35, 0.10, 0.93),
    'palm_r': (-0.80, -0.55, 0.05), 'palm_l': (0.80, -0.55, 0.0),
    'elbow_r': (0.70, -0.45, -0.60), 'elbow_l': (-0.75, -0.40, -0.55),
    'fingers_r': (0.35, 0.95, 0.5), 'fingers_l': (0.35, 0.95, 0.5),
    'shoulder_r': (-12, 9), 'shoulder_l': (-12, 9),
}
H = HEAVY


def both(channel, keys, pose=None):
    """The same keys for both sides, the right hand's written down; 'hold' is `pose`'s own value a side."""
    def value(v, side):
        if v == 'hold':
            return pose[f'{channel}_{side}']
        mirrored = side == 'l' and not isinstance(v, str) and channel not in ('fingers', 'shoulder')
        return (-v[0], *v[1:]) if mirrored else v
    return {f'{channel}_{side}': [(k[0], value(k[1], side), *k[2:]) for k in keys] for side in 'rl'}


heavy_charge = {
    'fps': 30, 'length': 2800, 'hold': (1000, 2600),
    'shots': (0, 130, 260, 400, 500, 650, 800, 1000, 1400, 1800, 2200, 2600),
    'keys': {
        # the right foot steps back, the left out: a brace, each foot lifted and set down
        'foot_r': [(0, 'idle'), (30, 'idle'), (110, (0.04, 0.055, -0.06)), (185, (0.09, 0.022, -0.13)), (230, HEAVY_FEET['foot_r'])],
        'foot_l': [(0, 'idle'), (220, 'idle'), (300, (-0.06, 0.05, 0.035)), (375, (-0.13, 0.02, 0.07)), (420, HEAVY_FEET['foot_l'])],
        'step_r': [(0, (0, 0)), (60, (0, 12)), (230, (4, 0))],
        'step_l': [(0, (0, 0)), (250, (0, 10)), (420, (-10, 0))],
        'hips': [(0, 'idle'), (120, (-0.04, -0.03, 0.0)), (300, (0.05, -0.08, -0.05)), (460, (0.02, -0.11, 0.0)),
                 (1000, H['hips'])],
        'hips_turn': [(0, 'idle'), (420, (2, 8, 0)), (1000, H['hips_turn'])],
        # curled over the seam as the fingers find it, then the chest opens as it gives
        'chest_turn': [(0, 'idle'), (420, (0, 20, 0)), (560, (0, 18, 0)), (1000, H['chest_turn'])],
        'head_turn': [(0, 'idle'), (420, (0, 16, 0)), (1000, H['head_turn'])],
        **both('shoulder', [(0, 'idle'), (420, (16, 4)), (560, (14, 8)), (1000, 'hold')], H),
        **both('hand', [(0, 'idle'), (190, (0.32, 1.02, 0.20)), (400, (0.115, 1.17, 0.36)), (520, (0.11, 1.18, 0.36)),
                        (700, (0.20, 1.17, 0.32)), (1000, 'hold')], H),
        **both('elbow', [(0, 'idle'), (200, (0.8, -0.4, -0.5)), (420, (0.85, -0.45, -0.3)), (1000, 'hold')], H),
        **both('point', [(0, 'idle'), (200, (0.0, 0.05, 1.0)), (400, (-0.10, 0.30, 0.95)), (1000, 'hold')], H),
        **both('palm', [(0, 'idle'), (200, (-0.75, -0.65, 0.0)), (400, (-0.75, -0.65, 0.1)), (1000, 'hold')], H),
        **both('fingers', [(0, 'idle'), (220, (0.0, 0.2, 0.2)), (400, (0.1, 0.45, 0.2)), (520, (0.35, 0.95, 0.5)),
                           (1000, 'hold')], H),
        'tremor': [(0, (0, 0)), (520, (0, 0)), (760, (5.0, 0)), (1000, (5.5, 1))],
    },
}
heavy_release = {
    'fps': 60, 'length': 1150, 'strike': 67,
    'shots': (0, 17, 33, 50, 67, 117, 183, 283, 400, 550, 700, 850, 1000, 1150),
    'keys': {
        'hips': [(0, H['hips'], 'whip'), (75, (-0.01, -0.17, 0.13)), (140, (-0.02, -0.20, 0.19)),
                 (270, (0.0, -0.13, 0.08)), (420, (0.0, -0.13, 0.06)), (700, (0.02, -0.08, 0.0)), (950, (0.0, -0.035, 0.01)),
                 (1150, 'idle')],
        'hips_turn': [(0, H['hips_turn'], 'whip'), (75, (-3, 9, 0)), (150, (-3, 11, 0)), (280, (0, 0, 0)), (440, (0, 3, 0)),
                      (1100, 'idle')],
        'chest_turn': [(0, H['chest_turn'], 'whip'), (75, (0, 17, 0)), (140, (0, 21, 0)), (270, (2, -5, 0)),
                       (430, (0, 7, 0)), (700, (0, 11, 0)), (1150, 'idle')],
        'head_turn': [(0, H['head_turn']), (90, (0, 4, 0)), (260, (0, -4, 0)), (430, (0, 5, 0)), (700, (0, 9, 0)), (1150, 'idle')],
        **both('shoulder', [(0, 'hold', 'whip'), (70, (20, 5)), (150, (20, 4)), (280, (2, 10)), (450, (4, 3)),
                            (900, 'idle')], H),
        # both palms driven through the rip; the kick throws them up and apart
        **both('hand', [(0, 'hold'), (33, (0.28, 1.24, 0.46)), (67, (0.15, 1.26, 0.80)), (130, (0.135, 1.25, 0.86)),
                        (260, (0.33, 1.33, 0.44)), (400, (0.31, 1.22, 0.42)), (620, (0.35, 1.04, 0.28)),
                        (880, (0.36, 0.94, 0.05)), (1150, 'idle')], H),
        **both('elbow', [(0, 'hold'), (67, (0.8, -0.6, 0.0)), (270, (0.85, -0.4, -0.3)), (600, (0.7, -0.5, -0.5)),
                         (1150, 'idle')], H),
        **both('point', [(0, 'hold'), (33, (-0.1, 0.5, 0.86)), (67, (-0.12, 0.72, 0.68)), (140, (-0.12, 0.66, 0.74)),
                         (270, (0.05, 0.75, 0.65)), (430, (0.05, 0.30, 0.95)), (680, (0.05, -0.35, 0.93)), (1150, 'idle')], H),
        **both('palm', [(0, 'hold'), (33, (-0.35, -0.75, 0.5)), (67, (-0.08, -0.66, 0.75)), (140, (-0.08, -0.72, 0.69)),
                        (270, (-0.25, -0.45, 0.85)), (430, (-0.3, -0.9, 0.3)), (680, (-0.5, -0.85, -0.2)), (1150, 'idle')], H),
        **both('fingers', [(0, 'hold'), (50, (0.0, 0.3, 0.2)), (80, (-0.15, 0.15, 0.0)), (280, (-0.1, 0.35, 0.05)),
                           (500, (0.3, 0.5, 0.4)), (1000, 'idle')], H),
        # the front foot stamps forward under the lunge; both walk back to Idle's stance
        'foot_l': [(0, HEAVY_FEET['foot_l']), (45, (-0.115, 0.045, 0.15)), (83, (-0.10, 0.02, 0.23)), (100, (-0.10, 0, 0.23)), (480, (-0.10, 0, 0.23)),
                   (590, (-0.05, 0.05, 0.11)), (675, (0, 0.018, 0)), (720, 'idle')],
        'step_l': [(0, (-10, 0)), (100, (-5, 0)), (480, (-5, 0)), (560, (-3, 12)), (720, (0, 0))],
        'foot_r': [(0, HEAVY_FEET['foot_r']), (740, HEAVY_FEET['foot_r']), (840, (0.045, 0.05, -0.07)), (925, (0, 0.018, 0)), (970, 'idle')],
        'step_r': [(0, (4, 0)), (80, (4, 26)), (150, (4, 33)), (290, (4, 8)), (420, (4, 6)), (700, (4, 8)),
                   (800, (2, 14)), (970, (0, 0))],
    },
}

# ---- Fold Shut: space held between hooked hands, then crushed ----

CRUSH = {
    'hips': (0.0, -0.05, -0.035), 'hips_turn': (3, 1, 0), 'chest_turn': (3, 4, 0), 'head_turn': (0, 13, 0),
    'hand_r': (0.40, 1.28, 0.27), 'hand_l': (-0.40, 1.25, 0.30),
    'point_r': (-0.18, 0.72, 0.67), 'point_l': (0.18, 0.72, 0.67),
    'palm_r': (-0.93, -0.10, 0.10), 'palm_l': (0.93, -0.10, 0.10),
    'elbow_r': (0.70, -0.70, -0.15), 'elbow_l': (-0.70, -0.70, -0.15),
    'fingers_r': (-0.05, 0.52, 0.10), 'fingers_l': (-0.05, 0.52, 0.10),
    'shoulder_r': (-2, 5), 'shoulder_l': (-2, 5),
}
C = CRUSH
crush_charge = {
    'fps': 30, 'length': 1850, 'hold': (450, 1650),
    'shots': (0, 100, 200, 300, 400, 450, 750, 1050, 1350, 1650),
    'keys': {
        'hips': [(0, 'idle'), (180, (0.0, -0.065, 0.0)), (450, C['hips'])],
        'hips_turn': [(0, 'idle'), (450, C['hips_turn'])],
        'chest_turn': [(0, 'idle'), (160, (2, 10, 0)), (450, C['chest_turn'])],
        'head_turn': [(0, 'idle'), (160, (0, 12, 0)), (450, C['head_turn'])],
        **both('shoulder', [(0, 'idle'), (180, (4, 0)), (450, 'hold')], C),
        **both('hand', [(0, 'idle'), (150, (0.36, 0.98, 0.16)), (300, (0.45, 1.20, 0.27)), (450, 'hold')], C),
        **both('elbow', [(0, 'idle'), (200, (0.9, -0.3, -0.4)), (450, 'hold')], C),
        **both('point', [(0, 'idle'), (170, (0.15, -0.1, 0.95)), (320, (0.05, 0.55, 0.83)), (450, 'hold')], C),
        **both('palm', [(0, 'idle'), (170, (-0.75, -0.45, 0.2)), (450, 'hold')], C),
        **both('fingers', [(0, 'idle'), (200, (0.1, 0.25, 0.1)), (340, (-0.1, 0.3, 0.1)), (450, 'hold')], C),
        'tremor': [(0, (0, 0)), (320, (0, 0)), (450, (3.2, 1))],
    },
}
crush_release = {
    'fps': 60, 'length': 1000, 'strike': 67,
    'shots': (0, 17, 33, 50, 67, 117, 200, 320, 450, 600, 750, 880, 1000),
    'keys': {
        'hips': [(0, C['hips'], 'whip'), (80, (0.0, -0.12, 0.0)), (140, (0.0, -0.135, 0.005)), (330, (0.0, -0.12, 0.0)),
                 (700, (0.0, -0.045, 0.0)), (1000, 'idle')],
        'hips_turn': [(0, C['hips_turn'], 'whip'), (80, (0, 6, 0)), (330, (0, 6, 0)), (900, 'idle')],
        'chest_turn': [(0, C['chest_turn'], 'whip'), (75, (-2, 24, 0)), (140, (-2, 28, 0)), (340, (-1, 25, 0)),
                       (640, (0, 8, 0)), (1000, 'idle')],
        'head_turn': [(0, C['head_turn']), (90, (0, 20, 0)), (160, (0, 22, 0)), (360, (0, 16, 0)), (640, (0, 4, 0)), (1000, 'idle')],
        **both('shoulder', [(0, 'hold', 'whip'), (70, (20, 8)), (340, (18, 7)), (700, (4, 1)), (1000, 'idle')], C),
        **both('hand', [(0, 'hold'), (33, (0.24, 1.25, 0.37)), (67, (0.085, 1.13, 0.37)), (130, (0.078, 1.09, 0.35)),
                        (340, (0.080, 1.09, 0.35)), (520, (0.14, 1.08, 0.32)), (740, (0.28, 1.02, 0.24)), (1000, 'idle')], C),
        **both('elbow', [(0, 'hold'), (67, (0.85, -0.5, 0.0)), (340, (0.85, -0.5, 0.0)), (650, (0.8, -0.5, -0.4)),
                         (1000, 'idle')], C),
        **both('point', [(0, 'hold'), (67, (-0.28, 0.45, 0.85)), (340, (-0.28, 0.45, 0.85)), (560, (-0.15, 0.2, 0.97)),
                         (760, (0.0, -0.4, 0.9)), (1000, 'idle')], C),
        **both('palm', [(0, 'hold'), (67, (-0.80, -0.10, -0.40)), (340, (-0.80, -0.10, -0.40)), (560, (-0.75, -0.55, -0.1)),
                        (1000, 'idle')], C),
        **both('fingers', [(0, 'hold'), (33, (0.35, 0.95, 0.6)), (60, (1.22, 1.2, 1.25)), (350, (1.22, 1.2, 1.25)),
                           (540, (0.35, 0.55, 0.5)), (720, (0.3, 0.45, 0.4)), (1000, 'idle')], C),
        'tremor': [(0, (0, 0)), (67, (0, 0)), (110, (4.0, 0)), (300, (2.5, 0)), (420, (0, 0))],
    },
}

CLIPS = {
    'Cast_Throw_Charge': throw_charge, 'Cast_Throw_Release': throw_release,
    'Cast_Heavy_Charge': heavy_charge, 'Cast_Heavy_Release': heavy_release,
    'Cast_Crush_Charge': crush_charge, 'Cast_Crush_Release': crush_release,
}
