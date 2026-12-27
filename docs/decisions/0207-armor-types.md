# ADR 0207: Four armor types, for looks only

Date: 2026-12-27. **Status: accepted** by the user on 2026-12-27 ("table is good, looks only").

## Context

Every class gets a starting set of gear. Players should tell classes apart by outline before they see detail, and sets of one kind should share their base materials, so that each new set is not started from nothing.

## Decision

| Class | Armor | Look |
|---|---|---|
| Gladiator | Plate | scarred plate, the only class in full plate |
| Sunwarden | Mail | soot-black chain and scale under a smith's apron |
| Tidesinger | Mail | light, wet-looking scales over flowing cloth |
| Nightblade | Leather | quiet and close-fitting, little armor |
| Wildkeeper | Leather | hides, bark and moss |
| PlagueDoctor | Leather | long waxed coat, mask and gloves |
| Bloodbinder | Cloth | wrapped robes with red cords, bare forearms |
| Necromancer | Cloth | heavy, ragged grave robes with some bone |
| Riftcaller | Cloth | a sharp, layered battle robe with metal clasps |

- **Looks only.** The armor type changes no health, defense, damage or speed, and no rule reads it. Gear stays free of power ([ADR 0087](0087-hub-and-arena-progression.md)).
- **Outline by type.** Plate is broad and hard-edged, mail is heavy and hangs, leather is slim, cloth is long and moves.
- **Shared materials by type, own colors and shapes by class.** A set is designed as one whole outfit on the game's own body before any piece is built.
- The Gladiator's starting set is plate over a leather coat, accepted as a humble first set. Later Gladiator sets are fuller plate.
- **Build order:** plate, leather (Nightblade first, whose animations are finished), mail, cloth.

## Consequences

Cloth comes last because long robes must move with the legs, which the character kits cannot do yet. Which types a class may wear in a later wardrobe is not decided here.
