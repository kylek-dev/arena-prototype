# ADR 0099: Melee auto attacks and the weapon-blow tag

Date: 2026-12-12. **Status: proposed (implemented on `auto/mech-auto-attacks`, slice 1.2 of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)).** Follows [ADR 0092](0092-combat-data-files.md) (combat data files), [ADR 0095](0095-classes-and-per-player-kits.md) (classes and kits), [ADR 0096](0096-spell-aware-combat-events.md) (spell-aware combat events) and [ADR 0098](0098-diminishing-returns-conditions-and-passives.md) (diminishing returns, conditions and passives).

## Context

The class template decided auto attacks on 2026-12-12 (melee only; the weapon sets swing time and damage at the same damage per second; Disarm stops swings, Silence does not; lost control stops them; a class may build its resource per swing; no cleave). The class files already carried `[auto_attack]` and `OnSwing` gains, validated but unused; `auto_attacks.rs` held a fixed 2 s swing nothing called. Whether Disarm or Silence stopped an ability was guessed from its damage category (any `Physical` damage was a weapon blow). Every melee class of the roster is `playable = false` until its kit slice, so nothing could swing in a match.

## Decision

### Engaging

- **Automatic, with no new input, through an engaged enemy.** Each fighter whose class has a weapon keeps the enemy it is **engaged** with (`Combatant::engaged`): the last enemy it cast a spell at (**chosen**) or swung at (**picked**). When its swing timer is ready it swings at that enemy if it is alive, within `melee_reach_mm` (combat.toml) and in line of sight.
- **Otherwise it picks** the nearest living enemy in reach and in sight, ties to the lowest actor index, that is **not under a control damage breaks** (an incapacitate; fear does not break on damage), and engages it. A swing never picks an enemy its team has incapacitated, and an enemy it picked that is then incapacitated is left for another enemy in reach, or for nobody. ~~An enemy the fighter **chose** by casting at it still takes its swings under an incapacitate, as the player asked for that fight.~~ Changed by the user (2026-12-12, below): a swing never hits a unit under a control damage breaks; on a chosen enemy the swings pause.
- **A fighter's own incapacitate:** a spell that applies a control damage breaks (an incapacitate) engages nobody: it clears the engagement, so the caster's next swings pick another enemy (never the incapacitated one) instead of breaking its own control.
- An engaged enemy that steps out of reach, dies or falls out of sight is replaced by the pick above, and the new engagement is picked, not chosen: the chosen flag is lost, and does not come back if the first enemy returns until the fighter casts at it again. With nothing to pick the engagement stays. The fallen are engaged with nobody, and friendly spells engage nobody.
- **Later step:** the server has no selected target yet (targets are client-side), so the engagement stands in for the template's "selected enemy". When `InputFrame` carries the selected target, swings will follow it and the pick rule will only cover a fighter with none. One target per swing: no cleave.
- **Facing is ignored**, as for spells: no rule reads facing yet.

### The swing timer

- Per fighter, `Combatant::swing_remaining` in ticks: `swing_ms` from the class data rounded to ticks (a 3 s two-handed weapon is 90 ticks, a 1 s one-handed 30).
- **It starts ready** (0): the first swing lands the tick an enemy is first in reach. A swing restarts it at the full swing time. It **counts down every tick**, in reach or not, casting or not; a fighter that walks into reach after its timer ran out swings at once.
- **Moving does not stop or reset it**: melee fighters fight while chasing. Proposed; the user may prefer swings to wait for a standing fighter, or a reset on leaving reach.
- The timer and the engagement are in the state hash (after the diminishing returns), in `Arena::restore`'s checks (a timer never above the class's swing time and 0 without a weapon; an engagement only on a living fighter with a weapon, naming an enemy in the roster), and on the wire.

### What stops swings

- **Casting**: a fighter with a timed cast running after this tick's casts started and completed does not swing; it swings again from the tick its cast completes (or is interrupted), its timer having run on meanwhile.
- **Disarm**, and **lost control** (stun, incapacitate, fear).
- **Not**: Silence, roots, an interrupt lockout, moving.
- Controls are read from the state before this tick's combat, like every other effect of the tick, so a disarm landing this tick stops swings from the next.

### A swing

- Damage is the class's `damage`, changed by the attacker's damage-done and the target's damage-taken auras within `modifier_limits`, at most the target's health. No crits, no passives (they name abilities or categories; a swing has neither), and swings never miss.
- It is an `ArenaEvent::Hit` with `Source::AutoAttack`; it never lands on a unit under a control damage breaks (since 2026-12-12), and a swing that takes the last health is the killing blow (`Died { killer, source: AutoAttack }`), counted on the scoreboard like any other.
- Each swing grants the class's `OnSwing` gains, capped at each resource's maximum. An `OnSwing` gain on a class without a weapon is refused by validation.
- Swings resolve in the combat phase after periodic pulses, in actor order. Client prediction never replays them (`Arena::set_auto_attacks(false)` in the predictor): their damage and kills are the server's.
- **No swings in a hub world** (superseded 2026-12-18, below): `Arena::hub` and `Arena::restore_hub` turn auto attacks off (the hub has no fights to start, and training enemies would otherwise be hit by anyone walking past), and a hub roster with an engagement is refused.

### The weapon-blow tag

- An ability is a **weapon blow** when its data says `weapon = true` (default `false`): a disarm stops it, a silence does not. Without the tag it is a spell: a silence stops it, a disarm does not. The damage category no longer decides.
- `haft_strike`, the only ability the old Physical rule made a weapon blow, is tagged, so every shipped ability behaves as before. The page's spell table carries the tag.

### The melee test fixture

- No roster melee class has a kit, so a test class plays auto attacks: `test_melee` (class index 10), the PlagueDoctor's 4-spell kit by `includes` plus its own `test_melee_sap` (an instant incapacitate in melee reach, the last spell of the data), a one-handed weapon (1 s, 300), and Energy built only by swings (4 a swing). It is not a design and will be removed or kept as a fixture when the melee kits land.
- A new class flag, **`fixture = true`**: the class is playable (so the rules, the wire, the headless runner and `/dev/match?classes=test_melee` accept it), but nothing offered to players does: the class picker and bots leave it out, and the door refuses it as `class_unavailable` on `set_class`, queues, lobbies and challenges (`ticket::offered_class`), so a modified client cannot play it in a public or custom match. A fixture cannot say `playable = false`, and the default class is never one.

### Bots and headless

- A bot whose class has a weapon closes to 80% of melee reach before it strafes, and backs off only inside 40% of it; other bots are unchanged (most of Pulse's range, back off inside 2.5 m).
- `arena-headless` with no arguments also runs a melee scenario on the fixture: swings at the data cadence building Energy, a `wrench` disarm stopping them until it ends, a `hush` silence not. `--classes test_melee,test` plays bot matches with it.

### Versions

`RULES_VERSION` 14. `PROTOCOL_VERSION` 21: `FighterState.swing_remaining` (a varint after `diminishing`) and `FighterState.engaged` (`Option<(actor: u8, chosen: bool)>`, after the timer, before `connected`; a match snapshot whose engagement names a friend or sits on a fighter without a weapon or a fallen one is refused), the delta bits `MASK_SWING = 1 << 17` (sent when the timer did not simply count down) and `MASK_ENGAGED = 1 << 18` (sent when the engagement changed), and decoding accepts an `AutoAttack` source only from a fighter whose class has a weapon (the `Hit` or `Absorbed` actor, the `Died` killer), never on a `Healed`.

## Consequences

- Melee kits (slices 3.x) need only their `[auto_attack]` data and `weapon = true` on their weapon-school abilities.
- Every match plays with swings on; a class without a weapon never swings, so matches of the shipped playable classes are unchanged apart from the state hash covering the timer.
- **Deferred:** no swing timer or swing animation in the HUD (combat text already shows `AutoAttack` hits); target selection on the wire; paired-blade alternation (cosmetic); swing parry, dodge or miss.

## Open items

- Proposed for the user: automatic engagement (the last enemy cast at or swung at, else the nearest in reach under no incapacitate) until targets travel, ~~a chosen enemy's incapacitate still broken by swings~~ (decided by the user 2026-12-12: swings pause), the timer starting ready and running on while out of reach, swings continuing while moving, swings ignoring facing, ~~no swings in the hub~~ (changed 2026-12-18, below).

## Changed by the user, 2026-12-12

- **Swings pause on a unit under a damage-breakable control, whoever cast it.** An engaged enemy the fighter **chose** (cast at) that is under such a control is not swung at: the swing waits with its timer ready, nobody else is hit, and the engagement stays, so swings resume on it the tick the control ends. An enemy the swings **picked** themselves still gives way to the nearest other enemy in reach under no such control, or to nobody. A spell may still break the control on purpose (its damage breaks it as before), and the swings follow.
- **The check reads a property, not the kind:** `Control::breaks_on_damage` (an incapacitate by its category's default today), through `AuraSpec::breaks_on_damage` and `Auras::under_breakable_control`. Swings, the pet AI (ADR 0110) and the damage break itself all ask it, and a spell that applies such a control engages nobody (`Spell::applies_breakable_control`), so slice 1.15's per-effect break rules (thresholds, overrides) plug in at one place.
- Bots and headless policies are unchanged. `RULES_VERSION` 26; no wire change.

## Changed by the user, 2026-12-13 (slice 1.15, [ADR 0118](0118-control-behaviour-and-aura-rules.md))

- **"Damage-breakable control" now means one that takes the target out of the fight and that damage may break**: an incapacitate or a fear by its category's default (any damage; past 15% after 0.5 s), not a stun (never breaks) and not a root, even when a root breaks past a threshold. Swings keep hitting rooted (and stunned) units; swings and pets pause, and a spell that applies such a control engages nobody, only for incapacitates, fears and any control an ability makes take control away and breakable. `Control::breaks_on_damage` is replaced by `AuraSpec::pauses_attacks` (the control takes control away and its `breaks` is not `Never`), read by `Auras::under_breakable_control`, the pet AI and `Spell::applies_breakable_control`. Decided by the user.

## Changed by the user, 2026-12-13 ([ADR 0125](0125-attack-input-per-class.md))

- **The attack input engages.** For a class with a weapon the attack input no longer casts Pulse: it engages the chosen enemy (as a cast at it would) with no cast, cost or GCD, so the swings follow the player's choice. This is the "later step" of Engaging above, done through the input rather than a selected target on `InputFrame`.

## Changed by the user, 2026-12-14 (melee reach)

"Melee range is too small, can we extend it to 5m." `melee_reach_mm` is 5,000 (was 2,000), and an ability's `range_mm` may be `"melee"`, which the loader replaces with `melee_reach_mm`, so swings, the companion's heel bite and every melee ability's reach follow the one number. The Gladiator's, Nightblade's and Sunwarden's 2 m abilities (and the fixture's) now say `"melee"`. Bot rules that stood for "in melee" with a fixed 3 or 4 m read the melee ability's range instead. `RULES_VERSION` 41.

The same day the user decided that summons fight at melee reach too: a unit's `attack.reach_mm` may be `"melee"` as well (Umbral Double's shade and the fixture's pets use it; the Necromancer's Ghouls will), and Millwheel's reach and radius and Broadside's cone grew from 4 m to 6 m, past the new melee reach. Abilities whose own 5 m is not meant as melee keep the number: Fistful of Sand (a throw), Chainsweep (the chain's lash) and Nightburst (an area's radius).

## Changed by the user, 2026-12-21 (melee reach)

"lets adjust the melee range across the game, and set it to 4m instead of 5m." `melee_reach_mm` is 4,000, and everything that says `"melee"` follows: swings, melee abilities, summons and the bots' rules. Abilities with their own distance keep it (Millwheel and Broadside 6 m; Fistful of Sand, Chainsweep and Nightburst 5 m), so Chainsweep now reaches a step past the hammer. `RULES_VERSION` 63.

Later the same day: "lets swap melee to 3m, its still too large". `melee_reach_mm` is 3,000, and a swing also waits until the fighter faces its enemy ([ADR 0167](0167-melee-needs-facing.md)). `RULES_VERSION` 64.

## Amended 2026-12-18: weapons swing in the hub, at a chosen enemy (proposed)

The user: "Autoattacks don't work in the hub?" They did not, for any class with a weapon (the Gladiator, Nightblade and Sunwarden): the attack input was refused (`NoSwings`, "Weapons rest here"), a cast at a training dummy engaged nobody, and the swing step passed every player by. A caster's attack is its basic spell (ADR 0125) and always worked there. So a melee player could not try a rotation on the dummies, nor build the resource each swing grants.

- **A player's weapon swings in a hub world at the training enemy the player chose**: by the attack input (ADR 0125) or by a cast at it, with the match's rules for reach, sight, the timer, casting, controls and `OnSwing` gains.
- **It never picks one by itself.** That keeps the reason for the old rule (the hub has no fights to start, and nobody should hit a dummy by walking past): a weapon with no chosen enemy rests, and one whose chosen enemy is out of reach waits for it and hits no other. Choosing lasts as in a match, so stepping back to the same dummy resumes the swings.
- Players, pets and healing dummies are friends there and are never engaged; practice posts never act. `valid_hub_roster` (also the wire decoder's check) accepts a player engaged with an enemy it **chose** and refuses a friend or a picked one.
- `NoSwings` remains for an arena with auto attacks off (a client's replay).
- `RULES_VERSION` 54, `PROTOCOL_VERSION` 47: no message's layout changed, but a decoder checks a hub snapshot's roster with `valid_hub_roster`, so an older client would refuse a world where a player is engaged as malformed. The version turns it away on joining instead.

## Amended 2026-12-18: an auto attack is on at the selected enemy, or off (proposed)

The user: "auto attacks should only happen on your current target and if you detarget it should stop auto attacking", and "it should not attack anyone near them". This replaces the picking of **Engaging** above, in matches and the hub alike, and is its "later step": the input now carries the selected target.

- **On:** the attack input (ADR 0125), or a hostile spell cast at the selected enemy, turns the auto attack on at it (`engaged`, always `chosen` for a player). Selecting an enemy alone never does, so clicking one to look at it starts no fight.
- **Follows:** while it is on it goes with the selection to another enemy.
- **Off:** with nobody, a friend or an invalid target selected; when the enemy falls, hides or may not be targeted; and when the player casts a control that damage breaks (an incapacitate) at it. It stays off until the next attack input or cast. A spell pressed into the cast buffer turns it on as it is pressed; one that fires after the player looked away does not turn it back on.
- **Nobody else is ever hit:** a weapon no longer picks the nearest enemy. Out of reach or sight, or under a control damage breaks, the swing waits.
- **Summons keep their own rules** (ADR 0110): they go for the enemy their AI chose, and a guard still strikes whatever enemy comes in reach.
- `ActorInput::selected` is `None` when no input came this tick (the auto attack stays as it was), else the selection or nobody. Bots always select the enemy they chase.
- `RULES_VERSION` 57, `PROTOCOL_VERSION` 49: `InputFrame.target: Option<u8>`, last in the frame (one or two bytes more).
- Every snapshot carries `engaged`, so the client can draw a fighter whose auto attack is on as ready to strike.

A landed swing is also heard ([ADR 0135](0135-game-audio.md), amended the same day).
