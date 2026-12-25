# ADR 0198: Interface text, its voice and its words

Date: 2026-12-25. **Status: accepted in principle at the user's request 2026-12-24; result pending the user's review.**

## Context

The interface had grown long and uneven: hints that repeated their button, notes about how the game works inside, three words for one thing and two spellings. The user asked for every text to be read again and shortened. An audit of the whole interface listed each text, and the user accepted most of its proposals.

## Decision

### Voice guide

Every text a player reads keeps to this, in the page, the engine and the data.

1. **A text must do a job.** If the label, icon, layout or the control itself already says it, there is no text. A tooltip that repeats its button is deleted.
2. **Labels over sentences.** "Loading", not "Loading your matches."
3. **Sentence case** for titles, buttons, columns and options. Capitals only for names: classes, spells, resources, Marks, Glory, Materials, Tear, Ghoul, the Veil.
4. **Full stop** after a sentence (it has a verb and stands alone). None after labels, buttons, statuses, column heads or cast errors.
5. **Say what is wrong, then what to do**, only if there is something to do. "Leave your custom lobby to queue."
6. **No** apologies, "please", "at the moment", "currently", exclamation marks, first person, or explanations of how the game works inside.
7. **Never shown to a player:** seat, ticket, matchmaker, kit, engine, snapshot, build, JSON, HTTP codes, WebGL, WebGPU, procedural, anchor, modifier, WorkOS (privacy notice excepted).
8. **American spelling:** color, gray, center, behavior, canceled, offense, stabilize.
9. **Numbers** are digits: "3 enemies". A space before the unit: "5 s", "20 m". None before %. Ranges use an en dash: "3–16".
10. **Punctuation:** `·` joins short facts, a colon joins a label and its value, `→` is for a menu path. No em dashes.
11. **Spell tooltips** start with the effect in the third person ("Deals", "Heals", "Stuns") and hold only what the facts under them do not: no range, cost, cast time or dispel type, no story. The name and the icon carry the flavor.

One wording per effect:

| Effect | Wording |
|---|---|
| Damage | Deals {damage} {category} damage. |
| Damage over time | Deals {per_tick} {category} damage {each} for {duration}, {total} in all. |
| Heal | Heals you or an ally for {heal}. |
| Shield | Absorbs {absorb} damage for {duration}. |
| Take less damage | You take {percent} less damage for {duration}. |
| Less healing | Reduces healing received by {percent} for {duration}. |
| Slow | Slows by {percent} for {duration}. |
| Freedom | Removes roots and slows. For {duration} you are immune to them and move {percent} faster. |
| Interrupt | Interrupts a cast and locks its school for {lockout}. |
| Control | Stuns / Roots / Fears / Silences / Disarms / Incapacitates … for {duration} |
| Knockback | Knocks back {area} by {distance}. |
| Resource gained | Builds {gain}. |

### Glossary, one word per thing

| Use | Not |
|---|---|
| party | group |
| invite (noun and verb) | invitation |
| player | fighter |
| enemy, ally (in a fight; an ally is never you: write "you or an ally") | opponent, friend, friendly target |
| Your team, Opponents (results) | |
| friend | only someone on the friends list |
| spell (buttons, windows, messages) | ability, except in class guides |
| action bar, slot | spell bar, assignment |
| key, keybindings | binding, chord, keybinds, capture |
| cooldown | recharging |
| match; round (the fight inside it) | network match |
| custom match (what is played), lobby (where players wait) | |
| queue, leave the queue | search, public queue |
| host | lobby host |
| launcher | launcher page, home screen |
| hub, arena, practice | town, practice mode |
| infusion, forge, title, dye, banner | glow, weapon glow |
| Materials, Marks, Glory | |
| crowd control; stun, incapacitate, fear, silence, root, disarm | control alone, blind |
| dispel (harmful, off an ally), purge (helpful, off an enemy) | strip |
| walls and pillars | blockers |
| canceled | cancelled |
| killing blow | kill |
| damage taken, healing taken | received (scores only) |
| log in, log out | sign in |

Standard messages, used everywhere they fit:

| Case | Text |
|---|---|
| Waiting for data | Loading |
| Data did not come | {Thing} could not be loaded. |
| Server not reached | The server could not be reached. |
| Too many requests | Too many requests. Try again in a moment. |
| Any other failure | Something went wrong. Try again in a moment. |
| Not logged in | Log in from the launcher to {do it}. |
| Blocked by a match | Not available during a match. |
| Blocked while spectating | Not available while spectating. |
| Nothing in a list | No {things} yet. |

### What went with the texts

- **Controls that did nothing of their own.** *Model detail* changed only stand-in figures seen when loading fails. The *Interface sounds* box did what volume 0 does: a device that had it unticked is moved to volume 0. *Interface scale* is in General only. *Inspect* returns when it works.
- **Repeats.** The launcher's welcome, the summary in the class guide, the "Shown as" line above the titles, the level meter in the Inventory (the Character window has it) and most hints on tabs.
- **Ruin reads "Damage"** ([ADR 0165](0165-ruin.md)); ids, code and data keep `ruin`.
- **Nothing drops that cannot be used** ([ADR 0090](0090-rewards-and-loot.md)): dyes, banners and spell looks stay in the catalogue and with their owners, and drop again once they can be worn. The chance of each rarity is unchanged, but fewer different items share it, so duplicates, and the Materials they turn into, come sooner.
- `/diagnostics` is for admins only.

### Kept, though short

- A refused cast says why. The guide's "say what to do" does not apply in a fight: there is no time to read it.
- Privacy facts. Only their wording changed.

## Consequences

- The page knows the engine's cast messages by their words (`web/src/runtime/cast-feedback.ts` and `crates/arena-client/src/lib.rs`): change both in one commit and rebuild the engine.
- `tests/unit/player-text.test.mjs` reads the page's texts for British spelling, "please", words of rule 7, em dashes and exclamation marks. It leaves out tools for admins and developers, and the words that are also everyday code ("kit", "build", "anchor"). It cannot tell a good text from a needless one, and does not read the engine or the data files.
- Texts of the admin panel, the map editor and the labs follow the guide where they are touched, not all at once.

## Alternatives considered

- **All texts in one file:** easier to read through, but a text belongs beside the control it explains, and there is one language.
- **A spelling checker as a dependency:** names of spells and places would drown its findings.
