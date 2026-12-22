# ADR 0164: Rites, player-written casting orders

Date: 2026-12-21. **Status: proposed** (the user's request of 2026-12-21; on `feat/rites`, pending human review, BROWSER.md item 104). Builds on [ADR 0007](0007-react-combat-ui.md) (profiles and action bar slots), [ADR 0058](0058-cast-buffer.md) (the cast buffer) and [ADR 0125](0125-attack-input-per-class.md) (how a plain slot aims). No protocol or rules change.

## Context

The user asked on 2026-12-21 for macros:

- "where you can edit the position on who you want the spell to go on ... it to go on the focus frame instead of the person you're targeting ... This also should apply to Arena 1, Arena 2, and Arena 3", and "party 1 and party 2 and self macros as well";
- a "cast sequence macro, which allows people to combine multiple spells together into one macro, or into one bind";
- "a modifier depending on the state of what the character is in. If the character state is in combat ... out of combat";
- "multiple lines to the macro for each ability. if the first ability cannot be used in the first line, that it should fail, because we don't want spells to be queued up and then immediately used the moment they're off cooldown, which could basically lead to people cheating and using like rotation bots";
- "You can use any syntax ... more human to read ... write instructions on the macro tab ... you don't even need to call it macros."

## Decision

### The name

They are called **rites**: a few written lines that perform a cast. The window is the Rites window, and the shared types are in `web/src/domain/rites/types.ts`.

### The language

A rite is plain words, one order per line (`web/src/domain/rites/language.ts`; its tests pin the exact spelling). Spells are named as the spellbook names them.

- **`cast <spell>`** casts one spell. **`cast <spell> at <unit>`** casts it at a named unit. Without `at`, the spell aims as the plain slot would: the current target, or the player for a friendly spell.
- **`sequence <spell>, <spell>, ...`** is a cast sequence of up to 8 steps. Each step may carry its own `at <unit>`. Each press casts the current step.
- **Reset clauses** on a sequence send it back to its first step:
  - `reset after <n> s`, after that long without a press;
  - `reset out of combat`, when the player leaves combat.
- **`when <condition> [and <condition>]`** (`if` means the same) ends a line and limits when it is chosen. The conditions are:
  - `in combat` and `out of combat` (the player's own combat state);
  - `<unit> exists` and `no <unit>`.
- **`# ...`** is a note, and a blank line is ignored.
- **Units:**
  - `target` and `focus`;
  - `me` or `self`;
  - `arena1`, `arena2`, `arena3`: the enemy players, in the order the arena frames list them;
  - `party1`, `party2`: the player's teammates, not the player.
- Each problem is reported with its line number (`RiteError`). A rite with errors does not cast. The Rites window shows the errors beside the text and holds written instructions with examples.

### The press rule (anti-automation)

These rules keep a rite a way of aiming, not a rotation bot:

- **Conditions read state, never readiness.** A line can ask about combat and which units exist. It cannot ask whether a spell is off cooldown, affordable or in range. A rite therefore cannot say "cast A if ready, else B".
- **The chosen line is final.** The first line, top to bottom, whose conditions all hold is the one pressed. If its spell cannot be cast now (cooldown, resource, range, a missing unit), the press fails with the usual error, and **no later line is tried**.
- **No cast buffer.** A rite's press is never held by the cast buffer (ADR 0058), so nothing waits to fire the moment a cooldown ends.
- **A sequence step moves only on a sent press.** A press that fails before it is sent leaves the step where it was, so the step cannot be advanced without casting.
- **One press, at most one spell.** A rite never casts two spells from one key press. Each cast needs its own press, as any slot does.

### Targeting

- The page resolves the named unit to an engine actor from the snapshot (focus, the arena order, the party order, the player). It sends the cast with that actor as **ABI field 26** (`InputState.requestCast(spell, targetActor)`; -1 means none).
- The engine casts at that actor **without changing the selection**: the target frame and the auto attack's target stay as they were.
- The network wire already carries a cast's target (`WireAction::Cast { spell, target }`, PROTOCOL.md), so there is **no protocol change and no rules change**. The server judges range, team, line of sight and everything else exactly as for any other cast.
- For the `in combat` and `out of combat` conditions, the snapshot the engine gives the page gains `player.inCombat`, read from the fighter's combat timer (protocol 35, [ADR 0112](0112-stealth.md)).

### Saving and slots

- Rites are saved in the active settings profile (ADR 0007), in the browser like the rest of the profile. Every class uses the same list.
- An action bar slot can hold a rite in place of a spell. Pressing the slot, or its keybinding, presses the rite. Its tooltip shows the rite's name.
- The Rites window opens from the launcher's **R** or its keybinding, **Shift+P** by default (beside the Spellbook's P; a profile that already uses Shift+P keeps it, and Rites starts unbound). A rite is put on a slot by dragging it from the list, as a spell from the Spellbook, or with **Put on bar** (the first empty slot). On the bars it drags as itself: to another slot (Shift copies, a filled slot swaps), or onto the world to take it off the bar; the rite stays saved. Locked assignments (Settings → Action bars) stop all of these.
- A slot holding a rite shows the spell its next press would cast: that spell's icon, cooldown and charges, with a small rite mark, or a warning mark while the rite has problems.
- **Limits:**
  - 60 rites;
  - names of at most 24 characters;
  - at most 1,000 characters of text;
  - at most 12 lines;
  - at most 8 steps in a sequence.

  These limits keep the saved profile small.

### Deliberately not supported

| Feature | Why it is left out |
| --- | --- |
| **Mouseover** | The user asked for named units (focus, arena, party, self), and those cover it. Mouseover can be added later as another unit. |
| **Modifier-key conditions** (Shift, Ctrl, Alt) | Modifiers are already part of keybindings ([ADR 0007](0007-react-combat-ui.md)). Two bindings do the same job without a second meaning for a held key. |
| **Cooldown, resource, health or aura conditions** | Each one reads readiness or lets a rite pick the best available spell, which is the rotation bot the user ruled out. |
| **`stopcasting` and cancel orders** | One press does one thing. Cancelling and casting in one keystroke would be two actions. |
| **Chat commands, emotes and calling other rites** | Outside casting. There is no chat command system to call, and nesting would get round the one-spell-per-press rule. |

## Consequences

- Players can cast at focus, arena 1–3, party 1–2 and themselves without retargeting, which arena play depends on. Range, team and line of sight still decide the cast on the server.
- A rite does nothing a player could not do with more keys and retargeting. It never chooses a spell by readiness and never queues one, so a rite cannot play a rotation by itself.
- The page and the WASM must be rebuilt together for field 26 and `player.inCombat`. The world server is unchanged.
- A unit that is missing, fallen or out of range fails the press with the usual error. A rite does not fall back to the current target.

## Verification

Planned:

- Unit tests of the language: each form, the conditions, the units, the reset clauses, errors with line numbers, and the limits.
- Unit tests of the press runtime:
  - the first line whose conditions hold is chosen;
  - a failing line does not fall through;
  - no cast buffer on a rite press;
  - a sequence advances only on a sent press and resets as written;
  - one cast per press.
- An input test that field 26 is sent with a cast and cleared after it.

Human browser review is pending (BROWSER.md item 104). Nothing here has been observed in a browser.
