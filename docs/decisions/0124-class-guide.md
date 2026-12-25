# ADR 0124: Class guide screen

Changed by [ADR 0192](0192-one-home-for-each-thing.md) (2026-12-24): the guide is a tab of the Character window, without Previous, Next and its own list.

Date: 2026-12-13. **Status: proposed (implemented on `auto/class-guide`, slice 2.5 of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)); the look is pending the user's review ([UI-REVIEW.md](../UI-REVIEW.md)).** Builds on [ADR 0091](0091-class-kits-and-tunable-combat-data.md) (class colours), [ADR 0092](0092-combat-data-files.md) (class data files), [ADR 0097](0097-class-choice.md) (the class picker, which deferred this guide), [ADR 0099](0099-melee-auto-attacks.md) (test fixtures), [ADR 0112](0112-stealth.md) (hidden units), [ADR 0120](0120-icon-ids-and-the-icon-pipeline.md) (icons) and [ADR 0121](0121-tooltips-from-data.md) (tooltips from data). Answers part of [GAME.md](../GAME.md) question 5: how players learn the kits, and what beat them.

## Context

Each class file in `docs/classes/` describes its role, its resource, how it plays (opener, burst window, defensive trade, reset), its strengths and weaknesses and how to beat it, but nothing of that reached the game. The class data had a `guide` string per class holding "TODO(Phase 3)". Nine kits of about twenty abilities each are hard to learn from tooltips alone, and a player who lost to a class had no way to read what it does.

## Decision

### Data (Lane A)

- **A `[guide]` table per class file** replaces the `guide` string (`GuideData`, `deny_unknown_fields`): `role`, `resource`, `opener`, `burst`, `defensive`, `reset` (text) and `strengths`, `weaknesses`, `counterplay` (lists of points), plus `checked`.
- **Validated at load:** each text part at most 240 characters (`MAX_GUIDE_TEXT_CHARS`), each list at most 4 points (`MAX_GUIDE_POINTS`) of at most 100 characters (`MAX_GUIDE_POINT_CHARS`), no blank point; every part filled on a playable class; empty parts allowed on a class whose kit is not built (`playable = false`). Limits are display limits of the guide window, not balance, so they stay in the loader beside `MAX_SUMMARY_CHARS`.
- **`checked`** (default `false`) says the text was checked against the abilities the file gives the class (Phase 3 step f sets it). Until then the guide describes the kit planned in the class file, and the window says so. Only a playable class may say `true`; the two test classes, whose short guides describe their own test kits, do.
- **Text for all nine roster classes now.** Each guide is shortened from its class file (Identity, Resource, Gameplay loop, Strengths, weaknesses and counterplay), faithful to it and adding no design. Authoring them ahead of the kits means Phase 3 checks rather than writes them (recipe steps a and f), and the guide has something to show for the classes the picker already lists as "In development". The PlagueDoctor's guide describes its designed kit while it still plays the shared four-spell kit; `checked = false` makes the window say so.
- **Carried to the page:** each `ClassRow` of the generated table gains `guide` (`ClassGuide` in `spells.d.ts`), and `spell_tables.rs` tests that every class row carries its guide whole.

### Screen (Lane B)

- **A "Class guide" window in the dock** (`features/class-guide/`), the dock's size and place, non-modal (its buttons leave the keys with the game, like Spells). It shows one class: the name in the class colour (the heading's text colour), "In development" for a class without its kit, the role and resource line, the summary, a note when the text describes the planned kit, then Role, Resource, How to play (Opener, Burst window, Defensive trade, Reset), Strengths, Weaknesses, How to beat it, and Abilities: every ability of the kit (shared ones included) with its icon or symbol and its tooltip from data (ADR 0121) filled at that class's own pool, facts block and all. Parts a class in development has not written are left out; its abilities read "Its abilities arrive with its kit."
- **Passives and emblem** (added in Phase 3 Gladiator step d, [ADR 0120](0120-icon-ids-and-the-icon-pipeline.md)'s amendment): after Abilities, a Passives section lists the class's `[[passives]]` (its includes' first) with their icons, or the ◈ symbol, names and, since 2026-12-25, what each does ([ADR 0121](0121-tooltips-from-data.md) as amended); the header shows the class emblem once prepared. A weapon class's swing passive (the Gladiator's Two-Handed Arc) is its `[auto_attack]`, not a `[[passives]]` entry, so the guide does not list it: its icon (`attack.icon_id`) shows on the action bar's attack slot.
- **Class colour without a stripe:** the name is drawn in the class colour and the window's border is tinted with it on all four sides (a black stone border mixed with the swatch), never a one-edge accent. Palette swatches only, sans-serif, square icon frames and square list markers (no circles), no portrait, no brown.
- **Which classes:** exactly the classes the class picker shows (the roster by role, in development or not, then the test kit), in its order; a test fixture (`test_melee`) is never listed, and opening the guide on one shows nothing.
- **Navigation:** Previous and Next buttons (wrapping round) and a list of the classes by role at the foot of the window. **Closing:** its × button or Escape (the dock's windows close on Escape before the game menu opens).
- **Over the custom lobby and the scoreboard:** both close the dock's windows as they open. A guide opened while one is up (from the lobby's class picker, or a death recap over the scoreboard) is drawn above it (`.window-dock.raised`, between the scoreboard and the death recap), Escape closes the guide before the lobby, and the guide closes with the lobby or scoreboard instead of staying behind in the dock.
- **Opened from:**
  - the **class picker** (the Play window's Class tab and the custom lobby's "Change class"): a button under the picker opens the chosen class's guide;
  - the **spellbook**: a "Class guide" button under the spells opens the player's own class;
  - a **unit's menu**: "Class guide" opens that unit's class, so a player can read what an enemy plays. Right-click on the target, focus or a team frame opens the menu as before; **Shift+right-click** on an arena (enemy) frame or an enemy nameplate now opens it too, while a plain right-click there still focuses. The engine already names each unit's class; the page now keeps it on the unit (`Entity.classId`). Not offered for a unit hidden from the player (stealth) or a test fixture;
  - the **death recap**: a "Class guide" button on the killing-blow line opens the killer's class (a summon's owner's), so a player can read what beat them; none for a killer hidden from the reader, a test fixture or a unit the roster no longer has. The recap's killing blow now carries the dealer's actor.

## Consequences

- The data format changes (`guide` is a table); no rules, wire or protocol change. `DATA_VERSION` changes with the class files.
- Phase 3 recipe: step a keeps the guide (already written); step f checks it against the built kit, corrects what the build changed and sets `checked = true`.
- Not done here (deferred): a guide entry on the scoreboard's rows; class emblems in the header (with the class emblem icons, Phase 3 step d; since done, [ADR 0120](0120-icon-ids-and-the-icon-pipeline.md)'s amendment); passives listed apart from abilities (passives have no text field yet, ADR 0121; since Gladiator step d they are listed by icon and name after the abilities, still without text); passives in the spellbook (deferred: the guide lists them; the spellbook lists only what can be dragged onto a bar); a key binding to open the guide.

## Alternatives considered

- **One free-text `guide` string:** simplest, but the screen could not head its sections, the loader could not require them, and lengths could not be checked per part.
- **Guide text only for playable classes:** less to keep in step while kits are built, but the picker already lists the other eight, and Phase 3 would have to write nine guides instead of checking them.
- **A modal dialog:** blocks the game while reading; a dock window lets a player read between rounds without leaving the arena.
- **A guide button on each picker entry:** the entries are radio buttons; a nested control would break the radio group's keys.
