//! The proc step and what follows from procs and modifiers in a tick (ADR
//! 0114, slice 1.13a): event triggers fired by the tick's blows, parries,
//! interrupts and controls; splashes; cooldown changes; refunds on a kill;
//! and triggers when an aura runs out.

use super::{
    Arena, ArenaEvent, Before, Combatant, Moving, Outcome, QueuedMove, Source, friendly,
    queue_effects_on, refuses_aura,
};
use crate::auras::{Aura, AuraEffect};
use crate::data::{ProcRecipient, ProcTrigger};
use crate::procs::{Entry, Mark, ProcRule};
use crate::spells::{DamageCategory, SpellEffect, SpellId};

/// One thing that happened this tick a proc may answer: `bearer` is whose
/// procs it reaches, `other` the unit on the other side of it.
#[derive(Clone, Copy, Debug)]
struct Happening {
    on: ProcTrigger,
    bearer: usize,
    other: usize,
    /// The spell behind it (a blow's, the interrupt's, the control's).
    spell: Option<SpellId>,
    /// A blow's source and dealer, for its categories.
    source: Option<Source>,
    dealer: usize,
    /// A blow's amount, absorbed or not.
    amount: u32,
    /// A blow's own damage categories as bits (its leaf's), when the tick
    /// recorded them.
    categories: Option<u16>,
    /// The world's tick (an `OnBeat` answers when its beat divides it).
    tick: u64,
}

/// The proc rule at `spell`'s leaf `leaf`.
fn rule_at(spell: SpellId, leaf: usize) -> Option<&'static ProcRule> {
    match spell.spell().leaves().get(leaf).copied() {
        Some(SpellEffect::Proc { rule, .. }) => Some(rule),
        _ => None,
    }
}

/// The damage categories of a blow of `source` dealt by `dealer`, when the
/// tick did not record the blow's own: every damage leaf of its spell.
fn blow_categories(source: Source, dealer: &Combatant) -> Vec<DamageCategory> {
    match source {
        Source::Spell(spell) | Source::Periodic(spell) => spell
            .spell()
            .leaves()
            .into_iter()
            .flat_map(|effect| match effect {
                SpellEffect::Damage { categories, .. }
                | SpellEffect::DamageOverTime { categories, .. } => categories.clone(),
                _ => Vec::new(),
            })
            .collect(),
        Source::AutoAttack => match dealer.unit {
            Some(unit) => unit.kind.unit().categories.clone(),
            None => crate::auto_attacks::SWING_CATEGORIES.to_vec(),
        },
        Source::Environment => Vec::new(),
    }
}

/// What this tick did that procs answer (ADR 0114), in event order: each
/// blow between enemies (with the shields it drained; not a share a link
/// moved), each parry and interrupt, then each control the tick's
/// applications will land (an immune or diminished target refuses it).
fn happenings(
    (events, hit_categories): (&[ArenaEvent], &[u16]),
    applications: &[(usize, Aura)],
    fighters: &[Combatant],
    before: Before,
    tick: u64,
) -> Vec<Happening> {
    let moved = crate::resources::moved_hits(events);
    // Each `Hit`'s own categories, in event order, when every hit's were
    // recorded.
    let sent = events
        .iter()
        .filter(|event| matches!(event, ArenaEvent::Hit { .. }))
        .count();
    let recorded = (sent == hit_categories.len()).then_some(hit_categories);
    let mut nth_hit = 0usize;
    let enemies = |a: usize, b: usize| friendly(before.slots, a, b) == Some(false);
    let mut out = Vec::new();
    let mut absorbed = 0u32;
    for (index, event) in events.iter().enumerate() {
        match *event {
            ArenaEvent::Absorbed { amount, .. } => absorbed = absorbed.saturating_add(amount),
            ArenaEvent::Hit {
                actor,
                target,
                damage,
                source,
                ..
            } => {
                let amount = damage.saturating_add(std::mem::take(&mut absorbed));
                let categories = recorded.map(|masks| masks[nth_hit]);
                nth_hit += 1;
                if amount == 0 || moved.contains(&index) || !enemies(actor, target) {
                    continue;
                }
                let blow = |on, bearer, other| Happening {
                    on,
                    bearer,
                    other,
                    spell: source.spell(),
                    source: Some(source),
                    dealer: actor,
                    amount,
                    categories,
                    tick,
                };
                out.push(blow(ProcTrigger::OnHitTaken, target, actor));
                out.push(blow(ProcTrigger::OnDamageDealt, actor, target));
                if let Some(unit) = before.pre_combat[actor].unit
                    && source == Source::AutoAttack
                {
                    out.push(blow(ProcTrigger::OnPetHit, unit.owner, target));
                }
            }
            ArenaEvent::Parried { actor, target, .. } => out.push(Happening {
                on: ProcTrigger::OnParry,
                bearer: target,
                other: actor,
                spell: None,
                source: None,
                dealer: actor,
                amount: 0,
                categories: None,
                tick,
            }),
            ArenaEvent::CastInterrupted {
                actor,
                by: Some(by),
                ..
            } => out.push(Happening {
                on: ProcTrigger::OnInterrupt,
                bearer: by.actor,
                other: actor,
                spell: Some(by.spell),
                source: None,
                dealer: by.actor,
                amount: 0,
                categories: None,
                tick,
            }),
            _ => {}
        }
        if !matches!(event, ArenaEvent::Absorbed { .. }) {
            absorbed = 0;
        }
    }
    // Controls as they will land: the same immunity and diminishing
    // returns, counted in the order queued.
    let rules = crate::data::CombatData::embedded().rules();
    let mut diminishing: Vec<_> = fighters.iter().map(|fighter| fighter.diminishing).collect();
    for &(target, aura) in applications {
        let Some(spec) = aura.spec() else {
            continue;
        };
        let AuraEffect::Control(control) = spec.effect else {
            continue;
        };
        if fighters[target].health == 0
            || !enemies(aura.caster, target)
            || refuses_aura(before, aura.caster, target, spec)
        {
            continue;
        }
        let kind = rules.diminishing_returns.kinds.of(control);
        if diminishing[target]
            .apply(kind, aura.remaining_ticks, rules)
            .is_some()
        {
            out.push(Happening {
                on: ProcTrigger::OnControlLanded,
                bearer: aura.caster,
                other: target,
                spell: Some(aura.spell),
                source: None,
                dealer: aura.caster,
                amount: 0,
                categories: None,
                tick,
            });
        }
    }
    // The world's beat: each living unit with an `OnBeat` passive answers
    // it every tick its beat divides (checked per rule in `answers`).
    for (unit, fighter) in before.pre_combat.iter().enumerate() {
        let beats = fighter.class_kit().procs.iter().any(|&(spell, leaf)| {
            rule_at(spell, usize::from(leaf)).is_some_and(|rule| rule.on == ProcTrigger::OnBeat)
        });
        if beats && fighter.health > 0 {
            out.push(Happening {
                on: ProcTrigger::OnBeat,
                bearer: unit,
                other: unit,
                spell: None,
                source: None,
                dealer: unit,
                amount: 0,
                categories: None,
                tick,
            });
        }
    }
    out
}

/// Whether `rule` answers `what` for a bearer as the tick began.
fn answers(rule: &ProcRule, what: &Happening, before: Before) -> bool {
    if rule.on != what.on {
        return false;
    }
    if rule.on == ProcTrigger::OnBeat
        && (rule.cooldown_ticks == 0
            || what.tick == 0
            || !what.tick.is_multiple_of(u64::from(rule.cooldown_ticks)))
    {
        return false;
    }
    let pre = before.pre_combat;
    if !rule.abilities.is_empty()
        && what
            .spell
            .is_none_or(|spell| !rule.abilities.contains(&spell))
    {
        return false;
    }
    if rule.direct && matches!(what.source, Some(Source::Periodic(_))) {
        return false;
    }
    if let Some(category) = rule.category
        && !match (what.categories, what.source) {
            (Some(mask), _) => mask & category.bit() != 0,
            (None, Some(source)) => blow_categories(source, &pre[what.dealer]).contains(&category),
            (None, None) => false,
        }
    {
        return false;
    }
    if what.on == ProcTrigger::OnPetHit {
        let Some(unit) = pre[what.dealer].unit else {
            return false;
        };
        if !rule.units.is_empty() && !rule.units.contains(&unit.kind) {
            return false;
        }
        if let Some(order) = rule.order {
            use crate::data::PetOrder;
            use crate::summons::Order;
            let matches = matches!(
                (order, unit.order),
                (PetOrder::Free, Order::Free)
                    | (PetOrder::Attack, Order::Attack { .. })
                    | (PetOrder::Guard, Order::Guard { .. })
                    | (PetOrder::Hold, Order::Hold { .. })
            );
            if !matches {
                return false;
            }
        }
    }
    let holds = |spell: SpellId| {
        pre[what.bearer]
            .auras
            .iter()
            .any(|aura| aura.spell == spell)
    };
    rule.while_aura.is_none_or(holds) && !rule.unless_aura.is_some_and(holds)
}

/// The allies this tick's damage wounds but does not fell, for the
/// `OnAllyLow` procs of every friend of theirs (ADR 0231): which share of
/// its health each fell below, `ally_low` asks by rule.
fn wounded_allies(
    fighters: &[Combatant],
    (before, tick): (Before, u64),
    incoming: &[u32],
) -> Vec<Happening> {
    let pre = before.pre_combat;
    let mut out = Vec::new();
    for (other, ally) in pre.iter().enumerate() {
        let left = fighters[other].health.saturating_sub(incoming[other]);
        if ally.unit.is_some() || left == 0 || left >= ally.health {
            continue;
        }
        out.extend(
            (0..pre.len())
                .filter(|&bearer| {
                    bearer != other && friendly(before.slots, bearer, other) == Some(true)
                })
                .map(|bearer| Happening {
                    on: ProcTrigger::OnAllyLow,
                    bearer,
                    other,
                    spell: None,
                    source: None,
                    dealer: bearer,
                    amount: 0,
                    categories: None,
                    tick,
                }),
        );
    }
    out
}

/// Whether the wounded ally of `what` stands within `rule`'s reach of the
/// bearer and fell below its share of health this tick, from it or above.
fn ally_low(
    rule: &ProcRule,
    what: &Happening,
    fighters: &[Combatant],
    pre: &[Combatant],
    incoming: &[u32],
) -> bool {
    let ally = &pre[what.other];
    let line = u64::from(ally.max_health()) * u64::from(rule.below_percent);
    let left = fighters[what.other]
        .health
        .saturating_sub(incoming[what.other]);
    u64::from(ally.health) * 100 >= line
        && u64::from(left) * 100 < line
        && pre[what.bearer]
            .position
            .distance_squared(ally.position)
            .unsigned_abs()
            <= u64::from(rule.range_mm).pow(2)
}

/// The unit a fired proc's effects reach, if any.
fn recipient(rule: &ProcRule, what: &Happening, before: Before, incoming: &[u32]) -> Option<usize> {
    match rule.to {
        ProcRecipient::Bearer => Some(what.bearer),
        ProcRecipient::Other => Some(what.other),
        // The friend (not the bearer) within range of the bearer with the
        // lowest share of health after this tick's damage, else the
        // bearer (`LowestHealthAlly`) or no one (`LowestHealthAllyNotSelf`).
        ProcRecipient::LowestHealthAlly | ProcRecipient::LowestHealthAllyNotSelf => {
            let pre = before.pre_combat;
            let at = pre[what.bearer].position;
            let reach = u64::from(rule.range_mm).pow(2);
            (0..pre.len())
                .filter(|&unit| {
                    unit != what.bearer
                        && friendly(before.slots, what.bearer, unit) == Some(true)
                        && pre[unit].health > incoming[unit]
                        && at.distance_squared(pre[unit].position).unsigned_abs() <= reach
                })
                .min_by(|&a, &b| {
                    let left = |unit: usize| u64::from(pre[unit].health - incoming[unit]);
                    let max = |unit: usize| u64::from(pre[unit].max_health().max(1));
                    (left(a) * max(b)).cmp(&(left(b) * max(a))).then(a.cmp(&b))
                })
                .or((rule.to == ProcRecipient::LowestHealthAlly).then_some(what.bearer))
        }
    }
}

/// The proc step (ADR 0114, M55), after shields drain and before health
/// falls: every happening of the tick, in order, fires the bearer's
/// passive procs, then its aura procs in aura order, each once, for a
/// bearer this tick's damage does not fell. Their effects queue like any
/// effect, landing this tick; they fire no proc themselves (nothing reads
/// this tick's events again), so a proc goes one level deep. Internal
/// cooldowns and units fired on go in the bearer's ledger.
pub(super) fn fire_procs(
    fighters: &mut [Combatant],
    (before, tick): (Before, u64),
    applications: usize,
    incoming: &[u32],
    out: &mut Outcome,
) {
    let pre = before.pre_combat;
    let any = pre.iter().any(|fighter| {
        !fighter.class_kit().procs.is_empty()
            || fighter
                .auras
                .iter()
                .any(|aura| matches!(aura.spec().map(|spec| spec.effect), Some(AuraEffect::Proc)))
    });
    if !any {
        return;
    }
    let mut seen = happenings(
        (out.events, &out.queued.hit_categories),
        &out.applications[..applications],
        fighters,
        before,
        tick,
    );
    seen.extend(wounded_allies(fighters, (before, tick), incoming));
    for what in &seen {
        let bearer = what.bearer;
        if bearer >= fighters.len()
            || what.other >= fighters.len()
            || pre[bearer].health == 0
            || fighters[bearer].health <= incoming[bearer]
        {
            continue;
        }
        // (caster, spell, leaf, the aura's time left; 0 for a passive).
        let mut sources: Vec<(usize, SpellId, usize, u32)> = pre[bearer]
            .class_kit()
            .procs
            .iter()
            .map(|&(spell, leaf)| (bearer, spell, usize::from(leaf), 0))
            .collect();
        sources.extend(
            pre[bearer]
                .auras
                .iter()
                .filter(|aura| {
                    matches!(aura.spec().map(|spec| spec.effect), Some(AuraEffect::Proc))
                })
                // Not one a purge took or a shield's end removed this tick.
                .filter(|aura| {
                    fighters[bearer].auras.iter().any(|held| {
                        held.spell == aura.spell
                            && held.effect == aura.effect
                            && held.caster == aura.caster
                    })
                })
                .map(|aura| {
                    (
                        aura.caster,
                        aura.spell,
                        usize::from(aura.effect),
                        aura.remaining_ticks,
                    )
                }),
        );
        for (caster, spell, leaf, left) in sources {
            let Some(rule) = rule_at(spell, leaf) else {
                continue;
            };
            if caster >= fighters.len() || !answers(rule, what, before) {
                continue;
            }
            if rule.on == ProcTrigger::OnAllyLow && !ally_low(rule, what, fighters, pre, incoming) {
                continue;
            }
            let ledger = &fighters[bearer].ledger;
            let same = |entry: &Entry, mark| {
                entry.mark == mark
                    && entry.spell == spell
                    && usize::from(entry.leaf) == leaf
                    && entry.caster == caster
            };
            // An `OnBeat`'s `cooldown_ticks` is its beat, kept by the clock.
            let internal = rule.cooldown_ticks > 0 && rule.on != ProcTrigger::OnBeat;
            if internal && ledger.holds(|entry| same(entry, Mark::Cooldown)) {
                continue;
            }
            if rule.once_per_unit
                && ledger.holds(|entry| {
                    same(entry, Mark::Unit) && entry.other == what.other && left <= entry.ticks
                })
            {
                continue;
            }
            // A proc with no one to reach does not fire (its cooldown
            // unspent).
            let Some(to) = recipient(rule, what, before, incoming) else {
                continue;
            };
            // A roll lost leaves its internal cooldown unspent too.
            if rule.chance_percent < 100
                && before.rolls.percent(
                    caster,
                    if what.other == caster {
                        bearer
                    } else {
                        what.other
                    },
                    spell,
                    leaf,
                    super::rolls::PROC_SALT,
                ) >= rule.chance_percent
            {
                continue;
            }
            // The marks first: a proc that cannot remember them does not
            // fire.
            let mut marks = Vec::new();
            if internal {
                marks.push((Mark::Cooldown, caster, rule.cooldown_ticks));
            }
            if rule.once_per_unit {
                marks.push((Mark::Unit, what.other, left));
            }
            let ledger = &mut fighters[bearer].ledger;
            if ledger.entries.len() + marks.len() > crate::procs::MAX_ENTRIES {
                continue;
            }
            for (mark, other, ticks) in marks {
                ledger.push(Entry {
                    mark,
                    spell,
                    leaf: leaf as u8,
                    caster,
                    other,
                    ticks,
                    amount: 0,
                });
            }
            queue_effects_on(
                caster,
                spell,
                (&rule.effects, leaf + 1),
                to,
                Source::Spell(spell),
                Before {
                    trigger: what.amount,
                    fired: true,
                    cast_target: None,
                    ..before
                },
                out,
            );
        }
    }
}

/// A splash (ADR 0114, M56): `actor`'s cast of `spell` at the enemy
/// `target` repeats its damage on up to the splash's count of other
/// enemies within its radius of the target, nearest first, at its share.
pub(super) fn queue_splash(
    actor: usize,
    spell: SpellId,
    effects: &[SpellEffect],
    target: usize,
    before: Before,
    out: &mut Outcome,
) {
    let pre = before.pre_combat;
    let Some(splash) = crate::procs::splash(&pre[actor].auras, spell) else {
        return;
    };
    if friendly(before.slots, actor, target) != Some(false) {
        return;
    }
    let at = pre[target].position;
    let reach = u64::from(splash.radius_mm).pow(2);
    let mut near: Vec<(u64, usize)> = (0..pre.len())
        .filter(|&unit| {
            unit != target
                && pre[unit].health > 0
                && friendly(before.slots, actor, unit) == Some(false)
                && !pre[unit].untargetable()
                && !super::hidden_from(before.slots, pre, actor, unit)
                && splash.bearing.is_none_or(|spell| {
                    crate::conditions::has_aura(&pre[unit].auras, spell, Some(actor))
                })
        })
        .map(|unit| (at.distance_squared(pre[unit].position).unsigned_abs(), unit))
        .filter(|&(distance, _)| distance <= reach)
        .collect();
    near.sort_unstable();
    for (_, unit) in near.into_iter().take(usize::from(splash.max_targets)) {
        queue_effects_on(
            actor,
            spell,
            (effects, 0),
            unit,
            Source::Spell(spell),
            Before {
                percent: splash.percent,
                ..before
            },
            out,
        );
    }
}

impl Arena {
    /// Cooldown changes the tick queued (ADR 0114, M58), after its auras
    /// land, for the living; then a modifier that landed this tick with a
    /// cooldown of its own shortens what is left of its abilities'.
    pub(super) fn land_cooldowns(
        &mut self,
        queued: &[(usize, SpellId, usize)],
        applications: &[(usize, Aura)],
    ) {
        for &(unit, spell, leaf) in queued {
            let fighter = &mut self.fighters[unit];
            if fighter.health == 0 {
                continue;
            }
            let Some(SpellEffect::ReduceCooldown {
                spells,
                by_ticks,
                reset,
            }) = spell.spell().leaves().get(leaf).copied()
            else {
                continue;
            };
            for &of in spells {
                let slot = &mut fighter.cooldowns[of.index()];
                *slot = if *reset {
                    0
                } else {
                    slot.saturating_sub(*by_ticks)
                };
            }
        }
        for &(unit, aura) in applications {
            let Some(SpellEffect::ModifyAbilities { modify, .. }) = aura
                .spell
                .spell()
                .leaves()
                .get(usize::from(aura.effect))
                .copied()
            else {
                continue;
            };
            let Some(ticks) = modify.cooldown_ticks else {
                continue;
            };
            let fighter = &mut self.fighters[unit];
            if !fighter.auras.iter().any(|held| {
                held.spell == aura.spell && held.effect == aura.effect && held.caster == aura.caster
            }) {
                continue;
            }
            for &spell in fighter.kit() {
                if modify.covers(spell) && spell.spell().charges == 0 {
                    let slot = &mut fighter.cooldowns[spell.index()];
                    *slot = (*slot).min(ticks);
                }
            }
        }
    }

    /// Kill refunds (ADR 0114, M58): each unit that died this tick gives
    /// back to every living caster the cost it holds a refund of for it.
    pub(super) fn pay_refunds(&mut self, died: &[usize]) {
        if died.is_empty() {
            return;
        }
        for fighter in &mut self.fighters {
            if fighter.health == 0 {
                continue;
            }
            let mut back: Vec<(usize, u32)> = Vec::new();
            fighter.ledger.entries.retain(|entry| {
                let paid = entry.mark == Mark::Refund && died.contains(&entry.other);
                if paid {
                    back.push((usize::from(entry.leaf), entry.amount));
                }
                !paid
            });
            let kit = fighter.class_kit();
            for (slot, amount) in back {
                if let (Some(held), Some(value)) = (
                    kit.resources.get(slot),
                    fighter.resources.as_mut_slice().get_mut(slot),
                ) {
                    crate::effects::gain_resource(value, held.max, amount);
                }
            }
        }
    }

    /// Fires the `OnExpire` procs of auras that ran out this tick (ADR
    /// 0114: expiry only; a dispel, a break or a cancel fires nothing), on
    /// a living bearer, at once: heals, resource gains, helpful auras on
    /// the bearer, and a teleport beside the bearer's companion when it
    /// stands within the proc's `range_mm`.
    pub(super) fn fire_expiries(
        &mut self,
        expired: &[(usize, Aura)],
        pre_combat: &[Combatant],
        events: &mut Vec<ArenaEvent>,
    ) {
        for &(bearer, aura) in expired {
            let leaf = usize::from(aura.effect);
            let Some(rule) = rule_at(aura.spell, leaf) else {
                continue;
            };
            if rule.on != ProcTrigger::OnExpire || self.fighters[bearer].health == 0 {
                continue;
            }
            let source = Source::Spell(aura.spell);
            for (index, effect) in rule.effects.iter().enumerate() {
                match effect {
                    SpellEffect::Heal { amount, .. } => {
                        let amount = super::healing(pre_combat, aura.caster, bearer, *amount);
                        self.apply_heal((aura.caster, bearer), amount, source, false, events);
                    }
                    SpellEffect::GainResource { resource, amount } => {
                        let fighter = &mut self.fighters[bearer];
                        let kit = fighter.class_kit();
                        if let Some(slot) = kit.slot(*resource)
                            && let Some(value) = fighter.resources.as_mut_slice().get_mut(slot)
                        {
                            crate::effects::gain_resource(value, kit.resources[slot].max, *amount);
                        }
                    }
                    SpellEffect::Teleport {
                        to: crate::forced::TeleportTo::Companion,
                        offset_mm,
                        ..
                    } => {
                        // Beside the living companion within the proc's
                        // `range_mm`, else the bearer stays where it is.
                        let at = self.fighters[bearer].position;
                        let reach = u64::from(rule.range_mm).pow(2);
                        let Some(companion) = (0..self.fighters.len()).find(|&unit| {
                            let fighter = &self.fighters[unit];
                            fighter.health > 0
                                && fighter.unit.is_some_and(|state| {
                                    state.owner == bearer && state.kind.unit().is_companion()
                                })
                                && at.distance_squared(fighter.position).unsigned_abs() <= reach
                        }) else {
                            continue;
                        };
                        let Some(to) = super::beside_unit(
                            &self.layout,
                            &self.fighters[companion],
                            self.fighters[bearer].position,
                            crate::forced::TeleportTo::BesideTarget,
                            *offset_mm,
                        ) else {
                            continue;
                        };
                        self.apply_move(
                            QueuedMove {
                                actor: bearer,
                                spell: aura.spell,
                                unit: bearer,
                                what: Moving::Teleport {
                                    to,
                                    face: None,
                                    used: None,
                                },
                            },
                            pre_combat,
                            events,
                        );
                    }
                    other => {
                        let Some(duration) = other.aura_duration() else {
                            continue;
                        };
                        let landed = Aura {
                            spell: aura.spell,
                            effect: (leaf + 1 + index) as u8,
                            caster: aura.caster,
                            remaining_ticks: duration,
                            amount: 0,
                        };
                        if landed.spec().is_some() && !landed.is_shield() {
                            let how = self.fighters[bearer].auras.apply(landed);
                            super::push_landed(events, bearer, landed, how);
                        }
                    }
                }
            }
        }
    }
}
