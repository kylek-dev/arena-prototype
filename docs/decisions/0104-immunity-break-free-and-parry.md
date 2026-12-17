# ADR 0104: Immunity, Break Free and parry

Date: 2026-12-12. **Status: proposed (implemented on `auto/mech-immunity`, slice 1.5 of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)).** Follows [ADR 0103](0103-shields-and-modifiers.md) (the damage pipeline and `Dispelled`), [ADR 0100](0100-area-shapes-caps-and-friendly-rules.md) (area geometry and caps), [ADR 0099](0099-melee-auto-attacks.md) (weapon blows and engagement), [ADR 0098](0098-diminishing-returns-conditions-and-passives.md) (diminishing returns, where `Resisted::Immune` was reserved) and [ADR 0091](0091-tunable-combat-data.md) (every number in data).

## Context

Matrix rows M18 (damage and crowd control immunity), M19 (damage-category immunity), M20 (root and slow removal with immunity), M21 (the shared Break Free) and M22 (facing arcs and the frontal parry) had no rules. Five kits need an immunity with differing extras (Become the Dark, Sealed Phylactery, Interstice, Sink to the Roots, Sink Beneath), one a category immunity (Mithridate), every kit a sprint that clears roots and slows, every kit Break Free (TEMPLATE.md), and the Gladiator a frontal parry (Champion's Guard). Facing was state that no rule read.

## Decision

### Immunity (M18, M19)

- `Immunity { duration_ms, to, category, untargetable, cannot_cast, cannot_move, pause_periodic, cancel_on_recast, ends_on_hostile }` is a buff aura. A unit's immunities combine (their union). `to` lists `Damage`, `Harmful`, `Control` and `RootsAndSlows`; `category` covers one damage category.
- **Harmful** means a new effect from an **enemy** that would harm: a debuff aura (crowd control, a slow, a damage-over-time, a harmful modifier), an interrupt of a cast in progress, a shield strip, and a refresh of the enemy's auras. Direct damage is `Damage`'s, not `Harmful`'s; kits that want both list both (Become the Dark, Sealed Phylactery). Buffs and the bearer's own and allies' effects always land.
- **Damage** immunity is judged where a blow is queued, by the categories it carries: a spell's `Damage`, a damage-over-time pulse, a swing. A refused blow sends `Immune { actor, target, source }` and no `Hit`: no shield drains, no incapacitate breaks, nothing reaches health.
- **Refused auras** are judged in the tick's aura applications, before diminishing returns: refused crowd control is `ControlResisted { reason: Immune }` and counts no DR; another refused debuff is `Immune` with its spell as source. Zone `Inside` auras the bearer refuses are neither kept nor queued.
- Every check reads the state as the tick's combat began (simultaneous resolution, as elsewhere): an immunity cast this tick protects from the next, and a stun landing in the same tick lands.
- **Untargetable** (enemies only): their single-target casts are refused `Untargetable` (a timed cast whose target turns untargetable ends with interrupt reason `Untargetable`); their areas skip the unit, which takes no place under the cap; a zone keeps the presence and slot of a unit already in it (or entering) but no rule reaches it while it is untargetable, so turning untargetable inside is no leaving and turning back no entering; their swings never pick it and a weapon engaged with it disengages. An area still picks an **immune** unit, which takes nothing (`Immune`): only untargetable units are invisible to caps. Allies still target the unit.
- `cannot_cast`: no casts (`CannotAct`) and no swings. `cannot_move`: no walking and no jumps (`CannotAct`). `pause_periodic`: damage over time on the bearer neither pulses nor runs down (its time freezes by the state as the tick began, so a pause never costs or adds a pulse).
- `cancel_on_recast` (a `Self` ability without an area): a cast of the spell while its caster holds its immunity ends every aura the spell left on the caster, with `AuraRemoved` reason `Cancelled` (new). It bypasses everything that stops casts (the bearer cannot cast otherwise) and charges no cooldown, GCD or cost.
- `ends_on_hostile`: a hostile cast — at an enemy, or with an area that reaches `Enemies` — ends the immunity and the other auras of its spell (`Cancelled`) when the cast starts or lands. The weapon does not swing meanwhile (an attack would end it).
- Category immunity is `Immunity { category }`; Mithridate's removal of the bearer's own damage over time is a separate effect, below.

### Removal (M19, M20)

- `RemoveControls { controls, slows }` takes the listed crowd control and, with `slows`, every slow off the target; `RemovePeriodicDamage { category }` takes its damage over time (all, or one category's). Both are helpful and act **after** the tick's auras land, so a control or slow landing in the same tick goes too. Each aura taken sends `AuraRemoved` (`Dispelled`) and `Dispelled` (actor, spell, aura caster, aura). Root and slow immunity is `Immunity { to = ["RootsAndSlows"] }`.
- The pets hook (Funeral March, "and your pets") waits for summons (slice 1.10).

### Break Free (M21)

- `combat.toml` gains `[[shared_abilities]]`: abilities every playable class has. Break Free (`break_free`) is the first: instant, off the GCD, 120 s cooldown, no cost or school, `usable_while = ["Stun", "Incapacitate", "Fear", "Silence", "Lockout"]`, `RemoveControls` of stun, incapacitate and fear (never roots, slows or silences).
- Shared abilities take the spell ids after every class file's (existing indices are unchanged), close every **playable** kit after its own abilities (`test`, `test_melee`, `plaguedoctor` today; each roster kit as it is built), have no class (`Spell.class` is `None`, `class: null` in the generated tables), must cost nothing, and count toward the kit limit (TEMPLATE.md counts "Break Free (shared)" in its totals). `CombatData::ability(spell)` now returns the ability only; `owner(spell)` names its class file, if any.
- This deliberately changes default gameplay: every default (`test`) fighter and every bot now has Break Free. Bots press it `BREAK_FREE_REACTION_TICKS` (20 ticks, proposed) after they first saw themselves lose control (each bot remembers that tick, so a control shortened by diminishing returns is waited out the same), once it is ready.
- An ability's `usable_while` lists what does not stop it: the crowd controls `Stun`, `Incapacitate`, `Fear` and `Silence`, and `Lockout`, an interrupt's lockout (`Hindrance` in the rules), each for it alone. **Proposed, for the user:** Break Free is usable while silenced and through a lockout too, since it has no school; otherwise a stun with a silence (or a lockout) leaves no way out. Slice 1.8 generalises these flags for kit abilities with schools.
- The HUD lists Break Free in the spellbook; a new action bar puts it in slot 5 after the shared kit, and existing profiles get it on an empty slot. Its permanent default slot is for the action bar work of phase 2.

### Facing arcs and parry (M22)

- `area::in_arc(origin, facing, point, half_angle)` is the cone test without a radius, in integers, reusing the area geometry (half angles above a quarter turn are clamped to the front half). `in_front` is the front 180°, side line and the unit's own spot included; `behind` is its complement, so every point is exactly one. "Behind" conditions use it in slice 1.11.
- `Parry { duration_ms, arc_degrees }` (a buff, 1–180°) makes enemy weapon blows from within the arc of the bearer's facing deal nothing: abilities with the `weapon` tag (their `Damage`) and swings. It sends `Parried { actor, target, source }` (new). Spells that are no weapon blow land. Order on a blow: immunity, then parry, then the damage pipeline (modifiers, shields, health).

### Wire (`PROTOCOL_VERSION` 26)

- New events `Immune` (variant 20) and `Parried` (21): `actor`, `target`, `source`. `AuraRemoval::Cancelled` (reason 4), `WireRejection::Untargetable` and `CannotAct` (19, 20), `WireInterruptReason::Untargetable` (10). `ControlResisted` with reason `Immune` and `Dispelled` for removals are now sent. No fighter-state change.
- Decoding refuses an `Immune` from the environment or whose spell neither damages nor leaves a debuff, interrupts or strips; a `Parried` that is no weapon blow (a weapon ability that damages, or a swing from a class with a weapon); a `Cancelled` aura whose spell has no immunity that ends early; a `Dispelled` (or `AuraRemoved` `Dispelled`) taking something other than a shield, crowd control, a slow or damage over time, or by a spell that neither strips nor removes. A periodic `Immune` is dropped with the periodic events when a tick passes the event limit.
- The largest server frame is measured with a test fixture's kit of up to 48 abilities (`MAX_FIXTURE_KIT_ABILITIES`) cooling down: 24,845 bytes, 26,589 with two-byte spell indices; the 32 KiB limit holds.

### Client (pending human review)

- Floating combat text says "Immune" (pale sand) or "Parry" (stone) for the player's blow an immunity or a parry took whole. Aura icons say "Immune" and "Parrying"; aura kinds `immunity` and `parry` are on the page. Break Free has a chain symbol and a tooltip from the data.

### Fixtures

On `test_melee` only (a fixture may hold 48 abilities): `test_venom` (a Poison damage over time), `test_cleave` (a weapon blow), `test_bash` (a stun), `test_pin` (a root and a slow), `test_vanish` (Become the Dark's rules), `test_seal` (Sealed Phylactery's), `test_interstice` (Interstice's), `test_antidote` (Mithridate's), `test_unchain` (Unchained's) and `test_guard` (Champion's Guard's, a 180° parry and −30% damage taken). Test values. `arena-headless` with no arguments also runs an immunity scenario.

### Versions

`RULES_VERSION` 19. `PROTOCOL_VERSION` 26.

## Consequences

- Kits write immunities, sprints, Break Free and the parry as data; ABILITIES §4.6 describes the fields.
- Default gameplay changes: every playable fighter, bots included, carries Break Free.
- **Deferred:** the pets hook of root and slow removal and immunity on summons (1.10); lockouts by spell school and `usable_while` for kit abilities with schools (1.8); Champion's Guard's "each parry grants 10 Momentum", a parry event trigger (M55, 1.13); immunity to displacement (1.7); "behind" conditions (1.11); dispel types (1.6); the action bar's default slot for Break Free (2.x).

## Open items

- Proposed for the user to confirm: Break Free usable while silenced and through an interrupt lockout (it has no school); Break Free's reaction time for bots (20 ticks); a refused crowd control counting no DR; an immune unit still taking a place under an area's cap while an untargetable one does not; a hostile cast ending `ends_on_hostile` immunities when it starts (a timed cast) rather than when it lands; `Harmful` not covering direct damage (kits list `Damage` too).
- Whether a parry should negate a weapon ability's damage only: today a parried weapon ability still lands its other effects (its debuffs and crowd control), only its `Damage` is taken. Kept so for now; the user to decide.
- Whether an `Immune` should also be shown to the player who was protected (today only the attacker's own blows show text, like every floating number).
- For human review in the browser (`docs/UI-REVIEW.md`): the "Immune" and "Parry" text, the immunity and parry aura icons, and Break Free in the spellbook and on a new bar.
