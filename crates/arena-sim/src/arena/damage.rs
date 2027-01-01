//! Blows, healing and shields (ADR 0103): modifiers, criticals, defense,
//! immunity and parry, and health landing on a unit.

use super::*;

/// Most absorb a unit with `max_health` holds from all its shields
/// together (ADR 0103): `shields.max_absorb_percent` of it.
pub fn shield_cap(max_health: u32) -> u32 {
    let percent = crate::data::CombatData::embedded()
        .rules()
        .shields
        .max_absorb_percent;
    (u64::from(max_health) * u64::from(percent) / 100).min(u64::from(u32::MAX)) as u32
}

impl Arena {
    /// Lands `heal` (ADR 0103) and what links make of it (ADR 0113):
    /// healing past full on its target flows to the other end of the
    /// target's bond, and with `echoes` the healer's echoing link that the
    /// target bears copies it to the link's other units in reach, each
    /// after its receiver's own healing-taken modifiers (each receiver's
    /// apply once: an echo is of the amount after the healer's modifiers
    /// only). A heal of a spell
    /// with a health cost never reaches its own caster this way
    /// (Lifeprice). Links are read from the state before this tick's
    /// damage.
    pub(super) fn land_heal(
        &mut self,
        pre_combat: &[Combatant],
        heal: QueuedHeal,
        events: &mut Vec<ArenaEvent>,
    ) {
        use crate::links::Transfer;
        let QueuedHeal {
            actor,
            target,
            amount: base,
            done,
            source,
            echoes,
            critical,
        } = heal;
        let taken = |unit: usize| pre_combat[unit].auras.healing_taken_percent();
        // Paid in health as its caster cast it: not one a modifier paid
        // in a resource (ADR 0114, Blood Tithe).
        // One that `heals_caster` is exempt (Crimson Font, 2026-12-21).
        let paid_in_health = source.spell().is_some_and(|spell| {
            let def = pre_combat[actor].spell(spell);
            def.health_cost > 0 && !def.heals_caster
        });
        // Lifeprice (ADR 0113 amended): such a heal never lands on its
        // caster, directly (Communion of Blood's own heal) as through a
        // link below.
        if paid_in_health && target == actor {
            return;
        }
        let amount = crate::auras::modified_amount(base, done, taken(target));
        let alive = self.fighters[target].health > 0;
        let restored = self.apply_heal((actor, target), amount, source, critical, events);
        if !alive {
            return;
        }
        let reaches = |unit: usize| !(paid_in_health && unit == actor);
        // (receiver, part sent, part landing, link, kind)
        let mut moved: Vec<(usize, u32, u32, SpellId, Transfer)> = Vec::new();
        let over = amount.saturating_sub(restored);
        if over > 0
            && let Some((partner, link)) = crate::links::overheal_partner(pre_combat, target)
            && reaches(partner)
        {
            let lands = crate::auras::modified_amount(over, 0, taken(partner));
            moved.push((partner, over, lands, link, Transfer::Overhealed));
        }
        if echoes
            && let Some((percent, link, members)) =
                crate::links::echo_group(pre_combat, actor, target)
        {
            // Of the heal after the healer's modifiers, not the target's.
            let echo = crate::links::percent_of(base, percent);
            for member in members.into_iter().filter(|&member| reaches(member)) {
                let sent = crate::auras::modified_amount(echo, done, 0);
                let lands = crate::auras::modified_amount(echo, done, taken(member));
                moved.push((member, sent, lands, link, Transfer::Echoed));
            }
        }
        for (to, sent, lands, link, kind) in moved {
            if sent == 0 || self.fighters[to].health == 0 {
                continue;
            }
            events.push(ArenaEvent::Transferred {
                actor,
                from: target,
                to,
                amount: sent,
                kind,
                link: Some(link),
            });
            self.apply_heal((actor, to), lands, source, critical, events);
        }
    }

    /// Restores up to `amount` of `target`'s health, sending `Healed` for
    /// what it restored; returns that.
    pub(super) fn apply_heal(
        &mut self,
        (actor, target): (usize, usize),
        amount: u32,
        source: Source,
        critical: bool,
        events: &mut Vec<ArenaEvent>,
    ) -> u32 {
        let max = self.fighters[target].max_health();
        let restored = effects::apply_heal(&mut self.fighters[target].health, max, amount);
        if restored > 0 {
            events.push(ArenaEvent::Healed {
                actor,
                target,
                amount: restored,
                source,
                critical,
            });
        }
        restored
    }

    /// `actor`'s `spell` swaps health with `target` (ADR 0113, M53): their
    /// values or their shares of maximum health as `mode` says, each
    /// clamped to its own maximum and never below 1; shields stay. Nothing
    /// when either is down. What each loses joins `lost` (health lost for
    /// the gain rules, `(unit, spell, amount)`).
    pub(super) fn swap_health(
        &mut self,
        (actor, target, spell): (usize, usize, SpellId),
        mode: crate::data::SwapMode,
        lost: &mut Vec<crate::resources::Paid>,
        events: &mut Vec<ArenaEvent>,
    ) {
        let (a, b) = (&self.fighters[actor], &self.fighters[target]);
        if a.health == 0 || b.health == 0 {
            return;
        }
        let (a_max, b_max) = (a.max_health(), b.max_health());
        let (a_new, b_new) = match mode {
            crate::data::SwapMode::Values => (b.health, a.health),
            crate::data::SwapMode::Percent => {
                let share = |health: u32, from: u32, to: u32| {
                    (u64::from(health) * u64::from(to) / u64::from(from.max(1))) as u32
                };
                (share(b.health, b_max, a_max), share(a.health, a_max, b_max))
            }
        };
        let (a_new, b_new) = (a_new.clamp(1, a_max), b_new.clamp(1, b_max));
        let (a_old, b_old) = (a.health, b.health);
        self.fighters[actor].health = a_new;
        self.fighters[target].health = b_new;
        for (unit, old, new, other) in
            [(actor, a_old, a_new, target), (target, b_old, b_new, actor)]
        {
            if new < old {
                lost.push((unit, spell, old - new));
            }
            if new > old {
                events.push(ArenaEvent::Transferred {
                    actor,
                    from: other,
                    to: unit,
                    amount: new - old,
                    kind: crate::links::Transfer::Swapped,
                    link: Some(spell),
                });
            }
        }
    }

    /// Modifiers spent by a cast (`consume`, the user's request of
    /// 2026-12-21): each cast completed this tick takes off its caster
    /// every such modifier of it the caster bore as the tick began (that
    /// cast was changed by it; one a proc gave this tick stays for the
    /// next), as `Consumed`.
    pub(super) fn spend_modifiers(
        &mut self,
        pre_combat: &[Combatant],
        completed: &[(usize, SpellId, u32)],
        events: &mut Vec<ArenaEvent>,
    ) {
        for &(actor, spell, took) in completed {
            let Some(before) = pre_combat.get(actor) else {
                continue;
            };
            let held = |aura: &crate::auras::Aura| {
                // Held as the tick began and not refreshed since: a fresh
                // copy (an `OnBeat` landing this tick) waits for the next
                // cast.
                crate::procs::spent_by(aura, spell)
                    && before.auras.iter().any(|old| {
                        old.spell == aura.spell
                            && old.effect == aura.effect
                            && old.caster == aura.caster
                            && aura.remaining_ticks <= old.remaining_ticks
                    })
                    // Held before the cast began (not one landing mid-cast).
                    && crate::procs::held_through(aura, took)
            };
            let spent: Vec<_> = self.fighters[actor]
                .auras
                .iter()
                .filter(|aura| held(aura))
                .copied()
                .collect();
            if spent.is_empty() {
                continue;
            }
            self.fighters[actor].auras.remove_where(|aura| held(aura));
            events.extend(spent.into_iter().map(|aura| ArenaEvent::AuraRemoved {
                actor: aura.caster,
                target: actor,
                spell: aura.spell,
                effect: aura.effect,
                reason: AuraRemoval::Consumed,
            }));
        }
    }
}

/// What a blow from `dealer` to `taker` does before modifiers (ADR 0104),
/// by the state before this tick's damage: nothing to a taker immune to
/// its `categories`, nothing to an enemy whose parry stance faces a
/// `weapon` blow (a weapon ability or a swing), else it lands.
pub(super) fn blow_outcome(
    before: Before,
    (dealer, taker): (usize, usize),
    categories: &[crate::spells::DamageCategory],
    weapon: bool,
) -> Blocked {
    let bearer = &before.pre_combat[taker];
    if bearer.auras.immunity().refuses_damage(categories) {
        return Blocked::Immune;
    }
    if weapon
        && friendly(before.slots, dealer, taker) == Some(false)
        && let Some(half_angle) = bearer.auras.parry_half_angle()
        && crate::area::in_arc(
            bearer.position,
            bearer.facing,
            before.pre_combat[dealer].position,
            half_angle,
        )
    {
        return Blocked::Parried;
    }
    Blocked::Lands
}

/// What became of a blow ([`blow_outcome`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Blocked {
    Lands,
    Immune,
    Parried,
}

impl Blocked {
    /// The event for a blow that did not land, if it did not.
    pub(super) fn event(self, actor: usize, target: usize, source: Source) -> Option<ArenaEvent> {
        match self {
            Self::Lands => None,
            Self::Immune => Some(ArenaEvent::Immune {
                actor,
                target,
                source,
            }),
            Self::Parried => Some(ArenaEvent::Parried {
                actor,
                target,
                source,
            }),
        }
    }
}

/// The damage-done percent of a blow from `dealer` to `taker` (of
/// `spell`, if a spell's, and `categories`): the dealer's damage-done
/// auras that count it, its passives (a spell's blow: with its
/// `TargetAurasDamage` ones, Virulent Load, read against the taker's
/// auras) and `extra` (an ambush's, ADR 0112), against the state before
/// this tick's damage (ADR 0103). A unit's damage to itself is never
/// changed so (Brimming's burn in Seamrend; ADR 0103 amended, proposed).
fn done_percent(
    pre_combat: &[Combatant],
    (dealer, taker): (usize, usize),
    (spell, extra): (Option<SpellId>, i32),
    categories: &[crate::spells::DamageCategory],
) -> i32 {
    if dealer == taker {
        return 0;
    }
    let blow = crate::auras::Blow {
        categories,
        dealer,
        taker,
        spell,
    };
    let from = &pre_combat[dealer];
    let passives = spell
        .map_or(0, |spell| {
            let kit = from.class_kit();
            let on_auras = kit
                .aura_damage
                .iter()
                .map(|bonus| bonus.percent_for(categories, dealer, &pre_combat[taker].auras))
                .fold(0, i32::saturating_add);
            kit.passives
                .damage_bonus_percent(spell, categories)
                .saturating_add(on_auras)
        })
        .saturating_add(extra)
        .saturating_add(power_percents(from, dealer).0)
        .saturating_add(crate::levels::damage_done_percent(&from.auras));
    from.auras.damage_done_percent_for(blow, passives)
}

/// What `from` (the fighter `dealer`) does to a wall (ADR 0232) with a blow
/// of `amount` (of `spell` and its cast's ticks, if a spell's, and
/// `categories`): its own damage
/// bonuses count as on a unit with nothing on it. Never a critical hit.
pub(super) fn blow_on_wall(
    from: &Combatant,
    dealer: usize,
    spell: Option<(SpellId, u32)>,
    categories: &[crate::spells::DamageCategory],
    amount: u32,
) -> u32 {
    let (modified, passives) = spell.map_or((0, 0), |(spell, cast_ticks)| {
        (
            crate::procs::amount_percent(&from.auras, spell, cast_ticks),
            from.class_kit()
                .passives
                .damage_bonus_percent(spell, categories),
        )
    });
    let blow = crate::auras::Blow {
        categories,
        dealer,
        // No unit: a bonus against a named one does not count.
        taker: usize::MAX,
        spell: spell.map(|(spell, _)| spell),
    };
    let passives = passives
        .saturating_add(power_percents(from, dealer).0)
        .saturating_add(crate::levels::damage_done_percent(&from.auras));
    let done = from.auras.damage_done_percent_for(blow, passives);
    let rules = crate::data::CombatData::embedded().rules();
    crate::formulas::ruinous_damage(
        modified_damage(crate::procs::scaled(amount, modified), done, 0),
        from.stats.ruin_permille(rules),
    )
}

/// The damage-taken percent of `unit` against a blow from `dealer` (of
/// `spell` and `categories`): its damage-taken auras that count it, plus a
/// summon's own (ADR 0110; a companion's against an area's blows, ADR
/// 0111), against the state before this tick's damage (ADR 0103).
fn taken_percent(
    pre_combat: &[Combatant],
    (dealer, unit): (usize, usize),
    spell: Option<SpellId>,
    categories: &[crate::spells::DamageCategory],
) -> i32 {
    let blow = crate::auras::Blow {
        categories,
        dealer,
        taker: unit,
        spell,
    };
    let taker = &pre_combat[unit];
    let from_area = spell.is_some_and(|spell| spell.spell().area.is_some());
    let own = taker.unit.map_or(0, |unit| {
        let def = unit.kind.unit();
        match def.companion {
            Some(companion) if from_area => companion.area_taken_percent,
            _ => def.damage_taken_percent,
        }
    });
    let own = if dealer == unit {
        own
    } else {
        own.saturating_add(power_percents(taker, unit).1)
    };
    taker.auras.damage_taken_percent_for_plus(blow, own)
}

/// What `unit`'s `ResourcePower` passives change of its damage done and
/// taken by the resources it holds (ADR 0231).
fn power_percents(fighter: &Combatant, unit: usize) -> (i32, i32) {
    if fighter.unit.is_some() {
        return (0, 0);
    }
    fighter
        .class_kit()
        .powers
        .iter()
        .map(|power| power.percents(unit, fighter.resources.as_slice(), &fighter.auras))
        .fold((0, 0), |(done, taken), (more, less)| {
            (done.saturating_add(more), taken.saturating_add(less))
        })
}

/// What a direct blow's critical strike and resilience roll from (ADR
/// 0098, ADR 0168).
#[derive(Clone, Copy, Debug)]
pub(super) enum Roll {
    /// A spell's direct blow, by its effect's index.
    Spell(Rolls, SpellId, usize),
    /// A weapon swing: a critical strike only.
    Swing(Rolls),
}

/// `damage` to `unit` after its build's defense (ADR 0168): the last cut
/// before shields. What a unit does to itself is not lessened.
fn defended(pre_combat: &[Combatant], dealer: usize, unit: usize, damage: u32) -> u32 {
    if dealer == unit {
        return damage;
    }
    let rules = crate::data::CombatData::embedded().rules();
    crate::formulas::defended_damage(damage, pre_combat[unit].stats.defense_permille(rules))
}

/// One blow for [`land_blow`] to send (ADR 0103, ADR 0113).
pub(super) struct Landing<'a> {
    pub(super) dealer: usize,
    pub(super) taker: usize,
    /// The spell whose blow it is (its dealer's passives join) and an
    /// extra damage-done percent (an ambush's).
    pub(super) spell: Option<SpellId>,
    pub(super) extra: i32,
    pub(super) categories: &'a [crate::spells::DamageCategory],
    /// Before modifiers; with `modified`, after them.
    pub(super) amount: u32,
    /// Damage dealt along with `amount` that already holds every modifier
    /// (a delayed curse's share of damage dealt before, ADR 0231): no
    /// damage-done, damage-taken, Ruin or defense changes it again, a
    /// link's receiver's neither. Immunities and shields meet it as ever.
    pub(super) settled: u32,
    pub(super) source: Source,
    /// A direct blow's crit and resilience; none for a pulse or a copy.
    pub(super) roll: Option<Roll>,
    /// The most it takes from the struck unit (a non-lethal pulse).
    pub(super) spare: Option<u32>,
    /// `amount` already holds its modifiers (a mirror's copy).
    pub(super) modified: bool,
    /// A `Hit` of 0 on the struck unit is still sent (a spell's blow or a
    /// swing; a pulse of nothing is not).
    pub(super) zero_hits: bool,
}

/// Sends one blow's events (ADR 0113): the struck unit's `Hit` and, where
/// its links and guards move part of it, a `Transferred` and the
/// receiver's own `Hit` (or `Immune`) for each part, all credited to the
/// dealer. In order: redirects taken before reductions come off the
/// amount before modifiers (the receiver's own modifiers then apply to
/// its part); then the struck unit's modifiers, the dealer's Ruin (ADR
/// 0165), crits and resilience;
/// then redirects taken after reductions and an even share with its
/// linked group come off what is left (each receiver's own damage-taken
/// modifiers apply again). Each unit's own defense (ADR 0168) then lessens
/// what lands on it alone, never a part on its way to another. Moved parts
/// never move again (one hop); 4c drains each unit's shields. Returns what
/// the blow deals in all after reductions (before shields), and what it
/// would have dealt the struck unit without links and before its defense
/// (a mirror copies that, and the defense lessens the copy as it lands).
pub(super) fn land_blow(
    pre_combat: &[Combatant],
    tick: u64,
    blow: Landing,
    events: &mut Vec<ArenaEvent>,
    hits: &mut Vec<u16>,
) -> (u32, u32) {
    // The blow's own categories, one set per `Hit` it sends, for the proc
    // step's category filters (ADR 0114: a spell's hit is its leaf's).
    let mask = blow
        .categories
        .iter()
        .fold(0u16, |mask, category| mask | category.bit());
    let start = events.len();
    let landed = send_blow(pre_combat, tick, blow, events);
    let sent = events[start..]
        .iter()
        .filter(|event| matches!(event, ArenaEvent::Hit { .. }))
        .count();
    hits.extend(std::iter::repeat_n(mask, sent));
    landed
}

/// [`land_blow`]'s events.
fn send_blow(
    pre_combat: &[Combatant],
    tick: u64,
    blow: Landing,
    events: &mut Vec<ArenaEvent>,
) -> (u32, u32) {
    use crate::data::RedirectStage;
    use crate::links::{Transfer, percent_of, split};
    let rules = crate::data::CombatData::embedded().rules();
    let (dealer, taker, categories) = (blow.dealer, blow.taker, blow.categories);
    let roll = |damage: u32| {
        // A build changes nothing a unit does to itself (ADR 0168).
        let (build, ruin) = if dealer == taker {
            (0, 0)
        } else {
            let stats = pre_combat[dealer].stats;
            (stats.crit_permille(rules), stats.ruin_permille(rules))
        };
        // Its dealer's Ruin (ADR 0165), once: a copy already holds it.
        let damage = if blow.modified {
            damage
        } else {
            crate::formulas::ruinous_damage(damage, ruin)
        };
        match blow.roll {
            Some(Roll::Spell(rolls, spell, effect)) => {
                rolls.damage(rules, damage, (dealer, taker), spell, effect, build)
            }
            Some(Roll::Swing(rolls)) => rolls.swing_damage(rules, damage, dealer, taker, build),
            None => (damage, false),
        }
    };
    let (done, taken) = if blow.modified {
        (0, 0)
    } else {
        (
            done_percent(
                pre_combat,
                (dealer, taker),
                (blow.spell, blow.extra),
                categories,
            ),
            taken_percent(pre_combat, (dealer, taker), blow.spell, categories),
        )
    };
    // Every part of the blow shares its one roll.
    let (full, critical) = roll(modified_damage(blow.amount, done, taken));
    let spare = |damage: u32| blow.spare.map_or(damage, |most| damage.min(most));
    // A unit's own blow on itself (Brimming's pulse) stays its own.
    let selfward = dealer == taker;
    let moves = if selfward {
        Vec::new()
    } else {
        crate::links::redirects(pre_combat, taker, tick, rules.links.max_redirect_percent)
    };
    let share = if selfward {
        None
    } else {
        crate::links::share_group(pre_combat, taker)
    };
    let hit = |target: usize, damage: u32| ArenaEvent::Hit {
        actor: dealer,
        target,
        damage,
        source: blow.source,
        critical,
    };
    if moves.is_empty() && share.is_none() {
        let damage = defended(pre_combat, dealer, taker, full).saturating_add(blow.settled);
        let damage = spare(damage);
        if damage > 0 || blow.zero_hits {
            events.push(hit(taker, damage));
        }
        return (damage, full.saturating_add(blow.settled));
    }
    // (receiver, part, settled part, link, kind, before reductions)
    let mut parts: Vec<(usize, u32, u32, Option<SpellId>, Transfer, bool)> = Vec::new();
    let mut base = blow.amount;
    // What is settled moves by the same shares, on its own.
    let mut settled = blow.settled;
    // A copy already holds its modifiers: its redirects come off after.
    let before = |stage: RedirectStage| stage == RedirectStage::BeforeReductions && !blow.modified;
    for moving in moves.iter().filter(|moving| before(moving.stage)) {
        let (each, _) = split(
            percent_of(blow.amount, moving.percent),
            moving.receivers.len() as u32,
        );
        let (apart, _) = split(
            percent_of(blow.settled, moving.percent),
            moving.receivers.len() as u32,
        );
        for &receiver in &moving.receivers {
            let kind = Transfer::Redirected;
            parts.push((receiver, each, apart, moving.link, kind, true));
            base = base.saturating_sub(each);
            settled = settled.saturating_sub(apart);
        }
    }
    let (mut struck, _) = roll(modified_damage(base, done, taken));
    let reference = (struck, settled);
    for moving in moves.iter().filter(|moving| !before(moving.stage)) {
        let (each, _) = split(
            percent_of(reference.0, moving.percent),
            moving.receivers.len() as u32,
        );
        let (apart, _) = split(
            percent_of(reference.1, moving.percent),
            moving.receivers.len() as u32,
        );
        for &receiver in &moving.receivers {
            let kind = Transfer::Redirected;
            parts.push((receiver, each, apart, moving.link, kind, false));
            struck = struck.saturating_sub(each);
            settled = settled.saturating_sub(apart);
        }
    }
    if let Some((link, members)) = share {
        // The remainder stays with the struck unit.
        let (each, _) = split(struck, members.len() as u32 + 1);
        let (apart, _) = split(settled, members.len() as u32 + 1);
        for receiver in members {
            parts.push((receiver, each, apart, Some(link), Transfer::Shared, false));
            struck = struck.saturating_sub(each);
            settled = settled.saturating_sub(apart);
        }
    }
    let struck = spare(defended(pre_combat, dealer, taker, struck).saturating_add(settled));
    let mut total = struck;
    if struck > 0 || blow.zero_hits {
        events.push(hit(taker, struck));
    }
    // A blow that may not fell its target (a non-lethal pulse) fells no
    // receiver of its parts either: each keeps at least 1 health.
    let mut spared: Vec<(usize, u32)> = Vec::new();
    for (receiver, part, apart, link, kind, before_reductions) in parts {
        if part == 0 && apart == 0 {
            continue;
        }
        events.push(ArenaEvent::Transferred {
            actor: dealer,
            from: taker,
            to: receiver,
            amount: part.saturating_add(apart),
            kind,
            link,
        });
        // The receiver's immunity takes its part whole (ADR 0104).
        if pre_combat[receiver]
            .auras
            .immunity()
            .refuses_damage(categories)
        {
            events.push(ArenaEvent::Immune {
                actor: dealer,
                target: receiver,
                source: blow.source,
            });
            continue;
        }
        let own = taken_percent(pre_combat, (dealer, receiver), blow.spell, categories);
        let mut damage = if before_reductions {
            roll(modified_damage(part, done, own)).0
        } else {
            modified_damage(part, 0, own)
        };
        damage = defended(pre_combat, dealer, receiver, damage).saturating_add(apart);
        if blow.spare.is_some() {
            let at = match spared.iter().position(|&(unit, _)| unit == receiver) {
                Some(at) => at,
                None => {
                    spared.push((receiver, 0));
                    spared.len() - 1
                }
            };
            let room = pre_combat[receiver]
                .health
                .saturating_sub(1)
                .saturating_sub(spared[at].1);
            damage = damage.min(room);
            spared[at].1 += damage;
        }
        total = total.saturating_add(damage);
        events.push(hit(receiver, damage));
    }
    (total, full.saturating_add(blow.settled))
}

/// `amount` of healing from `healer` to `target` after the healer's
/// healing-done auras and passives (with their missing-health bonuses) and
/// the target's healing-taken auras (ADR 0103), against the state before
/// this tick's damage.
pub(super) fn healing(pre_combat: &[Combatant], healer: usize, target: usize, amount: u32) -> u32 {
    crate::auras::modified_amount(
        amount,
        healing_done(pre_combat, healer),
        pre_combat[target].auras.healing_taken_percent(),
    )
}

/// `healer`'s healing-done percent: its auras and passives with their
/// missing-health bonuses (ADR 0103), before this tick's damage.
pub(super) fn healing_done(pre_combat: &[Combatant], healer: usize) -> i32 {
    let from = &pre_combat[healer];
    let (health, max) = (from.health, from.max_health());
    let passives = from.class_kit().passives.healing_bonus_percent(
        health,
        max,
        companion_down(pre_combat, healer),
    );
    from.auras.healing_done_percent(health, max, passives)
}

/// How `shield`'s spell stacks it and the most it holds, in percent of
/// the bearer's maximum health (ADR 0103).
pub(super) fn shield_stacking(shield: Aura) -> (crate::data::ShieldStack, Option<u32>) {
    match shield
        .spell
        .spell()
        .leaves()
        .get(usize::from(shield.effect))
    {
        Some(SpellEffect::Shield {
            stack, max_percent, ..
        }) => (*stack, *max_percent),
        _ => (crate::data::ShieldStack::Replace, None),
    }
}

/// The leaves of `spell` that are shields in a `Conditional`'s branches: a
/// caster's cast lays one of them, in place of the other (ADR 0231).
pub(super) fn conditional_shields(spell: SpellId) -> Vec<u8> {
    let def = spell.spell();
    let mut shields = Vec::new();
    let mut leaf = 0u8;
    for effect in &def.effects {
        let count = match effect {
            SpellEffect::Conditional {
                effects, otherwise, ..
            } => {
                for (index, inner) in effects.iter().chain(otherwise).enumerate() {
                    if matches!(inner, SpellEffect::Shield { .. }) {
                        shields.push(leaf + index as u8);
                    }
                }
                effects.len() + otherwise.len()
            }
            other => other.with_triggers().len(),
        };
        leaf += count as u8;
    }
    shields
}

/// `percent` of `max_health`, rounded down.
pub(super) fn percent_of_health(max_health: u32, percent: u32) -> u32 {
    (u64::from(max_health) * u64::from(percent) / 100).min(u64::from(u32::MAX)) as u32
}

/// Why a shield left early (ADR 0103): each fires its own trigger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fired {
    /// Damage drained it to nothing (`on_depleted`).
    Depleted,
    /// An effect stripped it (`on_removed`).
    Removed,
}

/// The trigger `shield` fires for `why`, if its spell gives one, and the
/// leaf number of its first effect: a shield's trigger effects follow it
/// among its spell's leaves, `on_depleted` before `on_removed`.
pub(super) fn shield_trigger(
    shield: Aura,
    why: Fired,
) -> Option<(&'static crate::spells::ShieldTrigger, usize)> {
    let leaves = shield.spell.spell().leaves();
    let SpellEffect::Shield {
        on_depleted,
        on_removed,
        ..
    } = leaves.get(usize::from(shield.effect))?
    else {
        return None;
    };
    let first = usize::from(shield.effect) + 1;
    match why {
        Fired::Depleted => on_depleted.as_ref().map(|trigger| (trigger, first)),
        Fired::Removed => on_removed.as_ref().map(|trigger| {
            (
                trigger,
                first
                    + on_depleted
                        .as_ref()
                        .map_or(0, |depleted| depleted.effects.len()),
            )
        }),
    }
}

/// A dispel's `on_each` triggers (ADR 0105) for its effect at `leaf` of
/// `spell`, each with the leaf number of its first effect: they follow the
/// dispel among its spell's leaves, in order.
pub(super) fn dispel_triggers(
    spell: SpellId,
    leaf: usize,
) -> Vec<(&'static crate::spells::ShieldTrigger, usize)> {
    let leaves = spell.spell().leaves();
    let (Some(SpellEffect::Cleanse { on_each, .. }) | Some(SpellEffect::Purge { on_each, .. })) =
        leaves.get(leaf).copied()
    else {
        return Vec::new();
    };
    let mut first = leaf + 1;
    on_each
        .iter()
        .map(|trigger| {
            let at = first;
            first += trigger.effects.len();
            (trigger, at)
        })
        .collect()
}
