# ADR 0064: Effects, buffs and debuffs

Date: 2026-11-30. **Status: accepted (implemented as a stack of `auto/effects-*`
branches, reviewed by the user in their browser on 2026-12-05, who approved merging; after their feedback the icons grew and their
times moved under them)**, from the user's request of
2026-11-30:

> Effects: the underlying actions or modifiers of an aura such as damage,
> damage over time, healing, healing over time, crowd control (silence, root,
> stun, incap, fear, disarm), movement, or modifier. Buffs: positive auras with
> timers. Debuffs: negative auras with timers.

The request also asks for movable player buff and debuff sections, buff and
debuff rows on target, focus, party and enemy unit frames, crowd control
highlighted on portraits, a crowd control alert for the player, and a test
spell for each new kind of effect.

Supersedes the naming-only "Effects terminology" section of
[GAME.md](../GAME.md) (Positive and Negative Effects), which the user has now
replaced with these terms.

## Terms

- **Effect:** what a spell does: damage, damage over time, healing, healing
  over time, crowd control (stun, incapacitate, fear, silence, root, disarm),
  movement (speed), or a modifier (damage done or damage taken). In code these
  are `SpellEffect` variants, grouped by `EffectKind`.
- **Aura:** the timed mark a lasting effect leaves on its target.
- **Buff:** an aura that helps its bearer (healing over time, quickened
  movement, more damage done, less damage taken).
- **Debuff:** an aura that harms its bearer (damage over time, any crowd
  control, slowed movement, less damage done, more damage taken).

Whether an aura is a buff or a debuff follows from its effect (`Polarity`),
not from who cast it.

## Decision (rules, `arena-sim`)

- **Auras live on the fighter.** `Combatant.auras` holds at most 16 (`MAX_AURAS`)
  in a fixed array, packed in the order they landed, so `Combatant` stays `Copy`
  and the rules never allocate per fighter. An aura names its spell, the effect's
  index in that spell's definition, its caster and its remaining ticks. The
  spell definition stays the one source of its numbers, read through a table
  built once (`aura_spec`).
- **Stacking:** one caster's aura from one spell effect refreshes, never
  stacks. Different casters' copies coexist. A full set replaces the aura with
  the least time left.
- **Timing:** an aura lands in the combat phase with its full duration `D` and
  loses a tick at the end of each tick. One reading `0` at the end of a tick
  expires. It acts on the `D` ticks after the tick it landed. Damage and
  healing over time pulse in the combat phase whenever the remaining ticks are
  a multiple of the interval: `D / interval` pulses, the last on the final
  tick, each `total / pulses`. Pulses land with the tick's other damage and
  healing against the same pre-damage state, as `Hit` and `Healed` events from
  the caster, so scoreboards count them.
- **Crowd control** (silently ignoring what it stops, since held keys keep
  sending):
  - **Stun:** no walking, turning, jumping or casting.
  - **Incapacitate:** as a stun, but any damage breaks it, damage over time
    included.
  - **Fear:** as a stun, and the fighter runs straight away from where its
    fearer stood after the tick's airborne carry, at its walking speed, facing
    where it runs. A stun, incapacitate or root at the same time holds it in
    place.
  - **Silence:** no spells except weapon blows. An interrupt lockout (Quell)
    stays stricter: it blocks weapon blows too.
  - **Root:** no walking. Turning, jumping in place and casting still work.
  - **Disarm:** no weapon blows. A weapon blow is a spell dealing Physical
    damage.
- **Casting under crowd control:**
  - Refused casts and jumps are `Rejection::Stunned`, `Silenced` or `Disarmed`.
  - A cast in progress ends at the next tick's check
    (`InterruptReason::Stunned`, `Silenced` or `Disarmed`).
- **Movement:** speed changes take the strongest quickening plus the strongest
  slow, within 30–200% of normal.
- **Modifiers:** damage done and damage taken percentages each sum, then clamp
  to −90…+200%. They scale direct damage and damage over time:
  `amount × (100 + done) × (100 + taken) / 10 000`, rounded down.
- **Death** clears a fighter's auras. A hub world's leaver takes away every
  aura they cast. A block removes the auras between the pair, and a player's
  view of the world hides auras cast by players hidden from them. A hub's
  training enemies take auras too, and a fear makes them run, so a world
  roster now allows them inert ground momentum. They stay where the fear
  leaves them until they fall and stand up at home. *(Amended 2026-12-07 by
  [ADR 0075](0075-training-dummies-stand-still.md): training enemies never
  move; a fear lands but they stay on their posts.)* A world roster refuses
  auras cast from a vacant slot.
- **Events:** damage over time that a modifier reduces to nothing emits no
  `Hit`. A hub world caps each snapshot's events at `MAX_EVENTS` (256),
  dropping the rest, since a full world's pulses can exceed it. A match's
  pulses (at most 96 a tick) cannot.
- **Test spells**, one per kind of new effect, are part of the shared kit
  (`SpellId` 4–17):

  | Spell | Effect | Kind |
  | --- | --- | --- |
  | Haft Strike | a Physical weapon blow, so disarms have something to stop | — |
  | Blight | damage over time | debuff |
  | Wellspring | healing over time | buff |
  | Clout | stun | debuff |
  | Slumber | incapacitate, 1.5 s cast | debuff |
  | Dread | fear, 1.5 s cast | debuff |
  | Hush | silence | debuff |
  | Thornbind | root | debuff |
  | Wrench | disarm | debuff |
  | Hobble | movement −50% | debuff |
  | Quicken | movement +40%, self | buff |
  | Fervor | damage done +25%, self | modifier buff |
  | Mark of Ruin | damage taken +20% | modifier debuff |
  | Bulwark | damage taken −30% | modifier buff |

  Their numbers are placeholders for testing the system, not balance.
- `Arena::state_hash` covers the auras. `RULES_VERSION` is 9.

## Decision (wire)

- `PROTOCOL_VERSION` 15:
  - `FighterState.auras` is a length-prefixed list of at most 16
    `(spell, effect, caster, remaining_ticks)`. What each may be is checked by
    `Combatant::is_valid` when a snapshot is decoded.
  - `WireSpell` gains the test spells, and `WireRejection` and
    `WireInterruptReason` gain `Stunned` and `Disarmed`.
  - In deltas, the cooldown mask is a `u32` (18 spells), and `MASK_AURAS`
    (bit 14) carries the whole list whenever it differs from the previous
    snapshot's after plain decay.
- A quiet 3v3 match snapshot grows from under 200 to under 256 bytes: 18
  cooldowns and an aura count per fighter.
- Clients renumber aura casters into local actor order with the cast targets.
- Client prediction (ADR 0048) keeps only crowd control and movement-speed
  auras in its replay. They change how the player moves. Damage and healing
  over time and modifiers stay with the server, so a replay never predicts
  damage or a kill.

## Decision (presentation)

Built in the later branches of the stack:

- The engine publishes each unit's auras to the page. Each `roster` entry,
  `player` and `target` in its snapshot JSON carries `auras`, in landing
  order. Each aura has:
  - `spell`
  - `kind`: `damageOverTime`, `healOverTime`, `control`, `movement` or
    `modifier`
  - `control`: the crowd control, or `null`
  - `debuff`
  - `remainingTicks`: the ticks it acts after the current one
  - `durationTicks`
  - `caster`: the caster's unit tag, or `null`

  Later fields: `amount` (what a shield still absorbs, ADR 0103; 0 for
  every other aura, whatever the rules keep in it: a scaled damage over
  time's pulse, a leashed link's count, a threshold control's grace mark),
  `dispel` (ADR 0105) and `untimed` (ADR 0113). `durationTicks` is never
  less than `remainingTicks`: a control lengthened past its data duration
  (a finisher's steps, a hold through a move) publishes its time left as its
  duration. The engine writes within this contract
  (`write_auras_json`); `tests/domain/fixtures/aura-contract.json` is the
  fixture both its Rust test and the page's Vitest check.

  The page validates them (`domain/units/auras.ts`, at most 16 per unit) and
  delivers a snapshot at once when a unit gains or loses one. It shows
  `(remainingTicks + 1) / tickRate` seconds. Debuffs sort crowd control
  first, by severity: stun, incapacitate, fear, silence, disarm, root.
- The player's buffs and debuffs are two movable HUD frames (`playerBuffs`,
  `playerDebuffs`).
- Target, focus, party and arena frames carry buff and debuff rows, outside
  each frame's box so a frame never moves.
- Crowd control is highlighted on portraits: the most severe crowd control
  shows in every frame's portrait socket.
- A crowd control alert shows on the player's HUD: a movable panel naming
  the most severe crowd control holding the player, with its time. It can be
  turned off, or limited to losing control (stun, incapacitate, fear).

Each branch records its own rendered-review status in `docs/UI-REVIEW.md`.

## Amended 2026-12-31: one spell, one icon

The user: a spell must not leave five buffs or debuffs with the same icon; an icon must be readable without hovering it.

- All that one spell of one caster leaves on a unit is **one icon** (`auraGroups`), buffs apart from debuffs. Before, each effect had its own: Plague Bell showed four.
- It shows the time of its most severe crowd control, else of what lasts longest. The tooltip names every effect, with its own time where that differs.
- If one effect can be dispelled and another cannot, the icon shows the type that can. What stays after the dispel keeps the icon.
- Another caster's same spell is another icon. The rules and the wire are unchanged: this is how the page shows them.
- A new spell with effects that must be told apart gives each its own icon. None does today.

## Amended 2026-12-31: own effects on nameplates, renewing, stages

For the class redesign ([ADR 0231](0231-nine-classes-nine-ways-to-fight.md)): the player keeps effects up by reading the enemy's nameplate. Page only; **pending the user's review**.

- **Over each nameplate's name stand the player's own effects** (`plateAuras`), one icon a spell, at most four: debuffs on an enemy (crowd control, then damage over time and less healing received, then the rest), buffs on an ally (healing over time first). Within a kind they keep the order they landed in, so icons do not trade places. The pointer goes through them. A spectator sees none. Settings → Nameplates → Show my effects turns them off.
- **An own effect lights up when casting it again would renew it**, over nameplates and on the target and focus frames: gold edge and seconds, the picture out of its shade. It lights once and stays lit, with no pulse; with reduced motion it does not swell either. Which effects, and how near their end, is the spell's `renew` in the data, through the generated spell table; crowd control and every spell without `renew` never light.
- **Stages.** An aura may carry `level` (1 to 9) and `count` (0 to 99); both may be absent, and anything else is refused. The corner shows the count, else the level; a count of 0 shows nothing. A spell row may name `levelIcons`, one icon for each level from the first, and a test asks that they are prepared and all different. The engine sends both for a counter (`Levels`): `count` only where a level takes more than one point, as the points toward the next. The spell table names no `levelIcons` yet.

## Not decided here

- Diminishing returns on repeated crowd control (`formulas::calculate_cc_duration_ticks`
  exists but is not wired).
- Dispels and purges.
- Immunities.
- Fear breaking after a damage threshold.
- Aura stacks or charges.
- Per-class kits that would replace the test spells.
- Icons for the test spells: they use symbols until art exists.
