//! Tooltip templates (ADR 0121): checks of an ability's `tooltip` text.
//!
//! A template is plain words with placeholders the page fills from the
//! ability's own numbers (`web/src/domain/abilities/tooltip-template.ts`)
//! and, for `{aura_gain}`, its class's resource rules (for a summon's
//! `{lifetime}`, `{mirror}` and `{leash}`, its class's units),
//! so retuning a number never leaves a tooltip stale. A placeholder is
//! `{name}`, or `{name.N}` for the ability's `N`th effect (counted from 1 in
//! its `effects` list). A bare effect placeholder reads the first effect
//! that has the value (`{duration}`), or for amounts the sum of every such
//! effect (`{damage}`). Presentation only: the rules never read a template.
//!
//! The loader refuses a template the page could not fill: an unknown
//! placeholder, a malformed one or a stray brace, an index past the
//! ability's effects, an effect without the value, or an ability without
//! it. The page's filler throws on the same, and its tests fill every
//! shipped template, so the two lists stay one.

use crate::data::{
    AbilityData, AnchorData, ClassData, ConditionData, EffectData, GainTrigger, OrderKind,
    PassiveEffectData, ShapeData, ShieldScaleData, UnitData, ZoneData,
};

/// The longest template, in bytes.
pub const MAX_TOOLTIP_CHARS: usize = 600;

/// Whether a placeholder reads the ability or one of its effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// The ability itself: never indexed.
    Ability,
    /// An effect's value: bare for the first (or the sum), or indexed.
    Effect,
}

/// Every placeholder a template may use, with its scope (ADR 0121; the
/// page's filler reads the same names).
pub const PLACEHOLDERS: &[(&str, Scope)] = &[
    // The ability's own numbers.
    ("range", Scope::Ability),
    ("cast", Scope::Ability),
    ("cooldown", Scope::Ability),
    ("cost", Scope::Ability),
    ("school", Scope::Ability),
    ("charges", Scope::Ability),
    ("pulses", Scope::Ability),
    // A channel's walking speed (`move_percent`, 100 by default), only on
    // one cast while moving: `70%`.
    ("move", Scope::Ability),
    ("radius", Scope::Ability),
    ("cap", Scope::Ability),
    ("area", Scope::Ability),
    // A cast gate's target health thresholds (ADR 0098): `80%`.
    ("above", Scope::Ability),
    ("below", Scope::Ability),
    // A class resource gain its aura turns on (`while_aura` or
    // `from_aura` naming the ability, ADR 0108): `5 Momentum`.
    ("aura_gain", Scope::Ability),
    // The cooldown after a use in combat (`combat_cooldown_ms`, ADR 0112):
    // `2 minutes`.
    ("combat_cooldown", Scope::Ability),
    // A toggle's cooldown once its stealth ends (`toggle.cooldown_ms`,
    // ADR 0146): `2 seconds`.
    ("toggle_cooldown", Scope::Ability),
    // A lasting zone's time (ADR 0102): `6 seconds`; and the percent of
    // the first of its rules' effects that has one: `25%`.
    ("zone", Scope::Ability),
    ("zone_percent", Scope::Ability),
    // A finisher's refund (`spend_all.refund`, the user's decision
    // 2026-12-14): `1 Energy per 4 Dread spent`.
    ("refund", Scope::Ability),
    // The summons an ability eats (`summons.consume`, ADR 0110): `3`; a
    // telegraph's delay before it acts (`area.delay_ms`, ADR 0102):
    // `0.5 seconds`; how many more of its class's units its aura lets the
    // caster hold (a unit's `cap_raised_by` naming it): `2`.
    ("consume", Scope::Ability),
    ("delay", Scope::Ability),
    ("cap_raise", Scope::Ability),
    // Ground anchors (ADR 0117), of the kind the ability opens or uses, or
    // whose cap its aura raises: how long one hangs (`15 seconds`), how
    // many its caster holds (`2`; the raised cap, `3`, on an ability
    // raising it) and how near its anchor must be (`anchor.within_mm`,
    // `20 m`).
    ("anchor_life", Scope::Ability),
    ("anchor_cap", Scope::Ability),
    ("anchor_within", Scope::Ability),
    // A class resource gain as the ability is cast (a gain rule
    // `OnSpellCompleted` naming it, ADR 0108): `10 Flux`.
    ("cast_gain", Scope::Ability),
    // A lasting zone's rule numbers (ADR 0102): the first rule damage
    // (`1,200`), how often its `Tick` rules act (`each second`) and the
    // first rule slow, without its sign (`40%`).
    ("zone_damage", Scope::Ability),
    ("zone_each", Scope::Ability),
    ("zone_slow", Scope::Ability),
    // The threshold of the class resource that turns a passive ability's
    // auras on (a passive's `Threshold` naming it, ADR 0108): `80 Flux`.
    ("threshold", Scope::Ability),
    // A strain's spreading (`spread`, ADR 0116): its pulse, reach and
    // host cap, `every 3 seconds within 5 m, on at most 3 enemies at once`;
    // and the most time a copy keeps (`spread.copy_max_ms`): `5 seconds`.
    // (A zone's damage each time its rules deal it is `zone_damage`,
    // above.)
    ("spread", Scope::Ability),
    ("copy", Scope::Ability),
    // The Bloodbinder's (step f): the health a cast costs (`health_cost`,
    // ADR 0108), `1,800 health`; and a lasting zone's first rule heal
    // (ADR 0102), `750`.
    ("health_cost", Scope::Ability),
    ("zone_heal", Scope::Ability),
    // The Tidesinger's (step f): a lasting zone's rule numbers (ADR 0102):
    // how long the first rule slow lasts once laid, after its bearer
    // leaves (`1 second`), how far the first rule move takes a unit
    // (`3 m`), and the dispel type of what it lays, the ability's
    // (`Magic`).
    ("zone_linger", Scope::Ability),
    // How long the first crowd control among a lasting zone's rules lasts
    // (Congealing Pool's root): `3 seconds`.
    ("zone_control", Scope::Ability),
    ("zone_pull", Scope::Ability),
    ("zone_dispel", Scope::Ability),
    // The Wildkeeper's (step f): how near its companion a relayed
    // ability's target may be (`relay.range_mm`, ADR 0111), `15 m`; and
    // the class resource gain each pulse of its heal over time gives (a
    // gain rule `OnHealTick` naming it, ADR 0108), `2 Life Essence`.
    ("relay", Scope::Ability),
    ("tick_gain", Scope::Ability),
    // An effect's numbers.
    ("damage", Scope::Effect),
    ("category", Scope::Effect),
    ("heal", Scope::Effect),
    ("absorb", Scope::Effect),
    ("total", Scope::Effect),
    ("per_tick", Scope::Effect),
    ("each", Scope::Effect),
    ("duration", Scope::Effect),
    ("percent", Scope::Effect),
    ("control", Scope::Effect),
    ("dr", Scope::Effect),
    ("breaks", Scope::Effect),
    ("lockout", Scope::Effect),
    ("distance", Scope::Effect),
    ("dispel", Scope::Effect),
    // A resource gain (`GainResource`, or the one a `Proc` grants):
    // `15 Momentum`.
    ("gain", Scope::Effect),
    // A resource gain rate change (`ResourceRates`' `gain_percent`): `100%`.
    ("rate", Scope::Effect),
    // A purge's count, types, what it takes (its priority) and order:
    // `1 Magic buff at random`.
    ("purge", Scope::Effect),
    // A `Conditional`'s amount when its condition holds, and otherwise:
    // its branch's damage, else its healing, else its resource gain with
    // the resource's name (`40 Dread`), else its crowd control's time
    // (`3 seconds`).
    ("then", Scope::Effect),
    ("else", Scope::Effect),
    // A finisher's growth (ADR 0108): what a `Damage`, `Heal` or over-time
    // effect adds per point spent, over-time effects in all, with the
    // resource's name: `60 per Dread spent`.
    ("per_spent", Scope::Effect),
    // A finisher's crowd control steps: each longer time with the points
    // it takes, `4 seconds at 70 Dread and 5 seconds at 100 Dread`.
    ("steps", Scope::Effect),
    // A regeneration change (`ResourceRates`' `regen_percent`), without
    // its sign: `50%`.
    ("regen", Scope::Effect),
    // A teleport's distance from its target (`offset_mm`): `1.5 m`.
    ("offset", Scope::Effect),
    // A link's share of each blow moved to another unit (ADR 0113): `30%`.
    ("redirect", Scope::Effect),
    // A `Stealth`'s numbers (ADR 0112): the reach within which enemies see
    // the bearer (`2.5 m`), the time damage taken does not break it
    // (`1 second`) and how long it lasts drawn in combat (`6 seconds`).
    ("detection", Scope::Effect),
    ("grace", Scope::Effect),
    ("combat_duration", Scope::Effect),
    // A summoned unit's numbers (ADR 0110, ADR 0111), from its class's
    // `[[units]]`: its lifetime (`8 seconds`), a mirror's share of the
    // owner's damage it repeats (`40%`) and its leash (`25 m`).
    ("lifetime", Scope::Effect),
    ("mirror", Scope::Effect),
    ("leash", Scope::Effect),
    // A proc's numbers (ADR 0114): the share of the blow that fired it a
    // shield takes (`scale = Trigger`, `20%`), the most a stacking shield
    // holds (`max_percent`, `20% of the bearer's maximum health`, also a
    // shield's own), how far its `to` looks (`range_mm`, `12 m`) and how
    // long what it lays lasts (`8 seconds`).
    ("share", Scope::Effect),
    ("stack_cap", Scope::Effect),
    ("reach", Scope::Effect),
    ("proc_duration", Scope::Effect),
    // An ability change's splash (`ModifyAbilities`' `splash`, ADR 0114):
    // `50% of its damage to up to 2 more enemies within 3 m of its target`.
    ("splash", Scope::Effect),
    // Summons' numbers (ADR 0110): how many a `Summon` raises, or the most
    // a `CommandSummons` orders (`2`); what each raised costs (`1 Soul`);
    // the fewest an area's `Summon` raises (`min_total`, `2`); how much
    // faster ordered units swing (`swing_percent`, `50%`); how near the
    // target a unit must stand (a `SummonWithin` condition's or an order's
    // `within_mm`, `5 m`); and a guard order's share of each blow its units
    // take (the unit's `guard.percent`, `40%`).
    ("count", Scope::Effect),
    ("summon_cost", Scope::Effect),
    ("least", Scope::Effect),
    ("swing", Scope::Effect),
    ("within", Scope::Effect),
    ("guard", Scope::Effect),
    // An ability change's numbers (`ModifyAbilities`, ADR 0114), without
    // their signs: its damage or healing change (`amount_percent`,
    // `15%`), its cost change (`cost_percent`, `50%`) and the cooldown it
    // sets (`cooldown_ms`, `4 seconds`).
    ("bonus", Scope::Effect),
    ("cost_change", Scope::Effect),
    ("cooldown_to", Scope::Effect),
    // The PlagueDoctor's numbers (step f): a damage's count scaling, what
    // it adds for each listed aura on the target (`scale.per_aura`,
    // `900`); an ability change's spreading (`ModifyAbilities`' `spread`,
    // ADR 0116), `every 1 second within 8 m`; its cost change without its
    // sign (`cost_percent`), `50%`; and the percent of the first effect a
    // proc lays that has one, without its sign: `20%`.
    ("per_aura", Scope::Effect),
    ("jump", Scope::Effect),
    ("cost_cut", Scope::Effect),
    ("proc_percent", Scope::Effect),
    // The Bloodbinder's numbers (step f): a damage's leech (`leech_percent`,
    // ADR 0113), `50%`; a link's heal echo (`echo_percent`), `40%`; how
    // long a link's ends may stay past its leash (`leash.break_ms`; the
    // leash itself is `{leash}`, and a link's `reach_mm` is `{reach}`),
    // `3 seconds`; the resource a shield gives back used up
    // (`on_depleted`'s gain), `10 Blood`; an ability change paying health
    // costs in a resource (`pay_health_in`), `1 Blood per 1% of health`;
    // and a cleanse's count and the share of their time the effects it
    // moves keep (`max`, `transfer_percent`), `2`, `50%`.
    ("leech", Scope::Effect),
    ("echo", Scope::Effect),
    ("leash_time", Scope::Effect),
    ("depleted_gain", Scope::Effect),
    ("pay_rate", Scope::Effect),
    ("cleanse_max", Scope::Effect),
    ("transfer", Scope::Effect),
    // The Tidesinger's numbers (step f): what a shield lays used up
    // (`on_depleted`): the percent of the first of its effects that has
    // one, without its sign (`30%`), and how long the first lasting one
    // lasts (`3 seconds`); and what a cleanse gives for each effect it
    // removes (`on_each`): its heal (`900`) and its resource gain
    // (`5 Cadence`).
    ("depleted_percent", Scope::Effect),
    ("depleted_time", Scope::Effect),
    ("cleanse_heal", Scope::Effect),
    ("cleanse_gain", Scope::Effect),
    // The Wildkeeper's numbers (step f): a proc's internal cooldown
    // (`cooldown_ms`, ADR 0114), `6 seconds`. (`{guard}` also reads a
    // companion's `ByTarget` order, which guards an ally.)
    ("proc_cooldown", Scope::Effect),
];

/// How long an effect lasts, if it has a time above 0: an aura's duration,
/// or a timed move's.
pub const fn duration_ms(effect: &EffectData) -> Option<u32> {
    let ms = match *effect {
        EffectData::DamageOverTime { duration_ms, .. }
        | EffectData::HealOverTime { duration_ms, .. }
        | EffectData::ApplyCC { duration_ms, .. }
        | EffectData::MovementSpeed { duration_ms, .. }
        | EffectData::DamageDone { duration_ms, .. }
        | EffectData::DamageTaken { duration_ms, .. }
        | EffectData::Mark { duration_ms, .. }
        | EffectData::HealingDone { duration_ms, .. }
        | EffectData::HealingTaken { duration_ms, .. }
        | EffectData::Shield { duration_ms, .. }
        | EffectData::ResourceRates { duration_ms, .. }
        | EffectData::Immunity { duration_ms, .. }
        | EffectData::Parry { duration_ms, .. }
        | EffectData::CommandSummons { duration_ms, .. }
        | EffectData::ModifyAbilities { duration_ms, .. } => duration_ms,
        EffectData::Stealth { duration_ms, .. }
        | EffectData::Link { duration_ms, .. }
        | EffectData::Proc { duration_ms, .. }
        | EffectData::Knockback { duration_ms, .. }
        | EffectData::Pull { duration_ms, .. }
        | EffectData::Charge { duration_ms, .. }
        | EffectData::Leap { duration_ms, .. }
        | EffectData::Dash { duration_ms, .. } => match duration_ms {
            Some(ms) => ms,
            None => 0,
        },
        _ => 0,
    };
    if ms > 0 { Some(ms) } else { None }
}

/// A shield `effect` is, or the first a `Proc` lays.
fn proc_shield(effect: &EffectData) -> Option<&EffectData> {
    match effect {
        EffectData::Shield { .. } => Some(effect),
        EffectData::Proc { effects, .. } => effects
            .iter()
            .find(|e| matches!(e, EffectData::Shield { .. })),
        _ => None,
    }
}

/// The unit a `Summon` raises, from its class's `[[units]]`.
fn summoned<'a>(effect: &EffectData, class: Option<&'a ClassData>) -> Option<&'a UnitData> {
    match effect {
        EffectData::Summon { unit, .. } => {
            class.and_then(|class| class.units.iter().find(|u| u.id == *unit))
        }
        _ => None,
    }
}

/// Whether `effect` of `ability` (of `class`, if a class file defines it)
/// has the value effect placeholder `name` reads.
fn carries(
    name: &str,
    ability: &AbilityData,
    effect: &EffectData,
    class: Option<&ClassData>,
) -> bool {
    match name {
        "damage" => matches!(effect, EffectData::Damage { .. }),
        // A blow's damage categories, instant or over time, a conditional
        // branch's included.
        "category" => has_blow(effect),
        "heal" => matches!(effect, EffectData::Heal { .. }),
        "absorb" => matches!(effect, EffectData::Shield { .. }),
        "total" if matches!(effect, EffectData::Mark { amount, .. } if *amount > 0) => true,
        "total" | "per_tick" | "each" => matches!(
            effect,
            EffectData::DamageOverTime { .. } | EffectData::HealOverTime { .. }
        ),
        "duration" => duration_ms(effect).is_some(),
        "percent" => has_percent(effect),
        "control" | "breaks" => matches!(effect, EffectData::ApplyCC { .. }),
        // A control's kind, or a displacement's (ADR 0098).
        "dr" => matches!(
            effect,
            EffectData::ApplyCC { .. } | EffectData::Knockback { .. } | EffectData::Pull { .. }
        ),
        "lockout" => matches!(effect, EffectData::Interrupt { .. }),
        "distance" => match *effect {
            EffectData::Knockback { distance_mm, .. }
            | EffectData::Pull { distance_mm, .. }
            | EffectData::Leap { distance_mm, .. }
            | EffectData::Dash { distance_mm, .. }
            | EffectData::Teleport { distance_mm, .. } => distance_mm > 0,
            _ => false,
        },
        // An aura's type (ADR 0105): its own, else the ability's.
        "dispel" => effect.own_dispel().is_some() || (ability.dispel.is_some() && effect.lasts()),
        "gain" => match effect {
            EffectData::GainResource { .. } => true,
            EffectData::Proc { effects, .. } => effects
                .iter()
                .any(|e| matches!(e, EffectData::GainResource { .. })),
            _ => false,
        },
        "rate" => {
            matches!(effect, EffectData::ResourceRates { gain_percent, .. } if *gain_percent != 0)
        }
        "purge" => matches!(effect, EffectData::Purge { .. }),
        "per_spent" => effect.per_spent() > 0 && ability.spend_all.is_some(),
        "steps" => !effect.spent_steps().is_empty() && ability.spend_all.is_some(),
        "then" => matches!(effect, EffectData::Conditional { then, .. } if has_amount(then)),
        "else" => {
            matches!(effect, EffectData::Conditional { otherwise, .. } if has_amount(otherwise))
        }
        "regen" => {
            matches!(effect, EffectData::ResourceRates { regen_percent, .. } if *regen_percent != 0)
        }
        "offset" => matches!(
            *effect,
            EffectData::Teleport { offset_mm, .. } | EffectData::TeleportTarget { offset_mm, .. }
                if offset_mm > 0
        ),
        "redirect" => matches!(
            effect,
            EffectData::Link {
                redirect: Some(_),
                ..
            }
        ),
        "detection" => {
            matches!(effect, EffectData::Stealth { detection_mm, .. } if *detection_mm > 0)
        }
        "grace" => matches!(effect, EffectData::Stealth { grace_ms, .. } if *grace_ms > 0),
        "combat_duration" => {
            matches!(effect, EffectData::Stealth { combat_duration_ms, .. } if *combat_duration_ms > 0)
        }
        "lifetime" => summoned(effect, class).is_some_and(|unit| unit.lifetime_ms > 0),
        "mirror" => summoned(effect, class).is_some_and(|unit| unit.mirror.is_some()),
        // A summoned unit's leash, or a link's (ADR 0113).
        "leash" => {
            summoned(effect, class).is_some_and(|unit| unit.leash_mm > 0)
                || matches!(effect, EffectData::Link { leash: Some(leash), .. } if leash.range_mm > 0)
        }
        "leash_time" => {
            matches!(effect, EffectData::Link { leash: Some(leash), .. } if leash.break_ms > 0)
        }
        "share" => proc_shield(effect).is_some_and(|shield| {
            matches!(
                shield,
                EffectData::Shield {
                    scale: Some(ShieldScaleData::Trigger { .. }),
                    ..
                }
            )
        }),
        "stack_cap" => proc_shield(effect).is_some_and(|shield| {
            matches!(
                shield,
                EffectData::Shield {
                    max_percent: Some(_),
                    ..
                }
            )
        }),
        // How far a proc's `to` looks, or a link's share and echo reach.
        "reach" => match effect {
            EffectData::Proc {
                range_mm: Some(mm), ..
            } => *mm > 0,
            EffectData::Link { reach_mm, .. } => *reach_mm > 0,
            _ => false,
        },
        "proc_duration" => match effect {
            EffectData::Proc { effects, .. } => effects.iter().any(|e| duration_ms(e).is_some()),
            _ => false,
        },
        "splash" => matches!(
            effect,
            EffectData::ModifyAbilities {
                splash: Some(_),
                ..
            }
        ),
        "count" => matches!(
            effect,
            EffectData::Summon { .. } | EffectData::CommandSummons { max: Some(_), .. }
        ),
        "summon_cost" => matches!(effect, EffectData::Summon { cost: Some(_), .. }),
        "least" => matches!(effect, EffectData::Summon { min_total, .. } if *min_total > 0),
        "swing" => {
            matches!(effect, EffectData::CommandSummons { swing_percent, .. } if *swing_percent > 0)
        }
        "within" => match effect {
            EffectData::CommandSummons { within_mm, .. } => within_mm.is_some_and(|mm| mm > 0),
            EffectData::Conditional { condition, .. } => {
                matches!(condition, ConditionData::SummonWithin { .. })
            }
            _ => false,
        },
        "bonus" => {
            matches!(effect, EffectData::ModifyAbilities { amount_percent, .. } if *amount_percent != 0)
        }
        "cost_change" => {
            matches!(effect, EffectData::ModifyAbilities { cost_percent, .. } if *cost_percent != 0)
        }
        "cooldown_to" => matches!(
            effect,
            EffectData::ModifyAbilities {
                cooldown_ms: Some(_),
                ..
            }
        ),
        "guard" => match effect {
            EffectData::CommandSummons {
                unit,
                order: OrderKind::Guard | OrderKind::ByTarget,
                ..
            } => class.is_some_and(|class| {
                class
                    .units
                    .iter()
                    .any(|u| u.id == *unit && u.guard.is_some())
            }),
            _ => false,
        },
        "per_aura" => matches!(effect, EffectData::Damage { scale: Some(_), .. }),
        "jump" => matches!(
            effect,
            EffectData::ModifyAbilities { spread: Some(spread), .. }
                if spread.every_ms.is_some_and(|ms| ms > 0)
                    || spread.radius_mm.is_some_and(|mm| mm > 0)
        ),
        "cost_cut" => {
            matches!(effect, EffectData::ModifyAbilities { cost_percent, .. } if *cost_percent != 0)
        }
        "proc_cooldown" => matches!(
            effect,
            EffectData::Proc {
                cooldown_ms: Some(ms),
                ..
            } if *ms > 0
        ),
        "proc_percent" => match effect {
            EffectData::Proc { effects, .. } => effects.iter().any(has_percent),
            _ => false,
        },
        "leech" => matches!(effect, EffectData::Damage { leech_percent, .. } if *leech_percent > 0),
        "echo" => matches!(effect, EffectData::Link { echo_percent, .. } if *echo_percent > 0),
        "depleted_gain" => match effect {
            EffectData::Shield {
                on_depleted: Some(trigger),
                ..
            } => trigger
                .effects
                .iter()
                .any(|e| matches!(e, EffectData::GainResource { .. })),
            _ => false,
        },
        "pay_rate" => matches!(
            effect,
            EffectData::ModifyAbilities {
                pay_health_in: Some(_),
                ..
            }
        ),
        "cleanse_max" => matches!(effect, EffectData::Cleanse { max: Some(n), .. } if *n > 0),
        "depleted_percent" => depleted(effect).any(has_percent),
        "depleted_time" => depleted(effect).any(|e| duration_ms(e).is_some()),
        "cleanse_heal" => cleansed(effect).any(|e| matches!(e, EffectData::Heal { .. })),
        "cleanse_gain" => cleansed(effect).any(|e| matches!(e, EffectData::GainResource { .. })),
        "transfer" => matches!(
            effect,
            EffectData::Cleanse { transfer_percent: Some(p), .. } if *p > 0
        ),
        _ => false,
    }
}

/// The effects a shield lays when used up (`on_depleted`); none for any
/// other effect.
fn depleted(effect: &EffectData) -> impl Iterator<Item = &EffectData> {
    let trigger = match effect {
        EffectData::Shield { on_depleted, .. } => on_depleted.as_ref(),
        _ => None,
    };
    trigger.into_iter().flat_map(|trigger| &trigger.effects)
}

/// The effects a cleanse fires for each effect it removes (`on_each`);
/// none for any other effect.
fn cleansed(effect: &EffectData) -> impl Iterator<Item = &EffectData> {
    let each: &[crate::data::ShieldTriggerData] = match effect {
        EffectData::Cleanse { on_each, .. } => on_each,
        _ => &[],
    };
    each.iter().flat_map(|trigger| &trigger.effects)
}

/// Whether an effect has the percentage `{percent}` reads: a modifier's,
/// a consumed aura's or a `Stealth`'s movement change.
fn has_percent(effect: &EffectData) -> bool {
    match effect {
        EffectData::MovementSpeed { .. }
        | EffectData::DamageDone { .. }
        | EffectData::DamageTaken { .. }
        | EffectData::HealingDone { .. }
        | EffectData::HealingTaken { .. }
        | EffectData::ConsumeAura { .. } => true,
        EffectData::Stealth { speed_percent, .. } => *speed_percent != 0,
        EffectData::Mark { percent, .. } => *percent > 0,
        EffectData::DamageOverTime { health_percent, .. } => *health_percent > 0,
        _ => false,
    }
}

/// Whether an effect is a blow with damage categories, instant or over
/// time, or a `Conditional` holding one in a branch (at any depth, as the
/// page's `categoriesOf` reads them).
fn has_blow(effect: &EffectData) -> bool {
    match effect {
        EffectData::Damage { .. }
        | EffectData::DamageOverTime { .. }
        | EffectData::Mark {
            categories: Some(_),
            ..
        } => true,
        EffectData::Conditional {
            then, otherwise, ..
        } => then.iter().chain(otherwise).any(has_blow),
        _ => false,
    }
}

/// Whether a conditional branch deals damage, heals, shields, gains a
/// resource or lays a crowd control (its time): what `{then}` and `{else}` read.
fn has_amount(branch: &[EffectData]) -> bool {
    branch.iter().any(|e| {
        matches!(
            e,
            EffectData::Damage { .. }
                | EffectData::Heal { .. }
                | EffectData::GainResource { .. }
                | EffectData::ApplyCC { .. }
                | EffectData::Shield { scale: None, .. }
        )
    })
}

/// Whether `conditions` (cast gates, through `Any` and `All`) test the
/// target's health above (`above`) or below a share.
fn has_threshold(conditions: &[ConditionData], above: bool) -> bool {
    conditions.iter().any(|condition| match condition {
        ConditionData::TargetHealthAbove { .. } => above,
        ConditionData::TargetHealthBelow { .. } => !above,
        ConditionData::Any { conditions } | ConditionData::All { conditions } => {
            has_threshold(conditions, above)
        }
        _ => false,
    })
}

/// Whether `class` has a resource gain rule that the ability's aura turns
/// on: `while_aura` or `from_aura` naming it.
fn has_aura_gain(ability: &AbilityData, class: Option<&ClassData>) -> bool {
    class.is_some_and(|class| {
        class.resources.iter().any(|resource| {
            resource.gains.iter().any(|gain| {
                gain.while_aura.as_deref() == Some(ability.id.as_str())
                    || gain.from_aura.as_deref() == Some(ability.id.as_str())
            })
        })
    })
}

/// The anchor kind of `class` an ability opens (`OpenAnchor`), uses
/// (`anchor.kind`) or raises the cap of (`cap_raised_by`), with whether it
/// raises it.
fn anchor_of<'a>(
    ability: &AbilityData,
    class: Option<&'a ClassData>,
) -> Option<(&'a AnchorData, bool)> {
    let class = class?;
    let opened = ability.effects.iter().find_map(|effect| match effect {
        EffectData::OpenAnchor { anchor, .. } => Some(anchor.as_str()),
        _ => None,
    });
    let kind = opened.or(ability.anchor.as_ref().map(|used| used.kind.as_str()));
    if let Some(kind) = kind {
        return class
            .anchors
            .iter()
            .find(|anchor| anchor.id == kind)
            .map(|anchor| (anchor, false));
    }
    class
        .anchors
        .iter()
        .find(|anchor| {
            anchor
                .cap_raised_by
                .iter()
                .any(|raise| raise.ability == ability.id)
        })
        .map(|anchor| (anchor, true))
}

/// The effects of the rules of the ability's lasting zone.
fn zone_effects(ability: &AbilityData) -> impl Iterator<Item = &EffectData> {
    zone_of(ability)
        .into_iter()
        .flat_map(|zone| &zone.rules)
        .flat_map(|rule| &rule.effects)
}

/// The radius of an area's shape, if it has one.
pub const fn radius_mm(shape: &ShapeData) -> Option<u32> {
    match *shape {
        ShapeData::AroundCaster { radius_mm }
        | ShapeData::AroundTarget { radius_mm }
        | ShapeData::AtPoint { radius_mm }
        | ShapeData::Cone { radius_mm, .. }
        | ShapeData::AroundSummon { radius_mm, .. }
        | ShapeData::AroundAnchors { radius_mm } => Some(radius_mm),
        ShapeData::Line { .. } | ShapeData::Chain { .. } => None,
    }
}

/// The lasting zone an ability's area leaves (ADR 0102), if any.
fn zone_of(ability: &AbilityData) -> Option<&ZoneData> {
    ability.area.as_ref().and_then(|area| area.zone.as_ref())
}

/// Whether the ability (of `class`, if a class file defines it) has the
/// value ability placeholder `name` reads.
fn ability_has(name: &str, ability: &AbilityData, class: Option<&ClassData>) -> bool {
    match name {
        "range" => ability.range_mm > 0,
        "cast" => ability.cast_time_ms > 0,
        "cooldown" => ability.cooldown_ms > 0,
        "cost" => ability.resource_cost > 0,
        "school" => ability.school != crate::data::NO_SCHOOL,
        "charges" => ability.charges.is_some(),
        "pulses" => ability.channel.is_some(),
        "move" => ability.channel.is_some() && ability.cast_while_moving,
        "radius" => ability
            .area
            .as_ref()
            .is_some_and(|area| radius_mm(&area.shape).is_some()),
        "cap" | "area" => ability.area.is_some(),
        "above" => has_threshold(&ability.conditions, true),
        "below" => has_threshold(&ability.conditions, false),
        "aura_gain" => has_aura_gain(ability, class),
        "combat_cooldown" => ability.combat_cooldown_ms.is_some_and(|ms| ms > 0),
        "toggle_cooldown" => ability
            .toggle
            .as_ref()
            .is_some_and(|toggle| toggle.cooldown_ms > 0),
        "zone" => zone_of(ability).is_some_and(|zone| zone.duration_ms > 0),
        "zone_percent" => zone_of(ability).is_some_and(|zone| {
            zone.rules
                .iter()
                .flat_map(|rule| &rule.effects)
                .any(has_percent)
        }),
        "refund" => ability
            .spend_all
            .as_ref()
            .is_some_and(|spend| spend.refund.is_some()),
        "consume" => ability
            .summons
            .as_ref()
            .is_some_and(|summons| summons.consume > 0 || summons.consume_all),
        "delay" => ability.area.as_ref().is_some_and(|area| area.delay_ms > 0),
        "cap_raise" => class.is_some_and(|class| {
            class.units.iter().any(|unit| {
                unit.cap_raised_by
                    .iter()
                    .any(|raise| raise.ability == ability.id)
            })
        }),
        "anchor_life" | "anchor_cap" => anchor_of(ability, class).is_some(),
        "anchor_within" => ability
            .anchor
            .as_ref()
            .is_some_and(|used| used.within_mm > 0),
        "cast_gain" => class.is_some_and(|class| {
            class.resources.iter().any(|resource| {
                resource.gains.iter().any(|gain| {
                    matches!(
                        gain.trigger,
                        GainTrigger::OnSpellCompleted | GainTrigger::OnHit
                    )
                        && gain.while_aura.is_none()
                        && gain.unless_aura.is_none()
                        && gain.abilities.contains(&ability.id)
                })
            })
        }),
        "zone_damage" => {
            zone_effects(ability).any(|effect| matches!(effect, EffectData::Damage { .. }))
        }
        "zone_each" => zone_of(ability).is_some_and(|zone| zone.interval_ms > 0),
        // Only a slow: a zone that speeds units up has no "slower" to say.
        "zone_slow" => zone_effects(ability)
            .any(|effect| matches!(effect, EffectData::MovementSpeed { percent, .. } if *percent < 0)),
        "threshold" => class.is_some_and(|class| {
            class.passives.iter().flat_map(|p| &p.effects).any(|effect| {
                matches!(effect, PassiveEffectData::Threshold { ability: id, .. } if *id == ability.id)
            })
        }),
        "health_cost" => ability.health_cost > 0,
        "zone_heal" => {
            zone_effects(ability).any(|effect| matches!(effect, EffectData::Heal { .. }))
        }
        "zone_linger" => zone_effects(ability).any(|effect| {
            matches!(effect, EffectData::MovementSpeed { percent, duration_ms, .. }
                if *percent < 0 && *duration_ms > 0)
        }),
        "zone_control" => {
            zone_effects(ability).any(|effect| matches!(effect, EffectData::ApplyCC { .. }))
        }
        "zone_pull" => zone_effects(ability).any(|effect| {
            matches!(effect, EffectData::Pull { distance_mm, .. }
                | EffectData::Knockback { distance_mm, .. } if *distance_mm > 0)
        }),
        "zone_dispel" => ability.dispel.is_some() && zone_effects(ability).any(EffectData::lasts),
        "relay" => ability.relay.as_ref().is_some_and(|relay| relay.range_mm > 0),
        "tick_gain" => class.is_some_and(|class| {
            class.resources.iter().any(|resource| {
                resource.gains.iter().any(|gain| {
                    gain.trigger == GainTrigger::OnHealTick
                        && gain.while_aura.is_none()
                        && gain.unless_aura.is_none()
                        && gain.abilities.contains(&ability.id)
                })
            })
        }),
        "spread" => ability.spread.is_some(),
        "copy" => ability
            .spread
            .as_ref()
            .is_some_and(|spread| spread.copy_max_ms.is_some_and(|ms| ms > 0)),
        _ => false,
    }
}

/// What is wrong with `template` for `ability` of `class` (`None` for a
/// shared ability), one message per fault; empty when the page can fill
/// it.
pub fn check(template: &str, ability: &AbilityData, class: Option<&ClassData>) -> Vec<String> {
    let mut errors = Vec::new();
    if template.trim().is_empty() {
        errors.push("is empty".to_owned());
    }
    if template.len() > MAX_TOOLTIP_CHARS {
        errors.push(format!("is longer than {MAX_TOOLTIP_CHARS} bytes"));
    }
    let mut rest = template;
    loop {
        let open = rest.find('{');
        let close = rest.find('}');
        match (open, close) {
            (None, None) => break,
            (None, Some(_)) => {
                errors.push("has a `}` without its `{`".to_owned());
                break;
            }
            (Some(open), Some(close)) if close < open => {
                errors.push("has a `}` without its `{`".to_owned());
                break;
            }
            (Some(_), None) => {
                errors.push("has a `{` without its `}`".to_owned());
                break;
            }
            (Some(open), Some(close)) => {
                let token = &rest[open + 1..close];
                if token.contains('{') {
                    errors.push("has a `{` without its `}`".to_owned());
                    break;
                }
                if let Some(error) = check_placeholder(token, ability, class) {
                    errors.push(error);
                }
                rest = &rest[close + 1..];
            }
        }
    }
    errors
}

/// What is wrong with one placeholder (the text between its braces), if
/// anything.
fn check_placeholder(
    token: &str,
    ability: &AbilityData,
    class: Option<&ClassData>,
) -> Option<String> {
    let (name, index) = match token.split_once('.') {
        None => (token, None),
        Some((name, digits)) => {
            let index = digits
                .parse::<usize>()
                .ok()
                .filter(|&n| n >= 1 && !digits.starts_with('0'));
            match index {
                Some(index) => (name, Some(index)),
                None => {
                    return Some(format!(
                        "`{{{token}}}`: an effect number counts from 1 (`{{{name}.1}}`)"
                    ));
                }
            }
        }
    };
    let Some(&(_, scope)) = PLACEHOLDERS.iter().find(|(known, _)| *known == name) else {
        return Some(format!("unknown placeholder `{{{token}}}`"));
    };
    match (scope, index) {
        (Scope::Ability, Some(_)) => Some(format!(
            "`{{{token}}}`: `{name}` is the ability's, not an effect's; write `{{{name}}}`"
        )),
        (Scope::Ability, None) => (!ability_has(name, ability, class))
            .then(|| format!("`{{{token}}}`: the ability has no {name}")),
        (Scope::Effect, Some(index)) => match ability.effects.get(index - 1) {
            None => Some(format!(
                "`{{{token}}}`: the ability has {} effect(s), not {index}",
                ability.effects.len()
            )),
            Some(effect) => (!carries(name, ability, effect, class))
                .then(|| format!("`{{{token}}}`: effect {index} has no {name}")),
        },
        // A bare total adds every over-time effect's: damage and healing
        // never add up, so it names one by number then.
        (Scope::Effect, None)
            if name == "total"
                && ability
                    .effects
                    .iter()
                    .any(|e| matches!(e, EffectData::DamageOverTime { .. }))
                && ability
                    .effects
                    .iter()
                    .any(|e| matches!(e, EffectData::HealOverTime { .. })) =>
        {
            Some(format!(
                "`{{{token}}}`: the ability has damage and healing over time; name one (`{{total.N}}`)"
            ))
        }
        (Scope::Effect, None) => (!ability
            .effects
            .iter()
            .any(|effect| carries(name, ability, effect, class)))
        .then(|| format!("`{{{token}}}`: no effect of the ability has a {name}")),
    }
}
