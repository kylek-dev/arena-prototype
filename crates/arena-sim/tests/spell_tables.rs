//! The page's spell tables, generated from the combat data (ADR 0093).
//!
//! `web/src/generated/spells.js` (the table) and `spells.d.ts` (its types)
//! hold every ability of the embedded data in spell index order, and
//! `assets/icons/manifest.json` every painted icon the data names (ADR 0120,
//! read by `scripts/prepare_icons.py`). This test fails when they differ
//! from what the data makes, so a data change that
//! is not regenerated never ships. Regenerate with
//!
//! ```text
//! ARENA_WRITE_GENERATED=1 cargo test -p arena-sim --test spell_tables
//! ```

use std::fmt::Write as _;
use std::path::PathBuf;

use arena_sim::classes::Class;
use arena_sim::data::Role;
use arena_sim::data::{
    self, AbilityData, CombatData, ConditionData, EffectData, Gcd, ScaleData, TargetType,
};
use arena_sim::spells::SpellId;

const BANNER: &str = "Generated from assets/data by crates/arena-sim/tests/spell_tables.rs \
(ARENA_WRITE_GENERATED=1 cargo test -p arena-sim --test spell_tables). Do not edit.";

/// A JSON string literal (also valid JavaScript).
fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if u32::from(c) < 0x20 || c == '\u{2028}' || c == '\u{2029}' => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A list of ids as a JavaScript array.
fn keys(ids: &[String]) -> String {
    let quoted: Vec<_> = ids.iter().map(|id| quote(id)).collect();
    format!("[{}]", quoted.join(", "))
}

fn categories(list: Vec<arena_sim::spells::DamageCategory>) -> String {
    let names: Vec<_> = list.iter().map(|c| quote(&format!("{c:?}"))).collect();
    format!("[{}]", names.join(", "))
}

/// A damage modifier's filter (ADR 0103), or nothing.
fn damage_filter(
    category: Option<arena_sim::spells::DamageCategory>,
    except_caster: bool,
) -> String {
    let mut out = String::new();
    if let Some(category) = category {
        let _ = write!(out, ", category: {}", quote(&format!("{category:?}")));
    }
    if except_caster {
        out.push_str(", exceptCaster: true");
    }
    out
}

/// A missing-health bonus (ADR 0103), or nothing.
fn missing(bonus: Option<data::MissingHealthData>) -> String {
    bonus.map_or_else(String::new, |bonus| {
        format!(
            ", missingHealth: {{ everyPercent: {}, percent: {}, maxPercent: {} }}",
            bonus.every_percent, bonus.percent, bonus.max_percent
        )
    })
}

/// A dispel's per-removal triggers (ADR 0105), or nothing.
fn each(on_each: &[data::ShieldTriggerData]) -> String {
    if on_each.is_empty() {
        return String::new();
    }
    let triggers: Vec<_> = on_each
        .iter()
        .map(|trigger| {
            let inner: Vec<_> = trigger.effects.iter().map(effect).collect();
            format!(
                "{{ to: \"{:?}\", effects: [{}] }}",
                trigger.to,
                inner.join(", ")
            )
        })
        .collect();
    format!(", onEach: [{}]", triggers.join(", "))
}

/// A count scaling as the file writes it (ADR 0098), or nothing.
fn scale(scale: &Option<ScaleData>) -> String {
    scale.as_ref().map_or_else(String::new, |scale| {
        let auras: Vec<_> = scale.auras.iter().map(|id| quote(id)).collect();
        format!(
            ", scale: {{ perAura: {}, auras: [{}], max: {} }}",
            scale.per_aura,
            auras.join(", "),
            scale.max
        )
    })
}

/// A condition as the file writes it (ADR 0098).
fn condition(condition: &ConditionData) -> String {
    let list = |conditions: &[ConditionData]| {
        let inner: Vec<_> = conditions.iter().map(self::condition).collect();
        format!("[{}]", inner.join(", "))
    };
    match condition {
        ConditionData::TargetHealthAbove { percent } => {
            format!("{{ type: \"TargetHealthAbove\", percent: {percent} }}")
        }
        ConditionData::TargetHealthBelow { percent } => {
            format!("{{ type: \"TargetHealthBelow\", percent: {percent} }}")
        }
        ConditionData::TargetHasAura { ability, own } => format!(
            "{{ type: \"TargetHasAura\", ability: {}, own: {own} }}",
            quote(ability)
        ),
        ConditionData::TargetLacksAura { ability, own } => format!(
            "{{ type: \"TargetLacksAura\", ability: {}, own: {own} }}",
            quote(ability)
        ),
        ConditionData::CasterHasAura { ability } => {
            format!("{{ type: \"CasterHasAura\", ability: {} }}", quote(ability))
        }
        ConditionData::TargetStunned => "{ type: \"TargetStunned\" }".to_owned(),
        ConditionData::TargetLostControl => "{ type: \"TargetLostControl\" }".to_owned(),
        ConditionData::TargetSlowedOrRooted => "{ type: \"TargetSlowedOrRooted\" }".to_owned(),
        ConditionData::CasterStealthed => "{ type: \"CasterStealthed\" }".to_owned(),
        ConditionData::CasterBehind => "{ type: \"CasterBehind\" }".to_owned(),
        ConditionData::Empowered => "{ type: \"Empowered\" }".to_owned(),
        ConditionData::IsCastTarget => "{ type: \"IsCastTarget\" }".to_owned(),
        ConditionData::CasterSummons {
            unit,
            at_least,
            at_most,
        } => {
            let most = at_most.map_or(String::new(), |most| format!(", atMost: {most}"));
            format!(
                "{{ type: \"CasterSummons\", unit: {}, atLeast: {at_least}{most} }}",
                quote(unit)
            )
        }
        ConditionData::SummonWithin { unit, within_mm } => format!(
            "{{ type: \"SummonWithin\", unit: {}, withinMm: {within_mm} }}",
            quote(unit)
        ),
        ConditionData::Any { conditions } => {
            format!("{{ type: \"Any\", conditions: {} }}", list(conditions))
        }
        ConditionData::All { conditions } => {
            format!("{{ type: \"All\", conditions: {} }}", list(conditions))
        }
    }
}

/// An effect's finisher scaling and own school (ADR 0107, ADR 0108),
/// written only when set.
fn extras(effect: &EffectData) -> String {
    let mut out = String::new();
    if effect.per_spent() > 0 {
        let _ = write!(out, ", perSpent: {}", effect.per_spent());
    }
    let steps = effect.spent_steps();
    if !steps.is_empty() {
        let steps: Vec<String> = steps
            .iter()
            .map(|step| format!("{{ atLeast: {}, addMs: {} }}", step.at_least, step.add_ms))
            .collect();
        let _ = write!(out, ", perSpentSteps: [{}]", steps.join(", "));
    }
    if let Some(school) = effect.own_school() {
        let _ = write!(out, ", school: {}", quote(school));
    }
    if let EffectData::DamageOverTime {
        non_lethal: true, ..
    } = effect
    {
        out.push_str(", nonLethal: true");
    }
    out
}

/// One effect as the file writes it: its `type` and fields, times in ms,
/// and its own dispel type if it names one (ADR 0105).
fn effect(effect: &EffectData) -> String {
    let written = effect_fields(effect);
    let extra = extras(effect);
    let written = if extra.is_empty() {
        written
    } else {
        format!(
            "{}{extra} }}",
            written
                .strip_suffix(" }")
                .expect("an effect closes its braces")
        )
    };
    match effect.own_dispel() {
        Some(kind) => format!(
            "{}, dispel: {} }}",
            written
                .strip_suffix(" }")
                .expect("an effect closes its braces"),
            quote(kind.name())
        ),
        None => written,
    }
}

/// A timed move's pace (ADR 0106): a speed or a duration.
fn pace(speed: Option<u32>, duration: Option<u32>) -> String {
    match (speed, duration) {
        (Some(speed), _) => format!(", speedMmPerS: {speed}"),
        (None, Some(ms)) => format!(", durationMs: {ms}"),
        (None, None) => String::new(),
    }
}

fn stop(stop_mm: u32) -> String {
    if stop_mm > 0 {
        format!(", stopMm: {stop_mm}")
    } else {
        String::new()
    }
}

/// `blockedByRoot`, written only when it is not the effect's default.
const fn root(blocked: bool, default: bool) -> &'static str {
    match (blocked == default, blocked) {
        (true, _) => "",
        (false, true) => ", blockedByRoot: true",
        (false, false) => ", blockedByRoot: false",
    }
}

fn standing_field(standing: arena_sim::forced::Standing) -> &'static str {
    match standing {
        arena_sim::forced::Standing::Facing => "",
        arena_sim::forced::Standing::Backward => ", standing: \"Backward\"",
    }
}

/// When damage breaks a control (ADR 0118), as the tooltip reads it, with
/// the share damage over time must reach (`periodicPercent`, the user's
/// decision 2026-12-21) when it has one.
fn breaks(rules: arena_sim::spells::ControlRules) -> String {
    use arena_sim::spells::Breaks;
    let periodic = match (rules.breaks, rules.periodic_percent) {
        (Breaks::Never, _) | (_, 0) => String::new(),
        (_, share) => format!(", periodicPercent: {share}"),
    };
    match rules.breaks {
        Breaks::Never => "{ type: \"Never\" }".to_owned(),
        Breaks::AnyDamage => format!("{{ type: \"AnyDamage\"{periodic} }}"),
        Breaks::Threshold {
            percent,
            grace_ticks,
        } => format!(
            "{{ type: \"Threshold\", percent: {percent}, graceMs: {}{periodic} }}",
            u64::from(grace_ticks) * 1_000 / arena_sim::TICKS_PER_SECOND
        ),
    }
}

fn effect_fields(effect: &EffectData) -> String {
    match *effect {
        EffectData::Damage {
            amount,
            categories: c,
            scale: ref scaled,
            leech_percent,
            ..
        } => {
            // Leech (ADR 0113), written only when set.
            let leech = if leech_percent > 0 {
                format!(", leechPercent: {leech_percent}")
            } else {
                String::new()
            };
            format!(
                "{{ type: \"Damage\", amount: {amount}, categories: {}{}{leech} }}",
                categories(c.to_vec()),
                scale(scaled)
            )
        }
        EffectData::Heal {
            amount,
            scale: ref scaled,
            ..
        } => format!("{{ type: \"Heal\", amount: {amount}{} }}", scale(scaled)),
        EffectData::DamageOverTime {
            amount,
            duration_ms,
            tick_interval_ms,
            categories: c,
            ..
        } => format!(
            "{{ type: \"DamageOverTime\", amount: {amount}, durationMs: {duration_ms}, tickIntervalMs: {tick_interval_ms}, categories: {} }}",
            categories(c.to_vec())
        ),
        EffectData::HealOverTime {
            amount,
            duration_ms,
            tick_interval_ms,
            ..
        } => format!(
            "{{ type: \"HealOverTime\", amount: {amount}, durationMs: {duration_ms}, tickIntervalMs: {tick_interval_ms} }}"
        ),
        EffectData::ApplyCC {
            category,
            duration_ms,
            after_move,
            ..
        } => format!(
            "{{ type: \"ApplyCC\", category: \"{category:?}\", durationMs: {duration_ms}{}, breaks: {}, dr: \"{:?}\" }}",
            if after_move { ", afterMove: true" } else { "" },
            breaks(CombatData::embedded().rules().controls.resolve(effect)),
            // Its diminishing returns kind, from the rules (ADR 0098).
            CombatData::embedded()
                .rules()
                .diminishing_returns
                .kinds
                .of(category)
        ),
        EffectData::ApplyAura {
            ref ability,
            effect,
        } => format!(
            "{{ type: \"ApplyAura\", ability: {}, effect: {effect} }}",
            quote(ability)
        ),
        EffectData::MovementSpeed {
            percent,
            duration_ms,
            ..
        } => {
            format!("{{ type: \"MovementSpeed\", percent: {percent}, durationMs: {duration_ms} }}")
        }
        EffectData::DamageDone {
            percent,
            duration_ms,
            category,
            except_caster,
            ref except_ability,
            ..
        } => format!(
            "{{ type: \"DamageDone\", percent: {percent}, durationMs: {duration_ms}{}{} }}",
            damage_filter(category, except_caster),
            except_ability
                .as_ref()
                .map_or_else(String::new, |id| format!(", exceptAbility: \"{id}\""))
        ),
        EffectData::DamageTaken {
            percent,
            duration_ms,
            category,
            except_caster,
            ..
        } => format!(
            "{{ type: \"DamageTaken\", percent: {percent}, durationMs: {duration_ms}{} }}",
            damage_filter(category, except_caster)
        ),
        EffectData::HealingDone {
            percent,
            duration_ms,
            missing_health,
            ..
        } => format!(
            "{{ type: \"HealingDone\", percent: {percent}, durationMs: {duration_ms}{} }}",
            missing(missing_health)
        ),
        EffectData::HealingTaken {
            percent,
            duration_ms,
            spread_max_ms,
            ..
        } => format!(
            "{{ type: \"HealingTaken\", percent: {percent}, durationMs: {duration_ms}{} }}",
            spread_max_ms.map_or_else(String::new, |ms| format!(", spreadMaxMs: {ms}"))
        ),
        EffectData::Shield {
            amount,
            duration_ms,
            scale: shield_scale,
            stack,
            max_percent,
            ref on_depleted,
            ref on_removed,
            ..
        } => {
            let scale = shield_scale.map_or_else(String::new, |scale| match scale {
                data::ShieldScaleData::CasterMaxHealth { percent } => {
                    format!(", scale: {{ type: \"CasterMaxHealth\", percent: {percent} }}")
                }
                data::ShieldScaleData::TargetMaxHealth { percent } => {
                    format!(", scale: {{ type: \"TargetMaxHealth\", percent: {percent} }}")
                }
                data::ShieldScaleData::CasterMissingHealth { percent } => {
                    format!(", scale: {{ type: \"CasterMissingHealth\", percent: {percent} }}")
                }
                data::ShieldScaleData::PerSummon {
                    percent_per,
                    max_percent,
                } => format!(
                    ", scale: {{ type: \"PerSummon\", percentPer: {percent_per}, maxPercent: {max_percent} }}"
                ),
                data::ShieldScaleData::Trigger { percent } => {
                    format!(", scale: {{ type: \"Trigger\", percent: {percent} }}")
                }
            });
            let stack = match stack {
                data::ShieldStack::Replace => String::new(),
                data::ShieldStack::Add => ", stack: \"Add\"".to_owned(),
            };
            let max_percent =
                max_percent.map_or_else(String::new, |max| format!(", maxPercent: {max}"));
            let trigger = |field: &str, trigger: &Option<data::ShieldTriggerData>| {
                trigger.as_ref().map_or_else(String::new, |trigger| {
                    let inner: Vec<_> = trigger.effects.iter().map(self::effect).collect();
                    format!(
                        ", {field}: {{ to: \"{:?}\", effects: [{}] }}",
                        trigger.to,
                        inner.join(", ")
                    )
                })
            };
            format!(
                "{{ type: \"Shield\", amount: {amount}, durationMs: {duration_ms}{scale}{stack}{max_percent}{}{} }}",
                trigger("onDepleted", on_depleted),
                trigger("onRemoved", on_removed)
            )
        }
        EffectData::Cleanse {
            max,
            ref types,
            ref categories,
            roots_and_slows,
            include_control,
            order,
            transfer_percent,
            include_healing_reduction,
            ref on_each,
        } => {
            let types: Vec<_> = types.iter().map(|kind| quote(kind.name())).collect();
            let mut out = format!("{{ type: \"Cleanse\", types: [{}]", types.join(", "));
            if !categories.is_empty() {
                let _ = write!(
                    out,
                    ", categories: {}",
                    self::categories(categories.clone())
                );
            }
            if roots_and_slows {
                out.push_str(", rootsAndSlows: true");
            }
            if !include_control {
                out.push_str(", includeControl: false");
            }
            if let Some(max) = max {
                let _ = write!(out, ", max: {max}");
            }
            if order != arena_sim::dispel::RemovalOrder::Random {
                let _ = write!(out, ", order: \"{order:?}\"");
            }
            if let Some(percent) = transfer_percent {
                let _ = write!(out, ", transferPercent: {percent}");
            }
            if include_healing_reduction {
                out.push_str(", includeHealingReduction: true");
            }
            out.push_str(&each(on_each));
            out.push_str(" }");
            out
        }
        EffectData::Purge {
            ref types,
            ref priority,
            max,
            order,
            ref on_each,
        } => {
            let types: Vec<_> = types.iter().map(|kind| quote(kind.name())).collect();
            let priority: Vec<_> = priority
                .iter()
                .map(|tier| quote(&format!("{tier:?}")))
                .collect();
            let mut out = format!(
                "{{ type: \"Purge\", types: [{}], priority: [{}]",
                types.join(", "),
                priority.join(", ")
            );
            if let Some(max) = max {
                let _ = write!(out, ", max: {max}");
            }
            if order != arena_sim::dispel::RemovalOrder::Random {
                let _ = write!(out, ", order: \"{order:?}\"");
            }
            out.push_str(&each(on_each));
            out.push_str(" }");
            out
        }
        EffectData::BreakShields => "{ type: \"BreakShields\" }".to_owned(),
        EffectData::RefreshAura { ref ability } => {
            format!("{{ type: \"RefreshAura\", ability: {} }}", quote(ability))
        }
        // ADR 0116: a consume of the caster's auras of an ability.
        EffectData::ConsumeAura {
            ref ability,
            percent,
        } => format!(
            "{{ type: \"ConsumeAura\", ability: {}, percent: {percent} }}",
            quote(ability)
        ),
        // ADR 0114: procs, ability modifiers and cooldown changes.
        EffectData::Proc {
            duration_ms,
            on,
            to,
            range_mm,
            ref abilities,
            category,
            ref units,
            order,
            direct,
            ref while_aura,
            ref unless_aura,
            cooldown_ms,
            once_per_unit,
            ref effects,
            ..
        } => {
            let mut out = format!("{{ type: \"Proc\", on: {}", quote(&format!("{on:?}")));
            if let Some(ms) = duration_ms {
                let _ = write!(out, ", durationMs: {ms}");
            }
            if to != data::ProcRecipient::Bearer {
                let _ = write!(out, ", to: {}", quote(&format!("{to:?}")));
            }
            if let Some(range) = range_mm {
                let _ = write!(out, ", rangeMm: {range}");
            }
            if !abilities.is_empty() {
                let _ = write!(out, ", abilities: {}", keys(abilities));
            }
            if let Some(category) = category {
                let _ = write!(out, ", category: {}", quote(&format!("{category:?}")));
            }
            if !units.is_empty() {
                let _ = write!(out, ", units: {}", keys(units));
            }
            if let Some(order) = order {
                let _ = write!(out, ", order: {}", quote(&format!("{order:?}")));
            }
            if direct {
                out.push_str(", direct: true");
            }
            if let Some(id) = while_aura {
                let _ = write!(out, ", whileAura: {}", quote(id));
            }
            if let Some(id) = unless_aura {
                let _ = write!(out, ", unlessAura: {}", quote(id));
            }
            if let Some(ms) = cooldown_ms {
                let _ = write!(out, ", cooldownMs: {ms}");
            }
            if once_per_unit {
                out.push_str(", oncePerUnit: true");
            }
            let inner: Vec<_> = effects.iter().map(self::effect).collect();
            let _ = write!(out, ", effects: [{}] }}", inner.join(", "));
            out
        }
        EffectData::ModifyAbilities {
            duration_ms,
            ref abilities,
            ref tags,
            ref resource,
            instant,
            amount_percent,
            cost_percent,
            cooldown_ms,
            splash,
            ref pay_health_in,
            spread,
            ..
        } => {
            let mut out = format!("{{ type: \"ModifyAbilities\", durationMs: {duration_ms}");
            if !abilities.is_empty() {
                let _ = write!(out, ", abilities: {}", keys(abilities));
            }
            if !tags.is_empty() {
                let _ = write!(out, ", tags: {}", keys(tags));
            }
            if let Some(resource) = resource {
                let _ = write!(out, ", resource: {}", quote(resource));
            }
            if instant {
                out.push_str(", instant: true");
            }
            if amount_percent != 0 {
                let _ = write!(out, ", amountPercent: {amount_percent}");
            }
            if cost_percent != 0 {
                let _ = write!(out, ", costPercent: {cost_percent}");
            }
            if let Some(ms) = cooldown_ms {
                let _ = write!(out, ", cooldownMs: {ms}");
            }
            if let Some(splash) = splash {
                let _ = write!(
                    out,
                    ", splash: {{ radiusMm: {}, maxTargets: {}, percent: {} }}",
                    splash.radius_mm, splash.max_targets, splash.percent
                );
            }
            if let Some(pay) = pay_health_in {
                let _ = write!(
                    out,
                    ", payHealthIn: {{ resource: {}, perPercent: {} }}",
                    quote(&pay.resource),
                    pay.per_percent
                );
            }
            // ADR 0116: a faster or wider spread.
            if let Some(spread) = spread {
                let mut parts = Vec::new();
                if let Some(ms) = spread.every_ms {
                    parts.push(format!("everyMs: {ms}"));
                }
                if let Some(mm) = spread.radius_mm {
                    parts.push(format!("radiusMm: {mm}"));
                }
                let _ = write!(out, ", spread: {{ {} }}", parts.join(", "));
            }
            out.push_str(" }");
            out
        }
        EffectData::ReduceCooldown {
            ref abilities,
            by_ms,
            reset,
        } => {
            let how = if reset {
                ", reset: true".to_owned()
            } else {
                format!(", byMs: {by_ms}")
            };
            format!(
                "{{ type: \"ReduceCooldown\", abilities: {}{how} }}",
                keys(abilities)
            )
        }
        EffectData::GainResource {
            ref resource,
            amount,
        } => format!(
            "{{ type: \"GainResource\", resource: {}, amount: {amount} }}",
            quote(resource)
        ),
        EffectData::ResourceRates {
            ref resource,
            duration_ms,
            gain_percent,
            regen_percent,
            pause_decay,
            ..
        } => format!(
            "{{ type: \"ResourceRates\", resource: {}, durationMs: {duration_ms}, gainPercent: {gain_percent}, regenPercent: {regen_percent}, pauseDecay: {pause_decay} }}",
            quote(resource)
        ),
        EffectData::Interrupt { lockout_ms } => {
            format!("{{ type: \"Interrupt\", lockoutMs: {lockout_ms} }}")
        }
        EffectData::Immunity {
            duration_ms,
            ref to,
            category,
            untargetable,
            cannot_cast,
            cannot_move,
            pause_periodic,
            cancel_on_recast,
            ends_on_hostile,
            ..
        } => {
            let to: Vec<_> = to.iter().map(|kind| quote(&format!("{kind:?}"))).collect();
            let mut out = format!(
                "{{ type: \"Immunity\", durationMs: {duration_ms}, to: [{}]",
                to.join(", ")
            );
            if let Some(category) = category {
                let _ = write!(out, ", category: {}", quote(&format!("{category:?}")));
            }
            for (on, field) in [
                (untargetable, "untargetable"),
                (cannot_cast, "cannotCast"),
                (cannot_move, "cannotMove"),
                (pause_periodic, "pausePeriodic"),
                (cancel_on_recast, "cancelOnRecast"),
                (ends_on_hostile, "endsOnHostile"),
            ] {
                if on {
                    let _ = write!(out, ", {field}: true");
                }
            }
            out.push_str(" }");
            out
        }
        EffectData::Parry {
            duration_ms,
            arc_degrees,
            ..
        } => format!("{{ type: \"Parry\", durationMs: {duration_ms}, arcDegrees: {arc_degrees} }}"),
        EffectData::Stealth {
            duration_ms,
            combat_duration_ms,
            detection_mm,
            grace_ms,
            speed_percent,
            ..
        } => {
            let duration = duration_ms.map_or(String::new(), |ms| format!(", durationMs: {ms}"));
            format!(
                "{{ type: \"Stealth\"{duration}, combatDurationMs: {combat_duration_ms}, detectionMm: {detection_mm}, graceMs: {grace_ms}, speedPercent: {speed_percent} }}"
            )
        }
        EffectData::Link {
            duration_ms,
            leash,
            one_per_caster,
            redirect,
            share,
            echo_percent,
            reach_mm,
            overheal,
            ..
        } => {
            // A link (ADR 0113): each part written only when set.
            let mut out = String::from("{ type: \"Link\"");
            if let Some(ms) = duration_ms {
                let _ = write!(out, ", durationMs: {ms}");
            }
            if let Some(leash) = leash {
                let _ = write!(
                    out,
                    ", leash: {{ rangeMm: {}, breakMs: {} }}",
                    leash.range_mm, leash.break_ms
                );
            }
            if one_per_caster {
                out.push_str(", onePerCaster: true");
            }
            if let Some(redirect) = redirect {
                let _ = write!(
                    out,
                    ", redirect: {{ percent: {}, stage: {}, to: {} }}",
                    redirect.percent,
                    quote(&format!("{:?}", redirect.stage)),
                    quote(&format!("{:?}", redirect.to))
                );
            }
            if share {
                out.push_str(", share: true");
            }
            if echo_percent > 0 {
                let _ = write!(out, ", echoPercent: {echo_percent}");
            }
            if reach_mm > 0 {
                let _ = write!(out, ", reachMm: {reach_mm}");
            }
            if overheal {
                out.push_str(", overheal: true");
            }
            out.push_str(" }");
            out
        }
        EffectData::SwapHealth { mode } => format!(
            "{{ type: \"SwapHealth\", mode: {} }}",
            quote(&format!("{mode:?}"))
        ),
        EffectData::RemoveControls {
            ref controls,
            slows,
        } => {
            let controls: Vec<_> = controls
                .iter()
                .map(|hindrance| quote(&format!("{hindrance:?}")))
                .collect();
            format!(
                "{{ type: \"RemoveControls\", controls: [{}]{} }}",
                controls.join(", "),
                if slows { ", slows: true" } else { "" }
            )
        }
        EffectData::RemovePeriodicDamage { category } => format!(
            "{{ type: \"RemovePeriodicDamage\"{} }}",
            category.map_or_else(String::new, |category| format!(
                ", category: {}",
                quote(&format!("{category:?}"))
            ))
        ),
        EffectData::Knockback {
            distance_mm,
            from,
            speed_mm_per_s,
            duration_ms,
        } => format!(
            "{{ type: \"Knockback\", from: {}, distanceMm: {distance_mm}{} }}",
            quote(&format!("{from:?}")),
            pace(speed_mm_per_s, duration_ms)
        ),
        EffectData::Pull {
            to,
            distance_mm,
            stop_mm,
            speed_mm_per_s,
            duration_ms,
        } => format!(
            "{{ type: \"Pull\", to: {}, distanceMm: {distance_mm}{}{} }}",
            quote(&format!("{to:?}")),
            stop(stop_mm),
            pace(speed_mm_per_s, duration_ms)
        ),
        EffectData::Charge {
            stop_mm,
            speed_mm_per_s,
            duration_ms,
            blocked_by_root,
        } => format!(
            "{{ type: \"Charge\"{}{}{} }}",
            stop(stop_mm),
            pace(speed_mm_per_s, duration_ms),
            root(blocked_by_root, true)
        ),
        EffectData::Leap {
            to,
            distance_mm,
            standing,
            speed_mm_per_s,
            duration_ms,
            blocked_by_root,
            untargetable,
            stop_mm,
            by,
        } => format!(
            "{{ type: \"Leap\", to: {}{}{}{}{}{}{}{} }}",
            quote(&format!("{to:?}")),
            if distance_mm > 0 {
                format!(", distanceMm: {distance_mm}")
            } else {
                String::new()
            },
            standing_field(standing),
            pace(speed_mm_per_s, duration_ms),
            root(blocked_by_root, true),
            if untargetable {
                ", untargetable: true"
            } else {
                ""
            },
            stop(stop_mm),
            // ADR 0111: the caster's companion leaps.
            if by == data::Mover::Companion {
                ", by: \"Companion\""
            } else {
                ""
            }
        ),
        EffectData::Dash {
            distance_mm,
            standing,
            speed_mm_per_s,
            duration_ms,
            blocked_by_root,
            untargetable,
        } => format!(
            "{{ type: \"Dash\", distanceMm: {distance_mm}{}{}{}{} }}",
            standing_field(standing),
            pace(speed_mm_per_s, duration_ms),
            root(blocked_by_root, true),
            if untargetable {
                ", untargetable: true"
            } else {
                ""
            }
        ),
        EffectData::Teleport {
            to,
            distance_mm,
            offset_mm,
            blocked_by_root,
        } => {
            let mut out = format!("{{ type: \"Teleport\", to: {}", quote(&format!("{to:?}")));
            if distance_mm > 0 {
                let _ = write!(out, ", distanceMm: {distance_mm}");
            }
            if offset_mm > 0 {
                let _ = write!(out, ", offsetMm: {offset_mm}");
            }
            out.push_str(root(blocked_by_root, false));
            out.push_str(" }");
            out
        }
        EffectData::TeleportTarget { offset_mm, to } => {
            // ADR 0117: onto the newest anchor the ability finds.
            let to = if to == arena_sim::forced::TargetTo::Anchor {
                ", to: \"Anchor\""
            } else {
                ""
            };
            format!("{{ type: \"TeleportTarget\", offsetMm: {offset_mm}{to} }}")
        }
        EffectData::OpenAnchor { ref anchor, at } => format!(
            "{{ type: \"OpenAnchor\", anchor: {}, at: {} }}",
            quote(anchor),
            quote(&format!("{at:?}"))
        ),
        EffectData::Swap {
            blocked_by_root,
            with,
        } => format!(
            "{{ type: \"Swap\"{}{} }}",
            root(blocked_by_root, false),
            // ADR 0111: with the caster's companion.
            if with == data::SwapWith::Companion {
                ", with: \"Companion\""
            } else {
                ""
            }
        ),
        // ADR 0110.
        EffectData::Summon {
            ref unit,
            count,
            at,
            ref cost,
            min_total,
        } => {
            let mut out = format!(
                "{{ type: \"Summon\", unit: {}, count: {count}, at: {}",
                quote(unit),
                quote(&format!("{at:?}"))
            );
            if let Some(cost) = cost {
                let _ = write!(
                    out,
                    ", cost: {{ resource: {}, amount: {} }}",
                    quote(&cost.resource),
                    cost.amount
                );
            }
            if min_total > 0 {
                let _ = write!(out, ", minTotal: {min_total}");
            }
            out.push_str(" }");
            out
        }
        EffectData::CommandSummons {
            ref unit,
            order,
            duration_ms,
            swing_percent,
            max,
            within_mm,
            mark,
        } => {
            let mut out = format!(
                "{{ type: \"CommandSummons\", unit: {}, order: {}, durationMs: {duration_ms}",
                quote(unit),
                quote(&format!("{order:?}"))
            );
            if swing_percent > 0 {
                let _ = write!(out, ", swingPercent: {swing_percent}");
            }
            if let Some(max) = max {
                let _ = write!(out, ", max: {max}");
            }
            if let Some(within) = within_mm {
                let _ = write!(out, ", withinMm: {within}");
            }
            if mark {
                out.push_str(", mark: true");
            }
            out.push_str(" }");
            out
        }
        EffectData::Conditional {
            condition: ref test,
            ref then,
            ref otherwise,
        } => {
            let branch = |effects: &[EffectData]| {
                let inner: Vec<_> = effects.iter().map(self::effect).collect();
                format!("[{}]", inner.join(", "))
            };
            format!(
                "{{ type: \"Conditional\", condition: {}, then: {}, else: {} }}",
                condition(test),
                branch(then),
                branch(otherwise)
            )
        }
    }
}

/// The icon an ability shows: its own `icon_id`, or for a passive's hidden
/// ability (`passive = true`) that names none, the icon of the passive that
/// bears it (its `Proc` or `Threshold` ability): Sun Tithe's procs show
/// Sun Tithe.
fn icon_of<'a>(owner: Option<&'a data::ClassData>, ability: &'a AbilityData) -> Option<&'a str> {
    ability.icon_id.as_deref().or_else(|| {
        if !ability.passive {
            return None;
        }
        owner?
            .passives
            .iter()
            .find(|passive| {
                passive.effects.iter().any(|effect| match effect {
                    data::PassiveEffectData::Proc { ability: id }
                    | data::PassiveEffectData::Threshold { ability: id, .. } => *id == ability.id,
                    _ => false,
                })
            })
            .and_then(|passive| passive.icon_id.as_deref())
    })
}

fn row(index: usize, class: Option<&str>, ability: &AbilityData, icon: Option<&str>) -> String {
    let target = match ability.target_type {
        TargetType::Enemy => "Enemy",
        TargetType::Friendly => "Friendly",
        TargetType::FriendlyNotSelf => "FriendlyNotSelf",
        TargetType::EnemyOrFriendly => "EnemyOrFriendly",
        TargetType::EnemyOrFriendlyNotSelf => "EnemyOrFriendlyNotSelf",
        TargetType::SelfTarget => "Self",
        TargetType::Ground => "Ground",
        TargetType::BondPartner => "BondPartner",
    };
    // A ground spell's circle at its point (ADR 0101), for its tooltip and
    // the client's reticle.
    let ground_radius = match ability.area.as_ref().map(|area| &area.shape) {
        Some(data::ShapeData::AtPoint { radius_mm }) => radius_mm.to_string(),
        _ => "null".to_owned(),
    };
    let gcd = match ability.gcd {
        Gcd::Normal => "Normal",
        Gcd::Off => "Off",
        Gcd::Custom => "Custom",
    };
    let gcd_ms = ability
        .gcd_ms
        .map_or_else(|| "null".to_owned(), |ms| ms.to_string());
    let effects: Vec<_> = ability.effects.iter().map(effect).collect();
    let conditions: Vec<_> = ability.conditions.iter().map(condition).collect();
    // Health costs, spend-all finishers and passive abilities (ADR 0108),
    // written only when set.
    let mut resources = String::new();
    if ability.health_cost > 0 {
        let _ = writeln!(resources, "    healthCost: {},", ability.health_cost);
    }
    if let Some(spend) = &ability.spend_all {
        let refund = spend.refund.as_ref().map_or(String::new(), |refund| {
            format!(
                ", refund: {{ resource: {}, amount: {}, per: {} }}",
                quote(&refund.resource),
                refund.amount,
                refund.per
            )
        });
        let _ = writeln!(
            resources,
            "    spendAll: {{ resource: {}, min: {}{refund} }},",
            quote(&spend.resource),
            spend.min
        );
    }
    if ability.passive {
        resources.push_str("    passive: true,\n");
    }
    if let Some(uses) = &ability.summons {
        let consume = if uses.consume_all {
            "\"all\"".to_owned()
        } else {
            uses.consume.to_string()
        };
        let share = if uses.share { ", share: true" } else { "" };
        let _ = writeln!(
            resources,
            "    summons: {{ unit: {}, atLeast: {}, consume: {consume}{share} }},",
            quote(&uses.unit),
            uses.at_least
        );
    }
    // Stealth rules of the ability (ADR 0112), written only when set.
    if ability.keeps_stealth {
        resources.push_str("    keepsStealth: true,\n");
    }
    if ability.instant_in_stealth {
        resources.push_str("    instantInStealth: true,\n");
    }
    if let Some(ms) = ability.combat_cooldown_ms {
        let _ = writeln!(resources, "    combatCooldownMs: {ms},");
    }
    // Cancelling and toggles (ADR 0146), written only when set.
    if ability.no_cancel {
        resources.push_str("    noCancel: true,\n");
    }
    if let Some(toggle) = &ability.toggle {
        let _ = writeln!(
            resources,
            "    toggle: {{ afterMs: {}, cooldownMs: {}, icon: {} }},",
            toggle.after_ms,
            toggle.cooldown_ms,
            toggle.icon_id.as_deref().map_or("null".to_owned(), quote),
        );
    }
    // Tags, charges and cooldown rules (ADR 0114), written only when set.
    if !ability.tags.is_empty() {
        let _ = writeln!(resources, "    tags: {},", keys(&ability.tags));
    }
    if let Some(charges) = ability.charges {
        let _ = writeln!(resources, "    charges: {charges},");
    }
    if let Some(shared) = &ability.shared_cooldown {
        let _ = writeln!(
            resources,
            "    sharedCooldown: {{ abilities: {}, ms: {} }},",
            keys(&shared.abilities),
            shared.ms
        );
    }
    if let Some(refund) = ability.refund_on_kill {
        let _ = writeln!(
            resources,
            "    refundOnKill: {{ withinMs: {} }},",
            refund.within_ms
        );
    }
    if let Some(id) = &ability.free_at_aura {
        let _ = writeln!(resources, "    freeAtAura: {},", quote(id));
    }
    // A channel (ADR 0115): its pulses, its walking speed, whether its
    // pulses follow the caster, and its effects on completion.
    if let Some(channel) = &ability.channel {
        let on_complete: Vec<_> = channel.on_complete.iter().map(effect).collect();
        let _ = writeln!(
            resources,
            "    channel: {{ pulses: {}, movePercent: {}, follow: {}, onComplete: [{}] }},",
            channel.pulses,
            channel.move_percent.unwrap_or(100),
            channel.follow,
            on_complete.join(", ")
        );
    }
    // A spreading strain (ADR 0116): its pulse, reach, host cap and the
    // most time a copy keeps.
    if let Some(spread) = &ability.spread {
        let copy = spread
            .copy_max_ms
            .map_or_else(String::new, |ms| format!(", copyMaxMs: {ms}"));
        let _ = writeln!(
            resources,
            "    spread: {{ everyMs: {}, radiusMm: {}, maxHosts: {}{copy} }},",
            spread.every_ms, spread.radius_mm, spread.max_hosts
        );
    }
    // The caster's ground anchors it uses (ADR 0117).
    if let Some(rule) = &ability.anchor {
        let _ = writeln!(
            resources,
            "    anchor: {{ kind: {}, pick: {}, withinMm: {}, from: {}, consume: {}, required: {} }},",
            quote(&rule.kind),
            quote(&format!("{:?}", rule.pick)),
            rule.within_mm,
            quote(&format!("{:?}", rule.from)),
            rule.consume,
            rule.required
        );
    }
    // Relayed through the caster's companion (ADR 0111).
    if let Some(relay) = &ability.relay {
        let range = if relay.range_mm > 0 {
            format!(", rangeMm: {}", relay.range_mm)
        } else {
            String::new()
        };
        let _ = writeln!(
            resources,
            "    relay: {{ unit: {}, mode: {}{range} }},",
            quote(&relay.unit),
            quote(&format!("{:?}", relay.mode))
        );
    }
    // Its area (ADR 0100, 0102): shape, side, cap, telegraph and zone, for
    // the tooltip (ADR 0121).
    if let Some(area) = &ability.area {
        let _ = writeln!(resources, "    area: {},", area_row(area));
    }
    // Its tooltip template (ADR 0121), filled by the page.
    if let Some(template) = &ability.tooltip {
        let _ = writeln!(resources, "    tooltip: {},", quote(template));
    }
    format!(
        "  {{\n    id: {},\n    index: {index},\n    name: {},\n    icon: {},\n    class: {},\n    target: \"{target}\",\n    resource: {},\n    cost: {},\n{resources}    castMs: {},\n    cooldownMs: {},\n    gcd: \"{gcd}\",\n    gcdMs: {gcd_ms},\n    rangeMm: {},\n    minRangeMm: {},\n    groundRadiusMm: {ground_radius},\n    castWhileMoving: {},\n    school: {},\n    weapon: {},\n    dispel: {},\n    usableWhile: [{}],\n    conditions: [{}],\n    effects: [\n{}\n    ],\n  }},\n",
        quote(&ability.id),
        quote(&ability.name),
        icon.map_or_else(|| "null".to_owned(), quote),
        class.map_or_else(|| "null".to_owned(), quote),
        quote(&ability.resource),
        ability.resource_cost,
        ability.cast_time_ms,
        ability.cooldown_ms,
        ability.range_mm,
        ability.min_range_mm,
        ability.cast_while_moving,
        // "None": a schoolless ability (ADR 0107), `null` here.
        if ability.school == data::NO_SCHOOL {
            "null".to_owned()
        } else {
            quote(&ability.school)
        },
        ability.weapon,
        ability
            .dispel
            .map_or_else(|| "null".to_owned(), |kind| quote(kind.name())),
        ability
            .usable_while
            .iter()
            .map(|hindrance| quote(&format!("{hindrance:?}")))
            .collect::<Vec<_>>()
            .join(", "),
        conditions.join(", "),
        effects
            .iter()
            .map(|e| format!("      {e},"))
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

/// An area (ADR 0100): its shape's type and sizes, whose units, its cap,
/// a telegraph's delay, and a zone's time and its rules' effects (for
/// `{zone_percent}`, ADR 0121), as the tooltip reads them.
fn area_row(area: &data::AreaData) -> String {
    use data::ShapeData;
    let shape = match &area.shape {
        ShapeData::AroundCaster { radius_mm } => {
            format!("{{ type: \"AroundCaster\", radiusMm: {radius_mm} }}")
        }
        ShapeData::AroundTarget { radius_mm } => {
            format!("{{ type: \"AroundTarget\", radiusMm: {radius_mm} }}")
        }
        ShapeData::AtPoint { radius_mm } => {
            format!("{{ type: \"AtPoint\", radiusMm: {radius_mm} }}")
        }
        ShapeData::Cone {
            radius_mm,
            angle_degrees,
            aim,
        } => format!(
            "{{ type: \"Cone\", radiusMm: {radius_mm}, angleDegrees: {angle_degrees}, aim: \"{aim:?}\" }}"
        ),
        ShapeData::Line {
            length_mm,
            width_mm,
            aim,
        } => format!(
            "{{ type: \"Line\", lengthMm: {length_mm}, widthMm: {width_mm}, aim: \"{aim:?}\" }}"
        ),
        ShapeData::Chain { jump_radius_mm } => {
            format!("{{ type: \"Chain\", jumpRadiusMm: {jump_radius_mm} }}")
        }
        ShapeData::AroundSummon {
            unit, radius_mm, ..
        } => format!(
            "{{ type: \"AroundSummon\", unit: {}, radiusMm: {radius_mm} }}",
            quote(unit)
        ),
        ShapeData::AroundAnchors { radius_mm } => {
            format!("{{ type: \"AroundAnchors\", radiusMm: {radius_mm} }}")
        }
    };
    let delay = if area.delay_ms > 0 {
        format!(", delayMs: {}", area.delay_ms)
    } else {
        String::new()
    };
    let zone = area.zone.as_ref().map_or_else(String::new, |zone| {
        let effects: Vec<String> = zone
            .rules
            .iter()
            .flat_map(|rule| &rule.effects)
            .map(effect)
            .collect();
        let per_side = if zone.per_side { ", perSide: true" } else { "" };
        // How often its `Tick` rules act (the tooltip's `{zone_each}`).
        let every = if zone.interval_ms > 0 {
            format!(", zoneIntervalMs: {}", zone.interval_ms)
        } else {
            String::new()
        };
        if effects.is_empty() {
            format!(", zoneMs: {}{every}{per_side}", zone.duration_ms)
        } else {
            format!(
                ", zoneMs: {}{every}{per_side}, zoneEffects: [{}]",
                zone.duration_ms,
                effects.join(", ")
            )
        }
    });
    format!(
        "{{ shape: {shape}, affects: \"{:?}\", maxTargets: {}{delay}{zone} }}",
        area.affects, area.max_targets
    )
}

/// A class's guide (ADR 0124): its text parts, its lists of points and
/// whether it was checked against the kit.
fn guide_row(guide: &data::GuideData) -> String {
    let mut out = String::from("    guide: {\n");
    for (name, text) in guide.texts() {
        let _ = writeln!(out, "      {name}: {},", quote(text));
    }
    for (name, points) in guide.lists() {
        let points: Vec<_> = points.iter().map(|point| quote(point)).collect();
        let _ = writeln!(out, "      {name}: [{}],", points.join(", "));
    }
    let _ = writeln!(out, "      checked: {},\n    }},", guide.checked);
    out
}

/// A resource: its id, maximum and start, and the gains an ability's aura
/// turns on (`while_aura` or `from_aura`, for `{aura_gain}`, ADR 0121), if
/// any.
fn resource_row(indent: &str, resource: &data::ResourceData) -> String {
    let aura_gains: Vec<String> = resource
        .gains
        .iter()
        .flat_map(|gain| {
            // A rule may name both: each is a gain its aura turns on.
            let mut abilities: Vec<&String> =
                gain.while_aura.iter().chain(&gain.from_aura).collect();
            abilities.dedup();
            abilities.into_iter().map(move |ability| {
                format!("{{ ability: {}, amount: {} }}", quote(ability), gain.amount)
            })
        })
        .collect();
    let aura_gains = if aura_gains.is_empty() {
        String::new()
    } else {
        format!(", auraGains: [{}]", aura_gains.join(", "))
    };
    // Gains as a named ability is cast (`OnSpellCompleted`, for
    // `{cast_gain}`, ADR 0121): Score the Air's 10 Flux.
    let cast_gains: Vec<String> = resource
        .gains
        .iter()
        .filter(|gain| {
            gain.trigger == data::GainTrigger::OnSpellCompleted
                && gain.while_aura.is_none()
                && gain.unless_aura.is_none()
        })
        .flat_map(|gain| {
            gain.abilities.iter().map(move |ability| {
                format!("{{ ability: {}, amount: {} }}", quote(ability), gain.amount)
            })
        })
        .collect();
    let cast_gains = if cast_gains.is_empty() {
        String::new()
    } else {
        format!(", castGains: [{}]", cast_gains.join(", "))
    };
    // Gains as each pulse of a named ability's heal over time restores
    // health (`OnHealTick`, for `{tick_gain}`, ADR 0121): Seedbloom's 2
    // Life Essence.
    let tick_gains: Vec<String> = resource
        .gains
        .iter()
        .filter(|gain| {
            gain.trigger == data::GainTrigger::OnHealTick
                && gain.while_aura.is_none()
                && gain.unless_aura.is_none()
        })
        .flat_map(|gain| {
            gain.abilities.iter().map(move |ability| {
                format!("{{ ability: {}, amount: {} }}", quote(ability), gain.amount)
            })
        })
        .collect();
    let tick_gains = if tick_gains.is_empty() {
        String::new()
    } else {
        format!(", tickGains: [{}]", tick_gains.join(", "))
    };
    format!(
        "{indent}{{ id: {}, max: {}, start: {}{aura_gains}{cast_gains}{tick_gains} }},\n",
        quote(&resource.id),
        resource.max,
        resource.start
    )
}

/// The table: the data version, the default class with its health pool and
/// resources, every class with its kit, and every spell in index order.
fn table(data: &CombatData) -> String {
    let mut out = format!("// {BANNER}\n\n");
    let _ = writeln!(
        out,
        "/** The combat data version these spells come from (`CombatData::version`). */"
    );
    let _ = writeln!(
        out,
        "export const DATA_VERSION = {};\n",
        quote(&data.version_hex())
    );
    let _ = writeln!(
        out,
        "/** The class the rules seat when a setup names none (`Class::DEFAULT`, ADR 0095): the test class; players start as `PLAYER_DEFAULT_CLASS`. */"
    );
    let _ = writeln!(
        out,
        "export const DEFAULT_CLASS = {};\n",
        quote(Class::DEFAULT.id())
    );
    let _ = writeln!(
        out,
        "/** The class a player plays until they choose one (`Class::PLAYER_DEFAULT`, slice 4.1; proposed). */"
    );
    let _ = writeln!(
        out,
        "export const PLAYER_DEFAULT_CLASS = {};\n",
        quote(Class::PLAYER_DEFAULT.id())
    );
    let default = data
        .class_of(Class::DEFAULT)
        .expect("the data defines the default class");
    let _ = writeln!(
        out,
        "/** The largest pool or amount the data may hold (`data::MAX_AMOUNT`, ADR 0094). */\nexport const MAX_AMOUNT = {};\n",
        data::MAX_AMOUNT
    );
    let _ = writeln!(
        out,
        "/** The default class's health pool (ADR 0094). */\nexport const DEFAULT_HEALTH = {};\n",
        default.health_pool
    );
    out.push_str(
        "/** The default class's resources, in a fighter's order (ADR 0094). */\nexport const DEFAULT_RESOURCES = [\n",
    );
    for resource in &default.resources {
        out.push_str(&resource_row("  ", resource));
    }
    out.push_str("];\n\n");
    let rules = data.rules();
    let stats = &rules.stats;
    let _ = writeln!(
        out,
        "/** Stat points (ADR 0168): the budget every player spreads, what a point of each gives in permille, and the build of a player who chose none. */\nexport const STAT_RULES = {{\n  points: {},\n  castSpeedPermille: {},\n  critPermille: {},\n  defensePermille: {},\n  ruinPermille: {},\n  critDamagePercent: {},\n  defaultBuild: {{ castSpeed: {}, crit: {}, defense: {}, ruin: {} }},\n}};\n",
        stats.points,
        stats.cast_speed_permille,
        stats.crit_permille,
        stats.defense_permille,
        stats.ruin_permille,
        rules.crit.damage_percent,
        stats.default_build.cast_speed,
        stats.default_build.crit,
        stats.default_build.defense,
        stats.default_build.ruin,
    );
    out.push_str(
        "/** Every class, in wire order (`Class::ALL`): its numbers and its kit, the spell indices a fighter of the class may cast (ADR 0095). */\nexport const CLASSES = [\n",
    );
    // The hands a class holds a weapon in come from the client's visuals
    // (ADR 0127): the page offers a glow for each (ADR 0150).
    let visuals: toml::Table =
        toml::from_str(include_str!("../../../assets/data/visuals/weapons.toml")).unwrap();
    let held = |id: &str| -> Vec<String> {
        let class = visuals.get("classes").and_then(|classes| classes.get(id));
        [("weapon", "main"), ("weapon_left", "off")]
            .into_iter()
            .filter(|(key, _)| class.and_then(|class| class.get(*key)).is_some())
            .map(|(_, hand)| quote(hand))
            .collect()
    };
    for class in Class::ALL {
        let file = data.class_of(class).expect("the data defines every class");
        let hands = held(&file.id);
        let includes: Vec<_> = file.includes.iter().map(|id| quote(id)).collect();
        let include_tags: Vec<_> = file.include_tags.iter().map(|tag| quote(tag)).collect();
        let kit: Vec<_> = data
            .kit_of(class)
            .iter()
            .map(|spell| spell.index().to_string())
            .collect();
        let role = match file.role {
            Role::Melee => "melee",
            Role::Caster => "caster",
            Role::Healer => "healer",
        };
        let _ = writeln!(
            out,
            "  {{\n    id: {},\n    index: {},\n    name: {},\n    role: \"{role}\",\n    colour: {},\n    emblem: {},\n    summary: {},\n    playable: {},\n    fixture: {},\n    customOnly: {},\n    healthPool: {},\n    resources: [",
            quote(&file.id),
            class.index(),
            quote(&file.name),
            quote(&file.colour),
            file.emblem
                .as_deref()
                .map_or_else(|| "null".to_owned(), quote),
            quote(&file.summary),
            file.playable,
            file.fixture,
            file.custom_only,
            file.health_pool,
        );
        for resource in &file.resources {
            out.push_str(&resource_row("      ", resource));
        }
        let _ = writeln!(
            out,
            "    ],\n    includes: [{}],\n    includeTags: [{}],\n    kit: [{}],\n    attack: {},\n    hands: [{}],\n    passives: [{}],",
            includes.join(", "),
            include_tags.join(", "),
            kit.join(", "),
            attack_row(file.attack.as_ref()),
            hands.join(", "),
            passive_rows(data, file),
        );
        out.push_str(&guide_row(&file.guide));
        out.push_str("  },\n");
    }
    out.push_str("];\n\n");
    out.push_str(
        "/** The spell schools (ADR 0107), in wire order: an interrupt locks the school of the cast it stops; a physical school's effects are never dispellable. */\nexport const SCHOOLS = [\n",
    );
    for school in &data.rules().schools {
        let _ = writeln!(
            out,
            "  {{ id: {}, physical: {} }},",
            quote(&school.id),
            school.physical
        );
    }
    out.push_str("];\n\n");
    out.push_str(
        "/** Every ability of the combat data, in spell index order (ADR 0093). */\nexport const SPELLS = [\n",
    );
    for spell in data.spell_ids() {
        // A shared ability (ADR 0104) has no class of its own: `null`.
        let owner = data.owner(spell);
        let class = owner.map(|class| class.id.as_str());
        let ability = data.ability(spell);
        out.push_str(&row(spell.index(), class, ability, icon_of(owner, ability)));
    }
    out.push_str("];\n\n");
    out.push_str(
        "/** The unit registry (ADR 0110), in wire order: what abilities summon. */\nexport const UNITS = [\n",
    );
    let reference = u64::from(data.rules().summons.reference_health);
    let mut index = 0;
    for class in data.classes() {
        for unit in &class.units {
            let _ = writeln!(
                out,
                "  {{ id: {}, index: {index}, name: {}, class: {}, maxHealth: {}, lifetimeMs: {}, cap: {}, leashMm: {}, model: {}{}{}{}{}{} }},",
                quote(&unit.id),
                quote(&unit.name),
                quote(&class.id),
                reference * u64::from(unit.health_percent) / 100,
                unit.lifetime_ms,
                unit.cap,
                unit.leash_mm,
                quote(&unit.model),
                // ADR 0111: a persistent companion and its regrowth, an
                // untargetable shade.
                unit.companion
                    .as_ref()
                    .map_or_else(String::new, |companion| {
                        format!(", regrowMs: {}", companion.regrow_ms)
                    }),
                if unit.untargetable {
                    ", untargetable: true"
                } else {
                    ""
                },
                // ADR 0113: its share of the blows on an ally it guards.
                unit.guard.map_or_else(String::new, |guard| format!(
                    ", guard: {{ percent: {}, stage: {}, rangeMm: {} }}",
                    guard.percent,
                    quote(&format!("{:?}", guard.stage)),
                    guard.range_mm
                )),
                // ADR 0111: a mirror's share of its owner's damage (the
                // tooltip's `{mirror}`, ADR 0121).
                unit.mirror
                    .as_ref()
                    .map_or_else(String::new, |mirror| format!(
                        ", mirrorPercent: {}",
                        mirror.percent
                    )),
                // ADR 0110: abilities raising its cap while their aura is
                // on its owner (the tooltip's `{cap_raise}`, ADR 0121).
                if unit.cap_raised_by.is_empty() {
                    String::new()
                } else {
                    format!(
                        ", capRaisedBy: [{}]",
                        unit.cap_raised_by
                            .iter()
                            .map(|raise| format!(
                                "{{ ability: {}, add: {} }}",
                                quote(&raise.ability),
                                raise.add
                            ))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                }
            );
            index += 1;
        }
    }
    out.push_str("];\n\n");
    out.push_str(
        "/** The ground anchor kinds (ADR 0117), in wire order: what abilities open and use. */\nexport const ANCHORS = [\n",
    );
    for (index, anchor) in data.anchors().iter().enumerate() {
        let class = data
            .classes()
            .iter()
            .find(|class| class.anchors.iter().any(|a| a.id == anchor.id))
            .expect("every anchor is a class file's");
        let raised: Vec<String> = anchor
            .cap_raised_by
            .iter()
            .map(|raise| {
                format!(
                    "{{ ability: {}, add: {} }}",
                    quote(&raise.ability),
                    raise.add
                )
            })
            .collect();
        let _ = writeln!(
            out,
            "  {{ id: {}, index: {index}, name: {}, class: {}, lifetimeMs: {}, cap: {}, capRaisedBy: [{}] }},",
            quote(&anchor.id),
            quote(&anchor.name),
            quote(&class.id),
            anchor.lifetime_ms,
            anchor.cap,
            raised.join(", "),
        );
    }
    out.push_str("];\n");
    out
}

/// The table's types: the spell ids as a union, and the row shape.
fn types(data: &CombatData) -> String {
    let keys: Vec<_> = data
        .spell_ids()
        .map(|spell| format!("  | {}", quote(&data.ability(spell).id)))
        .collect();
    format!(
        "// {BANNER}

/** Every spell's stable id, in spell index order. */
export type SpellKey =
{};

export type DamageCategory =
  | \"Physical\"
  | \"Shadow\"
  | \"Poison\"
  | \"Blood\"
  | \"Nature\"
  | \"Pet\"
  | \"Radiant\"
  | \"Arcane\"
  | \"Water\";
/** When damage breaks a control (ADR 0118): never, on any blow, or once the
 * unit has taken `percent` of its health after the first `graceMs`. With
 * `periodicPercent`, damage over time breaks it only once it has struck that
 * share of the unit's health (the user's decision 2026-12-21). */
export type ControlBreaks =
  | {{ readonly type: \"Never\" }}
  | {{ readonly type: \"AnyDamage\"; readonly periodicPercent?: number }}
  | {{
      readonly type: \"Threshold\";
      readonly percent: number;
      readonly graceMs: number;
      readonly periodicPercent?: number;
    }};
export type ControlKind = \"Stun\" | \"Incapacitate\" | \"Fear\" | \"Silence\" | \"Root\" | \"Disarm\";
/** A diminishing returns kind (ADR 0098): controls of one kind share a
 * counter; \"Displacement\" is knockbacks, pulls and enemy teleports. */
export type DrKind = ControlKind | \"Displacement\";
/** What an ability is still usable through (ADR 0104): a control that
 * stops casts, or \"Lockout\": an interrupt's lock on any school, its own
 * included (ADR 0107). */
export type Hindrance = \"Stun\" | \"Incapacitate\" | \"Fear\" | \"Silence\" | \"Lockout\";
/** An aura's dispel type (ADR 0105); \"None\": nothing dispels it. A buff
 * is \"Magic\" or \"None\". */
export type DispelType = \"Magic\" | \"Poison\" | \"Curse\" | \"Bleed\" | \"None\";

/** A count scaling (ADR 0098): `perAura` more for each of `auras` (ability
 * ids) that has the caster's aura on the target, at most `max` in all. */
export type AmountScale = {{
  readonly perAura: number;
  readonly auras: readonly SpellKey[];
  readonly max: number;
}};

/** A cast gate or a `Conditional` effect's test (ADR 0098). */
export type SpellCondition =
  | {{ readonly type: \"TargetHealthAbove\" | \"TargetHealthBelow\"; readonly percent: number }}
  | {{ readonly type: \"TargetHasAura\" | \"TargetLacksAura\"; readonly ability: SpellKey; readonly own: boolean }}
  | {{ readonly type: \"CasterHasAura\"; readonly ability: SpellKey }}
  | {{ readonly type: \"TargetStunned\" | \"TargetLostControl\" | \"TargetSlowedOrRooted\" }}
  /* Stealth (ADR 0112): the caster is stealthed; the caster stands in the
   * target's rear half (not a cast gate). */
  | {{ readonly type: \"CasterStealthed\" | \"CasterBehind\" | \"IsCastTarget\" }}
  /* The caster bears a modifier of this ability (ADR 0114); only a
   * `Conditional`'s own condition. */
  | {{ readonly type: \"Empowered\" }}
  | {{ readonly type: \"CasterSummons\"; readonly unit: string; readonly atLeast: number; readonly atMost?: number }}
  | {{ readonly type: \"SummonWithin\"; readonly unit: string; readonly withinMm: number }}
  | {{ readonly type: \"Any\" | \"All\"; readonly conditions: readonly SpellCondition[] }};

/** Effects a shield fires on its caster or its bearer when damage drains it
 * (`onDepleted`) or an effect strips it (`onRemoved`), ADR 0103. */
export type ShieldTrigger = {{
  readonly to: \"Caster\" | \"Bearer\";
  readonly effects: readonly SpellEffectData[];
}};

/** One effect as the class file writes it; times in milliseconds. */
export type SpellEffectData = (
  | {{
      readonly type: \"Damage\";
      readonly amount: number;
      readonly categories: readonly DamageCategory[];
      readonly scale?: AmountScale;
      /** Added per point a finisher spends (ADR 0108). */
      readonly perSpent?: number;
      /** Its own school, over the ability's (ADR 0107). */
      readonly school?: string;
      /** Percent of the damage dealt that heals the caster (ADR 0113). */
      readonly leechPercent?: number;
    }}
  | {{
      readonly type: \"Heal\";
      readonly amount: number;
      readonly scale?: AmountScale;
      readonly perSpent?: number;
    }}
  | {{
      readonly type: \"DamageOverTime\";
      readonly amount: number;
      readonly durationMs: number;
      readonly tickIntervalMs: number;
      readonly categories: readonly DamageCategory[];
      /** Added to each pulse per point a finisher spends (ADR 0108). */
      readonly perSpent?: number;
      readonly school?: string;
      /** Never takes the last health (ADR 0108). */
      readonly nonLethal?: true;
    }}
  | {{
      readonly type: \"HealOverTime\";
      readonly amount: number;
      readonly durationMs: number;
      readonly tickIntervalMs: number;
    }}
  | {{
      readonly type: \"ApplyCC\";
      readonly category: ControlKind;
      readonly durationMs: number;
      /** Timed from the landing of the move it rides with (ADR 0106). */
      readonly afterMove?: true;
      /** A finisher's steps: spending at least `atLeast` adds `addMs`, the highest step reached (ADR 0108). */
      readonly perSpentSteps?: readonly {{ readonly atLeast: number; readonly addMs: number }}[];
      /** When damage breaks it: its category's default or its own (ADR 0118). */
      readonly breaks: ControlBreaks;
      /** The diminishing returns kind it counts towards (ADR 0098). */
      readonly dr: DrKind;
    }}
  | {{
      /** Another ability's aura, as that ability lands it (ADR 0118). */
      readonly type: \"ApplyAura\";
      readonly ability: SpellKey;
      readonly effect: number;
    }}
  | {{ readonly type: \"MovementSpeed\"; readonly percent: number; readonly durationMs: number }}
  | {{
      readonly type: \"DamageDone\" | \"DamageTaken\";
      readonly percent: number;
      readonly durationMs: number;
      /** Only blows of this category count (ADR 0103). */
      readonly category?: DamageCategory;
      /** Blows to (done) or from (taken) the aura's caster do not count. */
      readonly exceptCaster?: boolean;
      /** A `DamageDone` that leaves this ability's blows alone (Seamrend
       * and Fold Shut). */
      readonly exceptAbility?: SpellKey;
      /** A `DamageTaken`'s own school, over the ability's (ADR 0107 as
       * amended in Sunwarden step a: Crucible Blow's Radiant debuff). */
      readonly school?: string;
    }}
  | {{
      readonly type: \"HealingDone\";
      readonly percent: number;
      readonly durationMs: number;
      /** `percent` more per full `everyPercent` of health missing, at most
       * `maxPercent` (ADR 0103). */
      readonly missingHealth?: {{
        readonly everyPercent: number;
        readonly percent: number;
        readonly maxPercent: number;
      }};
    }}
  | {{
      readonly type: \"HealingTaken\";
      readonly percent: number;
      readonly durationMs: number;
      /** Longest a spread copy lasts (slice 1.13). */
      readonly spreadMaxMs?: number;
    }}
  | {{
      readonly type: \"Shield\";
      readonly amount: number;
      readonly durationMs: number;
      readonly scale?:
        | {{ readonly type: \"CasterMaxHealth\" | \"TargetMaxHealth\" | \"CasterMissingHealth\"; readonly percent: number }}
        | {{ readonly type: \"PerSummon\"; readonly percentPer: number; readonly maxPercent: number }}
        /** Percent of the amount of the event that fired its proc (ADR 0114). */
        | {{ readonly type: \"Trigger\"; readonly percent: number }};
      /** \"Add\" tops the caster's shield up; absent, a recast starts it over. */
      readonly stack?: \"Add\";
      /** The most it holds, in percent of the bearer's maximum health. */
      readonly maxPercent?: number;
      readonly onDepleted?: ShieldTrigger;
      readonly onRemoved?: ShieldTrigger;
    }}
  | {{
      readonly type: \"Cleanse\";
      readonly types: readonly DispelType[];
      readonly categories?: readonly DamageCategory[];
      readonly rootsAndSlows?: true;
      /** false: it leaves crowd control (roots excepted with rootsAndSlows). */
      readonly includeControl?: false;
      readonly max?: number;
      readonly order?: \"Random\" | \"Newest\" | \"Oldest\";
      readonly transferPercent?: number;
      /** A transfer that moves healing reductions too (never a plain
       * cleanse). */
      readonly includeHealingReduction?: true;
      readonly onEach?: readonly ShieldTrigger[];
    }}
  | {{
      readonly type: \"Purge\";
      /** The buff types it takes (a buff is \"Magic\" or \"None\"). */
      readonly types: readonly DispelType[];
      readonly priority: readonly (\"Shields\" | \"HealsOverTime\" | \"Buffs\")[];
      readonly max?: number;
      readonly order?: \"Random\" | \"Newest\" | \"Oldest\";
      readonly onEach?: readonly ShieldTrigger[];
    }}
  | {{
      /** Breaks every absorb shield on the target, whatever its dispel
       * type: not a dispel (ADR 0105). */
      readonly type: \"BreakShields\";
    }}
  | {{ readonly type: \"RefreshAura\"; readonly ability: SpellKey }}
  | {{
      /** Takes the caster's auras of `ability` off the target and deals the
       * damage their pulses had left at once, at `percent` of it (ADR
       * 0116). */
      readonly type: \"ConsumeAura\";
      readonly ability: SpellKey;
      readonly percent: number;
    }}
  | {{
      /** An event trigger (ADR 0114): an aura for `durationMs`, or without
       * one a passive ability's always-on proc. */
      readonly type: \"Proc\";
      readonly on:
        | \"OnHitTaken\"
        | \"OnDamageDealt\"
        | \"OnParry\"
        | \"OnControlLanded\"
        | \"OnInterrupt\"
        | \"OnPetHit\"
        | \"OnExpire\"
        | \"OnBeat\";
      readonly durationMs?: number;
      /** Who its effects reach (absent: its bearer). */
      readonly to?: \"Other\" | \"LowestHealthAlly\" | \"LowestHealthAllyNotSelf\";
      readonly rangeMm?: number;
      readonly abilities?: readonly SpellKey[];
      readonly category?: DamageCategory;
      readonly units?: readonly string[];
      readonly order?: \"Free\" | \"Attack\" | \"Guard\" | \"Hold\";
      /** Not pulses of damage over time. */
      readonly direct?: true;
      readonly whileAura?: SpellKey;
      readonly unlessAura?: SpellKey;
      /** Its internal cooldown. */
      readonly cooldownMs?: number;
      /** Once per other unit for each aura. */
      readonly oncePerUnit?: true;
      readonly effects: readonly SpellEffectData[];
    }}
  | {{
      /** A buff changing its bearer's abilities (ADR 0114): those named or
       * tagged, or every one when it names neither. */
      readonly type: \"ModifyAbilities\";
      readonly durationMs: number;
      readonly abilities?: readonly SpellKey[];
      readonly tags?: readonly string[];
      readonly resource?: string;
      readonly instant?: true;
      readonly amountPercent?: number;
      readonly costPercent?: number;
      readonly cooldownMs?: number;
      readonly splash?: {{ readonly radiusMm: number; readonly maxTargets: number; readonly percent: number }};
      readonly payHealthIn?: {{ readonly resource: string; readonly perPercent: number }};
      /** A faster pulse or a longer reach for its abilities' spreading
       * (ADR 0116). */
      readonly spread?: {{ readonly everyMs?: number; readonly radiusMm?: number }};
    }}
  | {{
      /** Shortens or ends cooldowns (ADR 0114). */
      readonly type: \"ReduceCooldown\";
      readonly abilities: readonly SpellKey[];
      readonly byMs?: number;
      readonly reset?: true;
    }}
  | {{ readonly type: \"GainResource\"; readonly resource: string; readonly amount: number }}
  | {{
      readonly type: \"ResourceRates\";
      readonly resource: string;
      readonly durationMs: number;
      readonly gainPercent: number;
      readonly regenPercent: number;
      readonly pauseDecay: boolean;
    }}
  | {{ readonly type: \"Interrupt\"; readonly lockoutMs: number }}
  | {{
      readonly type: \"Immunity\";
      readonly durationMs: number;
      /** What the bearer is immune to (ADR 0104). */
      readonly to: readonly (\"Damage\" | \"Harmful\" | \"Control\" | \"RootsAndSlows\" | \"Displacement\")[];
      /** Immune to damage of this one category. */
      readonly category?: DamageCategory;
      readonly untargetable?: true;
      readonly cannotCast?: true;
      readonly cannotMove?: true;
      readonly pausePeriodic?: true;
      readonly cancelOnRecast?: true;
      readonly endsOnHostile?: true;
    }}
  | {{ readonly type: \"Parry\"; readonly durationMs: number; readonly arcDegrees: number }}
  | {{
      readonly type: \"Stealth\";
      /** Drawn out of combat; absent: until broken (ADR 0112). */
      readonly durationMs?: number;
      /** Drawn in combat. */
      readonly combatDurationMs: number;
      /** Enemies within this see and may target the bearer. */
      readonly detectionMm: number;
      /** Damage taken this soon does not break it. */
      readonly graceMs: number;
      /** Movement change in percent (negative slows). */
      readonly speedPercent: number;
    }}
  | {{
      readonly type: \"Link\";
      /** Absent: until broken (ADR 0113). */
      readonly durationMs?: number;
      /** It breaks when its ends stay farther apart than this for this long. */
      readonly leash?: {{ readonly rangeMm: number; readonly breakMs: number }};
      /** The caster's link of this ability is on one unit at a time. */
      readonly onePerCaster?: true;
      /** A share of every blow on the bearer moved to another unit. */
      readonly redirect?: {{
        readonly percent: number;
        readonly stage: \"BeforeReductions\" | \"AfterReductions\";
        readonly to: \"Caster\" | \"Companion\";
      }};
      /** Blows split evenly across the linked units in reach. */
      readonly share?: true;
      /** Percent of the caster's heals that echo to the other linked units. */
      readonly echoPercent?: number;
      readonly reachMm?: number;
      /** Healing past full flows across the bond. */
      readonly overheal?: true;
    }}
  | {{ readonly type: \"SwapHealth\"; readonly mode: \"Values\" | \"Percent\" }}
  | {{
      readonly type: \"RemoveControls\";
      readonly controls: readonly ControlKind[];
      readonly slows?: true;
    }}
  | {{ readonly type: \"RemovePeriodicDamage\"; readonly category?: DamageCategory }}
  /* Movement (ADR 0106): a timed move has a speed or a duration. */
  | {{
      readonly type: \"Knockback\";
      readonly from: \"Caster\" | \"Centre\" | \"Facing\";
      readonly distanceMm: number;
      readonly speedMmPerS?: number;
      readonly durationMs?: number;
    }}
  | {{
      readonly type: \"Pull\";
      readonly to: \"Caster\" | \"CasterFront\" | \"Centre\";
      readonly distanceMm: number;
      readonly stopMm?: number;
      readonly speedMmPerS?: number;
      readonly durationMs?: number;
    }}
  | {{
      readonly type: \"Charge\";
      readonly stopMm?: number;
      readonly speedMmPerS?: number;
      readonly durationMs?: number;
      /** false: usable while rooted. */
      readonly blockedByRoot?: false;
    }}
  | {{
      readonly type: \"Leap\" | \"Dash\";
      /** A leap's: the ground point, the movement direction or the target
       * (ADR 0111). */
      readonly to?: \"Point\" | \"Movement\" | \"Target\";
      readonly stopMm?: number;
      /** ADR 0111: the caster's companion leaps. */
      readonly by?: \"Companion\";
      readonly distanceMm?: number;
      readonly standing?: \"Backward\";
      readonly speedMmPerS?: number;
      readonly durationMs?: number;
      readonly blockedByRoot?: false;
      readonly untargetable?: true;
    }}
  | {{
      readonly type: \"Teleport\";
      readonly to: \"Point\" | \"Forward\" | \"BehindTarget\" | \"BesideTarget\" | \"Companion\" | \"Anchor\";
      readonly distanceMm?: number;
      readonly offsetMm?: number;
      /** true: refused while rooted. */
      readonly blockedByRoot?: true;
    }}
  | {{
      readonly type: \"TeleportTarget\";
      readonly offsetMm: number;
      /** ADR 0117: onto the newest anchor the ability finds. */
      readonly to?: \"Anchor\";
    }}
  | {{
      /** Opens one of the caster's ground anchors (ADR 0117). */
      readonly type: \"OpenAnchor\";
      readonly anchor: string;
      readonly at: \"Point\" | \"Caster\" | \"Target\";
    }}
  | {{
      readonly type: \"Swap\";
      readonly blockedByRoot?: true;
      /** ADR 0111: with the caster's companion. */
      readonly with?: \"Companion\";
    }}
  | {{
      /** Raises `count` of a unit of `UNITS` (ADR 0110). */
      readonly type: \"Summon\";
      readonly unit: string;
      readonly count: number;
      readonly at: \"Caster\" | \"Target\" | \"Point\";
      /** What each costs; one not paid for does not rise. */
      readonly cost?: {{ readonly resource: string; readonly amount: number }};
      /** With an area, the fewest that rise in all when it picks anyone. */
      readonly minTotal?: number;
    }}
  | {{
      /** Orders the caster's units (ADR 0110). */
      readonly type: \"CommandSummons\";
      readonly unit: string;
      readonly order: \"Attack\" | \"Guard\" | \"Hold\" | \"ByTarget\";
      /** 0: until replaced (a companion's, ADR 0111). */
      readonly durationMs: number;
      readonly swingPercent?: number;
      readonly max?: number;
      /** Only units within this of the target (ADR 0111). */
      readonly withinMm?: number;
      /** A guard's mark on the ally: the guard ends once it goes. */
      readonly mark?: boolean;
    }}
  | {{
      readonly type: \"Conditional\";
      readonly condition: SpellCondition;
      readonly then: readonly SpellEffectData[];
      readonly else: readonly SpellEffectData[];
    }}) & {{
  /** Its own dispel type, over the ability's (ADR 0105). */
  readonly dispel?: DispelType;
}};

/** One ability of the combat data (docs/ABILITIES.md); times in ms, ranges in mm. */
export type SpellRow = {{
  readonly id: SpellKey;
  /** Its spell index: the wire's and the engine's number for it. */
  readonly index: number;
  readonly name: string;
  /** Its painted icon (ADR 0120): `assets/icons/spells/<icon>-{{128,256}}.webp`;
   * null for a test spell without one, which shows a text symbol. */
  readonly icon: string | null;
  /** The class file that defines it; null for a shared ability every
   * playable class has (ADR 0104). */
  readonly class: string | null;
  /** \"FriendlyNotSelf\": a friend, never the caster (ADR 0100); \"Ground\": a
   * point on the floor (ADR 0101); \"BondPartner\": the caster's bond
   * partner, whatever the cast names (ADR 0113). */
  readonly target:
    | \"Enemy\"
    | \"Friendly\"
    | \"FriendlyNotSelf\"
    | \"EnemyOrFriendly\"
    | \"EnemyOrFriendlyNotSelf\"
    | \"Self\"
    | \"Ground\"
    | \"BondPartner\";
  /** A resource of the class that defines it, or \"None\". */
  readonly resource: string;
  readonly cost: number;
  /** Health it costs, paid as it completes; never lethal (ADR 0108). */
  readonly healthCost?: number;
  /** A finisher: spends all of a resource, at least `min` (ADR 0108). */
  readonly spendAll?: {{
    readonly resource: string;
    readonly min: number;
    readonly refund?: {{ readonly resource: string; readonly amount: number; readonly per: number }};
  }};
  /** A passive's auras, held by a threshold, never cast (ADR 0108). */
  readonly passive?: true;
  readonly castMs: number;
  readonly cooldownMs: number;
  readonly gcd: \"Normal\" | \"Off\" | \"Custom\";
  readonly gcdMs: number | null;
  readonly rangeMm: number;
  /** The nearest a target or point may be (ADR 0106), in mm; 0 is none. */
  readonly minRangeMm: number;
  /** A ground spell's circle radius at its point (`AtPoint`, ADR 0101), in
   * mm; null for every other spell. */
  readonly groundRadiusMm: number | null;
  readonly castWhileMoving: boolean;
  /** Its spell school (ADR 0107), an id of `SCHOOLS`; null for a
   * schoolless ability, which no lockout stops. */
  readonly school: string | null;
  /** A weapon blow (ADR 0099): a disarm stops it, a silence does not. */
  readonly weapon: boolean;
  /** The dispel type of the auras it leaves (ADR 0105), unless an effect
   * names its own; \"None\" when nothing dispels them; null when the data
   * names none (each aura's effect does, or it leaves none). */
  readonly dispel: DispelType | null;
  /** Crowd control, or its school's lockout, that does not stop it (ADR 0104, ADR 0107). */
  readonly usableWhile: readonly Hindrance[];
  /** Cast gates: every one must hold (ADR 0098). */
  readonly conditions: readonly SpellCondition[];
  /** What it needs or spends of the caster's units (ADR 0110). */
  readonly summons?: {{
    readonly unit: string;
    readonly atLeast: number;
    /** Most consumed; \"all\" for every one. */
    readonly consume: number | \"all\";
    /** Its effects on the caster land on these units too. */
    readonly share?: true;
  }};
  /** Using it keeps the caster's stealth (ADR 0112). */
  readonly keepsStealth?: true;
  /** Instant while the caster is stealthed (ADR 0112). */
  readonly instantInStealth?: true;
  /** Its cooldown when cast in combat (ADR 0112). */
  readonly combatCooldownMs?: number;
  /** Its bearer may never cancel its buffs (ADR 0146). */
  readonly noCancel?: true;
  /** Pressed again in its own stealth it leaves it, once the stealth has
   * lasted `afterMs`, then waits `cooldownMs`; its slot shows `icon` (an
   * icon another ability paints) or its own, marked active (ADR 0146). */
  readonly toggle?: {{
    readonly afterMs: number;
    readonly cooldownMs: number;
    readonly icon: string | null;
  }};
  /** Words that ability modifiers name it by (ADR 0114). */
  readonly tags?: readonly string[];
  /** Uses held at once, each recharging over `cooldownMs` (ADR 0114). */
  readonly charges?: number;
  /** Starts these abilities' cooldowns, at least `ms` (ADR 0114). */
  readonly sharedCooldown?: {{ readonly abilities: readonly SpellKey[]; readonly ms: number }};
  /** Its cost comes back if its target dies this soon (ADR 0114). */
  readonly refundOnKill?: {{ readonly withinMs: number }};
  /** Once per such aura, ignores its cooldown at a unit bearing the
   * caster's aura of this ability (ADR 0114). */
  readonly freeAtAura?: SpellKey;
  /** A channel (ADR 0115): `castMs` long, its effects acting `pulses`
   * times evenly over it, the caster walking at `movePercent` of its speed
   * (when it may walk), its area following the caster or staying where it
   * began, and `onComplete` once only after a full run. */
  readonly channel?: {{
    readonly pulses: number;
    readonly movePercent: number;
    readonly follow: boolean;
    readonly onComplete: readonly SpellEffectData[];
  }};
  /** A spreading strain (ADR 0116): every `everyMs` its debuffs copy
   * themselves from each enemy bearing them to the nearest other enemy
   * within `radiusMm` in sight, while fewer than `maxHosts` bear them; a
   * copy keeps at most `copyMaxMs`. */
  readonly spread?: {{
    readonly everyMs: number;
    readonly radiusMm: number;
    readonly maxHosts: number;
    readonly copyMaxMs?: number;
  }};
  /** Uses the caster's ground anchors of `kind` (ADR 0117): the newest or
   * all of them within `withinMm` (0: any) of the caster or the target,
   * closing those used with `consume`, refused without one if `required`. */
  readonly anchor?: {{
    readonly kind: string;
    readonly pick: \"Newest\" | \"All\";
    readonly withinMm: number;
    readonly from: \"Caster\" | \"Target\";
    readonly consume: boolean;
    readonly required: boolean;
  }};
  /** Resolved through the caster's companion (ADR 0111): always, or as a
   * fallback within `rangeMm` of it. */
  readonly relay?: {{
    readonly unit: string;
    readonly mode: \"Always\" | \"Fallback\";
    readonly rangeMm?: number;
  }};
  /** The units its effects reach instead of the target alone (ADR 0100). */
  readonly area?: SpellArea;
  /** Its tooltip text with `{{placeholders}}` (ADR 0121), filled by
   * `fillTooltip`; absent: the page describes it from its effects. */
  readonly tooltip?: string;
  readonly effects: readonly SpellEffectData[];
}};

/** An ability's area (ADR 0100): its shape, whose units (\"Allies\" has the
 * caster), the most it affects, a telegraph's delay and a lasting zone's
 * time (ADR 0102); distances in mm. */
export type SpellArea = {{
  readonly shape:
    | {{ readonly type: \"AroundCaster\" | \"AroundTarget\" | \"AtPoint\" | \"AroundAnchors\"; readonly radiusMm: number }}
    | {{ readonly type: \"Cone\"; readonly radiusMm: number; readonly angleDegrees: number; readonly aim: \"Facing\" | \"Target\" }}
    | {{ readonly type: \"Line\"; readonly lengthMm: number; readonly widthMm: number; readonly aim: \"Facing\" | \"Target\" }}
    | {{ readonly type: \"Chain\"; readonly jumpRadiusMm: number }}
    | {{ readonly type: \"AroundSummon\"; readonly unit: string; readonly radiusMm: number }};
  readonly affects: \"Enemies\" | \"Allies\" | \"Both\";
  readonly maxTargets: number;
  readonly delayMs?: number;
  readonly zoneMs?: number;
  /** How often a zone's `Tick` rules act (ADR 0102), for the tooltip's
   * `{{zone_each}}` (ADR 0121). */
  readonly zoneIntervalMs?: number;
  /** `maxTargets` caps allies and enemies apart (a `Both` zone: Bent
   * Haven). */
  readonly perSide?: boolean;
  /** Every effect of the zone's rules (ADR 0102), for the tooltip's
   * `{{zone_percent}}` (ADR 0121). */
  readonly zoneEffects?: readonly SpellEffectData[];
}};

/** One ground anchor kind (ADR 0117); its index in `ANCHORS` is its number
 * on the wire. */
export type AnchorRow = {{
  readonly id: string;
  readonly index: number;
  readonly name: string;
  /** The class file that defines it. */
  readonly class: string;
  /** How long one lasts. */
  readonly lifetimeMs: number;
  /** Most of the kind one owner holds; one more closes the oldest. */
  readonly cap: number;
  /** Abilities that raise `cap` by `add` while their aura is on the owner
   * (Seamrend's third Tear). */
  readonly capRaisedBy: readonly {{ readonly ability: SpellKey; readonly add: number }}[];
}};

/** One unit of the registry (ADR 0110); its index in `UNITS` is its number
 * on the wire. */
export type UnitRow = {{
  readonly id: string;
  readonly index: number;
  readonly name: string;
  /** The class file that defines it. */
  readonly class: string;
  readonly maxHealth: number;
  readonly lifetimeMs: number;
  readonly cap: number;
  /** Farthest it strays from its owner; a mirror fades once its unit is
   * farther than this from the owner (ADR 0111). */
  readonly leashMm: number;
  /** A visual id for the client (a placeholder until it has a model). */
  readonly model: string;
  /** A persistent companion: it regrows this long after it is killed
   * (ADR 0111). */
  readonly regrowMs?: number;
  /** Enemies cannot target it (ADR 0111). */
  readonly untargetable?: true;
  /** Its share of each blow on an ally it guards (ADR 0113). */
  readonly guard?: {{
    readonly percent: number;
    readonly stage: \"BeforeReductions\" | \"AfterReductions\";
    /** Only guards this near the ally take a share. */
    readonly rangeMm: number;
  }};
  /** A mirror's share of its owner's damage it repeats (ADR 0111). */
  readonly mirrorPercent?: number;
  /** Abilities that raise its cap by `add` while their aura is on its
   * owner (ADR 0110): Gravetide's two more Ghouls. */
  readonly capRaisedBy?: readonly {{ readonly ability: string; readonly add: number }}[];
}};

/** One spell school (ADR 0107); its index in `SCHOOLS` is its number on
 * the wire. */
export type SchoolRow = {{
  readonly id: string;
  /** Its abilities are physical or martial: never dispellable (ADR 0105). */
  readonly physical: boolean;
}};

/** One resource of a class: its id, maximum and starting value. */
export type ResourceRow = {{
  readonly id: string;
  readonly max: number;
  readonly start: number;
  /** Gains an ability's aura turns on (`while_aura` or `from_aura`, ADR
   * 0108): each hit taken under Grit, for example. Tooltips name them
   * (`{{aura_gain}}`, ADR 0121). */
  readonly auraGains?: readonly {{ readonly ability: SpellKey; readonly amount: number }}[];
  /** Gains as one of its class's abilities is cast (`OnSpellCompleted`
   * naming it, ADR 0108): Score the Air's 10 Flux. Tooltips name them
   * (`{{cast_gain}}`, ADR 0121). */
  readonly castGains?: readonly {{ readonly ability: SpellKey; readonly amount: number }}[];
  /** Gains as each pulse of one of its class's heals over time restores
   * health (`OnHealTick` naming it, ADR 0108): Seedbloom's 2 Life
   * Essence. Tooltips name them (`{{tick_gain}}`, ADR 0121). */
  readonly tickGains?: readonly {{ readonly ability: SpellKey; readonly amount: number }}[];
}};

/** One class (docs/ABILITIES.md, ADR 0095); `index` is its number on the wire. */
export type ClassRow = {{
  readonly id: string;
  readonly index: number;
  readonly name: string;
  readonly role: \"melee\" | \"caster\" | \"healer\";
  /** A swatch id in docs/palette.json. */
  readonly colour: string;
  /** Its emblem's painted icon (ADR 0120): `assets/icons/spells/<emblem>-{{128,256}}.webp`;
   * null for a class without one, shown by its name alone. */
  readonly emblem: string | null;
  /** One sentence on who the class is, for the class picker (ADR 0097). */
  readonly summary: string;
  /** Whether a seat may play it. */
  readonly playable: boolean;
  /** A test fixture (ADR 0099): playable, but not offered in the class
   * picker. */
  readonly fixture: boolean;
  /** Kept for custom matches (slice 4.1): the custom lobby's picker
   * offers it; queues, challenges, the hub and practice do not. */
  readonly customOnly: boolean;
  readonly healthPool: number;
  readonly resources: readonly ResourceRow[];
  /** Classes whose abilities open its kit. */
  readonly includes: readonly string[];
  /** When not empty, only the included abilities carrying one of these
   * tags join the kit, and no included passive does. */
  readonly includeTags: readonly string[];
  /** The spell indices a fighter of the class may cast, in kit order. */
  readonly kit: readonly number[];
  /** What its attack input does (ADR 0125): its weapon swings, or its
   * basic spell is cast; `null` for a class whose data does not say yet. */
  readonly attack: AttackRow | null;
  /** The hands it holds a weapon in (ADR 0127), each of which may wear a
   * weapon glow (ADR 0150): `main` the right, `off` the left. */
  readonly hands: readonly (\"main\" | \"off\")[];
  /** Its passives (ADR 0098), those of the classes it includes first. */
  readonly passives: readonly PassiveRow[];
  /** Its in-game guide (ADR 0124). */
  readonly guide: ClassGuide;
}};

/** A passive of a class (ADR 0098): always on, never cast. */
export type PassiveRow = {{
  readonly id: string;
  readonly name: string;
  /** Its painted icon (ADR 0120): `assets/icons/spells/<icon>-{{128,256}}.webp`;
   * null for a test passive without one, which shows a text symbol. */
  readonly icon: string | null;
  /** What it does, in words (ADR 0121). */
  readonly text?: string;
  /** Without a `text`: the passive ability of its name whose tooltip says
   * what it does (Brimming). Neither on a test passive. */
  readonly ability?: SpellKey;
  /** Holds its `ability`'s auras while the class's `resource` is at least
   * `atLeast` (ADR 0108): Brimming at 80 Flux. Unit frames mark it on the
   * resource's bar; tooltips name it (`{{threshold}}`, ADR 0121). */
  readonly threshold?: {{ readonly resource: string; readonly atLeast: number; readonly ability: SpellKey }};
  /** Grants `amount` of the class's `resource` to a spell completing
   * within `windowMs` of one of another school (ADR 0108: Call and
   * Response's beat). Unit frames mark where its spenders open on the
   * resource's bar. */
  readonly beat?: {{ readonly resource: string; readonly amount: number; readonly windowMs: number }};
}};

/** A class's attack input (ADR 0125). */
export type AttackRow =
  | {{
      readonly weapon: true;
      /** The weapon attack's painted icon (`attack.icon_id`, ADR 0120),
       * shown once prepared; else the bar's symbol. */
      readonly icon?: string;
    }}
  | {{ readonly spell: SpellKey }};

/** A class's guide (ADR 0124), shortened from its class file: empty parts
 * only on a class whose kit is not built yet. */
export type ClassGuide = {{
  /** Its role: where it fights and what it is best at. */
  readonly role: string;
  /** How its resources are gained and spent. */
  readonly resource: string;
  /** How to play: the opener, the burst window, the defensive trade and
   * the reset. */
  readonly opener: string;
  readonly burst: string;
  readonly defensive: string;
  readonly reset: string;
  readonly strengths: readonly string[];
  readonly weaknesses: readonly string[];
  /** How to beat it. */
  readonly counterplay: readonly string[];
  /** Checked against the kit in the data; until then it describes the kit
   * planned in the class file. */
  readonly checked: boolean;
}};

export declare const DATA_VERSION: string;
export declare const DEFAULT_CLASS: string;
export declare const PLAYER_DEFAULT_CLASS: string;
export declare const MAX_AMOUNT: number;
export declare const DEFAULT_HEALTH: number;
export declare const DEFAULT_RESOURCES: readonly ResourceRow[];
export declare const STAT_RULES: {{
  readonly points: number;
  readonly castSpeedPermille: number;
  readonly critPermille: number;
  readonly defensePermille: number;
  readonly ruinPermille: number;
  readonly critDamagePercent: number;
  readonly defaultBuild: {{
    readonly castSpeed: number;
    readonly crit: number;
    readonly defense: number;
    readonly ruin: number;
  }};
}};
export declare const CLASSES: readonly ClassRow[];
export declare const SCHOOLS: readonly SchoolRow[];
export declare const SPELLS: readonly SpellRow[];
export declare const UNITS: readonly UnitRow[];
export declare const ANCHORS: readonly AnchorRow[];
",
        keys.join("\n")
    )
}

/// The repository root.
fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// One painted icon of the data (ADR 0120): its id, the class folder its
/// master lives in, what it is (`ability`, `attack`, `passive` or
/// `emblem`), the id of what it paints and its name.
struct IconEntry<'a> {
    icon: &'a str,
    class: &'a str,
    kind: &'static str,
    id: &'a str,
    name: String,
}

/// Every icon the data names, in manifest order: the abilities in spell
/// index order, then each class in data order with its weapon attack's
/// icon, its passives' and its emblem.
fn icon_entries(data: &CombatData) -> Vec<IconEntry<'_>> {
    let mut entries = Vec::new();
    for spell in data.spell_ids() {
        let ability = data.ability(spell);
        let Some(icon) = &ability.icon_id else {
            continue;
        };
        let class = data
            .owner(spell)
            .map_or(data::SHARED_ICON_FOLDER, |class| class.id.as_str());
        entries.push(IconEntry {
            icon,
            class,
            kind: "ability",
            id: &ability.id,
            name: ability.name.clone(),
        });
    }
    for class in data.classes() {
        if let Some(icon) = class.attack.as_ref().and_then(|a| a.icon_id.as_deref()) {
            entries.push(IconEntry {
                icon,
                class: &class.id,
                kind: "attack",
                id: "attack",
                name: format!("{} weapon attack", class.name),
            });
        }
        for passive in &class.passives {
            if let Some(icon) = &passive.icon_id {
                entries.push(IconEntry {
                    icon,
                    class: &class.id,
                    kind: "passive",
                    id: &passive.id,
                    name: passive.name.clone(),
                });
            }
        }
        if let Some(icon) = &class.emblem {
            entries.push(IconEntry {
                icon,
                class: &class.id,
                kind: "emblem",
                id: &class.id,
                name: format!("{} emblem", class.name),
            });
        }
    }
    entries
}

/// The icon manifest (ADR 0120): every painted icon of the data
/// ([`icon_entries`]) with the class folder its master lives in
/// (`assets/icons/source/<class>/<icon>.png` or `.jpg`; `shared` for a
/// shared ability). `scripts/prepare_icons.py` reads it.
fn manifest(data: &CombatData) -> String {
    let mut out = format!("{{\n  \"generated\": {},\n  \"icons\": [", quote(BANNER));
    for (n, entry) in icon_entries(data).iter().enumerate() {
        let _ = write!(
            out,
            "{}\n    {{ \"icon\": {}, \"class\": {}, \"kind\": {}, \"id\": {}, \"name\": {} }}",
            if n == 0 { "" } else { "," },
            quote(entry.icon),
            quote(entry.class),
            quote(entry.kind),
            quote(entry.id),
            quote(&entry.name),
        );
    }
    out.push_str("\n  ]\n}\n");
    out
}

#[test]
fn generated_spell_tables_match_the_data() {
    let data = CombatData::embedded();
    let files = [
        ("web/src/generated/spells.js", table(data)),
        ("web/src/generated/spells.d.ts", types(data)),
        ("assets/icons/manifest.json", manifest(data)),
    ];
    let root = repo_root();
    // `ARENA_WRITE_GENERATED=1` rewrites the files; CI only ever checks them.
    if std::env::var("ARENA_WRITE_GENERATED").as_deref() == Ok("1") {
        assert!(
            std::env::var_os("CI").is_none(),
            "ARENA_WRITE_GENERATED=1 is refused under CI: regenerate locally and commit the files"
        );
        for (name, text) in &files {
            let path = root.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
    }
    for (name, text) in &files {
        let on_disk = std::fs::read_to_string(root.join(name)).unwrap_or_default();
        assert!(
            on_disk == *text,
            "{name} is stale: regenerate it with \
             `ARENA_WRITE_GENERATED=1 cargo test -p arena-sim --test spell_tables`"
        );
    }
}

/// The manifest names every icon id of the data once (abilities in spell
/// order, then weapon attacks, passives and emblems), and only those.
#[test]
fn the_icon_manifest_lists_every_icon() {
    let data = CombatData::embedded();
    let manifest = manifest(data);
    let mut icons: Vec<String> = data
        .spell_ids()
        .filter_map(|spell| data.ability(spell).icon_id.clone())
        .collect();
    let abilities = icons.len();
    assert!(abilities > 0);
    for class in data.classes() {
        icons.extend(class.attack.iter().filter_map(|a| a.icon_id.clone()));
        icons.extend(class.passives.iter().filter_map(|p| p.icon_id.clone()));
        icons.extend(class.emblem.clone());
    }
    assert_eq!(manifest.matches("\"icon\": ").count(), icons.len());
    let mut from = 0;
    for icon in &icons {
        let entry = format!("\"icon\": {}", quote(icon));
        from += manifest[from..]
            .find(&entry)
            .unwrap_or_else(|| panic!("{entry} in order"));
    }
    let mut unique = icons.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), icons.len(), "every icon once");
    assert!(manifest.contains(&format!(
        "\"class\": {}, \"kind\": \"ability\", \"id\": \"break_free\"",
        quote(data::SHARED_ICON_FOLDER)
    )));
    // The Gladiator's weapon attack, its passives and its emblem are listed
    // in its folder (Phase 3 step d), each passive of a playable roster
    // class with an icon.
    let gladiator = data.class("gladiator").expect("the Gladiator");
    assert!(
        manifest.contains("\"class\": \"gladiator\", \"kind\": \"attack\", \"id\": \"attack\"")
    );
    assert!(
        manifest.contains("\"class\": \"gladiator\", \"kind\": \"emblem\", \"id\": \"gladiator\"")
    );
    assert!(!gladiator.passives.is_empty());
    for passive in &gladiator.passives {
        assert!(manifest.contains(&format!(
            "\"class\": \"gladiator\", \"kind\": \"passive\", \"id\": {}",
            quote(&passive.id)
        )));
    }
}

/// The table holds every spell once, in index order, as the rules see it.
#[test]
fn the_table_lists_every_spell_in_index_order() {
    let data = CombatData::embedded();
    let table = table(data);
    let table = &table[table.find("export const SPELLS").expect("the spell list")..];
    let mut from = 0;
    for &spell in SpellId::all() {
        let id = format!("id: {},\n    index: {},", quote(spell.key()), spell.index());
        let at = table[from..]
            .find(&id)
            .unwrap_or_else(|| panic!("{id} in order"));
        from += at + id.len();
    }
    assert_eq!(table.matches("    index: ").count(), SpellId::count());
}

#[test]
fn quoting_escapes_what_javascript_needs() {
    assert_eq!(quote("Mark of Ruin"), "\"Mark of Ruin\"");
    assert_eq!(quote("a\"b\\c\nd"), "\"a\\\"b\\\\c\\nd\"");
    assert_eq!(quote("\u{1}"), "\"\\u0001\"");
}

/// What a passive's row says it does (ADR 0121): its own `text`, else the
/// passive ability of its own name that it bears, whose tooltip says it.
fn passive_text(data: &CombatData, passive: &data::PassiveData) -> String {
    if let Some(text) = &passive.text {
        return format!(", text: {}", quote(text));
    }
    passive
        .effects
        .iter()
        .find_map(|effect| match effect {
            data::PassiveEffectData::Proc { ability }
            | data::PassiveEffectData::Threshold { ability, .. } => {
                let borne = data.ability(data.spell_id(ability)?);
                (borne.name == passive.name && borne.tooltip.is_some())
                    .then(|| format!(", ability: {}", quote(ability)))
            }
            _ => None,
        })
        .unwrap_or_default()
}

/// A passive's beat (ADR 0108: Call and Response), if it keeps one: the
/// resource it grants on the beat, how much and the window, for the
/// resource bar's mark.
fn beat_entry(passive: &data::PassiveData) -> String {
    passive
        .effects
        .iter()
        .find_map(|effect| match effect {
            data::PassiveEffectData::ResourceGain { resource, gain }
                if gain.trigger == data::GainTrigger::OnBeat =>
            {
                Some(format!(
                    ", beat: {{ resource: {}, amount: {}, windowMs: {} }}",
                    quote(resource),
                    gain.amount,
                    gain.window_ms.unwrap_or(0)
                ))
            }
            _ => None,
        })
        .unwrap_or_default()
}

/// A class's passives as the page reads them (ADR 0098): those of the
/// classes it includes first, as the rules apply them, each with its id,
/// name, painted icon (ADR 0120) or null, and its text or the passive
/// ability whose tooltip says it (ADR 0121).
fn passive_rows(data: &CombatData, file: &data::ClassData) -> String {
    let rows: Vec<String> = file
        .includes
        .iter()
        .filter(|_| file.takes_included_passives())
        .filter_map(|id| data.class(id))
        .chain(std::iter::once(file))
        .flat_map(|class| &class.passives)
        .map(|passive| {
            // The threshold holding its ability's auras (ADR 0108): the
            // resource bar's mark and the tooltip's `{threshold}`.
            let threshold = passive
                .effects
                .iter()
                .find_map(|effect| match effect {
                    data::PassiveEffectData::Threshold {
                        resource,
                        at_least,
                        ability,
                    } => Some(format!(
                        ", threshold: {{ resource: {}, atLeast: {at_least}, ability: {} }}",
                        quote(resource),
                        quote(ability)
                    )),
                    _ => None,
                })
                .unwrap_or_default();
            let beat = beat_entry(passive);
            let text = passive_text(data, passive);
            format!(
                "{{ id: {}, name: {}, icon: {}{text}{threshold}{beat} }}",
                quote(&passive.id),
                quote(&passive.name),
                passive
                    .icon_id
                    .as_deref()
                    .map_or_else(|| "null".to_owned(), quote),
            )
        })
        .collect();
    rows.join(", ")
}

/// A class's attack input as the page reads it (ADR 0125).
fn attack_row(attack: Option<&arena_sim::data::AttackData>) -> String {
    match attack {
        None => "null".to_owned(),
        Some(attack) => match &attack.spell {
            Some(spell) => format!("{{ spell: {} }}", quote(spell)),
            None => match &attack.icon_id {
                Some(icon) => format!("{{ weapon: true, icon: {} }}", quote(icon)),
                None => "{ weapon: true }".to_owned(),
            },
        },
    }
}

/// The table lists every class in wire order with the kit the rules give it.
#[test]
fn the_table_lists_every_class_and_its_kit() {
    let data = CombatData::embedded();
    let table = table(data);
    let mut from = 0;
    for class in Class::ALL {
        let kit: Vec<_> = arena_sim::spells::class_kit(class)
            .spells
            .iter()
            .map(|spell| spell.index().to_string())
            .collect();
        let id = format!("id: {},\n    index: {},", quote(class.id()), class.index());
        let at = table[from..]
            .find(&id)
            .unwrap_or_else(|| panic!("{id} in order"));
        from += at + id.len();
        let row = &table[from..from + table[from..].find("\n  },").expect("row end")];
        let kit = format!("kit: [{}],", kit.join(", "));
        assert!(row.contains(&kit), "{kit} in {row}");
        // Its attack input (ADR 0125), as the rules resolve it.
        let attack = match arena_sim::spells::class_kit(class).attack {
            None => "attack: null,".to_owned(),
            // A weapon's painted icon, when it names one, follows.
            Some(arena_sim::spells::Attack::Weapon) => "attack: { weapon: true".to_owned(),
            Some(arena_sim::spells::Attack::Spell(spell)) => {
                format!("attack: {{ spell: {} }},", quote(spell.key()))
            }
        };
        assert!(row.contains(&attack), "{attack} in {row}");
        // Its emblem and its passives' icons (ADR 0120), as the data names
        // them.
        let file = data.class_of(class).expect("every class has a file");
        let emblem = match &file.emblem {
            Some(icon) => format!("emblem: {},", quote(icon)),
            None => "emblem: null,".to_owned(),
        };
        assert!(row.contains(&emblem), "{emblem} in {row}");
        for passive in &file.passives {
            let icon = passive
                .icon_id
                .as_deref()
                .map_or_else(|| "null".to_owned(), quote);
            // A threshold passive also names its threshold (ADR 0108).
            let threshold = passive
                .effects
                .iter()
                .find_map(|effect| match effect {
                    data::PassiveEffectData::Threshold {
                        resource,
                        at_least,
                        ability,
                    } => Some(format!(
                        ", threshold: {{ resource: {}, atLeast: {at_least}, ability: {} }}",
                        quote(resource),
                        quote(ability)
                    )),
                    _ => None,
                })
                .unwrap_or_default();
            let beat = beat_entry(passive);
            let text = passive_text(data, passive);
            let entry = format!(
                "{{ id: {}, name: {}, icon: {icon}{text}{threshold}{beat} }}",
                quote(&passive.id),
                quote(&passive.name)
            );
            assert!(row.contains(&entry), "{entry} in {row}");
        }
    }
}

/// The anchor kinds (ADR 0117) in wire order with their class, lifetime,
/// cap and what raises it (the tooltips' `{anchor_life}` and
/// `{anchor_cap}`, ADR 0121), and the cast gains of the class resources
/// (`{cast_gain}`).
#[test]
fn the_table_lists_every_anchor_kind_and_the_cast_gains() {
    let data = CombatData::embedded();
    let table = table(data);
    let anchors = &table[table.find("export const ANCHORS = [").expect("ANCHORS")..];
    assert!(!data.anchors().is_empty());
    for (index, anchor) in data.anchors().iter().enumerate() {
        let entry = format!(
            "{{ id: {}, index: {index}, name: {}, class: ",
            quote(&anchor.id),
            quote(&anchor.name)
        );
        assert!(anchors.contains(&entry), "{entry}");
    }
    let tear = data.anchor_index("tear").expect("the Riftcaller's Tear");
    let entry = format!(
        "{{ id: \"tear\", index: {tear}, name: \"Tear\", class: \"riftcaller\", lifetimeMs: 15000, cap: 2, capRaisedBy: [{{ ability: \"seamrend\", add: 1 }}] }}"
    );
    assert!(anchors.contains(&entry), "{entry}");
    // Score the Air's Flux, given as it is cast.
    assert!(table.contains(
        "{ id: \"Flux\", max: 100, start: 0, castGains: [{ ability: \"score_the_air\", amount: 10 }] }"
    ));
    // Seedbloom's Life Essence, given by each pulse that restores health
    // (`{tick_gain}`).
    assert!(table.contains(
        "{ id: \"LifeEssence\", max: 100, start: 60, tickGains: [{ ability: \"seedbloom\", amount: 2 }] }"
    ));
}

/// Every class row carries its guide (ADR 0124), whole and in order.
#[test]
fn the_table_carries_every_class_guide() {
    let data = CombatData::embedded();
    let table = table(data);
    for class in data.classes() {
        let id = format!("id: {},\n", quote(&class.id));
        let from = table.find(&id).expect("the class row");
        let row = &table[from..from + table[from..].find("\n  },").expect("row end")];
        let guide = guide_row(&class.guide);
        assert!(row.contains(guide.trim_end()), "{} guide", class.id);
        for (_, text) in class.guide.texts() {
            assert!(row.contains(&quote(text)));
        }
        for (_, points) in class.guide.lists() {
            for point in points {
                assert!(row.contains(&quote(point)));
            }
        }
    }
}

/// A passive's hidden ability with no icon of its own shows its passive's:
/// Sun Tithe's procs and White Heat's aura show Sun Tithe and White Heat;
/// an ability that names one keeps it.
#[test]
fn hidden_abilities_show_their_passives_icon() {
    let data = CombatData::embedded();
    let icon = |id: &str| {
        let spell = data.spell_id(id).unwrap();
        icon_of(data.owner(spell), data.ability(spell)).map(str::to_owned)
    };
    assert_eq!(icon("sun_tithe").as_deref(), Some("sun-tithe"));
    assert_eq!(icon("white_heat").as_deref(), Some("white-heat"));
    assert_eq!(icon("searbrand").as_deref(), Some("searbrand"));
    let js = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/src/generated/spells.js"),
    )
    .unwrap();
    assert!(js.contains("id: \"sun_tithe\",\n    index:"));
    let row = &js[js.find("id: \"sun_tithe\"").unwrap()..];
    assert!(
        row[..200].contains("icon: \"sun-tithe\""),
        "{}",
        &row[..200]
    );
}
