"""The performances of scripts/blender/dagger_clips.py: a fighter with a curved dagger in each hand.

Keys are written as in cast_clip_keys.py, with three differences. A key may name one of the standing POSES
below, and 'idle' is READY, the fighting stance, not the kit's Idle. A hand is turned by its dagger: `blade`
is where the blade points and `edge` where its cutting edge (the knuckles) faces. `spin` turns the whole body
about its own upright axis (degrees, to the left).

In the draw, a hand keyed 'back' is where it holds its dagger as that lies sheathed, so the blade changes
owner without moving: `takes` (right, left) are those moments.

Every ability of the class is instant, so a strike is already wound up on its first frame and its blades pass
the target within 70 ms; the weight is in what follows. The game's copy of these times is `SPELL_CLIPS` in
crates/arena-client/src/spell_clips.rs; a test there compares them.
"""

# ---- the three ways to stand ----
# Ready, an enemy in the weapons' mind: wide and low, the body turned side-on and the head on the enemy. The
# right blade waits low behind the hip, the left is the guard, its forearm across before
# the chest and its blade straight up.
READY = {
    'hips': (0.0, -0.085, 0.015), 'hips_turn': (33, 6, -3), 'chest_turn': (9, 9, -5), 'head_turn': (0, 5, 0),
    'shoulder_r': (-3, -3), 'shoulder_l': (12, 2),
    'foot_r': (0.02, 0.0, -0.04), 'foot_l': (-0.04, -0.008, 0.01), 'step_r': (8, 0), 'step_l': (10, 0),
    'knee_r': (10,), 'knee_l': (-6,),
    'hand_r': (0.385, 0.875, 0.0), 'blade_r': (0.06, 0.46, 0.88), 'edge_r': (0.02, -0.88, 0.46),
    'elbow_r': (0.62, -0.10, -0.78), 'fingers_r': (1.08, 1.05, 1.05),
    'hand_l': (-0.10, 1.200, 0.43), 'blade_l': (-0.08, 0.98, 0.16), 'edge_l': (0.66, -0.06, 0.74),
    'elbow_l': (-0.80, -0.60, 0.0), 'fingers_l': (1.08, 1.05, 1.05),
}
# Relaxed, the blades still out: upright, the feet near together, one hip carrying the weight, the arms
# hanging and the blades low along the thighs.
RELAXED = {
    'hips': (0.012, 0.030, 0.004), 'hips_turn': (5, 0, -1.5), 'chest_turn': (-2, -2, 2), 'head_turn': (-2, 0, 0),
    'shoulder_r': (-3, -5), 'shoulder_l': (-3, -5),
    'foot_r': (-0.200, -0.005, 0.235), 'foot_l': (0.140, -0.010, -0.170), 'step_r': (-34, 0), 'step_l': (-8, 0),
    'knee_r': (-34,), 'knee_l': (-10,),
    'hand_r': (0.315, 0.925, 0.02), 'blade_r': (0.20, -0.30, 0.93), 'edge_r': (0.10, -0.95, -0.30),
    'elbow_r': (0.28, 0.0, -0.95), 'fingers_r': (1.08, 1.05, 1.05),
    'hand_l': (-0.315, 0.925, 0.045), 'blade_l': (-0.20, -0.26, 0.94), 'edge_l': (-0.10, -0.96, -0.26),
    'elbow_l': (-0.28, 0.0, -0.95), 'fingers_l': (1.08, 1.05, 1.05),
}
# At rest, the blades on the back: the same feet, the hands open and hanging.
REST = {
    **RELAXED,
    'hand_r': (0.285, 0.912, 0.02), 'blade_r': (-0.45, -0.12, 0.88), 'edge_r': (0.10, -0.98, 0.10),
    'elbow_r': (0.28, 0.0, -0.95), 'fingers_r': (0.42, 0.50, 0.45),
    'hand_l': (-0.285, 0.912, 0.04), 'blade_l': (0.45, -0.12, 0.88), 'edge_l': (-0.10, -0.98, 0.10),
    'elbow_l': (-0.28, 0.0, -0.95), 'fingers_l': (0.42, 0.50, 0.45),
}
POSES = {'idle': READY, 'ready': READY, 'relaxed': RELAXED, 'rest': REST}
# What one body holds differently, by kit: his shoulders are broader, so his arms hang wider.
BODY = {
    'male': {
        # his chest folds where hers does not, so the guard is farther out and the shoulder behind it open
        'ready': {'chest_turn': (5, 9, -5), 'shoulder_l': (7, 4), 'hand_l': (-0.155, 1.205, 0.44),
                  'hand_r': (0.405, 0.885, 0.0)},
        'relaxed': {'hand_r': (0.340, 0.925, 0.02), 'hand_l': (-0.340, 0.925, 0.045)},
        'rest': {'hand_r': (0.305, 0.912, 0.02), 'hand_l': (-0.305, 0.912, 0.04)},
    },
    'female': {},
}


def pose(name, body=None):
    """A standing pose of POSES as that body holds it."""
    name = 'ready' if name == 'idle' else name
    return {**POSES[name], **BODY.get(body, {}).get(name, {})}


def mirrored(keys):
    """The same performance with the other hand: sides swapped, right for left."""
    def flip(channel, v):
        if isinstance(v, str) or channel.startswith(('fingers', 'shoulder')):
            return v
        if channel.startswith('knee') or channel == 'spin':
            return tuple(-x for x in v)
        if channel.endswith('_turn'):
            return (-v[0], v[1], -v[2])
        return (-v[0], *v[1:])
    out = {}
    for channel, row in keys.items():
        name = channel[:-1] + {'r': 'l', 'l': 'r'}[channel[-1]] if channel[-2:] in ('_r', '_l') else channel
        out[name] = [(k[0], flip(channel, k[1]), *k[2:]) for k in row]
    return out


def both(channel, keys):
    """The same keys for both sides, the right hand's written down."""
    side = mirrored({f'{channel}_r': keys})
    return {f'{channel}_r': keys, **side}


# ---- standing: the sway is whole waves over the loop and nothing at its start, so every loop closes on
# itself and begins exactly in its pose, where the clips before it end ----
# channel: (amplitude a part, waves, phase in turns); a channel's further waves are marked by spaces
ready = {
    'fps': 30, 'length': 2800, 'loop': True, 'shots': (0, 350, 700, 1050, 1400, 1750, 2100, 2450), 'keys': {},
    'sway': {
        # a slow bounce in the knees, deeper every second time, the weight rolling from foot to foot with it
        'hips': ((0.0, 0.015, 0.0), 2, 0.25), 'hips ': ((0.014, 0.0, 0.016), 1, 0.10), 'hips  ': ((0.0, 0.005, 0.0), 1, 0.6),
        'hips_turn': ((2.0, 0.0, 0.0), 1, 0.05), 'hips_turn ': ((0.0, 1.2, 0.0), 2, 0.30),
        'chest_turn': ((1.6, 0.0, 1.0), 1, 0.15), 'chest_turn ': ((0.0, 2.2, 0.0), 2, 0.38),
        'head_turn': ((1.5, 0.0, 0.0), 1, 0.55), 'head_turn ': ((0.0, 1.0, 0.0), 2, 0.45),
        'shoulder_r': ((0.0, 2.0), 2, 0.40), 'shoulder_l': ((0.0, 2.0), 2, 0.44),
        # the hands follow the body late: the low one swings, the guard gives and returns
        'hand_r': ((0.0, 0.015, 0.010), 2, 0.16), 'hand_r ': ((0.010, 0.0, 0.014), 1, 0.02),
        'hand_l': ((0.0, 0.017, 0.006), 2, 0.14), 'hand_l ': ((0.012, 0.0, 0.016), 1, 0.00),
        'blade_r': ((0.0, 0.05, 0.0), 2, 0.05), 'blade_r ': ((0.05, 0.0, 0.0), 1, 0.30),
        'blade_l': ((0.04, 0.0, 0.05), 2, 0.02), 'blade_l ': ((0.05, 0.0, 0.0), 1, 0.50),
    },
}
relaxed = {
    'base': 'relaxed', 'fps': 30, 'length': 6400, 'loop': True,
    'shots': (0, 800, 1600, 2400, 3200, 4000, 4800, 5600), 'keys': {},
    'sway': {
        # two breaths, and once over them the weight goes to the other hip and back
        'hips': ((0.020, 0.0, 0.0), 1, 0.25), 'hips ': ((0.0, 0.003, 0.0), 2, 0.10),
        'hips_turn': ((2.5, 0.0, -1.8), 1, 0.25),
        'chest_turn': ((-2.0, 0.0, 2.4), 1, 0.22), 'chest_turn ': ((0.0, -1.7, 0.0), 2, 0.0),
        'head_turn': ((5.0, 0.0, 0.0), 1, 0.45), 'head_turn ': ((0.0, 1.5, 0.0), 2, 0.15),
        'shoulder_r': ((0.0, 1.8), 2, 0.04), 'shoulder_l': ((0.0, 1.8), 2, 0.06),
        'hand_r': ((0.0, 0.006, 0.004), 2, 0.02), 'hand_r ': ((0.014, 0.0, 0.008), 1, 0.18),
        'hand_l': ((0.0, 0.006, 0.004), 2, 0.05), 'hand_l ': ((0.014, 0.0, -0.008), 1, 0.16),
        'blade_r': ((0.0, 0.05, 0.0), 2, 0.92), 'blade_r ': ((0.05, 0.03, 0.0), 1, 0.10),
        'blade_l': ((0.0, 0.05, 0.0), 2, 0.95), 'blade_l ': ((0.05, -0.03, 0.0), 1, 0.06),
    },
}
rest = {**relaxed, 'base': 'rest'}


def passing(start, end, length, when, **own):
    """Every channel from the pose `start` to the pose `end` between its two times in `when` (by the channel's
    name or its first word, else 'body'); the channels in `own` are as written there."""
    keys = {}
    for channel in POSES[start]:
        name = channel if channel in when else channel.split('_')[0]
        begin, finish = when.get(name, when['body'])
        row = [(0, start)]
        if begin:
            row.append((begin, start))
        row.append((finish, end))
        if finish < length:
            row.append((length, end))
        keys[channel] = row
    return {**keys, **own}


def stepping(start, end, lift, *spans):
    """The feet's rows for a step each: `spans` is (side, leaves the floor, lands)."""
    out = {}
    for s, leaves, lands in spans:
        a, b = POSES[start], POSES[end]

        def on(time, way, up):
            """The foot `way` across at that share of its step, and that far off the floor."""
            at = tuple(x + (y - x) * way for x, y in zip(a[f'foot_{s}'], b[f'foot_{s}']))
            return leaves + (lands - leaves) * time, (at[0], at[1] + lift * up, at[2])
        yaw = (a[f'step_{s}'][0] + b[f'step_{s}'][0]) / 2
        # off the floor before it travels, over it before it lands
        out[f'foot_{s}'] = [(0, start), (leaves, start), on(0.22, 0.06, 0.6), on(0.5, 0.52, 1.0), on(0.8, 0.96, 0.4), (lands, end)]
        out[f'step_{s}'] = [(0, start), (leaves, start), (leaves + (lands - leaves) * 0.35, (yaw, 24)), (lands, end)]
    return out


# ---- up into the stance: the knees give, the lead foot goes out, the rear one sets behind it ----
to_ready = {
    'fps': 60, 'length': 400, 'shots': (0, 50, 100, 150, 200, 250, 320, 400),
    'keys': passing('relaxed', 'ready', 400, {
        'body': (0, 280), 'head': (0, 170), 'chest': (0, 250), 'hand_l': (0, 290), 'blade_l': (0, 260), 'edge_l': (0, 260),
        'hand_r': (0, 320), 'blade_r': (20, 340), 'edge_r': (20, 340)},
        hips=[(0, 'relaxed'), (90, (0.02, -0.035, 0.01)), (280, (0.0, -0.10, 0.012)), (400, 'ready')],
        **stepping('relaxed', 'ready', 0.05, ('l', 15, 185), ('r', 135, 300))),
}
# ---- and out of it: the rear foot gathers in, the body rises, the arms come down last ----
to_relaxed = {
    'base': 'relaxed', 'fps': 60, 'length': 650, 'shots': (0, 90, 180, 270, 360, 450, 540, 650),
    'keys': passing('ready', 'relaxed', 650, {
        'body': (0, 470), 'head': (60, 420), 'chest': (0, 430), 'hand': (30, 500), 'blade': (0, 480), 'edge': (0, 480)},
        hips=[(0, 'ready'), (150, (-0.015, -0.07, 0.02)), (460, (0.016, 0.018, 0.004)), (650, 'relaxed')],
        **stepping('ready', 'relaxed', 0.045, ('r', 50, 280), ('l', 250, 470))),
}

# ---- the draw: both hands up over the shoulders to the hilts, the blades pulled clear and swung down ----


def drawing(reach, end, length, finish, **own):
    """From REST to the pose `end` by `finish`; the right hand has its hilt at `reach`, the left a moment later."""
    def arm(s, at):
        side = 1 if s == 'r' else -1

        def key(t, v, *ease):
            return (t, (v[0] * side, *v[1:]), *ease)
        free, over = at + 130, at + 235
        # up before the chest and over the shoulder; off along the blade until its point is free; over and down
        return {
            f'hand_{s}': [(0, 'rest'), key(at * 0.40, (0.34, 1.21, 0.24)), key(at * 0.74, (0.31, 1.62, 0.05)), (at, 'back'),
                          key(free, (0.33, 1.84, -0.20)), key(over, (0.47, 1.58, 0.30)), (finish, end), (length, end)],
            f'elbow_{s}': [(0, 'rest'), key(at * 0.40, (0.55, -0.75, -0.25)), key(at * 0.74, (0.80, 0.05, 0.60)), key(at, (0.92, 0.35, 0.15)),
                           key(free, (0.80, 0.50, 0.30)), key(over, (0.85, -0.45, 0.0)), (finish, end), (length, end)],
            f'blade_{s}': [(0, 'rest'), key(at * 0.40, (-0.35, 0.60, -0.45)), key(at * 0.74, (-0.40, -0.30, -0.80)), (at, 'back'),
                           key(free, (-0.38, -0.87, -0.32)), key(free + 45, (0.25, -0.35, -0.90)), key(over, (0.30, 0.75, -0.40)),
                           key(over + 50, (0.22, 0.85, 0.48)), (finish, end), (length, end)],
            f'edge_{s}': [(0, 'rest'), key(at * 0.40, (-0.10, 0.70, 0.70)), key(at * 0.74, (-0.50, 0.75, -0.35)), (at, 'back'), (free, 'back'),
                          key(over, (0.25, 0.40, 0.88)), key(over + 50, (0.15, -0.45, 0.88)), (finish, end), (length, end)],
            f'fingers_{s}': [(0, 'rest'), (at * 0.6, (0.30, 0.30, 0.25)), (at, (1.08, 1.05, 1.05)), (length, (1.08, 1.05, 1.05))],
            f'shoulder_{s}': [(0, 'rest'), (at, (-6, 20)), (free, (-2, 18)), (over, (6, 4)), (finish, end), (length, end)],
        }
    second = reach + 40
    keys = passing('rest', end, length, {'body': (reach, finish)})
    return {
        **keys, **arm('r', reach), **arm('l', second),
        'chest_turn': [(0, 'rest'), (reach, (-2, -7, 1)), (reach + 130, (0, -5, 0)), (reach + 260, (2, 6, 0)), (finish, end), (length, end)],
        'head_turn': [(0, 'rest'), (reach, (-1, 7, 0)), (reach + 130, (-1, 5, 0)), (finish, end), (length, end)],
        **own,
    }


draw = {
    'base': 'relaxed', 'fps': 60, 'length': 800, 'takes': (300, 340), 'shots': (0, 150, 250, 300, 340, 430, 500, 560, 620, 800),
    'keys': drawing(300, 'relaxed', 800, 740),
}
draw_ready = {
    'base': 'ready', 'fps': 60, 'length': 660, 'takes': (220, 260), 'shots': (0, 110, 170, 220, 260, 350, 420, 470, 560, 660),
    'keys': drawing(
        220, 'ready', 660, 610,
        hips=[(0, 'rest'), (200, (0.005, 0.01, 0.0)), (520, (0.0, -0.10, 0.012)), (660, 'ready')],
        **stepping('rest', 'ready', 0.05, ('l', 200, 400), ('r', 330, 540))),
}


def backwards(spec, length):
    """The same clip played from its end to its start, over `length`."""
    scale = length / spec['length']
    return {
        **spec, 'base': 'rest', 'length': length, 'takes': tuple(round(length - t * scale) for t in spec['takes']),
        'shots': tuple(round(length - t * scale) for t in reversed(spec['shots'])),
        'keys': {channel: [(length - k[0] * scale, *k[1:]) for k in reversed(row)] for channel, row in spec['keys'].items()},
    }


stow = backwards(draw, 900)

# ---- the jump: off both feet, the arms thrown up and out, one knee drawn up, the legs down again for the
# floor. The game seeks these by the flight, the first over most of it ----
TOUCH = {
    'shoulder': (0, 12), 'hand': (0.600, 1.540, 0.10), 'elbow': (0.45, -0.85, -0.30),
    'blade': (0.30, 0.90, 0.30), 'edge': (0.92, -0.25, 0.30),
}
jump_start = {
    'base': 'relaxed', 'fps': 30, 'length': 1333, 'aloft': True, 'shots': (0, 167, 333, 500, 667, 833, 1067, 1333),
    'keys': {
        'hips': [(0, (0.0, 0.050, 0.03)), (500, (0.0, 0.035, 0.01)), (1333, (0.0, 0.035, 0.0))],
        'hips_turn': [(0, (3, 4, 0)), (350, (4, -3, -1)), (800, (6, 3, -2)), (1333, (3, 5, 0))],
        'chest_turn': [(0, (0, 5, 0)), (350, (1, -9, 1)), (800, (-2, -3, 1)), (1333, (0, 2, 0))],
        'head_turn': [(0, (0, -4, 0)), (350, (0, -2, 0)), (900, (0, 4, 0)), (1333, (0, 9, 0))],
        **both('shoulder', [(0, (-6, 0)), (400, (-2, 10)), (1333, TOUCH['shoulder'])]),
        **both('hand', [(0, (0.40, 1.00, -0.10)), (170, (0.52, 1.13, 0.06)), (420, (0.60, 1.34, 0.12)), (800, (0.61, 1.50, 0.10)), (1333, TOUCH['hand'])]),
        **both('elbow', [(0, (0.40, 0.0, -0.90)), (300, (0.45, -0.60, -0.60)), (800, TOUCH['elbow']), (1333, TOUCH['elbow'])]),
        **both('blade', [(0, (0.30, -0.25, 0.92)), (200, (0.45, 0.20, 0.87)), (450, (0.42, 0.65, 0.62)), (850, TOUCH['blade']), (1333, TOUCH['blade'])]),
        **both('edge', [(0, (0.10, -0.96, -0.25)), (200, (0.35, -0.93, 0.10)), (450, (0.70, -0.65, 0.25)), (850, TOUCH['edge']), (1333, TOUCH['edge'])]),
        'foot_r': [(0, (-0.200, 0.0, 0.17)), (220, (-0.195, 0.12, 0.0)), (520, (-0.190, 0.30, -0.11)), (850, (-0.190, 0.24, -0.02)), (1333, (-0.200, 0.05, 0.19))],
        'foot_l': [(0, (0.140, -0.01, -0.21)), (220, (0.135, -0.02, -0.30)), (520, (0.130, -0.05, -0.28)), (850, (0.130, -0.03, -0.20)), (1333, (0.140, 0.015, -0.15))],
        'step_r': [(0, (-34, 48)), (300, (-34, 62)), (700, (-34, 48)), (1333, (-34, 24))],
        'step_l': [(0, (-8, 52)), (300, (-8, 58)), (800, (-8, 46)), (1333, (-8, 26))],
        'knee_r': [(0, 'relaxed'), (500, (-24,)), (1333, (-30,))],
        'knee_l': [(0, 'relaxed'), (1333, (-12,))],
    },
}
ALOFT = {channel: row[-1][1] for channel, row in jump_start['keys'].items()}
jump = {
    'base': 'relaxed', 'fps': 30, 'length': 2500, 'aloft': True, 'shots': (0, 200, 400, 1250),
    'keys': {
        **{channel: [(0, value)] for channel, value in ALOFT.items()},
        # the legs reach for the floor
        'foot_r': [(0, ALOFT['foot_r']), (260, (-0.200, 0.03, 0.235)), (2240, (-0.200, 0.03, 0.235)), (2500, ALOFT['foot_r'])],
        'foot_l': [(0, ALOFT['foot_l']), (260, (0.140, 0.015, -0.17)), (2240, (0.140, 0.015, -0.17)), (2500, ALOFT['foot_l'])],
    },
    'sway': {'chest_turn': ((1.5, 1.0, 0.0), 1, 0.0), 'hand_r': ((0.0, 0.02, 0.01), 2, 0.0), 'hand_l': ((0.0, 0.02, 0.01), 2, 0.1)},
}

# ---- landings, on the kit's clock (they play 1.6 times as fast): the knees take it, the arms fall after ----
land = {
    'base': 'relaxed', 'fps': 30, 'length': 1267, 'shots': (0, 67, 133, 200, 300, 467, 667, 933),
    'keys': {
        'hips': [(0, (0.0, 0.035, 0.0), 'drop'), (110, (0.0, -0.26, -0.05), 'whip'), (210, (0.0, -0.37, -0.085)), (290, (0.0, -0.35, -0.08)),
                 (600, (0.012, -0.03, -0.015)), (820, (0.016, 0.028, 0.0)), (1267, 'relaxed')],
        'hips_turn': [(0, (3, 2, 0)), (200, (3, 22, 0)), (300, (3, 21, 0)), (640, (4, 4, -1)), (1267, 'relaxed')],
        'chest_turn': [(0, (0, -2, 0)), (230, (0, 24, 0)), (330, (0, 25, 0)), (700, (-1, 5, 1)), (1000, (-2, 0, 2)), (1267, 'relaxed')],
        'head_turn': [(0, (0, 8, 0)), (170, (0, 12, 0)), (360, (0, 25, 0)), (560, (0, 20, 0)), (900, (-1, 2, 0)), (1267, 'relaxed')],
        **both('shoulder', [(0, TOUCH['shoulder']), (210, (6, 4)), (420, (6, 0)), (900, (-2, -3)), (1267, 'relaxed')]),
        **both('hand', [(0, TOUCH['hand']), (90, (0.645, 1.30, 0.10)), (200, (0.60, 0.89, 0.14)), (300, (0.535, 0.74, 0.17)),
                        (430, (0.50, 0.78, 0.15)), (680, (0.385, 0.925, 0.04)), (950, (0.318, 0.943, 0.01)), (1267, 'relaxed')]),
        **both('elbow', [(0, TOUCH['elbow']), (200, (0.65, 0.35, -0.55)), (430, (0.75, 0.20, -0.55)), (800, (0.55, -0.10, -0.80)), (1267, 'relaxed')]),
        **both('blade', [(0, TOUCH['blade']), (110, (0.55, 0.65, 0.52)), (230, (0.66, 0.05, 0.75)), (430, (0.55, -0.10, 0.83)),
                         (700, (0.25, -0.22, 0.94)), (1000, 'relaxed'), (1267, 'relaxed')]),
        **both('edge', [(0, TOUCH['edge']), (110, (0.60, -0.70, 0.30)), (230, (0.30, -0.93, -0.10)), (430, (0.20, -0.97, -0.20)),
                        (1000, 'relaxed'), (1267, 'relaxed')]),
        'step_r': [(0, (-34, 28)), (80, (-30, 0)), (200, (-28, 9)), (420, (-31, 3)), (640, 'relaxed'), (1267, 'relaxed')],
        'step_l': [(0, (-8, 32)), (95, (-10, 0)), (210, (-11, 5)), (420, (-9, 0)), (640, 'relaxed'), (1267, 'relaxed')],
        'knee_r': [(0, (-30,)), (200, (-14,)), (420, (-20,)), (760, 'relaxed'), (1267, 'relaxed')],
        'knee_l': [(0, (-12,)), (200, (-26,)), (420, (-20,)), (760, 'relaxed'), (1267, 'relaxed')],
    },
}
ready_land = {
    **land, 'base': 'ready',
    'keys': {
        'hips': [(0, (0.0, 0.0, 0.0), 'drop'), (110, (0.0, -0.22, -0.01), 'whip'), (210, (0.0, -0.31, -0.02)), (290, (0.0, -0.30, -0.015)),
                 (600, (0.0, -0.115, 0.01)), (820, (0.0, -0.075, 0.016)), (1267, 'ready')],
        'hips_turn': [(0, (16, 2, 0)), (200, (22, 18, 0)), (300, (25, 18, -1)), (640, (36, 8, -3)), (1267, 'ready')],
        'chest_turn': [(0, (2, -2, 0)), (230, (4, 24, -2)), (330, (6, 24, -3)), (700, (11, 13, -5)), (1267, 'ready')],
        'head_turn': [(0, (0, 8, 0)), (170, (0, 10, 0)), (360, (0, 12, 0)), (700, (0, 5, 0)), (1267, 'ready')],
        'shoulder_r': [(0, TOUCH['shoulder']), (210, (4, 4)), (700, 'ready'), (1267, 'ready')],
        'shoulder_l': [(0, TOUCH['shoulder']), (210, (8, 4)), (700, 'ready'), (1267, 'ready')],
        'hand_r': [(0, TOUCH['hand']), (90, (0.645, 1.28, 0.06)), (200, (0.62, 0.90, 0.02)), (300, (0.55, 0.75, -0.02)), (620, (0.40, 0.85, -0.01)),
                   (900, 'ready'), (1267, 'ready')],
        'hand_l': [(0, (-0.600, 1.540, 0.10)), (90, (-0.64, 1.30, 0.22)), (200, (-0.58, 0.98, 0.40)), (300, (-0.46, 0.96, 0.47)),
                   (620, (-0.10, 1.20, 0.45)), (900, 'ready'), (1267, 'ready')],
        'elbow_r': [(0, TOUCH['elbow']), (200, (0.65, 0.35, -0.55)), (700, 'ready'), (1267, 'ready')],
        'elbow_l': [(0, (-0.45, -0.85, -0.30)), (200, (-0.80, 0.25, -0.45)), (700, 'ready'), (1267, 'ready')],
        'blade_r': [(0, TOUCH['blade']), (110, (0.55, 0.65, 0.52)), (230, (0.60, 0.05, 0.80)), (380, (0.40, 0.10, 0.90)), (760, 'ready'), (1267, 'ready')],
        'edge_r': [(0, TOUCH['edge']), (110, (0.60, -0.70, 0.30)), (230, (0.30, -0.95, 0.0)), (760, 'ready'), (1267, 'ready')],
        'blade_l': [(0, (-0.30, 0.90, 0.30)), (110, (-0.50, 0.70, 0.50)), (230, (-0.45, 0.35, 0.82)), (380, (-0.35, 0.50, 0.78)), (760, 'ready'), (1267, 'ready')],
        'edge_l': [(0, (-0.92, -0.25, 0.30)), (110, (-0.50, -0.70, 0.45)), (230, (0.0, -0.90, 0.40)), (400, (0.40, -0.50, 0.60)), (760, 'ready'), (1267, 'ready')],
        'step_r': [(0, (8, 28)), (80, (8, 0)), (200, (8, 14)), (420, (8, 6)), (640, 'ready'), (1267, 'ready')],
        'step_l': [(0, (10, 30)), (95, (10, 0)), (1267, 'ready')],
    },
}

# ---- one blade, right to left across the target ----
slash_right = {
    'fps': 60, 'length': 560, 'strike': 67,
    'shots': (0, 17, 33, 50, 67, 83, 117, 183, 283, 383, 467, 560),
    'keys': {
        'hips': [(0, (0.03, -0.09, -0.04), 'whip'), (70, (-0.02, -0.11, 0.10)), (150, (-0.04, -0.12, 0.13)),
                 (300, (-0.02, -0.10, 0.07)), (560, 'idle')],
        'hips_turn': [(0, (30, 4, 2), 'whip'), (67, (-4, 7, -2)), (150, (-14, 8, -3)), (320, (-4, 6, -1)), (560, 'idle')],
        'chest_turn': [(0, (40, 3, 5), 'whip'), (67, (-14, 13, -5)), (150, (-38, 17, -8)), (280, (-32, 16, -6)),
                       (560, 'idle')],
        'head_turn': [(0, (4, 4, 0)), (90, (0, 7, 0)), (560, 'idle')],
        'shoulder_r': [(0, (-16, 6), 'whip'), (67, (14, 4)), (150, (20, 2)), (300, (14, 0)), (560, 'idle')],
        'hand_r': [(0, (0.50, 1.36, -0.04)), (33, (0.50, 1.36, 0.36)), (67, (0.10, 1.25, 0.72)), (117, (-0.30, 1.06, 0.50)),
                   (183, (-0.38, 0.99, 0.36)), (290, (-0.33, 0.99, 0.37)), (430, (0.10, 1.02, 0.36)), (560, 'idle')],
        'elbow_r': [(0, (0.8, -0.3, -0.5)), (50, (0.85, -0.45, -0.2)), (120, (0.6, -0.5, 0.6)), (290, (0.5, -0.6, 0.6)),
                    (560, 'idle')],
        'blade_r': [(0, (0.35, 0.80, -0.50)), (33, (0.85, 0.30, 0.42)), (67, (0.25, 0.05, 0.97)), (100, (-0.65, -0.12, 0.75)),
                    (150, (-0.97, -0.20, 0.15)), (290, (-0.93, -0.15, 0.32)), (420, (-0.40, 0.25, 0.88)), (560, 'idle')],
        'edge_r': [(0, (-0.10, 0.55, 0.83)), (33, (-0.40, 0.0, 0.92)), (67, (-0.96, -0.12, 0.25)), (100, (-0.75, -0.25, -0.60)),
                   (150, (-0.15, -0.45, -0.88)), (290, (-0.30, -0.60, -0.74)), (420, (-0.55, -0.83, 0.0)), (560, 'idle')],
        'shoulder_l': [(0, (14, 2)), (90, (-10, 0)), (300, (-6, 0)), (560, 'idle')],
        'hand_l': [(0, (-0.24, 1.20, 0.40)), (90, (-0.46, 1.10, 0.14)), (190, (-0.50, 1.07, 0.04)), (330, (-0.46, 1.06, 0.12)),
                   (560, 'idle')],
        'elbow_l': [(0, 'idle'), (90, (-0.7, -0.2, -0.7)), (330, (-0.7, -0.3, -0.65)), (560, 'idle')],
        'blade_l': [(0, (0.45, 0.60, 0.65)), (90, (-0.20, 0.45, 0.87)), (330, (-0.25, 0.40, 0.88)), (560, 'idle')],
        'edge_l': [(0, (0.25, -0.75, 0.60)), (90, (-0.30, -0.85, 0.40)), (330, (-0.25, -0.88, 0.35)), (560, 'idle')],
        'step_r': [(0, (8, 6)), (80, (3, 30)), (170, (2, 34)), (330, (4, 20)), (480, 'idle')],
    },
}
slash_left = {**slash_right, 'keys': mirrored(slash_right['keys'])}
# the left foot leads in the stance: it stays flat, the back foot drives as before
slash_left['keys'] = {**slash_left['keys'], 'step_l': [(0, 'idle')], 'step_r': slash_right['keys']['step_r'],
                      'hips': [(k[0], (v if isinstance(v := k[1], str) else (v[0] * 0.6, v[1], v[2])), *k[2:])
                               for k in slash_left['keys']['hips']]}

# ---- both blades from wide, crossing on the target and out past the hips ----
slash_both = {
    'fps': 60, 'length': 620, 'strike': 67,
    'shots': (0, 17, 33, 50, 67, 83, 117, 183, 283, 383, 500, 620),
    'keys': {
        'hips': [(0, (0.0, -0.07, -0.06), 'whip'), (70, (0.0, -0.13, 0.13)), (160, (0.0, -0.16, 0.17)), (330, (0.0, -0.13, 0.10)),
                 (620, 'idle')],
        'hips_turn': [(0, (8, -2, 0), 'whip'), (70, (4, 10, 0)), (160, (4, 12, 0)), (330, (8, 9, 0)), (620, 'idle')],
        'chest_turn': [(0, (4, -14, 0), 'whip'), (70, (0, 20, 0)), (160, (0, 30, 0)), (330, (2, 26, 0)), (620, 'idle')],
        'head_turn': [(0, (0, -2, 0)), (90, (0, 8, 0)), (330, (0, 10, 0)), (620, 'idle')],
        **both('shoulder', [(0, (-14, 8), 'whip'), (70, (16, 2)), (180, (16, -2)), (330, (12, -2)), (620, 'idle')]),
        # the right passes over the left, so the hands never meet
        'hand_r': [(0, (0.64, 1.46, 0.02)), (33, (0.56, 1.42, 0.42)), (67, (0.05, 1.30, 0.74)), (117, (-0.27, 1.05, 0.56)),
                   (183, (-0.36, 0.93, 0.42)), (320, (-0.32, 0.94, 0.44)), (470, (0.14, 1.04, 0.46)), (620, 'idle')],
        'hand_l': [(0, (-0.64, 1.44, 0.02)), (33, (-0.56, 1.35, 0.42)), (67, (-0.08, 1.17, 0.70)), (117, (0.24, 0.93, 0.48)),
                   (183, (0.33, 0.89, 0.32)), (320, (0.30, 0.90, 0.33)), (470, (-0.08, 1.02, 0.42)), (620, 'idle')],
        **both('elbow', [(0, (0.7, 0.0, -0.7)), (40, (0.85, -0.05, -0.5)), (75, (0.85, -0.35, 0.0)), (130, (0.7, -0.4, 0.45)), (320, (0.7, -0.4, 0.45)),
                         (620, 'idle')]),
        **both('blade', [(0, (0.45, 0.85, -0.25)), (33, (0.80, 0.50, 0.40)), (67, (0.30, 0.10, 0.95)), (100, (-0.55, -0.25, 0.80)),
                         (150, (-0.95, -0.18, 0.20)), (320, (-0.87, -0.16, 0.45)), (430, (-0.35, 0.10, 0.93)), (620, 'idle')]),
        **both('edge', [(0, (-0.25, 0.40, 0.88)), (33, (-0.50, 0.10, 0.85)), (67, (-0.80, -0.55, 0.20)), (100, (-0.65, -0.70, -0.40)),
                        (150, (-0.20, -0.60, -0.80)), (320, (-0.25, -0.65, -0.72)), (470, (-0.45, -0.88, 0.0)), (620, 'idle')]),
        'step_r': [(0, (8, 4)), (80, (4, 28)), (170, (4, 36)), (340, (6, 20)), (520, 'idle')],
    },
}

# ---- the finisher: a deep lunge, the right blade driven down through the target and held there ----
LUNGE = {'foot_l': (-0.05, 0.0, 0.28), 'foot_r': (0.05, 0.0, -0.15)}
finisher = {
    'fps': 60, 'length': 950, 'strike': 67,
    'shots': (0, 17, 33, 50, 67, 83, 133, 217, 350, 500, 650, 800, 950),
    'keys': {
        'hips': [(0, (0.02, 0.0, -0.07), 'whip'), (75, (0.0, -0.20, 0.17)), (150, (0.0, -0.27, 0.21)), (400, (0.0, -0.26, 0.20)),
                 (640, (0.0, -0.16, 0.08)), (950, 'idle')],
        'hips_turn': [(0, (26, -6, 0), 'whip'), (75, (2, 12, 0)), (150, (-4, 15, 0)), (400, (-3, 14, 0)), (700, (8, 9, 0)),
                      (950, 'idle')],
        'chest_turn': [(0, (34, -20, 8), 'whip'), (75, (-6, 26, -4)), (150, (-14, 38, -6)), (400, (-12, 36, -6)), (700, (2, 18, 0)),
                       (950, 'idle')],
        'head_turn': [(0, (2, -4, 0)), (90, (0, 14, 0)), (400, (0, 12, 0)), (950, 'idle')],
        'shoulder_r': [(0, (-10, 20), 'whip'), (75, (20, -2)), (160, (22, -6)), (400, (20, -5)), (950, 'idle')],
        'hand_r': [(0, (0.34, 1.82, -0.10)), (33, (0.32, 1.80, 0.38)), (67, (0.14, 1.30, 0.86)), (133, (-0.02, 0.90, 0.78)),
                   (190, (-0.04, 0.84, 0.74)), (400, (-0.04, 0.85, 0.74)), (600, (0.12, 0.92, 0.52)), (950, 'idle')],
        'elbow_r': [(0, (0.8, 0.2, 0.3)), (67, (0.85, -0.2, 0.2)), (150, (0.9, 0.1, 0.1)), (400, (0.9, 0.1, 0.1)), (950, 'idle')],
        'blade_r': [(0, (0.10, 0.55, -0.83)), (33, (0.10, 0.95, 0.25)), (67, (0.02, 0.10, 0.99)), (133, (-0.10, -0.72, 0.68)),
                    (190, (-0.12, -0.80, 0.58)), (400, (-0.12, -0.78, 0.60)), (620, (-0.20, -0.20, 0.95)), (950, 'idle')],
        'edge_r': [(0, (0.0, 0.83, 0.55)), (33, (-0.05, -0.25, 0.97)), (67, (-0.10, -0.99, 0.10)), (133, (-0.15, -0.68, -0.70)),
                   (190, (-0.15, -0.58, -0.80)), (400, (-0.15, -0.60, -0.78)), (620, (-0.15, -0.97, -0.15)), (950, 'idle')],
        # the left arm thrown back for balance
        'shoulder_l': [(0, (16, 4)), (90, (-18, 2)), (400, (-16, 2)), (950, 'idle')],
        'hand_l': [(0, (-0.26, 1.34, 0.46)), (90, (-0.55, 1.18, -0.02)), (170, (-0.60, 1.16, -0.16)), (400, (-0.58, 1.14, -0.14)),
                   (700, (-0.46, 1.08, 0.18)), (950, 'idle')],
        'elbow_l': [(0, 'idle'), (90, (-0.5, 0.2, -0.8)), (400, (-0.5, 0.1, -0.8)), (950, 'idle')],
        'blade_l': [(0, (0.40, 0.75, 0.50)), (90, (-0.60, 0.55, 0.55)), (170, (-0.62, 0.72, 0.10)), (400, (-0.62, 0.70, 0.15)),
                    (700, (-0.10, 0.60, 0.80)), (950, 'idle')],
        'edge_l': [(0, (0.20, -0.60, 0.75)), (90, (-0.70, -0.60, -0.10)), (170, (-0.75, -0.60, -0.25)), (400, (-0.75, -0.60, -0.25)),
                   (700, (-0.30, -0.80, 0.45)), (950, 'idle')],
        'foot_l': [(0, (-0.04, 0.05, 0.08)), (50, (-0.05, 0.045, 0.25)), (83, LUNGE['foot_l']), (520, LUNGE['foot_l']),
                   (610, (-0.045, 0.045, 0.14)), (700, 'idle')],
        'foot_r': [(0, LUNGE['foot_r']), (620, LUNGE['foot_r']), (720, (0.035, 0.04, -0.09)), (820, 'idle')],
        'step_l': [(0, (10, 4)), (83, (10, 0)), (950, 'idle')],
        'step_r': [(0, (8, 10)), (80, (5, 36)), (160, (5, 46)), (420, (5, 44)), (650, (6, 24)), (820, 'idle')],
    },
}

# ---- the toss: the right blade flicked flat from across the body ----
toss = {
    'fps': 60, 'length': 600, 'strike': 67,
    'shots': (0, 17, 33, 50, 67, 83, 133, 217, 317, 417, 500, 600),
    'keys': {
        'hips': [(0, (0.0, -0.08, -0.05), 'whip'), (70, (0.0, -0.09, 0.09)), (160, (0.0, -0.10, 0.11)), (600, 'idle')],
        'hips_turn': [(0, (28, 2, 2), 'whip'), (67, (0, 6, 0)), (150, (-8, 8, -2)), (330, (0, 6, 0)), (600, 'idle')],
        'chest_turn': [(0, (36, -4, 8), 'whip'), (67, (-8, 12, -4)), (150, (-24, 18, -8)), (330, (-14, 14, -3)), (600, 'idle')],
        'head_turn': [(0, (2, 2, 0)), (90, (0, 5, 0)), (600, 'idle')],
        'shoulder_r': [(0, (-16, 10), 'whip'), (67, (18, 6)), (170, (18, 2)), (600, 'idle')],
        'hand_r': [(0, (0.42, 1.62, -0.14)), (33, (0.42, 1.66, 0.30)), (67, (0.18, 1.48, 0.78)), (117, (0.02, 1.28, 0.74)),
                   (200, (-0.06, 1.12, 0.62)), (330, (0.06, 1.06, 0.50)), (600, 'idle')],
        'elbow_r': [(0, (0.8, -0.3, 0.2)), (67, (0.85, -0.4, 0.0)), (200, (0.9, -0.2, 0.1)), (600, 'idle')],
        'blade_r': [(0, (0.15, 0.50, -0.85)), (33, (0.25, 0.95, 0.10)), (67, (0.05, 0.20, 0.98)), (117, (-0.45, -0.35, 0.82)),
                    (200, (-0.60, -0.35, 0.72)), (330, (-0.50, 0.0, 0.86)), (600, 'idle')],
        'edge_r': [(0, (-0.10, 0.85, 0.50)), (33, (-0.20, -0.05, 0.98)), (67, (-0.35, -0.92, 0.20)), (117, (-0.55, -0.80, -0.30)),
                   (200, (-0.45, -0.85, -0.30)), (330, (-0.30, -0.95, 0.0)), (600, 'idle')],
        'shoulder_l': [(0, (16, 2)), (90, (-10, 0)), (330, (-6, 0)), (600, 'idle')],
        'hand_l': [(0, (-0.16, 1.28, 0.52)), (90, (-0.44, 1.10, 0.16)), (200, (-0.48, 1.06, 0.06)), (600, 'idle')],
        'elbow_l': [(0, 'idle'), (90, (-0.7, -0.2, -0.7)), (330, (-0.7, -0.3, -0.6)), (600, 'idle')],
        'blade_l': [(0, (0.45, 0.65, 0.60)), (90, (-0.20, 0.45, 0.87)), (330, (-0.15, 0.45, 0.87)), (600, 'idle')],
        'edge_l': [(0, (0.25, -0.70, 0.65)), (90, (-0.30, -0.85, 0.40)), (330, (-0.20, -0.88, 0.40)), (600, 'idle')],
        'step_r': [(0, (8, 6)), (80, (4, 28)), (180, (4, 30)), (420, 'idle')],
    },
}

# ---- the reel: one whole turn off the ground, both blades flung out ----
reel = {
    'fps': 60, 'length': 800, 'strike': 67,
    'shots': (0, 33, 67, 117, 167, 217, 267, 333, 400, 467, 600, 800),
    'keys': {
        'spin': [(0, (-14,), 'drop'), (50, (14,), 'even'), (290, (334,)), (350, (360,))],
        'hips': [(0, (0.0, -0.11, 0.0)), (60, (0.0, 0.02, 0.03)), (190, (0.0, 0.14, 0.02)), (320, (0.0, 0.02, 0.0)), (400, (0.0, -0.17, 0.0)),
                 (480, (0.0, -0.19, 0.0)), (800, 'idle')],
        'hips_turn': [(0, (16, 6, 0)), (190, (8, -2, 4)), (400, (14, 8, 0)), (800, 'idle')],
        'chest_turn': [(0, (26, 12, 0), 'whip'), (90, (-8, 0, 6)), (300, (-14, 4, 8)), (420, (-18, 18, 2)), (520, (-12, 18, 0)), (800, 'idle')],
        'head_turn': [(0, (-10, 4, 0)), (120, (-14, 2, 0)), (330, (-8, 6, 0)), (480, (0, 10, 0)), (800, 'idle')],
        'shoulder_r': [(0, (6, 0)), (90, (-4, 10)), (330, (-2, 8)), (800, 'idle')],
        'shoulder_l': [(0, (6, 0)), (90, (-6, 10)), (330, (-4, 8)), (800, 'idle')],
        'hand_r': [(0, (0.30, 1.14, 0.34)), (60, (0.64, 1.34, 0.34)), (200, (0.76, 1.42, 0.12)), (330, (0.68, 1.28, 0.22)),
                   (430, (0.30, 1.08, 0.52)), (540, (0.20, 1.02, 0.46)), (800, 'idle')],
        'hand_l': [(0, (-0.10, 1.16, 0.44)), (60, (-0.58, 1.28, 0.26)), (200, (-0.74, 1.34, -0.06)), (330, (-0.72, 1.24, -0.04)),
                   (430, (-0.56, 1.08, 0.04)), (540, (-0.48, 1.06, 0.16)), (800, 'idle')],
        'elbow_r': [(0, 'idle'), (90, (0.5, -0.8, -0.3)), (330, (0.6, -0.7, -0.4)), (800, 'idle')],
        'elbow_l': [(0, 'idle'), (90, (-0.5, -0.8, -0.3)), (330, (-0.6, -0.7, -0.4)), (800, 'idle')],
        # the right cuts with its edge, the left trails its own round
        'blade_r': [(0, (0.10, 0.30, 0.95)), (60, (0.75, 0.10, 0.65)), (200, (0.93, 0.15, 0.30)), (330, (0.85, 0.05, 0.50)),
                    (430, (0.0, 0.0, 1.0)), (540, (-0.35, 0.10, 0.93)), (800, 'idle')],
        'edge_r': [(0, (-0.30, -0.85, 0.35)), (60, (-0.55, -0.40, 0.72)), (200, (-0.25, -0.30, 0.92)), (330, (-0.45, -0.35, 0.80)),
                   (430, (-0.85, -0.50, 0.0)), (540, (-0.55, -0.80, -0.10)), (800, 'idle')],
        'blade_l': [(0, (0.30, 0.35, 0.88)), (60, (-0.80, 0.15, 0.55)), (200, (-0.96, 0.20, 0.10)), (330, (-0.96, 0.10, 0.20)),
                    (430, (-0.75, 0.10, 0.65)), (540, (-0.40, 0.30, 0.86)), (800, 'idle')],
        'edge_l': [(0, (0.10, -0.90, 0.35)), (60, (-0.50, -0.55, -0.65)), (200, (-0.15, -0.60, -0.78)), (330, (-0.20, -0.60, -0.76)),
                   (430, (-0.55, -0.70, -0.45)), (540, (-0.30, -0.92, 0.15)), (800, 'idle')],
        # both feet leave the floor and land in the stance
        'foot_r': [(0, (0.02, 0.025, -0.04)), (40, (0.02, 0.07, -0.03)), (180, (0.0, 0.26, -0.11)), (300, (0.02, 0.09, -0.06)), (365, 'idle')],
        'foot_l': [(0, (-0.04, 0.015, 0.01)), (40, (-0.04, 0.06, 0.01)), (180, (-0.01, 0.22, -0.02)), (300, (-0.04, 0.07, 0.01)), (355, 'idle')],
        'step_r': [(0, (8, 20)), (60, (7, 50)), (190, (5, 55)), (330, (7, 25)), (400, 'idle')],
        'step_l': [(0, (10, 10)), (60, (10, 45)), (190, (10, 40)), (320, (10, 20)), (375, (10, 0))],
    },
}

# ---- the guard: both blades snapped across before the face ----
guard = {
    'fps': 60, 'length': 900, 'strike': 67,
    'shots': (0, 17, 33, 50, 67, 100, 167, 300, 450, 600, 750, 900),
    'keys': {
        'hips': [(0, (0.0, -0.09, 0.04), 'whip'), (80, (0.0, -0.17, -0.05)), (150, (0.0, -0.18, -0.055)), (480, (0.0, -0.17, -0.05)),
                 (900, 'idle')],
        'hips_turn': [(0, (12, 5, 0), 'whip'), (80, (14, 4, 0)), (480, (14, 4, 0)), (900, 'idle')],
        'chest_turn': [(0, (8, 8, 0), 'whip'), (80, (2, 13, 0)), (150, (2, 15, 0)), (480, (2, 13, 0)), (900, 'idle')],
        'head_turn': [(0, (0, 5, 0)), (80, (0, 12, 0)), (480, (0, 11, 0)), (900, 'idle')],
        **both('shoulder', [(0, (2, 2), 'whip'), (80, (16, 10)), (480, (15, 9)), (900, 'idle')]),
        'hand_r': [(0, (0.46, 1.12, 0.30)), (33, (0.36, 1.26, 0.44)), (67, (0.13, 1.33, 0.50)), (120, (0.115, 1.32, 0.47)),
                   (480, (0.125, 1.31, 0.48)), (650, (0.26, 1.16, 0.38)), (900, 'idle')],
        'hand_l': [(0, (-0.44, 1.14, 0.34)), (33, (-0.34, 1.26, 0.48)), (67, (-0.13, 1.31, 0.56)), (120, (-0.115, 1.30, 0.53)),
                   (480, (-0.125, 1.29, 0.54)), (650, (-0.24, 1.18, 0.46)), (900, 'idle')],
        **both('elbow', [(0, (0.85, -0.4, -0.3)), (70, (0.75, -0.65, 0.0)), (480, (0.75, -0.65, 0.0)), (900, 'idle')]),
        **both('blade', [(0, (0.40, 0.50, 0.77)), (33, (0.10, 0.80, 0.60)), (67, (-0.62, 0.76, 0.20)), (120, (-0.66, 0.73, 0.16)),
                         (480, (-0.64, 0.74, 0.18)), (650, (-0.40, 0.65, 0.65)), (900, 'idle')]),
        **both('edge', [(0, (-0.05, -0.80, 0.60)), (33, (-0.10, -0.55, 0.83)), (67, (0.05, -0.20, 0.98)), (480, (0.05, -0.20, 0.98)),
                        (650, (0.0, -0.65, 0.75)), (900, 'idle')]),
        'tremor': [(0, (0, 0)), (67, (0, 0)), (90, (3.0, 0)), (260, (0, 0))],
    },
}

# ---- the call: shadow gathered low between the crossed blades, then thrown open ----
CALL = {
    'hips': (0.0, -0.17, -0.03), 'hips_turn': (12, 6, 0), 'chest_turn': (4, 24, 0), 'head_turn': (0, 16, 0),
    'shoulder_r': (14, 4), 'shoulder_l': (14, 4),
    'hand_r': (0.17, 1.02, 0.44), 'hand_l': (-0.17, 1.00, 0.50),
    'elbow_r': (0.85, -0.2, -0.2), 'elbow_l': (-0.85, -0.2, -0.2),
    'blade_r': (-0.72, -0.10, 0.68), 'blade_l': (0.72, -0.10, 0.68),
    'edge_r': (-0.35, -0.88, -0.30), 'edge_l': (0.35, -0.88, -0.30),
}
call_charge = {
    'fps': 30, 'length': 1650, 'hold': (400, 1500),
    'shots': (0, 100, 200, 300, 400, 775, 1150, 1500),
    'keys': {**{channel: [(0, 'idle'), (380, value)] for channel, value in CALL.items()},
             'tremor': [(0, (0, 0)), (300, (0, 0)), (400, (3.0, 1))]},
}
call_release = {
    'fps': 60, 'length': 800, 'strike': 67,
    'shots': (0, 17, 33, 50, 67, 100, 167, 267, 400, 533, 667, 800),
    'keys': {
        'hips': [(0, CALL['hips'], 'whip'), (80, (0.0, -0.03, 0.04)), (160, (0.0, -0.02, 0.05)), (360, (0.0, -0.04, 0.03)), (800, 'idle')],
        'hips_turn': [(0, CALL['hips_turn'], 'whip'), (80, (10, -2, 0)), (360, (10, 0, 0)), (800, 'idle')],
        'chest_turn': [(0, CALL['chest_turn'], 'whip'), (80, (2, -8, 0)), (160, (2, -13, 0)), (360, (2, -9, 0)), (800, 'idle')],
        'head_turn': [(0, CALL['head_turn']), (90, (0, 0, 0)), (360, (0, 2, 0)), (800, 'idle')],
        **both('shoulder', [(0, (14, 4), 'whip'), (80, (-12, 8)), (360, (-10, 6)), (800, 'idle')]),
        'hand_r': [(0, CALL['hand_r']), (33, (0.36, 1.10, 0.48)), (67, (0.60, 1.18, 0.30)), (130, (0.67, 1.16, 0.16)), (360, (0.64, 1.12, 0.17)),
                   (800, 'idle')],
        'hand_l': [(0, CALL['hand_l']), (33, (-0.36, 1.10, 0.52)), (67, (-0.60, 1.19, 0.32)), (130, (-0.67, 1.17, 0.18)), (360, (-0.64, 1.13, 0.19)),
                   (800, 'idle')],
        **both('elbow', [(0, (0.85, -0.2, -0.2)), (80, (0.5, -0.7, -0.5)), (360, (0.5, -0.7, -0.5)), (800, 'idle')]),
        **both('blade', [(0, (-0.72, -0.10, 0.68)), (33, (0.10, -0.05, 0.99)), (67, (0.75, -0.05, 0.65)), (130, (0.90, 0.0, 0.43)),
                         (360, (0.86, 0.02, 0.50)), (600, (0.30, 0.25, 0.92)), (800, 'idle')]),
        **both('edge', [(0, (-0.35, -0.88, -0.30)), (33, (0.35, -0.93, 0.0)), (67, (0.50, -0.80, -0.30)), (130, (0.30, -0.85, -0.45)),
                        (360, (0.30, -0.88, -0.35)), (600, (0.05, -0.96, 0.25)), (800, 'idle')]),
    },
}

CLIPS = {
    'Dagger_Idle': relaxed, 'Dagger_Ready': ready, 'Dagger_Rest': rest,
    'Dagger_To_Ready': to_ready, 'Dagger_To_Idle': to_relaxed,
    'Dagger_Draw': draw, 'Dagger_Draw_Ready': draw_ready, 'Dagger_Stow': stow,
    'Dagger_Jump': jump, 'Dagger_Jump_Start': jump_start, 'Dagger_Jump_Land': land, 'Dagger_Ready_Land': ready_land,
    'Dagger_Slash_Right': slash_right, 'Dagger_Slash_Left': slash_left, 'Dagger_Slash_Both': slash_both,
    'Dagger_Finisher': finisher, 'Dagger_Toss': toss, 'Dagger_Reel': reel, 'Dagger_Guard': guard,
    'Dagger_Call_Charge': call_charge, 'Dagger_Call_Release': call_release,
}

# ---- the kit's own gaits, the body over them carrying the daggers ----
# The legs and hips stay the kit's. Each hand is keyed from the chest joint (right, up, forward), in the
# chest's own turn, the left hand's numbers written as the right's. Over a stride a hand swings from `back`
# past `by` to `fore` and home: the right is at `fore` at the share `beat` of the loop, the left half a loop
# later. `lean` bends the spine (yaw, pitch, roll); `twist` turns it with the swing, against the hips, and
# `bob` nods it twice a stride (degrees). The face stays level.


def hold(hand, blade, edge, elbow):
    """One hand of a carry, the right one's numbers."""
    return {'hand': hand, 'blade': blade, 'edge': edge, 'elbow': elbow}


def left(right):
    return {name: (-v[0], *v[1:]) for name, v in right.items()}


# The run: the arms drive. A fist swings from behind the hip, its blade level, to before the chest, the blade
# up ahead of it.
RUN = {
    'back': hold((0.32, -0.33, -0.24), (0.16, 0.00, 0.99), (0.05, -1.00, 0.00), (0.35, 0.10, -0.95)),
    'by': hold((0.34, -0.42, 0.03), (0.20, 0.28, 0.94), (0.02, -0.95, 0.28), (0.45, -0.10, -0.90)),
    'fore': hold((0.17, -0.21, 0.31), (0.12, 0.78, 0.62), (-0.35, -0.50, 0.80), (0.60, -0.75, -0.20)),
}
# Sideways and back: the stance's own arms, looser: the right blade low, the left before the chest.
LOW = {
    'back': hold((0.36, -0.40, -0.08), (0.14, 0.20, 0.97), (0.05, -0.97, 0.20), (0.60, -0.10, -0.80)),
    'by': hold((0.37, -0.41, 0.00), (0.16, 0.28, 0.95), (0.05, -0.95, 0.28), (0.60, -0.15, -0.78)),
    'fore': hold((0.35, -0.37, 0.10), (0.18, 0.36, 0.91), (0.02, -0.92, 0.36), (0.60, -0.20, -0.75)),
}
GUARD = {
    'back': hold((0.20, -0.22, 0.30), (0.30, 0.62, 0.72), (-0.45, -0.45, 0.70), (0.85, -0.50, -0.10)),
    'by': hold((0.18, -0.18, 0.34), (0.30, 0.66, 0.68), (-0.50, -0.38, 0.70), (0.88, -0.45, -0.05)),
    'fore': hold((0.15, -0.15, 0.38), (0.30, 0.70, 0.64), (-0.55, -0.30, 0.70), (0.90, -0.40, 0.00)),
}
GAITS = {
    'Move_Forward': {'r': RUN, 'l': RUN, 'lean': (0, 11, 0), 'twist': 5, 'bob': 1.5, 'beat': 0.79},
    # the kit's run backwards in time, so the swing's beat is mirrored too
    'Move_Backward': {'r': LOW, 'l': GUARD, 'lean': (8, 2, 0), 'twist': 4, 'bob': 1.5, 'beat': 0.21},
    'Strafe_Left': {'r': LOW, 'l': GUARD, 'lean': (4, -3, 0), 'twist': 6, 'bob': 2.5, 'beat': 0.55},
    'Strafe_Right': {'r': LOW, 'l': GUARD, 'lean': (4, -3, 0), 'twist': 6, 'bob': 2.5, 'beat': 0.05},
}

# The library, in the order of arena-client's `Clip`.
ORDER = ('Dagger_Idle', 'Dagger_Ready', 'Dagger_Rest', 'Dagger_To_Ready', 'Dagger_To_Idle',
         'Dagger_Draw', 'Dagger_Draw_Ready', 'Dagger_Stow',
         *(f'Dagger_{name}' for name in GAITS), 'Dagger_Jump', 'Dagger_Jump_Start', 'Dagger_Jump_Land', 'Dagger_Ready_Land',
         'Dagger_Slash_Right', 'Dagger_Slash_Left', 'Dagger_Slash_Both', 'Dagger_Finisher', 'Dagger_Toss',
         'Dagger_Reel', 'Dagger_Guard', 'Dagger_Call_Charge', 'Dagger_Call_Release')
