# ADR 0083: The Tourney Field, a second zone outside the South Gate

Date: 2026-12-09. **Status: proposed (implemented on `feat/hub-buildings`, pending the user's browser review)**. Builds on [ADR 0081](0081-hub-town-master-plan.md) (the hub town), [ADR 0072](0072-black-stone-town-wall.md) (the town wall) and [ADR 0082](0082-hub-models-share-textures.md) (shared textures).

Revised by [ADR 0084](0084-open-town-and-back-wards.md): the camp is walkable inside a palisade, the tents are dressed in heavy canvas and embroidered trim, and the training dummy replaces the armour stands.

## Context

The overnight mission's stretch goal: once the hub town was finished, use the procedural pipeline to block out and stylize a second themed zone next to it, verified and committed the same way as the districts.

- **What was outside the town.** Grass ran to the horizon round the town wall. A cobbled road already left the wall's south side and ran 130 m to the horizon, but nothing could reach it, since the wall was closed and the South Gate was sealed.
- **What a separate world would need.** A separate map would need a new world on the world server, a choice of instance by the door and a way to travel between worlds: product decisions for the user.
- **What an adjacent zone needs.** A zone joined to the hub needs only what the districts already use: walkable areas in the town plan, procedural models and a gap in the wall.

## Decision

The second zone is the **Tourney Field**, an adjacent zone of the hub world outside the town wall, reached through the South Gate.

- **The gate opens.**
  - The South Gate moves into the line of the wall: its gate block fills a 13.2 m gap in the wall's south side (`GATE_HALF`), and its towers wrap the wall's ends.
  - Its round-arched passage now runs through the block. The ironbound gates stand open against the passage walls, and the portcullis stays raised.
  - Both faces carry lining stones, banners and lanterns.
  - Its plan gains the passage as a room and a doorway at each end. A gate warden stands on each side.
- **The wall.** The client builds the wall and its camera boxes from five runs, two on the south side. `buildings.json` marks the gatehouse `"gate": true`.
- **The wall test.** It now asks:
  - bodies keep 2 m from every run;
  - each building stands wholly inside the wall or wholly outside it;
  - exactly one building, the gate, stands in the gap, and its towers cover the wall's ends.
- **The zone** (`town.json`):
  - **Tourney Road:** cobbled, from the gate to the field, on the existing road south.
  - **The field:** sand, 60 × 56 m (x −30 to 30, z 140 to 196).
  - **Buildings round the edges:**
    - **north:** the enterable champion's pavilion, west of the road, and two pavilions east of it;
    - **east:** the grandstand, facing west (lit by the south-west sun);
    - **west and south:** six more pavilions.
  - **On the field:**
    - the lists: a 36 m tilt barrier down the middle and lance racks at its ends;
    - an archery range of three butts;
    - two food stalls, and benches facing the lists;
    - braziers at the corners;
    - banner poles where the road enters, and a roster board (the guild's notice board).
- **New models** (`scripts/hub/districts/tourney.py`):
  - **Pavilion tents:** `pavilion-tent-red`, `-blue` and `-gold`. Each is a round pavilion: a drum of striped canvas pegged into the ground, a cone roof with a gilt finial and a forked pennant, a scalloped valance, guy ropes to stakes and a laced door flap. Sealed.
  - **`champions-pavilion`** (enterable): a 12 × 9 m marquee of striped canvas on a plank deck with a skirting into the ground.
    - Outside: two masts through the ridge carry gilt finials and pennants, and the door flaps are tied back under a crest.
    - Inside: plate armour on two stands, a sword rack, a cot and a chest, a table with benches, a brazier between the masts, banners, shields and lamps hung from the ridge.
    - Its walls are 4.4 m, the ridge 7.6 m and the doorway 3.6 × 3.9 m.
    - Anchors: the armourer, a customer, the table, the brazier.
  - **`tourney-grandstand`**: four tiers of plank benches on a boarded frame under a sloping striped canopy, with a valance and pennants. A raised, gilt-edged royal box in the middle is hung with the town's banners. Anchor: the herald.
  - **Props:** `tilt-barrier` (anchor: the lists marshal), `lance-rack`, `archery-butt` (anchor: an archer's mark), `camp-brazier`.
  - **Canvas** is the `plaster` role wearing the library's `canvas` set (cream), striped with the palette's `cloth` colour.
- **New parts:**
  - `canvas_ring`: thin canvas gores round an axis (drum, frustum or cone), each a colour in turn. Alternate gores' ends stand 4 mm apart, so neighbours never share a plane.
  - `valance` and `straight_valance`: scalloped valances.
  - `pennant`, `brazier`, `kite_shield`, `armour_stand`, `sword_rack`.

## Consequences

- **Players can leave the town.** The rules walk the gate's passage like any doorway. Every area, the field and the pavilion included, stays reachable from the arrivals (the rules test checks).
- **The town's shape.** The wall is no longer closed. Its south side is the only way out, and the gate's towers and block keep the camera out of the gap's sides.
- **Data only.** The zone's areas and placements are data. The client's wall code and its test changed, and no rules code did. Positions are 32-bit millimetres, so the field's 200 m from the fountain is far inside the range.
- **Not a separate world.** The zone shares the hub instance: its players, chat and training enemies. A separate map (its own world, travel and instance choice) is left for the user to decide.
