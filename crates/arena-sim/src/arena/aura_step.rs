//! Auras that end or act by a rule of their own: cancelled buffs, stealth
//! breaks (ADR 0112), immunities, leashes and thresholds.

use super::*;

/// Gives living `unit` what a rule of `caster`'s rewards it with, at
/// once: resource gains join this tick's (`gains`), and each
/// `ApplyAura` lands the aura it names.
pub(super) fn grant(
    fighters: &mut [Combatant],
    (unit, caster): (usize, usize),
    effects: &[SpellEffect],
    gains: &mut Vec<(usize, Resource, u32)>,
    events: &mut Vec<ArenaEvent>,
) {
    if fighters[unit].health == 0 {
        return;
    }
    for effect in effects {
        match *effect {
            SpellEffect::GainResource { resource, amount } => {
                gains.push((unit, resource, amount));
            }
            SpellEffect::ApplyAura { spell, effect } => {
                if let Some(spec) = crate::auras::aura_spec(spell, effect) {
                    let aura = Aura {
                        spell,
                        effect,
                        caster,
                        remaining_ticks: spec.duration_ticks,
                        amount: 0,
                    };
                    let landed = fighters[unit].auras.apply(aura);
                    push_landed(events, unit, aura, landed);
                }
            }
            // Validation allows nothing else.
            _ => {}
        }
    }
}

impl Arena {
    /// Puts on and takes off each living fighter's threshold auras
    /// (ADR 0108): while its resource is at the threshold or above, the
    /// passive ability's auras stay on (one about to run out starts over
    /// without an event); below it they come off (`AuraRemoved`,
    /// `Expired`). Runs before the tick's aura countdown.
    /// Each leashed link (ADR 0113, M49) on a standing unit: its `amount`
    /// counts the ticks its bearer has stood farther than the leash from
    /// its caster (where the tick's moves left them), back to 0 within it;
    /// at the break time, or with its caster down, it breaks
    /// (`AuraRemoved`, `Broken`).
    pub(super) fn hold_leashes(&mut self, events: &mut Vec<ArenaEvent>) {
        let places: Vec<Option<Position>> = self
            .fighters
            .iter()
            .map(|fighter| (fighter.health > 0).then_some(fighter.position))
            .collect();
        for (bearer, fighter) in self.fighters.iter_mut().enumerate() {
            if fighter.health == 0 {
                continue;
            }
            let at = fighter.position;
            for slot in 0..fighter.auras.len() {
                let Some(aura) = fighter.auras.get_mut(slot) else {
                    continue;
                };
                let Some(crate::links::Link {
                    leash: Some((range, break_ticks)),
                    ..
                }) = crate::links::link_of(aura)
                else {
                    continue;
                };
                aura.amount = match places.get(aura.caster).copied().flatten() {
                    None => break_ticks,
                    Some(caster) if caster.distance_squared(at) > i64::from(range).pow(2) => {
                        aura.amount.saturating_add(1)
                    }
                    Some(_) => 0,
                };
            }
            let mut broken = Vec::new();
            fighter.auras.remove_where(|aura| {
                let breaks = crate::links::link_of(aura)
                    .and_then(|link| link.leash)
                    .is_some_and(|(_, break_ticks)| aura.amount >= break_ticks);
                if breaks {
                    broken.push(*aura);
                }
                breaks
            });
            for aura in broken {
                events.push(ArenaEvent::AuraRemoved {
                    actor: aura.caster,
                    target: bearer,
                    spell: aura.spell,
                    effect: aura.effect,
                    reason: AuraRemoval::Broken,
                });
            }
        }
    }

    pub(super) fn hold_thresholds(&mut self, events: &mut Vec<ArenaEvent>) {
        for (unit, fighter) in self.fighters.iter_mut().enumerate() {
            if fighter.health == 0 {
                continue;
            }
            for threshold in &fighter.class_kit().thresholds {
                let held = fighter
                    .resources
                    .as_slice()
                    .get(threshold.slot)
                    .is_some_and(|&value| value >= threshold.at_least);
                let held = held
                    && !threshold.unless_aura.is_some_and(|spell| {
                        crate::conditions::has_aura(&fighter.auras, spell, Some(unit))
                    });
                let spell = threshold.spell;
                let mine = |aura: &Aura| aura.spell == spell && aura.caster == unit;
                if !held {
                    cancel_like_expiry(fighter, unit, mine, events);
                    continue;
                }
                for (index, effect) in spell.spell().leaves().into_iter().enumerate() {
                    let Some(spec) = crate::auras::spec_of(effect) else {
                        continue;
                    };
                    let index = index as u8;
                    let mut aura = Aura {
                        spell,
                        effect: index,
                        caster: unit,
                        remaining_ticks: spec.duration_ticks,
                        amount: 0,
                    };
                    // It reads its full duration after this tick's
                    // countdown, which one an immunity pauses skips.
                    if !fighter.auras.pauses(&aura) {
                        aura.remaining_ticks += 1;
                    }
                    // Auras are packed, so a position is a slot.
                    let slot = fighter.auras.iter().position(|aura| {
                        aura.spell == spell && aura.caster == unit && aura.effect == index
                    });
                    match slot.and_then(|slot| fighter.auras.get_mut(slot)) {
                        // One aura count-down from its end goes round
                        // again.
                        Some(held) => {
                            if held.remaining_ticks <= 1 {
                                held.remaining_ticks = aura.remaining_ticks;
                            }
                        }
                        None => {
                            let landed = fighter.auras.apply(aura);
                            push_landed(
                                events,
                                unit,
                                Aura {
                                    remaining_ticks: spec.duration_ticks,
                                    ..aura
                                },
                                landed,
                            );
                        }
                    }
                }
            }
        }
    }
}

/// Takes `bearer`'s auras that `pick` chooses off as if their time ran out
/// (`AuraRemoved`, `Expired`): a threshold no longer met (ADR 0108).
fn cancel_like_expiry(
    fighter: &mut Combatant,
    bearer: usize,
    pick: impl Fn(&Aura) -> bool,
    events: &mut Vec<ArenaEvent>,
) {
    let mut gone = Vec::new();
    fighter.auras.remove_where(|aura| {
        let take = pick(aura);
        if take {
            gone.push(*aura);
        }
        take
    });
    for aura in gone {
        events.push(ArenaEvent::AuraRemoved {
            actor: aura.caster,
            target: bearer,
            spell: aura.spell,
            effect: aura.effect,
            reason: AuraRemoval::Expired,
        });
    }
}

/// Ends `bearer`'s auras that `pick` chooses early (ADR 0104), each with
/// an `AuraRemoved` (`Cancelled`).
pub(super) fn cancel_auras(
    fighter: &mut Combatant,
    bearer: usize,
    pick: impl Fn(&Aura) -> bool,
    events: &mut Vec<ArenaEvent>,
) {
    let mut ended = Vec::new();
    fighter.auras.remove_where(|aura| {
        let ends = pick(aura);
        if ends {
            ended.push(*aura);
        }
        ends
    });
    for aura in ended {
        events.push(ArenaEvent::AuraRemoved {
            actor: aura.caster,
            target: bearer,
            spell: aura.spell,
            effect: aura.effect,
            reason: AuraRemoval::Cancelled,
        });
    }
}

/// How long `fighter` (actor `actor`) has borne its own stealth of `spell`
/// (ADR 0146), in ticks; `None` without one.
pub(super) fn own_stealth_age(fighter: &Combatant, actor: usize, spell: SpellId) -> Option<u32> {
    fighter.auras.iter().find_map(|aura| {
        (aura.spell == spell
            && aura.caster == actor
            && matches!(
                aura.spec().map(|spec| spec.effect),
                Some(AuraEffect::Stealth(_))
            ))
        .then(|| aura.amount.saturating_sub(aura.remaining_ticks))
    })
}

/// `bearer` acted with hostility (ADR 0104): each immunity of its that ends
/// on a hostile action ends, with every other aura its caster's spell left
/// on the bearer (a quickening that came with it).
pub(super) fn end_on_hostile(fighter: &mut Combatant, bearer: usize, events: &mut Vec<ArenaEvent>) {
    let ending: Vec<(SpellId, usize)> = fighter
        .auras
        .iter()
        .filter(|aura| {
            matches!(
                aura.spec().map(|spec| spec.effect),
                Some(AuraEffect::Immunity(immunity)) if immunity.ends_on_hostile
            )
        })
        .map(|aura| (aura.spell, aura.caster))
        .collect();
    if !ending.is_empty() {
        cancel_auras(
            fighter,
            bearer,
            |aura| ending.contains(&(aura.spell, aura.caster)),
            events,
        );
    }
}

/// Ends `bearer`'s stealth (ADR 0112), each stealth aura with an
/// `AuraRemoved` (`Broken`). Says whether it was stealthed.
pub(super) fn break_stealth(
    fighter: &mut Combatant,
    bearer: usize,
    events: &mut Vec<ArenaEvent>,
) -> bool {
    let mut broken = Vec::new();
    fighter.auras.remove_where(|aura| {
        let stealth = matches!(
            aura.spec().map(|spec| spec.effect),
            Some(AuraEffect::Stealth(_))
        );
        if stealth {
            broken.push(*aura);
        }
        stealth
    });
    for aura in &broken {
        events.push(ArenaEvent::AuraRemoved {
            actor: aura.caster,
            target: bearer,
            spell: aura.spell,
            effect: aura.effect,
            reason: AuraRemoval::Broken,
        });
    }
    !broken.is_empty()
}

/// One pulse of the damage over time `aura` on `target` (4p, or at once by
/// a `TickAura`), against the state before this tick's damage.
pub(super) fn pulse_damage(
    pre_combat: &[Combatant],
    tick: u64,
    target: usize,
    aura: &Aura,
    events: &mut Vec<ArenaEvent>,
    hits: &mut Vec<u16>,
) {
    let bearer = &pre_combat[target];
    let immunity = bearer.auras.immunity();
    let Some(AuraEffect::DamageOverTime { per_pulse, .. }) = aura.spec().map(|spec| spec.effect)
    else {
        return;
    };
    // The caster's damage-done auras and passives
    // (ADR 0098) and the bearer's damage-taken auras
    // that count the pulse (ADR 0103) scale it.
    let categories = aura
        .spell
        .spell()
        .leaves()
        .get(usize::from(aura.effect))
        .map_or(&[][..], |effect| match effect {
            SpellEffect::DamageOverTime { categories, .. } => categories,
            _ => &[],
        });
    // An immune bearer takes nothing (ADR 0104).
    if immunity.refuses_damage(categories) {
        events.push(ArenaEvent::Immune {
            actor: aura.caster,
            target,
            source: Source::Periodic(aura.spell),
        });
        return;
    }
    // A finisher's damage over time holds its own
    // pulse (ADR 0108).
    let per_pulse = if aura.amount > 0 {
        aura.amount
    } else {
        per_pulse
    };
    // A non-lethal pulse spares the last health
    // (ADR 0108, Brimming); links move part of it
    // (ADR 0113).
    let leaf = aura.spell.spell().leaf(usize::from(aura.effect));
    let non_lethal = leaf.non_lethal;
    // A share of its bearer's health (ADR 0231).
    let per_pulse = if leaf.health_percent > 0 {
        percent_of_health(bearer.max_health(), leaf.health_percent)
    } else {
        per_pulse
    };
    land_blow(
        pre_combat,
        tick,
        Landing {
            dealer: aura.caster,
            taker: target,
            spell: Some(aura.spell),
            extra: 0,
            categories,
            amount: per_pulse,
            settled: 0,
            source: Source::Periodic(aura.spell),
            roll: None,
            spare: non_lethal.then(|| bearer.health.saturating_sub(1)),
            modified: false,
            zero_hits: false,
        },
        events,
        hits,
    );
}
