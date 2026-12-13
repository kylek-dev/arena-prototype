//! Spreading strains (ADR 0116, slice 1.13c, M60: Catching Fever): the
//! debuffs of an ability with a `spread` rule copy themselves from enemy
//! to enemy. The step runs once a tick in phase 4c, after the tick's auras,
//! cleanses and consumes have landed and before moves, by the state then.
//!
//! - **The pulse** is the match clock: on every tick that is a multiple of
//!   the strain's `every_ticks` (its caster's modifiers may shorten it,
//!   `procs::spread`), so it keeps no state of its own.
//! - **Strains** are `(caster, ability)` pairs: the caster's debuffs of
//!   that ability on its living enemies. A unit bearing any of them is a
//!   host; strains act by caster, then by ability index.
//! - **Carriers** are the hosts as the pulse begins, by actor index; a
//!   host that a jump reached this pulse does not pass it on until the
//!   next one. Each carrier passes the strain once: to the nearest living
//!   enemy of the caster within the reach of it and in its sight that is
//!   no host, not untargetable, not hidden from the caster's team (and
//!   not refusing every aura of the strain); ties to the lower actor.
//! - **The cap**: no jump while `max_hosts` enemies bear the strain (no
//!   modifier raises it). A direct cast at a new enemy while the cap is
//!   full moves the strain: it comes off the caster's last direct target
//!   (remembered in the caster's ledger), or, when that unit no longer
//!   bears it, off the host whose strain has the least time left (ties to
//!   the lower actor), `AuraRemoved` reason `Replaced`. A recast on a
//!   host is a plain refresh.
//! - **The copy** is each of the carrier's auras of the strain with its
//!   time left (the carrier keeps its own), at most the rule's
//!   `copy_max_ticks` and the aura's own `spread_max_ticks`, and its pulse
//!   amount. An aura the new host's immunity refuses is left off.
//! - **The caster's own incapacitate** (ADR 0118, M63: Catching Fever and
//!   Slumber Phial): a candidate under a control of the caster that any
//!   damage breaks does not catch a strain, so the jump never breaks it.
//! - **Hidden units**: a carrier, or a candidate, that no living fighter
//!   of the caster's team sees (ADR 0112) neither passes nor catches a
//!   strain, so a jump never tells where a hidden unit stands.
//!
//! Each jump sends `Spread` and then the copies' `AuraApplied`; resource
//! rules on `OnStrainJump` read the `Spread` events (ADR 0108).

use super::{Arena, ArenaEvent, AuraRemoval, Combatant, friendly, push_landed};
use crate::auras::Aura;
use crate::procs::{Entry, Mark};
use crate::spells::{Polarity, SpellEffect, SpellId, Spread};

/// Whether `aura` is a debuff of `caster`'s `spell`: part of a strain.
fn of_strain(aura: &Aura, caster: usize, spell: SpellId) -> bool {
    aura.caster == caster
        && aura.spell == spell
        && aura
            .spec()
            .is_some_and(|spec| spec.polarity == Polarity::Debuff)
}

/// The most time a copy of `aura` may keep: its leaf's own
/// `spread_max_ticks` (a healing reduction's, ADR 0103), if any.
fn own_cap(aura: &Aura) -> Option<u32> {
    match aura.spell.spell().leaves().get(usize::from(aura.effect)) {
        Some(SpellEffect::HealingTaken {
            spread_max_ticks, ..
        }) => *spread_max_ticks,
        _ => None,
    }
}

impl Arena {
    /// This tick's direct casts of strains (ADR 0116), before their auras
    /// land: at the host cap, a cast at a new enemy takes the strain off
    /// its caster's last direct target (or, when that unit no longer bears
    /// it, off the host with the least time left, ties to the lower
    /// actor); every direct cast that lands becomes its caster's last
    /// direct target. `refused` marks, for each application, an aura the
    /// target's immunity refuses; a cast none of whose auras land changes
    /// nothing.
    pub(super) fn cap_direct_casts(
        &mut self,
        applications: &[(usize, Aura)],
        refused: &[bool],
        events: &mut Vec<ArenaEvent>,
    ) {
        let mut seen: Vec<(usize, SpellId, usize)> = Vec::new();
        for &(target, aura) in applications {
            let (caster, spell) = (aura.caster, aura.spell);
            let Some(rule) = spell.spell().spread else {
                continue;
            };
            if seen.contains(&(caster, spell, target))
                || caster >= self.fighters.len()
                || self.fighters[target].health == 0
                || friendly(&self.slots, caster, target) != Some(false)
            {
                continue;
            }
            let landing = applications
                .iter()
                .zip(refused)
                .filter(|&(&(unit, other), &refused)| {
                    unit == target && other.caster == caster && other.spell == spell && !refused
                })
                .map(|(&(_, other), _)| other.remaining_ticks)
                .max();
            let Some(ticks) = landing else {
                continue;
            };
            seen.push((caster, spell, target));
            let holds = |fighter: &Combatant| {
                fighter
                    .auras
                    .iter()
                    .any(|held| of_strain(held, caster, spell))
            };
            if !holds(&self.fighters[target]) {
                let hosts: Vec<usize> = (0..self.fighters.len())
                    .filter(|&unit| {
                        unit != target
                            && self.fighters[unit].health > 0
                            && friendly(&self.slots, caster, unit) == Some(false)
                            && (holds(&self.fighters[unit])
                                || seen.contains(&(caster, spell, unit)))
                    })
                    .collect();
                if hosts.len() >= rule.max_hosts as usize {
                    let bearing: Vec<usize> = hosts
                        .iter()
                        .copied()
                        .filter(|&unit| holds(&self.fighters[unit]))
                        .collect();
                    let last = self.fighters[caster]
                        .ledger
                        .entries
                        .iter()
                        .find(|entry| entry.mark == Mark::LastDirect && entry.spell == spell)
                        .map(|entry| entry.other)
                        .filter(|unit| bearing.contains(unit));
                    let left = |unit: usize| {
                        self.fighters[unit]
                            .auras
                            .iter()
                            .filter(|held| of_strain(held, caster, spell))
                            .map(|held| held.remaining_ticks)
                            .max()
                            .unwrap_or(0)
                    };
                    let victim = last.or_else(|| {
                        bearing
                            .iter()
                            .copied()
                            .min_by_key(|&unit| (left(unit), unit))
                    });
                    if let Some(victim) = victim {
                        let mut taken = Vec::new();
                        self.fighters[victim].auras.remove_where(|held| {
                            let take = of_strain(held, caster, spell);
                            if take {
                                taken.push(*held);
                            }
                            take
                        });
                        for held in taken {
                            events.push(ArenaEvent::AuraRemoved {
                                actor: caster,
                                target: victim,
                                spell,
                                effect: held.effect,
                                reason: AuraRemoval::Replaced,
                            });
                        }
                    }
                }
            }
            // Remembered while the aura could last; a full ledger forgets
            // it, and the least time left decides instead.
            let ledger = &mut self.fighters[caster].ledger;
            ledger
                .entries
                .retain(|entry| !(entry.mark == Mark::LastDirect && entry.spell == spell));
            ledger.push(Entry {
                mark: Mark::LastDirect,
                spell,
                leaf: 0,
                caster: target,
                other: target,
                ticks: ticks
                    .saturating_add(1)
                    .min(crate::data::ticks(crate::data::MAX_TIME_MS)),
                amount: 0,
            });
        }
    }

    /// Every strain whose pulse falls on this tick jumps (see the module
    /// notes).
    pub(super) fn spread_strains(&mut self, events: &mut Vec<ArenaEvent>) {
        let mut strains: Vec<(usize, SpellId)> = Vec::new();
        for fighter in &self.fighters {
            for aura in fighter.auras.iter() {
                if aura.spell.spell().spread.is_some()
                    && !strains.contains(&(aura.caster, aura.spell))
                {
                    strains.push((aura.caster, aura.spell));
                }
            }
        }
        strains.sort_unstable_by_key(|&(caster, spell)| (caster, spell.index()));
        for (caster, spell) in strains {
            // A fallen caster's strains stay where they are.
            let Some(fighter) = self.fighters.get(caster).filter(|f| f.health > 0) else {
                continue;
            };
            let Some(rule) = crate::procs::spread(&fighter.auras, spell) else {
                continue;
            };
            if rule.every_ticks > 0 && self.tick.is_multiple_of(u64::from(rule.every_ticks)) {
                self.spread_strain(caster, spell, rule, events);
            }
        }
    }

    /// One pulse of `caster`'s strain of `spell` by `rule`.
    fn spread_strain(
        &mut self,
        caster: usize,
        spell: SpellId,
        rule: Spread,
        events: &mut Vec<ArenaEvent>,
    ) {
        let count = self.fighters.len();
        let enemy = |unit: usize| friendly(&self.slots, caster, unit) == Some(false);
        let mut hosts: Vec<bool> = (0..count)
            .map(|unit| {
                let fighter = &self.fighters[unit];
                fighter.health > 0
                    && enemy(unit)
                    && fighter
                        .auras
                        .iter()
                        .any(|aura| of_strain(aura, caster, spell))
            })
            .collect();
        let mut held = hosts.iter().filter(|&&host| host).count() as u32;
        let carriers: Vec<usize> = (0..count)
            .filter(|&unit| hosts[unit] && !self.hidden_from_team(caster, unit))
            .collect();
        let reach = u64::from(rule.radius_mm).pow(2);
        for carrier in carriers {
            if held >= rule.max_hosts {
                break;
            }
            let from = self.fighters[carrier].position;
            // The copies, with the time each may keep.
            let copies: Vec<Aura> = self.fighters[carrier]
                .auras
                .iter()
                .filter(|aura| of_strain(aura, caster, spell))
                .map(|aura| {
                    let mut ticks = aura.remaining_ticks;
                    for cap in rule.copy_max_ticks.into_iter().chain(own_cap(aura)) {
                        ticks = ticks.min(cap);
                    }
                    Aura {
                        remaining_ticks: ticks,
                        ..*aura
                    }
                })
                .filter(|aura| aura.remaining_ticks > 0)
                .collect();
            if copies.is_empty() {
                continue;
            }
            let picked = (0..count)
                .filter(|&unit| {
                    let fighter = &self.fighters[unit];
                    unit != carrier
                        && !hosts[unit]
                        && fighter.health > 0
                        && enemy(unit)
                        && !fighter.untargetable()
                        && !fighter.untargetable_by_all()
                        && from.distance_squared(fighter.position).unsigned_abs() <= reach
                        && (from == fighter.position
                            || self.layout.line_of_sight(from, fighter.position))
                        && !self.hidden_from_team(caster, unit)
                        && !slumbers_under(fighter, caster)
                        && copies.iter().any(|aura| !refuses(fighter, aura))
                })
                .min_by_key(|&unit| {
                    (
                        from.distance_squared(self.fighters[unit].position)
                            .unsigned_abs(),
                        unit,
                    )
                });
            let Some(to) = picked else {
                continue;
            };
            events.push(ArenaEvent::Spread {
                actor: caster,
                from: carrier,
                to,
                spell,
            });
            for copy in copies {
                if refuses(&self.fighters[to], &copy) {
                    continue;
                }
                let landed = self.fighters[to].auras.apply(copy);
                push_landed(events, to, copy, landed);
            }
            hosts[to] = true;
            held += 1;
        }
    }

    /// Whether no living fighter of `caster`'s team sees `unit` (ADR 0112):
    /// it is stealthed, and beyond the detection radius of each of them.
    fn hidden_from_team(&self, caster: usize, unit: usize) -> bool {
        let target = &self.fighters[unit];
        crate::stealth::is_stealthed(&target.auras)
            && !self.fighters.iter().enumerate().any(|(viewer, fighter)| {
                fighter.health > 0
                    && friendly(&self.slots, caster, viewer) == Some(true)
                    && !crate::stealth::hidden_from(fighter, target)
            })
    }
}

/// Whether `fighter`'s immunity refuses the strain's `aura` (ADR 0104):
/// the copy is an enemy's debuff.
fn refuses(fighter: &Combatant, aura: &Aura) -> bool {
    aura.spec()
        .is_some_and(|spec| fighter.auras.immunity().refuses(spec))
}

/// Whether `caster` holds `unit` under a control any damage breaks (ADR
/// 0118: an incapacitate by default), which a strain passes by.
fn slumbers_under(unit: &Combatant, caster: usize) -> bool {
    unit.auras.iter().any(|aura| {
        aura.caster == caster
            && aura
                .spec()
                .and_then(|spec| spec.hold)
                .is_some_and(|rules| rules.breaks == crate::spells::Breaks::AnyDamage)
    })
}
