//! A scripted rules scenario for slice 1.16 (ADR 0119): a 2v2 of the
//! default class on the colosseum with a 15 s preparation phase. The
//! shared bot policy plays every seat, told the phase's length as a world
//! server tells it: behind the closed gates each bot buffs itself with the
//! spells the phase allows, spends no cooldown longer than the global
//! cooldown and tries nothing harmful, every unit stays in
//! its start room's gated region, nobody is hit, and a Pulse at an enemy
//! is refused as `Preparation`. As the gates open every player's cooldowns,
//! resources and health are back at their start, and the short buffs cast
//! in the phase end (only long buffs carry); then the bots leave their
//! rooms to fight.
//!
//! It runs on the embedded data and the colosseum with no other input; the
//! phase's length is fixed here (servers play the data's), so retuning the
//! data keeps it true.

use arena_sim::arena::{Arena, ArenaEvent, Rejection, Resources};
use arena_sim::classes::Class;
use arena_sim::map::Layout;
use arena_sim::spells::SpellId;

use crate::policy::{Memory, Rng, decide};

/// Everyone plays the default class, as bots do.
pub const CLASS: Class = Class::DEFAULT;
/// The phase the scenario plays: 15 s.
pub const PREPARATION_TICKS: u64 = 15 * arena_sim::TICKS_PER_SECOND;
/// Ticks the scenario plays once the gates are open.
const AFTER_TICKS: u64 = 10 * arena_sim::TICKS_PER_SECOND;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PreparationReport {
    /// The phase's length in ticks ([`PREPARATION_TICKS`]).
    pub preparation_ticks: u64,
    /// Every spell a bot completed or whose aura it landed in the phase:
    /// `(tick, actor, spell)`.
    pub cast: Vec<(u64, usize, SpellId)>,
    /// Refusals of the bots' own intents in the phase, by reason.
    pub refused: Vec<Rejection>,
    /// Why a Pulse at an enemy in the phase was refused.
    pub pulse_refused: Option<Rejection>,
    /// Units seen outside their start room's gated region in the phase.
    pub escaped: Vec<(u64, usize)>,
    /// Blows landed in the phase.
    pub hits: usize,
    /// Whether, as the round started, every player's cooldowns were ready
    /// and its health and resources at their start.
    pub reset: bool,
    /// Auras cast in the phase still held as the round started.
    pub kept: usize,
    /// Of those, the ones that should have ended (not long buffs).
    pub short_kept: usize,
    /// Auras the round's start ended (short buffs cast in the phase).
    pub ended_at_round: usize,
    /// Players that left their start room once the gates opened.
    pub left_rooms: usize,
    /// Every event, tick-tagged, for printing.
    pub log: Vec<(u64, ArenaEvent)>,
}

/// Runs the scenario on `layout` (it must have its start rooms).
pub fn run(layout: &Layout) -> Result<PreparationReport, String> {
    let length = PREPARATION_TICKS;
    let mut arena = Arena::seated(layout.clone(), &[CLASS; 4])
        .ok_or("no 2v2 of the default class")?
        .with_preparation(length)
        .ok_or("the data's phase is out of bounds")?;
    let mut report = PreparationReport {
        preparation_ticks: length,
        ..PreparationReport::default()
    };
    let gates: Vec<_> = arena
        .fighters()
        .iter()
        .map(|fighter| {
            layout
                .room_holding(fighter.position)
                .map(|room| layout.gated_region(room))
                .ok_or("a player starts outside every room")
        })
        .collect::<Result<_, _>>()?;
    let mut rng = Rng::new(7);
    let mut memories: [Memory; 4] = std::array::from_fn(|_| Memory {
        preparation_ticks: length,
        ..Memory::default()
    });
    report.pulse_refused = arena.can_cast(0, SpellId::attack(), Some(1)).err();
    while arena.tick() < length + AFTER_TICKS && arena.result().is_none() {
        let tick = arena.tick();
        let inputs: Vec<_> = (0..4)
            .map(|actor| {
                decide(
                    actor,
                    tick,
                    arena.fighters(),
                    &mut rng,
                    &mut memories[actor],
                )
            })
            .collect();
        let events = arena.advance(&inputs);
        let preparing = tick < length;
        for event in &events {
            match *event {
                // An instant buff lands with no completion event: its
                // aura shows it.
                ArenaEvent::CastCompleted { actor, spell, .. }
                | ArenaEvent::AuraApplied { actor, spell, .. }
                    if preparing && actor < 4 =>
                {
                    report.cast.push((tick, actor, spell));
                }
                ArenaEvent::Rejected { reason, .. } if preparing => report.refused.push(reason),
                ArenaEvent::Hit { .. } if preparing => report.hits += 1,
                ArenaEvent::AuraRemoved {
                    reason: arena_sim::arena::AuraRemoval::Expired,
                    ..
                } if tick + 1 == length => report.ended_at_round += 1,
                _ => {}
            }
        }
        report
            .log
            .extend(events.into_iter().map(|event| (tick, event)));
        if preparing {
            for (actor, gate) in gates.iter().enumerate() {
                if !gate.contains(arena.fighters()[actor].position) {
                    report.escaped.push((tick, actor));
                }
            }
        }
        if arena.tick() == length {
            let players = &arena.fighters()[..4];
            report.reset = players.iter().all(|fighter| {
                fighter.cooldowns.iter().all(|&cd| cd == 0)
                    && fighter.health == fighter.max_health()
                    && fighter.resources == Resources::start(fighter.class)
            });
            report.kept = players
                .iter()
                .flat_map(|fighter| fighter.auras.iter())
                .filter(|aura| {
                    report
                        .cast
                        .iter()
                        .any(|&(_, actor, spell)| aura.caster == actor && aura.spell == spell)
                })
                .count();
            let carry_min = arena_sim::data::CombatData::embedded()
                .rules()
                .round
                .carry_min_ticks();
            report.short_kept = players
                .iter()
                .flat_map(|fighter| fighter.auras.iter())
                .filter(|aura| !arena_sim::arena::carries_into_the_round(aura, carry_min))
                .count();
        }
    }
    report.left_rooms = arena.fighters()[..4]
        .iter()
        .filter(|fighter| layout.room_holding(fighter.position).is_none())
        .count();
    Ok(report)
}

/// Checks the report against the rules.
pub fn check(report: &PreparationReport) -> Result<(), String> {
    if report.preparation_ticks == 0 {
        return Err("the scenario played no preparation phase".into());
    }
    let casters: std::collections::BTreeSet<usize> =
        report.cast.iter().map(|&(_, actor, _)| actor).collect();
    if casters.len() < 4 {
        return Err(format!(
            "only bots {casters:?} buffed in the phase: {:?}",
            report.cast
        ));
    }
    if let Some(&(_, actor, spell)) = report
        .cast
        .iter()
        .find(|(_, _, spell)| !spell.spell().friendly_only())
    {
        return Err(format!("bot {actor} cast {spell:?} in the phase"));
    }
    // A cooldown spent behind the gates is wasted (ADR 0119): bots keep
    // every spell whose cooldown outlasts the global cooldown.
    let gcd = arena_sim::spells::calculate_gcd_ticks(arena_sim::arena::ARENA_HASTE_PERCENTAGE, 100);
    if let Some(&(_, actor, spell)) = report
        .cast
        .iter()
        .find(|(_, _, spell)| spell.spell().cooldown_ticks > gcd)
    {
        return Err(format!(
            "bot {actor} spent {spell:?}, a long cooldown, in the phase"
        ));
    }
    if report.refused.contains(&Rejection::Preparation) {
        return Err(format!(
            "a bot tried a spell the phase refuses: {:?}",
            report.refused
        ));
    }
    if report.pulse_refused != Some(Rejection::Preparation) {
        return Err(format!(
            "Pulse at an enemy in the phase: {:?}, expected Preparation",
            report.pulse_refused
        ));
    }
    if !report.escaped.is_empty() {
        return Err(format!("units left their rooms: {:?}", report.escaped));
    }
    if report.hits > 0 {
        return Err(format!("{} blow(s) landed in the phase", report.hits));
    }
    if !report.reset {
        return Err("the round started without the resets".into());
    }
    // Only long buffs carry into the round (the user's decision
    // 2026-12-13); the default class's buffs are short, so the ones still
    // up end as the gates open.
    if report.short_kept > 0 {
        return Err(format!(
            "{} short aura(s) carried into the round",
            report.short_kept
        ));
    }
    if report.ended_at_round == 0 {
        return Err("no buff cast in the phase ended as the gates opened".into());
    }
    if report.left_rooms == 0 {
        return Err("no bot left its room once the gates opened".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_preparation_scenario_holds_on_the_colosseum() {
        let report = run(&arena_map::colosseum().layout).expect("the scenario runs");
        check(&report).expect("the scenario checks");
    }
}
