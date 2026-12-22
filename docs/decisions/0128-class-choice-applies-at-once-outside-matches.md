# ADR 0128: Class choice applies at once outside matches

Date: 2026-12-13. **Status: proposed (implemented on `auto/class-swap`; the user's request of 2026-12-13, the defaults below for the user's review).** Builds on [ADR 0057](0057-hub-on-the-world-server.md) (hub worlds), [ADR 0095](0095-classes-and-per-player-kits.md) (classes and kits), [ADR 0097](0097-class-choice.md) (class choice) and [ADR 0109](0109-owner-only-kit-state.md) (owner-only kit state).

## Context

The Play window's Class tab chose the class for the next queued, custom or challenge match only ([ADR 0097](0097-class-choice.md)). In the hub every player stayed the default class (hub tickets name it), and browser practice always played the Test kit. The user asked on 2026-12-13: "even in the hub it should immediately swap to the class I pick so I can set up my bars/UI/keybinds". The action bars were one layout for every class, so setting them up for one class disturbed another's.

## Decision

### Where a choice applies

- **Hub worlds: at once.** The page names the chosen class in each hub `Hello`, so the player joins as it (their first snapshot already shows it), and sends it again whenever the choice changes (once it has stood for 300 ms). The world server checks it as the door does (`CombatData::is_offered`: playable and not a test fixture; anything else is ignored) and swaps the player's fighter between ticks.
- **At most one change a cooldown.** A change sent within `WorldLimits::class_cooldown` (1 s, server configuration) of the player's last one waits until the cooldown is over, the latest choice winning, so a client cannot reset its fighter every tick and a quick second choice is not lost. Joining as a class starts no cooldown.
- **Practice: at once.** The browser tells the engine the chosen class every frame (input ABI field 24, the class's wire index plus one); practice plays it, and a change restarts the practice round with it. The engine reads its controls before it first reports its state, so practice shows the chosen class from its first frame. A class practice may not offer (in development or a fixture) plays the default class (the Test kit). Teammates and opponents keep the default class.
- **Matches: from the next match, as before.** Queued, ranked, custom and challenge matches play the class their tickets name; a match ignores a class message (the door already holds the choice for the next match).

### Rules (`RULES_VERSION` 39)

- `Arena::change_class(actor, class)`, hub worlds and players only: the fighter starts over as a fresh fighter of the class where it stands, facing as it faces: full health, the class's starting resources, no cooldowns, GCD, lockouts, auras, cast, held spell or move. Its zones close (holders let go of their inside auras), its ground anchors close (`Dropped` events) and its auras on others end, as when a player leaves, so nothing of the old kit lingers. Casts others aim at it go on. The same class, an unplayable class, a training enemy, a vacant slot and any match change nothing.
- A fallen hub fighter stands up as the class it plays (it was always the default class before).
- **Default chosen (for the user's review): a swap is allowed at any time, also in combat with the training enemies or while fallen, and it is a full reset** (a fallen player stands up at once). Hub players are all on one team and the training enemies never act, so a reset gains nothing over anyone. The alternative, refusing a swap in combat, needs a rule for what "in combat" means in the hub.

### Wire (`PROTOCOL_VERSION` 43)

- `Hello.class: Option<WireClass>` after `appearance`: the class to join a hub world as (a match ignores it).
- `ClientMessage::SetClass { class: WireClass }` (variant 3): one byte, the class's wire index; an index past the last class does not decode. Everyone sees the new class in the next snapshot (`FighterState.class`, already on the wire); the client's held weapon, kit, resources and spell looks follow the class it reports.

### Per-class action bars

- Each class keeps its own action bars and the keys bound to their slots: the configuration's `bars` and slot bindings are those of `barsClass`, and `classBars` keeps every other class's (bars and slot keys). When the class the engine reports for the player changes (hub, practice or a match seat; not while spectating), or another profile comes into use, the bars in play are stored for their class and the new class's are brought in.
- A class's first bars copy the current bars' places, sizes, slots and slot keys, with the class's kit in data order across them, adding bars stacked above the first (up to four) while the kit needs them.
- Keys of the global actions (moving, targeting, menus, windows) stay shared by every class. A slot key that a global action has taken since the class last played is left unbound.
- Migration: a layout saved before per-class bars belongs to the class with the most of its own abilities on it, the default class on a tie or with none.
- A new profile's untouched default bars are not stored when another class comes into play, so a fresh profile keeps nothing for the Test kit until it is set up; the default class gets the default bars back when it plays again.
- The preferences format stays version 1: a newer page reads an older save (migrating it), and an older page reads a newer one, ignoring `barsClass` and `classBars`. Bumping the version would make an older page (such as a `main` build served from the same origin) refuse every saved profile and run on temporary defaults; the cost of not bumping is that changing a setting in an older page saves the profile without the other classes' stored bars.
- Frames, windows and other interface layout stay shared by every class.

## Consequences

- The player can set up each class's bars and slot keys in the hub or in practice, and they are ready in its next match.
- Each class's bars are saved with the interface profile, so exporting a profile carries them all.
- The hub ticket still names the default class; the class to join as comes in the `Hello`, checked by the world server, so the door's tickets are unchanged.
- Known limits: abilities the data adds later are still offered once to the bars in play, whatever their class, with one `offeredSpells` list per profile rather than per class; a swap sends no `AuraRemoved` for the auras it ends (the next snapshot shows them gone, so a combat log does not list their ending).
- Proposed for the user: the full reset on every swap; the first-bars layout (copy of the current layout plus stacked bars); the migration rule.
- Since slice 4.1 ([ADR 0095](0095-classes-and-per-player-kits.md) amendment, protocol 44): a hub world refuses a `Hello.class` or `SetClass` naming a class it does not offer (the test class, a fixture, a class not playable) with `ClassNotOffered` instead of ignoring it, a hub arrival naming no class plays the Gladiator, and practice's fallback, teammates and opponents are the Gladiator rather than the Test kit.
