# ADR 0125: The attack input per class

Date: 2026-12-13. **Status: accepted (decided by the user 2026-12-13; implemented on `auto/gladiator-tests`, Phase 3 step b of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)).** Builds on [ADR 0093](0093-one-spell-list.md) (one spell list), [ADR 0095](0095-classes-and-per-player-kits.md) (classes and kits), [ADR 0099](0099-melee-auto-attacks.md) (melee auto attacks and engagement) and [ADR 0119](0119-preparation-phase.md) (the preparation phase).

## Context

The attack input (key 1, the first action slot, a bot's basic action) always cast the fixed `pulse` spell (`ATTACK_SPELL`), and the loader required every class file set to define it. That suited the caster test kit, but not the Gladiator, whose kit has no Pulse: its basic damage is its greatsword. A melee player had no input to choose whom its swings go to other than casting a spell at it.

The user decided on 2026-12-13: **the attack input starts auto-attack for a class with a weapon, and casters keep a per-class basic spell, replacing the fixed `pulse`.**

## Decision

### Data

- Each class file says what its attack input does: `attack = { weapon = true }` or `attack = { spell = "<id>" }` (`AttackData`, `deny_unknown_fields`). Exactly one of the two.
- A playable class must define it. A weapon attack needs `[auto_attack]`; a class with a weapon may not name a spell. A named spell must exist, be in the class's kit and target an enemy. The default class must attack with a spell: `SpellId::attack()` is that spell (Pulse), which client helpers and tests read.
- A weapon attack may name its painted icon, `attack = { weapon = true, icon_id = "..." }` (the icon form of [ADR 0120](0120-icon-ids-and-the-icon-pipeline.md), only with `weapon = true`); Phase 3 step d supplies the art. The spell table carries it as the class row's `attack.icon`.
- Shipped: `test` and `plaguedoctor` attack with `pulse`; `test_melee` and `gladiator` with their weapons. The rules read it as `ClassKit::attack: Option<Attack>` (`Attack::Weapon` or `Attack::Spell(id)`); the spell table carries it per class for the web.

### Rules

- A new action, `CastAction::Attack { target }` (`ArenaCommand::Attack`, `ActorInput::attack`). The rules resolve it by the actor's class:
  - **A basic spell:** exactly a `Cast` of that spell at the target (same checks, buffer, lag compensation and events).
  - **A weapon:** it engages the target (`engaged = Some(Engaged { actor: target, chosen: true })`) with no cast, cost, GCD or cooldown; any buffered cast is kept. The swings then go to it whenever it is in reach, by ADR 0099's rules. An enemy out of reach is accepted: the swings wait.
  - **No attack** (a class whose data does not say): refused `NotInKit`.
- **Proposed default (for the user's review): engaging works while controlled.** A stunned, incapacitated, feared or disarmed fighter may still press the attack input to switch its weapon's target; nothing swings until the control ends (ADR 0099's "what stops swings"), then the swings go to the new target. It is a choice of target, not an action, so no control refuses it (no `CannotAct`).
- A weapon attack is no press for the held spell: on a tick it is sent, a buffered spell whose wait is over still fires (as on a tick with no input). That spell, resolved after it, engages its own target only if the player still has it selected (ADR 0099 amended 2026-12-18).
- A weapon's attack is refused (`Arena::engagement_refusal`, the same as `Arena::can_attack`): a fallen attacker `InvalidActor`; a finished match `MatchOver`; before the gates open `Preparation`; where nobody swings (auto attacks off; until 2026-12-18 also the hub) the new **`NoSwings`**; oneself, a friend, the fallen, a unit outside the roster or one hidden in stealth `InvalidTarget`; an untargetable enemy `Untargetable`.
- `RULES_VERSION` 37.

### Wire

- `WireAction::Attack { target: u8 }` (variant 4) and `WireRejection::NoSwings` (variant 28). The server lets the rules resolve the action, so a client never names its class's spell. A caster's attack is lag-compensated and buffered as its `Cast` would be. `PROTOCOL_VERSION` 42.

### Client, web and bots

- The engine's attack input (ABI field 2) resolves by the local fighter's class: a caster presses its basic spell as before; a weapon class sends `Attack` at the selected enemy ("Select an enemy first" without one) and ends ground aiming. The action bar's attack status for a weapon class reports the engagement's refusals ("Weapons rest here" where auto attacks are off; until 2026-12-18 also in the hub).
- The web action bar's attack slot (the slot holding the default class's basic spell, Pulse) shows the weapon attack for a class with a weapon: its painted icon once prepared (`attack.icon_id`), else a crossed-swords symbol, an "Attack" tooltip, and a press that sends the attack input alone. `InputState.requestAttack()` sets only the attack input; a slot cast is never the attack input.
- Bots (`policy::decide`): a class with a weapon presses the attack input at the enemy it chases unless already engaged with it by choice; a caster casts its basic spell when ready and in range, as Pulse before.

### Kit trials

- `Arena::trial(layout, classes)` seats any class the data defines with a kit, playable or not, for headless scenarios of kits in development (Phase 3 step b, before a class is playable). It is for tests and the headless runner only (hidden from the docs): not a match, its fighters of an unplayable class do not restore or cross the wire, and the server never calls it.
- The server drops an attack input aimed at a player hidden from the sender by a block, as it drops a cast at them: the sender hears only an empty slot's refusal.

## Consequences

- The Gladiator plays without Pulse; any future class picks a weapon or its own basic spell in data.
- Saved action bars keep `pulse` in the first slot; for a class with a weapon that slot is its weapon attack. A class whose kit lacks Pulse and has no weapon shows the slot empty, as any spell outside its kit.
- Since 2026-12-18 a weapon's attack input works in the hub too, at training enemies (ADR 0099 amended, rules 54): `NoSwings` is only for an arena with auto attacks off, and the action bar no longer says "Weapons rest here" there.
- The attack slot's look is pending the user's review ([UI-REVIEW.md](../UI-REVIEW.md)).
