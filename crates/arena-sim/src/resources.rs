//! Resource systems (ADR 0108, slice 1.9 of `planning/CLASS-KITS-PLAN.md`).
//!
//! Every number is data (`assets/data`): a class resource's `decay` (when it
//! waits and how long), its `gains` and the `ResourceGain` passives (rules
//! that fire on this tick's combat events), `Threshold` passives (auras held
//! while a resource is high), `ResourceRates` auras (gain and regeneration
//! modifiers, a decay pause) and the global `[resources]` rules.
//!
//! One mechanism turns events into gains: after a tick's damage, healing,
//! auras, removals and moves have landed, [`earned`] reads the tick's
//! events (and the few facts events do not carry: health paid for spells,
//! spells completed, beats) against every fighter's gain rules, as the tick
//! began. The arena then applies those gains and the spells' own
//! `GainResource` effects together, each scaled by its fighter's
//! `ResourceRates` auras.
//!
//! A fighter's [`Tempo`] holds the little timing state the rules need: one
//! hold per resource (ticks before a waiting decay may run, counted down
//! every tick and restarted by the event its resource waits on) and the
//! beat (the school of its last on-GCD spell and the ticks left to answer
//! it with another school). Both count down, so the wire predicts them.

use crate::arena::{ArenaEvent, Combatant, Source};
use crate::classes::Resource;
use crate::data::GainTrigger;
use crate::schools::School;
use crate::spells::{MAX_RESOURCES, SpellId, class_kit};

/// A resolved gain rule of a class (ADR 0108): from a class resource's
/// `gains` or a `ResourceGain` passive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GainRule {
    /// The resource's slot in its fighter's resources.
    pub slot: usize,
    pub trigger: GainTrigger,
    pub amount: u32,
    /// Only events of these spells count; empty is all.
    pub abilities: Vec<SpellId>,
    pub max_per_cast: Option<u32>,
    pub every_percent: Option<u32>,
    /// `OnAllyDamagedNearby`'s reach, millimetres.
    pub range: Option<u32>,
    pub every_pulse: Option<u32>,
    /// `OnBearing`'s time, ticks (0 for every other trigger).
    pub every_ticks: u32,
    /// `OnBeat`'s window, ticks (0 for every other trigger).
    pub window: u32,
    /// Only while the fighter bears an aura of this spell.
    pub while_aura: Option<SpellId>,
    /// Only while the fighter bears no aura of this spell.
    pub unless_aura: Option<SpellId>,
    /// `(spell, max)`: the most it grants in one tick for health lost to
    /// `spell` (ADR 0113, `OnHealthLost`).
    pub caps: Vec<(SpellId, u32)>,
    /// The most it grants in one second of the match clock (ADR 0114),
    /// before `ResourceRates`.
    pub per_second: Option<u32>,
    /// Only blows from a unit bearing the fighter's aura of this spell
    /// (ADR 0114: Champion's Challenge).
    pub from_aura: Option<SpellId>,
}

/// A `Threshold` passive (ADR 0108): while the resource in `slot` is
/// `at_least` or more, the fighter bears the auras of `spell`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Threshold {
    /// Not while the fighter bears its own aura of this spell (ADR 0231).
    pub unless_aura: Option<SpellId>,
    pub slot: usize,
    pub at_least: u32,
    pub spell: SpellId,
}

/// A `ResourcePower` passive (ADR 0231): for every whole `every` of the
/// resource in `slot` the fighter holds as the tick begins, its damage
/// dealt changes by `done` percent and its damage taken from others by
/// `taken`, in the stance its gates name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Power {
    pub slot: usize,
    pub every: u32,
    pub done: i32,
    pub taken: i32,
    /// Only while the fighter bears its own aura of this spell.
    pub while_aura: Option<SpellId>,
    /// Only while it does not.
    pub unless_aura: Option<SpellId>,
}

impl Power {
    /// `(done, taken)` percent for a fighter `unit` of `held` resources and
    /// `auras`.
    pub fn percents(&self, unit: usize, held: &[u32], auras: &crate::auras::Auras) -> (i32, i32) {
        let bears = |spell| crate::conditions::has_aura(auras, spell, Some(unit));
        if self.while_aura.is_some_and(|spell| !bears(spell)) || self.unless_aura.is_some_and(bears)
        {
            return (0, 0);
        }
        let steps = held.get(self.slot).copied().unwrap_or(0) / self.every.max(1);
        let steps = i32::try_from(steps).unwrap_or(i32::MAX);
        (
            self.done.saturating_mul(steps),
            self.taken.saturating_mul(steps),
        )
    }
}

/// A `ResourceRates` aura's rules (ADR 0108).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rates {
    pub resource: Resource,
    pub gain_percent: i16,
    pub regen_percent: i16,
    pub pause_decay: bool,
    /// What costs and decay leave of it at least (ADR 0231).
    pub min_held: u32,
}

/// The school of a fighter's last on-GCD spell and the ticks left in which
/// a spell of another school is on the beat (ADR 0108, Call and Response).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Beat {
    pub school: School,
    pub ticks_left: u32,
}

/// A fighter's resource timing (ADR 0108): hashed and on the wire.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tempo {
    /// Per resource slot, the ticks before its waiting decay may run (0:
    /// it may; always 0 for a resource that decays at all times or not at
    /// all).
    pub holds: [u32; MAX_RESOURCES],
    /// The beat, for a class with an `OnBeat` rule; `None` when none runs.
    pub beat: Option<Beat>,
    /// Ticks before the fighter is out of combat (ADR 0112): restarted at
    /// `resources.out_of_combat_ms` whenever it deals damage to an enemy or
    /// takes damage from one; 0 is out of combat. Always 0 for a summon.
    pub combat: u32,
}

/// How long a fighter stays in combat after its last blow given or taken
/// (`resources.out_of_combat_ms`, ADR 0108 and ADR 0112).
pub fn combat_ticks() -> u32 {
    crate::data::ticks(
        crate::data::CombatData::embedded()
            .rules()
            .resources
            .out_of_combat_ms,
    )
}

impl Tempo {
    /// No hold and no beat, out of combat.
    pub const IDLE: Self = Self {
        holds: [0; MAX_RESOURCES],
        beat: None,
        combat: 0,
    };

    /// Whether the fighter is in combat (ADR 0112).
    pub const fn in_combat(&self) -> bool {
        self.combat > 0
    }

    /// A fighter of `class` as a round starts: every waiting decay waits
    /// its full time from the start (a round starts "in" the wait).
    pub fn start(class: crate::classes::Class) -> Self {
        let mut tempo = Self::IDLE;
        for (hold, kit) in tempo.holds.iter_mut().zip(&class_kit(class).resources) {
            *hold = kit.decay_after;
        }
        tempo
    }

    /// One tick of countdown: every hold, and the beat (which ends at 0).
    pub fn count_down(&mut self) {
        *self = self.after(1);
    }

    /// This tempo `ticks` later with nothing restarting it (the wire's
    /// prediction between snapshots).
    pub fn after(self, ticks: u64) -> Self {
        let ticks = u32::try_from(ticks).unwrap_or(u32::MAX);
        let mut next = self;
        for hold in &mut next.holds {
            *hold = hold.saturating_sub(ticks);
        }
        next.combat = self.combat.saturating_sub(ticks);
        next.beat = self.beat.and_then(|beat| {
            let ticks_left = beat.ticks_left.saturating_sub(ticks);
            (ticks_left > 0).then_some(Beat { ticks_left, ..beat })
        });
        next
    }

    /// Restarts the hold of the resource in `slot` at its full wait.
    pub fn restart(&mut self, class: crate::classes::Class, slot: usize) {
        if let (Some(hold), Some(kit)) = (
            self.holds.get_mut(slot),
            class_kit(class).resources.get(slot),
        ) {
            *hold = kit.decay_after;
        }
    }

    /// Whether a fighter of `class` could hold this: a hold only on a
    /// resource that waits, no longer than its wait; a beat only for a
    /// class with an `OnBeat` rule, within its window, of a known school.
    pub fn is_valid(&self, class: crate::classes::Class) -> bool {
        let kit = class_kit(class);
        let holds = self.holds.iter().enumerate().all(|(slot, &hold)| {
            kit.resources
                .get(slot)
                .map_or(hold == 0, |resource| hold <= resource.decay_after)
        });
        let beat = self.beat.is_none_or(|beat| {
            kit.beat_window > 0
                && (1..=kit.beat_window).contains(&beat.ticks_left)
                && beat.school.index() < School::count()
        });
        holds && beat && self.combat <= combat_ticks()
    }
}

/// Where a completed spell leaves the beat (ADR 0108): whether it is on
/// the beat (an on-GCD spell with a school completing while a beat of
/// another school runs), and the beat after it (that spell's school, for
/// `window` ticks after this one: a spell exactly `window` ticks later is
/// on the beat). A spell off the GCD or without a school neither triggers
/// nor resets it.
pub fn step_beat(beat: Option<Beat>, spell: SpellId, window: u32) -> (bool, Option<Beat>) {
    let rules = spell.spell();
    let on_gcd = !matches!(rules.gcd, crate::spells::GcdType::OffGcd);
    match rules.school {
        Some(school) if on_gcd && window > 0 => (
            beat.is_some_and(|beat| beat.school != school),
            // This tick's countdown (phase 6) takes the first.
            Some(Beat {
                school,
                ticks_left: window + 1,
            }),
        ),
        _ => (false, beat),
    }
}

/// How many full `every_percent` shares of `max_health` a unit at `from`
/// health crosses losing `lost` (ADR 0108): counted on a grid of whole
/// shares, so many small losses add up as one large one would.
pub fn shares_lost(from: u32, lost: u32, max_health: u32, every_percent: u32) -> u32 {
    let share = u64::from(max_health) * u64::from(every_percent);
    if share == 0 {
        return 0;
    }
    let after = from.saturating_sub(lost);
    let grid = |health: u32| u64::from(health) * 100 / share;
    u32::try_from(grid(from) - grid(after)).unwrap_or(u32::MAX)
}

/// Health a fighter paid for a spell this tick: `(fighter, spell, amount)`.
pub type Paid = (usize, SpellId, u32);
/// A spell a fighter completed this tick: `(fighter, spell)`.
pub type Completion = (usize, SpellId);
/// A weapon effect that struck this tick (ADR 0108): `(actor, target,
/// spell)`. Swings are not among them.
pub type Blow = (usize, usize, SpellId);

/// A summon killed this tick, `(summon, killer)` (ADR 0110).
pub type PetDeath = (usize, usize);

/// What the gain rules read of a tick beyond its events (ADR 0108).
pub struct TickFacts<'a> {
    /// Every fighter as the tick began.
    pub before: &'a [Combatant],
    /// Whether two units are friends (`Some(true)`), enemies
    /// (`Some(false)`), or not both on the roster (`None`).
    pub friendly: &'a dyn Fn(usize, usize) -> Option<bool>,
    /// Health paid for spells this tick: `(fighter, spell, amount)`.
    pub paid: &'a [Paid],
    /// Spells completed this tick, `(fighter, spell)`, in order.
    pub completed: &'a [Completion],
    /// Spells completed on the beat this tick, `(fighter, spell)`.
    pub beats: &'a [Completion],
    /// Weapon effects that struck this tick, `(actor, target, spell)`.
    pub blows: &'a [Blow],
    /// Summons killed this tick, `(summon, killer)` (ADR 0110): those
    /// that dissolved, were replaced or consumed are not here.
    pub pet_deaths: &'a [PetDeath],
    /// Ambushes this tick, `(fighter, spell)` (ADR 0112): the instant
    /// hostile abilities that broke their casters' stealth.
    pub ambushes: &'a [Completion],
    /// Spells cast at an enemy from behind it this tick, `(fighter,
    /// spell)` (ADR 0112).
    pub from_behind: &'a [Completion],
    /// Health health swaps took this tick, `(fighter, spell, amount)`
    /// (ADR 0113): health lost, though neither a blow nor a cost.
    pub swapped: &'a [Paid],
}

/// A gain one rule earned (ADR 0108), before rate modifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Earned {
    pub unit: usize,
    pub slot: usize,
    pub amount: u32,
    /// Its rule's cap per second (ADR 0114), counted in the fighter's
    /// ledger.
    pub per_second: Option<u32>,
}

/// Every gain this tick's `events` earn by the fighters' rules (ADR 0108),
/// fighter by fighter and rule by rule. A fighter down as the tick began
/// earns nothing.
pub fn earned(events: &[ArenaEvent], facts: &TickFacts<'_>) -> Vec<Earned> {
    let mut out = Vec::new();
    for (unit, fighter) in facts.before.iter().enumerate() {
        if fighter.health == 0 {
            continue;
        }
        for rule in &fighter.class_kit().gains {
            if !applies(rule, fighter) {
                continue;
            }
            let amount = rule_amount(rule, unit, events, facts);
            if amount > 0 {
                out.push(Earned {
                    unit,
                    slot: rule.slot,
                    amount,
                    per_second: rule.per_second,
                });
            }
        }
    }
    out
}

/// One rule's gain for `unit` this tick.
fn rule_amount(rule: &GainRule, unit: usize, events: &[ArenaEvent], facts: &TickFacts<'_>) -> u32 {
    use GainTrigger as T;
    let wanted = |spell: Option<SpellId>| {
        rule.abilities.is_empty() || spell.is_some_and(|spell| rule.abilities.contains(&spell))
    };
    let enemies = |a: usize, b: usize| (facts.friendly)(a, b) == Some(false);
    // A dealer bearing the fighter's mark, when the rule names one (ADR
    // 0114).
    let marked = |dealer: usize| {
        rule.from_aura.is_none_or(|of| {
            facts.before.get(dealer).is_some_and(|fighter| {
                fighter
                    .auras
                    .iter()
                    .any(|aura| aura.spell == of && aura.caster == unit)
            })
        })
    };
    // Counted per cast (one spell's events this tick), each cast capped.
    let mut casts: Vec<(Option<SpellId>, u32)> = Vec::new();
    let mut count = |spell: Option<SpellId>| {
        if !wanted(spell) {
            return;
        }
        match casts.iter_mut().find(|(seen, _)| *seen == spell) {
            Some((_, n)) => *n += 1,
            None => casts.push((spell, 1)),
        }
    };
    // Each (spell, unit) pair once: a spell striking a unit twice in one
    // tick is one hit.
    let mut seen: Vec<(Option<SpellId>, usize, usize)> = Vec::new();
    let mut first = |spell: Option<SpellId>, a: usize, b: usize| {
        let key = (spell, a, b);
        let new = !seen.contains(&key);
        if new {
            seen.push(key);
        }
        new
    };
    let zone = |spell: SpellId| spell.spell().zone_rules().next().is_some();
    let before = facts.before;
    // Hits a link moved to another unit (ADR 0113) are no hits of their
    // dealer's on that unit, nor swings that struck it.
    let moved = moved_hits(events);
    let struck = |index: usize| !moved.contains(&index);
    match rule.trigger {
        T::OnSwing => {
            for event in events {
                if let ArenaEvent::Hit {
                    actor,
                    source: Source::AutoAttack,
                    ..
                }
                | ArenaEvent::Parried {
                    actor,
                    source: Source::AutoAttack,
                    ..
                }
                | ArenaEvent::Immune {
                    actor,
                    source: Source::AutoAttack,
                    ..
                } = *event
                    && actor == unit
                {
                    count(None);
                }
            }
        }
        // An enemy's swing that struck: not one parried or met by an
        // immunity.
        T::OnSwingTaken => {
            for (index, event) in events.iter().enumerate() {
                if let ArenaEvent::Hit {
                    actor,
                    target,
                    source: Source::AutoAttack,
                    ..
                } = *event
                    && target == unit
                    && enemies(unit, actor)
                    && marked(actor)
                    && struck(index)
                {
                    count(None);
                }
            }
        }
        T::OnHit => {
            for (index, event) in events.iter().enumerate() {
                if let ArenaEvent::Hit {
                    actor,
                    target,
                    source: Source::Spell(spell),
                    ..
                } = *event
                    && actor == unit
                    && enemies(unit, target)
                    && struck(index)
                    && first(Some(spell), unit, target)
                {
                    count(Some(spell));
                }
            }
        }
        // Weapon effects that struck, once per spell and unit a tick:
        // swings are `OnSwing`'s, and an effect that is no weapon blow (a
        // parried blow's other-school hit) does not count (ADR 0108).
        T::OnWeaponBlowDealt | T::OnWeaponBlowTaken => {
            let dealt = rule.trigger == T::OnWeaponBlowDealt;
            for &(actor, target, spell) in facts.blows {
                let (me, other) = if dealt {
                    (actor, target)
                } else {
                    (target, actor)
                };
                if me == unit
                    && enemies(unit, other)
                    && (dealt || marked(other))
                    && first(Some(spell), actor, target)
                {
                    count(Some(spell));
                }
            }
        }
        T::OnDamageTaken => {
            let mut lost = 0u32;
            for event in events {
                let ArenaEvent::Hit {
                    actor,
                    target,
                    damage,
                    source,
                    ..
                } = *event
                else {
                    continue;
                };
                if target != unit || !enemies(unit, actor) || !marked(actor) {
                    continue;
                }
                if wanted(source.spell()) {
                    lost = lost.saturating_add(damage);
                }
                if rule.every_percent.is_none() {
                    count(source.spell());
                }
            }
            if let Some(percent) = rule.every_percent {
                let me = &before[unit];
                let from = me.health.saturating_sub(paid_by(facts, unit, None));
                return rule.amount.saturating_mul(shares_lost(
                    from,
                    lost,
                    me.max_health(),
                    percent,
                ));
            }
        }
        T::OnParry => {
            for event in events {
                if let ArenaEvent::Parried { target, source, .. } = *event
                    && target == unit
                {
                    count(source.spell());
                }
            }
        }
        T::OnControlLanded => {
            for event in events {
                if let ArenaEvent::ControlApplied {
                    actor,
                    target,
                    spell,
                    ..
                } = *event
                    && actor == unit
                    && enemies(unit, target)
                {
                    count(Some(spell));
                }
            }
        }
        T::OnInterrupt => {
            for event in events {
                if let ArenaEvent::CastInterrupted {
                    actor: target,
                    by: Some(by),
                    ..
                } = *event
                    && by.actor == unit
                    && enemies(unit, target)
                {
                    count(Some(by.spell));
                }
            }
        }
        T::OnAllyDamagedNearby => {
            let me = &before[unit];
            let reach = i64::from(rule.range.unwrap_or(0));
            let mut total = 0u32;
            for (ally, friend) in before.iter().enumerate() {
                if ally == unit
                    || friend.health == 0
                    || (facts.friendly)(unit, ally) != Some(true)
                    || me.position.distance_squared(friend.position) > reach * reach
                {
                    continue;
                }
                let lost = events
                    .iter()
                    .filter_map(|event| match *event {
                        ArenaEvent::Hit {
                            actor,
                            target,
                            damage,
                            ..
                        } if target == ally && enemies(ally, actor) => Some(damage),
                        _ => None,
                    })
                    .fold(0u32, u32::saturating_add);
                let from = friend.health.saturating_sub(paid_by(facts, ally, None));
                total = total.saturating_add(shares_lost(
                    from,
                    lost,
                    friend.max_health(),
                    rule.every_percent.unwrap_or(100),
                ));
            }
            return rule.amount.saturating_mul(total);
        }
        // By each enemy's own clock (`Arena::bearing_gains`).
        T::OnBearing => {}
        T::OnDotTick | T::OnHealTick | T::OnZoneTick => {
            for event in events {
                // A heal is sent only when it restored health.
                let (actor, target, spell, heal) = match *event {
                    ArenaEvent::Hit {
                        actor,
                        target,
                        source: Source::Periodic(spell),
                        ..
                    } => (actor, target, spell, false),
                    ArenaEvent::Healed {
                        actor,
                        target,
                        source: Source::Periodic(spell),
                        ..
                    } => (actor, target, spell, true),
                    _ => continue,
                };
                // A periodic hit of a spell with a zone is a zone tick.
                let fits = match rule.trigger {
                    T::OnDotTick => !heal && !zone(spell) && enemies(unit, target),
                    T::OnZoneTick => !heal && zone(spell),
                    _ => heal && !zone(spell),
                };
                if actor != unit || !fits {
                    continue;
                }
                if let Some(every) = rule.every_pulse
                    && pulse(&before[target], unit, spell, heal).is_none_or(|n| n % every != 0)
                {
                    continue;
                }
                count(Some(spell));
            }
        }
        T::OnDispel => {
            for event in events {
                if let ArenaEvent::Dispelled { actor, spell, .. } = *event
                    && actor == unit
                {
                    count(Some(spell));
                }
            }
        }
        T::OnUnitMoved => {
            for event in events {
                if let ArenaEvent::Displaced {
                    actor,
                    target,
                    spell,
                    from,
                    to,
                    ..
                } = *event
                    && actor == unit
                    && enemies(unit, target)
                    && from != to
                {
                    count(Some(spell));
                }
            }
        }
        T::OnHealthLost => {
            let me = &before[unit];
            let filter = (!rule.abilities.is_empty()).then_some(&rule.abilities[..]);
            let every = rule.every_percent.unwrap_or(100);
            // Health swaps take health too (ADR 0113).
            let swapped = |only: Option<&[SpellId]>| {
                facts
                    .swapped
                    .iter()
                    .filter(|&&(loser, spell, _)| {
                        loser == unit && only.is_none_or(|only| only.contains(&spell))
                    })
                    .fold(0u32, |sum, &(_, _, amount)| sum.saturating_add(amount))
            };
            let mut lost = paid_by(facts, unit, filter).saturating_add(swapped(filter));
            // (spell, lost to it) for each capped source.
            let mut capped: Vec<(SpellId, u32, u32)> = rule
                .caps
                .iter()
                .map(|&(spell, max)| {
                    let only = [spell];
                    (
                        spell,
                        max,
                        paid_by(facts, unit, Some(&only)).saturating_add(swapped(Some(&only))),
                    )
                })
                .collect();
            for event in events {
                if let ArenaEvent::Hit {
                    target,
                    damage,
                    source,
                    ..
                } = *event
                    && target == unit
                    && wanted(source.spell())
                {
                    lost = lost.saturating_add(damage);
                    if let Some((_, _, from)) = capped
                        .iter_mut()
                        .find(|(spell, _, _)| source.spell() == Some(*spell))
                    {
                        *from = from.saturating_add(damage);
                    }
                }
            }
            let gained =
                rule.amount
                    .saturating_mul(shares_lost(me.health, lost, me.max_health(), every));
            // What a capped source would grant alone, past its cap, is
            // taken off (ADR 0113: Exchanged Hearts' 30 Blood at most).
            let over = capped
                .iter()
                .map(|&(_, max, from)| {
                    rule.amount
                        .saturating_mul(shares_lost(me.health, from, me.max_health(), every))
                        .saturating_sub(max)
                })
                .fold(0u32, u32::saturating_add);
            return gained.saturating_sub(over);
        }
        T::OnSpellCompleted | T::OnBeat | T::OnAmbush | T::OnSpellFromBehind => {
            let list = match rule.trigger {
                T::OnBeat => facts.beats,
                T::OnAmbush => facts.ambushes,
                T::OnSpellFromBehind => facts.from_behind,
                _ => facts.completed,
            };
            for &(actor, spell) in list {
                if actor == unit {
                    count(Some(spell));
                }
            }
        }
        // A swing of one of the fighter's summons that struck an enemy
        // (ADR 0110).
        T::OnPetHit => {
            for (index, event) in events.iter().enumerate() {
                if let ArenaEvent::Hit {
                    actor,
                    target,
                    source: Source::AutoAttack,
                    ..
                } = *event
                    && owner_of(before, actor) == Some(unit)
                    && enemies(unit, target)
                    && struck(index)
                {
                    count(None);
                }
            }
        }
        // One of the fighter's summons an enemy killed (ADR 0110).
        T::OnPetDeath => {
            for &(actor, killer) in facts.pet_deaths {
                if owner_of(before, actor) == Some(unit) && enemies(unit, killer) {
                    count(None);
                }
            }
        }
        // Each jump of one of the fighter's strains (ADR 0116).
        T::OnStrainJump => {
            for event in events {
                if let ArenaEvent::Spread { actor, spell, .. } = *event
                    && actor == unit
                {
                    count(Some(spell));
                }
            }
        }
    }
    casts
        .into_iter()
        .map(|(_, n)| {
            let gained = rule.amount.saturating_mul(n);
            rule.max_per_cast.map_or(gained, |max| gained.min(max))
        })
        .fold(0, u32::saturating_add)
}

/// The owner of the summon at `actor` (ADR 0110), `None` for a player.
fn owner_of(before: &[Combatant], actor: usize) -> Option<usize> {
    before.get(actor)?.unit.map(|unit| unit.owner)
}

/// Whether `rule` applies to `fighter` as the tick began: it bears its
/// `while_aura` and not its `unless_aura`.
pub fn applies(rule: &GainRule, fighter: &Combatant) -> bool {
    let bears = |spell: SpellId| crate::conditions::has_aura(&fighter.auras, spell, None);
    rule.while_aura.is_none_or(bears) && !rule.unless_aura.is_some_and(bears)
}

/// Health `unit` paid for its spells this tick (of `only` those spells,
/// when given).
/// The indices in `events` of the hits a link moved to another unit (ADR
/// 0113): each `Transferred` of damage is followed, later in the tick's
/// events, by its receiver's `Hit` from the same dealer.
pub fn moved_hits(events: &[ArenaEvent]) -> Vec<usize> {
    use crate::links::Transfer;
    let mut pending: Vec<(usize, usize)> = Vec::new();
    let mut moved = Vec::new();
    for (index, event) in events.iter().enumerate() {
        match *event {
            ArenaEvent::Transferred {
                actor,
                to,
                kind: Transfer::Redirected | Transfer::Shared,
                ..
            } => pending.push((actor, to)),
            ArenaEvent::Hit { actor, target, .. } | ArenaEvent::Immune { actor, target, .. } => {
                if let Some(at) = pending.iter().position(|&pair| pair == (actor, target)) {
                    pending.remove(at);
                    moved.push(index);
                }
            }
            _ => {}
        }
    }
    moved
}

fn paid_by(facts: &TickFacts<'_>, unit: usize, only: Option<&[SpellId]>) -> u32 {
    facts
        .paid
        .iter()
        .filter(|&&(payer, spell, _)| {
            payer == unit && only.is_none_or(|only| only.contains(&spell))
        })
        .fold(0, |sum, &(_, _, amount)| sum.saturating_add(amount))
}

/// Which pulse of `caster`'s `spell` on `bearer` this tick is (1 for the
/// first), from its over-time aura as the tick began.
fn pulse(bearer: &Combatant, caster: usize, spell: SpellId, heal: bool) -> Option<u32> {
    use crate::auras::AuraEffect;
    bearer.auras.iter().find_map(|aura| {
        if aura.spell != spell || aura.caster != caster {
            return None;
        }
        let spec = aura.spec()?;
        let interval = match spec.effect {
            AuraEffect::DamageOverTime { interval, .. } if !heal => interval,
            AuraEffect::HealOverTime { interval, .. } if heal => interval,
            _ => return None,
        };
        // A renewed aura finishes the count of the time it was renewed in
        // first: past its duration it is that earlier aura's.
        let left = match aura.remaining_ticks.checked_sub(spec.duration_ticks) {
            Some(before) => before,
            None => aura.remaining_ticks,
        };
        (interval > 0 && left <= spec.duration_ticks)
            .then(|| (spec.duration_ticks - left) / interval)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::arena::Displacement;
    use crate::arena::Position;
    use crate::arena::{InterruptReason, Interrupter};
    use crate::data::GainTrigger as T;

    fn spell(key: &str) -> SpellId {
        SpellId::named(key)
    }

    /// Four fighters: 0 and 2 friends, 1 and 3 their enemies; 2 stands
    /// 10 m from 0, 3 far away.
    fn roster() -> Vec<Combatant> {
        let at = |x: i32| Position { x, z: 0 };
        let class = crate::classes::Class::TestMelee;
        vec![
            Combatant::of_class(class, at(0), 0),
            Combatant::of_class(class, at(1_000), 0),
            Combatant::of_class(class, at(10_000), 0),
            Combatant::of_class(class, at(40_000), 0),
        ]
    }

    fn rule(trigger: GainTrigger, amount: u32) -> GainRule {
        GainRule {
            every_ticks: 0,
            slot: 0,
            trigger,
            amount,
            abilities: Vec::new(),
            max_per_cast: None,
            every_percent: None,
            range: None,
            every_pulse: None,
            window: 0,
            while_aura: None,
            unless_aura: None,
            caps: Vec::new(),
            per_second: None,
            from_aura: None,
        }
    }

    /// What `rule` grants fighter 0 for `events` (and the extra facts).
    fn gain(
        rule: &GainRule,
        events: &[ArenaEvent],
        before: &[Combatant],
        paid: &[(usize, SpellId, u32)],
        completed: &[(usize, SpellId)],
        beats: &[(usize, SpellId)],
    ) -> u32 {
        let friendly = |a: usize, b: usize| Some(a % 2 == b % 2);
        let facts = TickFacts {
            before,
            friendly: &friendly,
            paid,
            completed,
            beats,
            blows: &[],
            pet_deaths: &[],
            ambushes: &[],
            from_behind: &[],
            swapped: &[],
        };
        rule_amount(rule, 0, events, &facts)
    }

    /// What `rule` grants fighter 0 for this tick's weapon `blows`.
    fn blown(rule: &GainRule, blows: &[Blow]) -> u32 {
        let friendly = |a: usize, b: usize| Some(a % 2 == b % 2);
        let facts = TickFacts {
            before: &roster(),
            friendly: &friendly,
            paid: &[],
            completed: &[],
            beats: &[],
            blows,
            pet_deaths: &[],
            ambushes: &[],
            from_behind: &[],
            swapped: &[],
        };
        rule_amount(rule, 0, &[], &facts)
    }

    fn simple(rule: &GainRule, events: &[ArenaEvent]) -> u32 {
        gain(rule, events, &roster(), &[], &[], &[])
    }

    fn hit(actor: usize, target: usize, damage: u32, source: Source) -> ArenaEvent {
        ArenaEvent::Hit {
            actor,
            target,
            damage,
            source,
            critical: false,
        }
    }

    #[test]
    fn swings_and_weapon_blows_count_each_blow() {
        let cleave = Source::Spell(spell("test_cleave"));
        let pulse = Source::Spell(spell("pulse"));
        let swings = [
            hit(0, 1, 300, Source::AutoAttack),
            ArenaEvent::Parried {
                actor: 0,
                target: 1,
                source: Source::AutoAttack,
            },
            hit(1, 0, 300, Source::AutoAttack),
        ];
        assert_eq!(simple(&rule(T::OnSwing, 4), &swings), 8, "dealt or parried");
        let taken = [
            hit(1, 0, 300, Source::AutoAttack),
            hit(3, 0, 300, Source::AutoAttack),
            hit(2, 0, 300, Source::AutoAttack),
            hit(1, 0, 300, cleave),
            ArenaEvent::Parried {
                actor: 1,
                target: 0,
                source: Source::AutoAttack,
            },
            ArenaEvent::Immune {
                actor: 1,
                target: 0,
                source: Source::AutoAttack,
            },
            hit(0, 1, 300, Source::AutoAttack),
        ];
        assert_eq!(
            simple(&rule(T::OnSwingTaken, 3), &taken),
            6,
            "enemy swings that struck, not a friend's, a spell, a parried or immune one, or its own"
        );
        // Weapon blows come from the tick's weapon effects that struck,
        // never from hit events (swings are `OnSwing`'s).
        let hits = [
            hit(0, 1, 300, cleave),
            hit(1, 0, 300, Source::AutoAttack),
            hit(1, 0, 300, pulse),
        ];
        assert_eq!(simple(&rule(T::OnWeaponBlowDealt, 5), &hits), 0);
        assert_eq!(simple(&rule(T::OnWeaponBlowTaken, 3), &hits), 0);
        let blows = [
            (0, 1, spell("test_cleave")),
            (0, 1, spell("test_cleave")),
            (0, 2, spell("test_cleave")),
            (1, 0, spell("test_cleave")),
            (1, 0, spell("test_crucible")),
        ];
        assert_eq!(
            blown(&rule(T::OnWeaponBlowDealt, 5), &blows),
            5,
            "once a spell and unit, not on a friend"
        );
        assert_eq!(blown(&rule(T::OnWeaponBlowTaken, 3), &blows), 6);
        let parry = [ArenaEvent::Parried {
            actor: 1,
            target: 0,
            source: cleave,
        }];
        assert_eq!(simple(&rule(T::OnParry, 7), &parry), 7);
    }

    #[test]
    fn hits_count_each_enemy_once_a_cast_capped_and_filtered() {
        let burst = Source::Spell(spell("test_burst"));
        let events = [
            hit(0, 1, 100, burst),
            hit(0, 1, 100, burst),
            hit(0, 3, 100, burst),
            hit(0, 2, 100, burst),
            hit(0, 1, 100, Source::Spell(spell("pulse"))),
        ];
        assert_eq!(simple(&rule(T::OnHit, 5), &events), 15);
        let capped = GainRule {
            max_per_cast: Some(8),
            ..rule(T::OnHit, 5)
        };
        assert_eq!(simple(&capped, &events), 8 + 5, "each cast its own cap");
        let only = GainRule {
            abilities: vec![spell("pulse")],
            ..rule(T::OnHit, 5)
        };
        assert_eq!(simple(&only, &events), 5);
    }

    #[test]
    fn damage_taken_and_health_lost_count_shares_of_health() {
        let max = roster()[0].max_health();
        let one = max / 100;
        let events = [
            hit(1, 0, one * 3, Source::AutoAttack),
            hit(2, 0, one * 5, Source::Spell(spell("pulse"))),
        ];
        assert_eq!(
            simple(&rule(T::OnDamageTaken, 2), &events),
            2,
            "from enemies only"
        );
        let shares = GainRule {
            every_percent: Some(1),
            ..rule(T::OnDamageTaken, 2)
        };
        assert_eq!(simple(&shares, &events), 6);
        // Health lost: any source, and health paid for spells.
        let lost = GainRule {
            every_percent: Some(1),
            ..rule(T::OnHealthLost, 1)
        };
        let paid = [(0, spell("test_offering"), one * 6)];
        assert_eq!(gain(&lost, &events, &roster(), &paid, &[], &[]), 14);
        let filtered = GainRule {
            abilities: vec![spell("test_offering")],
            ..lost
        };
        assert_eq!(gain(&filtered, &events, &roster(), &paid, &[], &[]), 6);
    }

    #[test]
    fn allies_hurt_nearby_count_within_range() {
        let max = roster()[2].max_health();
        let events = [
            hit(1, 2, max / 100 * 4, Source::AutoAttack),
            hit(1, 0, max / 100 * 4, Source::AutoAttack),
        ];
        let near = GainRule {
            every_percent: Some(2),
            range: Some(12_000),
            ..rule(T::OnAllyDamagedNearby, 1)
        };
        assert_eq!(
            simple(&near, &events),
            2,
            "the ally, not the fighter itself"
        );
        let short = GainRule {
            range: Some(5_000),
            ..near
        };
        assert_eq!(simple(&short, &events), 0);
    }

    #[test]
    fn control_interrupts_dispels_and_moves_count_per_unit() {
        let nova = spell("test_nova");
        let control = |target| ArenaEvent::ControlApplied {
            actor: 0,
            target,
            spell: nova,
            control: crate::spells::Control::Stun,
            duration_ticks: 30,
        };
        assert_eq!(
            simple(
                &rule(T::OnControlLanded, 10),
                &[control(1), control(3), control(2)]
            ),
            20
        );
        let kick = ArenaEvent::CastInterrupted {
            actor: 1,
            spell: spell("rift_bolt"),
            reason: InterruptReason::Interrupted,
            by: Some(Interrupter {
                actor: 0,
                spell: spell("quell"),
                lockout_ticks: 60,
            }),
        };
        assert_eq!(simple(&rule(T::OnInterrupt, 10), &[kick]), 10);
        let dispel = ArenaEvent::Dispelled {
            actor: 0,
            target: 1,
            spell: spell("test_ward"),
            aura_caster: 1,
            aura: spell("test_ward"),
        };
        assert_eq!(simple(&rule(T::OnDispel, 4), &[dispel]), 4);
        let moved = |target, to: i32| ArenaEvent::Displaced {
            actor: 0,
            target,
            spell: spell("test_shove"),
            kind: Displacement::Knockback,
            from: Position { x: 0, z: 0 },
            to: Position { x: to, z: 0 },
        };
        assert_eq!(
            simple(
                &rule(T::OnUnitMoved, 8),
                &[moved(1, 3_000), moved(3, 0), moved(2, 3_000)]
            ),
            8,
            "an enemy that moved"
        );
    }

    #[test]
    fn periodic_ticks_split_into_damage_heal_and_zone_ticks() {
        let blight = spell("blight");
        let mut before = roster();
        let spec = crate::auras::aura_spec(blight, 0).unwrap();
        let interval = match spec.effect {
            crate::auras::AuraEffect::DamageOverTime { interval, .. } => interval,
            _ => unreachable!(),
        };
        // The second pulse is due.
        before[1].auras.apply(crate::auras::Aura {
            spell: blight,
            effect: 0,
            caster: 0,
            remaining_ticks: spec.duration_ticks - 2 * interval,
            amount: 0,
        });
        let events = [
            hit(0, 1, 5, Source::Periodic(blight)),
            hit(0, 1, 5, Source::Periodic(spell("test_ground_mire"))),
            ArenaEvent::Healed {
                actor: 0,
                target: 2,
                amount: 5,
                source: Source::Periodic(spell("wellspring")),
                critical: false,
            },
        ];
        let at = |rule: &GainRule| gain(rule, &events, &before, &[], &[], &[]);
        assert_eq!(at(&rule(T::OnDotTick, 1)), 1);
        assert_eq!(at(&rule(T::OnZoneTick, 1)), 1);
        assert_eq!(at(&rule(T::OnHealTick, 1)), 1);
        let second = GainRule {
            every_pulse: Some(2),
            ..rule(T::OnDotTick, 1)
        };
        assert_eq!(at(&second), 1);
        let third = GainRule {
            every_pulse: Some(3),
            ..second.clone()
        };
        assert_eq!(at(&third), 0);
        // An aura extended past its duration has no pulse count: an
        // `every_pulse` rule skips it.
        let mut extended = before.clone();
        extended[1].auras = crate::auras::Auras::EMPTY;
        extended[1].auras.apply(crate::auras::Aura {
            spell: blight,
            effect: 0,
            caster: 0,
            remaining_ticks: spec.duration_ticks + interval,
            amount: 0,
        });
        let late = |rule: &GainRule| gain(rule, &events, &extended, &[], &[], &[]);
        assert_eq!(late(&rule(T::OnDotTick, 1)), 1);
        assert_eq!(late(&second), 0);
    }

    /// `while_aura` and `unless_aura` split one trigger in two (Gravetide
    /// over Soulwither): one rule with the aura, the other without.
    #[test]
    fn gains_follow_the_fighters_own_auras() {
        let command = spell("test_command");
        let with = GainRule {
            while_aura: Some(command),
            ..rule(T::OnDotTick, 1)
        };
        let without = GainRule {
            unless_aura: Some(command),
            every_pulse: Some(2),
            ..rule(T::OnDotTick, 1)
        };
        let mut fighter = roster().remove(0);
        assert!(!applies(&with, &fighter));
        assert!(applies(&without, &fighter));
        fighter.auras.apply(crate::auras::Aura {
            spell: command,
            effect: 0,
            caster: 0,
            remaining_ticks: 10,
            amount: 0,
        });
        assert!(applies(&with, &fighter));
        assert!(!applies(&without, &fighter));
        assert!(applies(&rule(T::OnDotTick, 1), &fighter), "no filter");
    }

    #[test]
    fn completions_and_beats_come_from_the_tick_facts() {
        let completed = [(0, spell("pulse")), (1, spell("pulse")), (0, spell("mend"))];
        let beats = [(0, spell("mend"))];
        let at = |rule: &GainRule| gain(rule, &[], &roster(), &[], &completed, &beats);
        assert_eq!(at(&rule(T::OnSpellCompleted, 2)), 4);
        assert_eq!(at(&rule(T::OnBeat, 8)), 8);
        // The beat itself: another school in time is on it; the same school,
        // or an off-GCD spell, is not.
        let window = 90;
        let (on, beat) = step_beat(None, spell("test_cone"), window);
        assert!(!on);
        let (on, next) = step_beat(beat, spell("pulse"), window);
        assert!(on);
        assert_eq!(next.map(|beat| beat.school), spell("pulse").spell().school);
        let (on, _) = step_beat(next, spell("pulse"), window);
        assert!(!on);
        let (on, kept) = step_beat(next, spell("test_kick"), window);
        assert!(!on);
        assert_eq!(kept, next, "off the GCD it neither triggers nor resets");
        assert_eq!(step_beat(None, spell("test_cone"), 0), (false, None));
        // A spell exactly `window` ticks later is still on the beat; one a
        // tick later is not. The countdown runs on the spell's own tick too.
        let mut tempo = Tempo {
            beat: step_beat(None, spell("test_cone"), window).1,
            ..Tempo::IDLE
        };
        for _ in 0..window {
            tempo.count_down();
        }
        assert!(step_beat(tempo.beat, spell("pulse"), window).0);
        tempo.count_down();
        assert!(!step_beat(tempo.beat, spell("pulse"), window).0);
    }

    #[test]
    fn shares_count_on_a_grid_of_whole_percentages() {
        // 1% of 30,000 is 300.
        assert_eq!(shares_lost(30_000, 300, 30_000, 1), 1);
        assert_eq!(shares_lost(30_000, 299, 30_000, 1), 1, "crossing 100%");
        assert_eq!(shares_lost(29_999, 298, 30_000, 1), 0);
        // Two half shares add up to one.
        let half = shares_lost(29_850, 150, 30_000, 1);
        let other = shares_lost(29_700, 150, 30_000, 1);
        assert_eq!(half + other, 1);
        assert_eq!(shares_lost(30_000, 1_800, 30_000, 1), 6);
        assert_eq!(shares_lost(30_000, 1_800, 30_000, 2), 3);
        assert_eq!(shares_lost(100, 500, 30_000, 1), 0, "health never below 0");
        assert_eq!(shares_lost(30_000, 30_000, 30_000, 1), 100);
        assert_eq!(shares_lost(10, 5, 0, 1), 0);
    }

    #[test]
    fn tempo_counts_down_and_a_beat_ends_at_zero() {
        let school = School::new(0);
        let mut tempo = Tempo {
            holds: [3, 0, 1, 0],
            beat: Some(Beat {
                school,
                ticks_left: 2,
            }),
            combat: 0,
        };
        tempo.count_down();
        assert_eq!(tempo.holds, [2, 0, 0, 0]);
        assert_eq!(tempo.beat.map(|beat| beat.ticks_left), Some(1));
        tempo.count_down();
        assert_eq!(tempo.beat, None);
        assert_eq!(tempo.after(10).holds, [0; MAX_RESOURCES]);
        assert_eq!(Tempo::IDLE.after(u64::MAX), Tempo::IDLE);
    }
}
