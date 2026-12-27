"""The human female's right hand closed on a weapon's grip, for weapon_in_hand.py's stills: not what the game reads.

  python scripts/weapons/hold_of.py OUT_DIR WEAPON ...          # OUT_DIR/<weapon>.json
The fingers are bent by scripts/finished_kit/weapon_hold.py; the grip sits off the palm by what it is thicker than the
dagger's, for which that script's seat was found. Needs numpy, scipy and opencv, as that script does.
"""
import json
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'finished_kit'))
import weapon_hold as hold  # noqa: E402

out, *weapons = sys.argv[1:]
dagger, off = hold.Grip(hold.WEAPON), hold.SEAT['off']
for name in weapons:
    # One bar as thick as the grip: these shafts have too few vertices for weapon_hold.Grip's slices.
    doc, blob = hold.read_glb(str(Path(hold.ROOT, 'assets/weapons', name, name + '.glb')))
    at = np.concatenate([hold.accessor(doc, blob, p['attributes']['POSITION']) for m in doc['meshes'] for p in m['primitives']])
    grip = hold.Grip.__new__(hold.Grip); grip.y = dagger.y
    grip.r = np.full(len(grip.y), np.quantile(np.hypot(*at[np.abs(at[:, 1]) < .045][:, [0, 2]].T), .6))
    thicker = np.interp(0, grip.y, grip.r) - np.interp(0, dagger.y, dagger.r)
    hold.SEAT['off'] = off + 0.8 * thicker
    hand = hold.Hand('meshy-human-female', 'r'); seat = hand.seat()
    closed, notes = hold.fingers(hand, grip, seat)
    closed['thumb'] = hold.thumb(hand, grip, seat, closed)[0]
    bones = hand.bones({f: np.radians(a) for f, a in closed.items()})
    wrist = hand.rest[hand.index['hand_r']]
    fingers = {n: (np.linalg.inv(bones[hand.index[parent]]) @ bones[hand.index[n]]).tolist()
               for chain in hand.chain.values() for n, parent in zip(chain, ['hand_r', *chain])}
    place = np.linalg.inv(hand.socket) @ np.linalg.inv(wrist) @ seat
    Path(out, name + '.json').write_text(json.dumps({'seat': place.tolist(), 'fingers': fingers}))
    print(name, f'grip {2e3 * np.interp(0, grip.y, grip.r):.0f} mm, most pressed in {-min(v[2] for v in notes.values()):.1f} mm;',
          'gaps on the finger tips', [v[1][2] for v in notes.values()])
