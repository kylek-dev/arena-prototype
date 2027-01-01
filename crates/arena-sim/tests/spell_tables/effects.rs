//! An ability's conditions, scales and effects as table fields.

use super::*;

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
fn scale(scale: &Option<ScaleData>, amount: u32) -> String {
    scale.as_ref().map_or_else(String::new, |scale| {
        let (per_aura, max) = scale.resolve(amount);
        let auras: Vec<_> = scale.auras.iter().map(|id| quote(id)).collect();
        format!(
            ", scale: {{ perAura: {}, auras: [{}], max: {} }}",
            per_aura,
            auras.join(", "),
            max
        )
    })
}

/// A condition as the file writes it (ADR 0098).
pub(super) fn condition(condition: &ConditionData) -> String {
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
        ConditionData::CasterResource {
            resource,
            at_least,
            at_most,
        } => {
            let most = at_most.map_or(String::new(), |most| format!(", atMost: {most}"));
            format!(
                "{{ type: \"CasterResource\", resource: {}, atLeast: {at_least}{most} }}",
                quote(resource)
            )
        }
        ConditionData::TargetStunned => "{ type: \"TargetStunned\" }".to_owned(),
        ConditionData::TargetLostControl => "{ type: \"TargetLostControl\" }".to_owned(),
        ConditionData::TargetSlowedOrRooted => "{ type: \"TargetSlowedOrRooted\" }".to_owned(),
        ConditionData::CasterStealthed => "{ type: \"CasterStealthed\" }".to_owned(),
        ConditionData::CasterBehind => "{ type: \"CasterBehind\" }".to_owned(),
        ConditionData::Empowered => "{ type: \"Empowered\" }".to_owned(),
        ConditionData::IsCastTarget => "{ type: \"IsCastTarget\" }".to_owned(),
        ConditionData::CastTargetHasAura { ability } => format!(
            "{{ type: \"CastTargetHasAura\", ability: {} }}",
            quote(ability)
        ),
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
    if let EffectData::DamageOverTime {
        health_percent: percent @ 1..,
        ..
    } = effect
    {
        let _ = write!(out, ", healthPercent: {percent}");
    }
    if let EffectData::ResourceRates {
        min_held: least @ 1..,
        ..
    } = effect
    {
        let _ = write!(out, ", minHeld: {least}");
    }
    out
}

/// One effect as the file writes it: its `type` and fields, times in ms,
/// and its own dispel type if it names one (ADR 0105).
pub(super) fn effect(effect: &EffectData) -> String {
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
pub(super) const fn root(blocked: bool, default: bool) -> &'static str {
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

fn splash(splash: &arena_sim::data::SplashData) -> String {
    let bearing = splash.bearing.as_ref().map_or_else(String::new, |ability| {
        format!(", bearing: {}", quote(ability))
    });
    format!(
        "{{ radiusMm: {}, maxTargets: {}, percent: {}{bearing} }}",
        splash.radius_mm, splash.max_targets, splash.percent
    )
}

/// What a buff gives each ability it names by itself (ADR 0231).
fn changes(each: &[arena_sim::data::AbilityChangeData]) -> String {
    let rows: Vec<_> = each
        .iter()
        .map(|change| {
            let mut row = format!("{{ ability: {}", quote(&change.ability));
            if change.instant {
                row.push_str(", instant: true");
            }
            if change.amount_percent != 0 {
                let _ = write!(row, ", amountPercent: {}", change.amount_percent);
            }
            if change.cost_percent != 0 {
                let _ = write!(row, ", costPercent: {}", change.cost_percent);
            }
            if change.no_cooldown {
                row.push_str(", noCooldown: true");
            }
            if change.no_conditions {
                row.push_str(", noConditions: true");
            }
            if let Some(splash) = &change.splash {
                let _ = write!(row, ", splash: {}", self::splash(splash));
            }
            row.push_str(" }");
            row
        })
        .collect();
    format!("[{}]", rows.join(", "))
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
                scale(scaled, amount)
            )
        }
        EffectData::Heal {
            amount,
            scale: ref scaled,
            ..
        } => format!(
            "{{ type: \"Heal\", amount: {amount}{} }}",
            scale(scaled, amount)
        ),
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
            fleeing_degrees,
            ..
        } => {
            let fleeing = fleeing_degrees.map_or_else(String::new, |degrees| {
                format!(", fleeingDegrees: {degrees}")
            });
            format!(
                "{{ type: \"MovementSpeed\", percent: {percent}, durationMs: {duration_ms}{fleeing} }}"
            )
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
        EffectData::TickAura { ref ability } => {
            format!("{{ type: \"TickAura\", ability: {} }}", quote(ability))
        }
        EffectData::Stance { ref rest } => match rest {
            Some(rest) => format!("{{ type: \"Stance\", rest: {} }}", quote(rest)),
            None => "{ type: \"Stance\" }".to_owned(),
        },
        EffectData::Levels {
            duration_ms,
            max,
            per_level,
            ref cast_speed_percent,
            ref damage_done_percent,
            ref shield_percent,
            ref top,
            ..
        } => {
            let mut out = format!("{{ type: \"Levels\", max: {max}, perLevel: {per_level}");
            if let Some(ms) = duration_ms {
                let _ = write!(out, ", durationMs: {ms}");
            }
            for (field, percents) in [
                ("castSpeedPercent", cast_speed_percent),
                ("damageDonePercent", damage_done_percent),
                ("shieldPercent", shield_percent),
            ] {
                if !percents.is_empty() {
                    let row: Vec<_> = percents.iter().map(u32::to_string).collect();
                    let _ = write!(out, ", {field}: [{}]", row.join(", "));
                }
            }
            if !top.is_empty() {
                let _ = write!(out, ", top: {}", changes(top));
            }
            out.push_str(" }");
            out
        }
        EffectData::Mark {
            duration_ms,
            amount,
            percent,
            categories: c,
            ref on_dispel,
            ..
        } => {
            let mut out = format!("{{ type: \"Mark\", durationMs: {duration_ms}");
            if let Some(c) = c {
                let _ = write!(
                    out,
                    ", amount: {amount}, percent: {percent}, categories: {}",
                    categories(c.to_vec())
                );
            }
            if !on_dispel.is_empty() {
                let rows: Vec<_> = on_dispel.iter().map(self::effect).collect();
                let _ = write!(out, ", onDispel: [{}]", rows.join(", "));
            }
            out.push_str(" }");
            out
        }
        // ADR 0114: procs, ability modifiers and cooldown changes.
        EffectData::Proc {
            duration_ms,
            on,
            to,
            range_mm,
            below_percent,
            ref abilities,
            category,
            ref units,
            order,
            direct,
            ref while_aura,
            ref unless_aura,
            cooldown_ms,
            chance_percent,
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
            if let Some(percent) = below_percent {
                let _ = write!(out, ", belowPercent: {percent}");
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
            if chance_percent < 100 {
                let _ = write!(out, ", chancePercent: {chance_percent}");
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
            ref splash,
            ref pay_health_in,
            spread,
            ref each,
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
                let _ = write!(out, ", splash: {}", self::splash(splash));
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
            if !each.is_empty() {
                let _ = write!(out, ", each: {}", changes(each));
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
        EffectData::RaiseWall {
            width_mm,
            height_mm,
            rise_ms,
            duration_ms,
            health,
            blocks_walking,
            blocks_sight,
            ..
        } => format!(
            "{{ type: \"RaiseWall\", widthMm: {width_mm}, heightMm: {height_mm}, riseMs: {rise_ms}, durationMs: {duration_ms}, health: {health}, blocksWalking: {blocks_walking}, blocksSight: {blocks_sight} }}"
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
