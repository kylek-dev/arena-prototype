//! Tooltip templates (ADR 0121): checks of an ability's `tooltip` text.
//!
//! A template is plain words with placeholders the page fills from the
//! ability's own numbers (`web/src/domain/abilities/tooltip-template.ts`),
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

use crate::data::{AbilityData, EffectData, ShapeData};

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
    ("radius", Scope::Ability),
    ("cap", Scope::Ability),
    ("area", Scope::Ability),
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

/// Whether `effect` of `ability` has the value effect placeholder `name`
/// reads.
fn carries(name: &str, ability: &AbilityData, effect: &EffectData) -> bool {
    match name {
        "damage" => matches!(effect, EffectData::Damage { .. }),
        // A blow's damage categories, instant or over time.
        "category" => matches!(
            effect,
            EffectData::Damage { .. } | EffectData::DamageOverTime { .. }
        ),
        "heal" => matches!(effect, EffectData::Heal { .. }),
        "absorb" => matches!(effect, EffectData::Shield { .. }),
        "total" | "per_tick" | "each" => matches!(
            effect,
            EffectData::DamageOverTime { .. } | EffectData::HealOverTime { .. }
        ),
        "duration" => duration_ms(effect).is_some(),
        "percent" => matches!(
            effect,
            EffectData::MovementSpeed { .. }
                | EffectData::DamageDone { .. }
                | EffectData::DamageTaken { .. }
                | EffectData::HealingDone { .. }
                | EffectData::HealingTaken { .. }
                | EffectData::ConsumeAura { .. }
        ),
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
        _ => false,
    }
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

/// Whether the ability has the value ability placeholder `name` reads.
fn ability_has(name: &str, ability: &AbilityData) -> bool {
    match name {
        "range" => ability.range_mm > 0,
        "cast" => ability.cast_time_ms > 0,
        "cooldown" => ability.cooldown_ms > 0,
        "cost" => ability.resource_cost > 0,
        "school" => ability.school != crate::data::NO_SCHOOL,
        "charges" => ability.charges.is_some(),
        "pulses" => ability.channel.is_some(),
        "radius" => ability
            .area
            .as_ref()
            .is_some_and(|area| radius_mm(&area.shape).is_some()),
        "cap" | "area" => ability.area.is_some(),
        _ => false,
    }
}

/// What is wrong with `template` for `ability`, one message per fault;
/// empty when the page can fill it.
pub fn check(template: &str, ability: &AbilityData) -> Vec<String> {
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
                if let Some(error) = check_placeholder(token, ability) {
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
fn check_placeholder(token: &str, ability: &AbilityData) -> Option<String> {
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
        (Scope::Ability, None) => (!ability_has(name, ability))
            .then(|| format!("`{{{token}}}`: the ability has no {name}")),
        (Scope::Effect, Some(index)) => match ability.effects.get(index - 1) {
            None => Some(format!(
                "`{{{token}}}`: the ability has {} effect(s), not {index}",
                ability.effects.len()
            )),
            Some(effect) => (!carries(name, ability, effect))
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
            .any(|effect| carries(name, ability, effect)))
        .then(|| format!("`{{{token}}}`: no effect of the ability has a {name}")),
    }
}
