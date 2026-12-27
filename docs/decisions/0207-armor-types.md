# ADR 0207: Four armor types, for looks only

Date: 2026-12-27. **Status: accepted** by the user on 2026-12-27 ("table is good, looks only").

## Context

Every class gets a starting set of gear. Players should tell classes apart by outline before they see detail, and sets of one kind should share their base materials, so that each new set is not started from nothing.

## Decision

| Class | Armor | Look |
|---|---|---|
| Gladiator | Plate | scarred plate, the only class in full plate |
| Sunwarden | Mail | soot-dark mail under a burnt orange tabard with a black sun |
| Tidesinger | Mail | sea-green bronze mail with sailcloth, rope and small bells |
| Nightblade | Leather | quiet and close-fitting, little armor |
| Wildkeeper | Leather | hides, bark and moss |
| PlagueDoctor | Leather | long waxed coat, mask and gloves |
| Bloodbinder | Cloth | black and red wraps with red cords, bare forearms |
| Necromancer | Cloth | heavy, ragged grave robes with some bone |
| Riftcaller | Cloth | a sharp, layered battle robe with metal clasps |

- **Looks only.** The armor type changes no health, defense, damage or speed, and no rule reads it. Gear stays free of power ([ADR 0087](0087-hub-and-arena-progression.md)).
- **Outline by type.** Plate is broad and hard-edged, mail is heavy and hangs, leather is slim, cloth is long and moves.
- **Shared materials by type, own colors and shapes by class.** A set is designed as one whole outfit on the game's own body before any piece is built.
- The Gladiator's starting set is plate over a leather coat, accepted as a humble first set. Later Gladiator sets are fuller plate.
- **Build order:** plate, leather (Nightblade first, whose animations are finished), mail, cloth.

## Starting sets

Picked by the user on 2026-12-27, each with a head piece: Gladiator "Pitwarden", Sunwarden "Ashen Penitent", Tidesinger "Drowned Bell", Nightblade "Hushed Hide", Wildkeeper "Barkhide", PlagueDoctor "Pestwarden", Bloodbinder "Red Oath", Necromancer "Gravekeeper", Riftcaller "Seamcutter". The names are working names. The pictures were made with Meshy (nano-banana-pro) and are kept outside Git.

## Every slot can be hidden

Decided by the user on 2026-12-27: a player can set each armor slot to "hidden", not only the head. The item stays worn; only its look is gone. So:

- Hidden is a setting per slot, kept apart from what is worn, saved with the character's look and seen by everyone.
- Every piece must look right with any other piece hidden: it closes its own edges and never relies on a neighbor to cover a hole. The body's base clothing shows underneath.
- A piece hides only the body parts it covers itself, so hiding it brings them back (hair and ears under a helmet too).
- A set is checked with each slot hidden in turn.

## Weapons

Decided by the user on 2026-12-27.

- **A weapon cannot be hidden.** Players will be able to change which one they hold later.
- **What a class may hold:** Nightblade one-handed; Gladiator and Sunwarden two-handed; the six casters anything, for looks only.
- **Starting weapons:** Gladiator and Nightblade keep the greatsword and the paired blades they have. Sunwarden a two-handed hammer with a sun on its head, Tidesinger a bell staff, Wildkeeper a grown crook, PlagueDoctor a vial cane, Bloodbinder a great needle, Necromancer a field scythe, Riftcaller a split staff.
- **The Sunwarden swings like a two-handed weapon** (the user, 2026-12-27): every 3 s for 900 and 9 Zeal, before every 1 s for 300 and 3 Zeal. The same a second, in heavier blows (`sunwarden.toml`, branch `feat/sunwarden-two-handed`).

## Consequences

Cloth comes last because long robes must move with the legs, which the character kits cannot do yet. Which types a class may wear in a later wardrobe is not decided here.
