//! A scripted rules scenario for slice 1.1 (ADR 0098): one fighter stuns
//! another three times inside the diminishing-returns window (full, then
//! diminished, then resisted), then casts the conditional test spell
//! `test_verdict` until its gate (target above 80% or below 20% health)
//! refuses it.
//!
//! It runs on the embedded data and the colosseum, both fighters of the
//! default (test) class, with no other input; every expected number is read
//! from the data, so retuning keeps the scenario's checks true.

use arena_sim::arena::{Arena, ArenaCommand, ArenaEvent, Rejection, Resisted, Source};
use arena_sim::data::CombatData;
use arena_sim::formulas::cc_duration_ticks;
use arena_sim::map::Layout;
use arena_sim::spells::SpellId;
use arena_sim::spells::{Control, SpellEffect};

/// The stun spell and the conditional spell the scenario casts.
pub const STUN_SPELL: &str = "clout";
pub const CONDITIONAL_SPELL: &str = "test_verdict";

/// How long the scenario may run before it is called stuck (45 s).
const MAX_TICKS: u64 = 45 * arena_sim::TICKS_PER_SECOND;

/// What one stun cast did to its target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StunOutcome {
    /// It landed for this many ticks.
    Landed { tick: u64, duration_ticks: u32 },
    /// Diminishing returns made the target immune.
    Resisted { tick: u64 },
}

/// What the conditional spell did, cast until its gate refused it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConditionalOutcome {
    /// Its hits, each with the target's health before it.
    pub hits: Vec<(u32, u32)>,
    /// Why the last cast was refused, once the gate no longer held (a
    /// failed condition travels as `InvalidTarget`).
    pub refused: Option<Rejection>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MechanicsReport {
    pub stuns: Vec<StunOutcome>,
    pub conditional: ConditionalOutcome,
    /// Every event, tick-tagged, for printing.
    pub log: Vec<(u64, ArenaEvent)>,
}

/// Runs the scenario on `layout` (two spawns of team 0's room are used, so
/// the fighters stand in range and in sight of each other).
pub fn run(layout: &Layout) -> Result<MechanicsReport, String> {
    let arena = Arena::practice(layout.clone(), 1).ok_or("no 1v1 practice arena")?;
    let spawns = layout.spawns(0);
    let [near, far, ..] = spawns[..] else {
        return Err("team 0's room needs two spawns".into());
    };
    let mut fighters = arena.fighters().to_vec();
    fighters[0].position = near;
    fighters[1].position = far;
    let mut arena =
        Arena::restore(layout.clone(), 0, fighters, None).ok_or("the placed fighters are valid")?;
    let stun = SpellId::named(STUN_SPELL);
    let verdict = SpellId::named(CONDITIONAL_SPELL);

    let mut log = Vec::new();
    let mut stuns = Vec::new();
    let mut hits = Vec::new();
    let mut refused = None;
    while arena.tick() < MAX_TICKS && refused.is_none() {
        let tick = arena.tick();
        // Stun whenever the spell is ready, three times; then the verdict
        // whenever the GCD allows.
        let caster = &arena.fighters()[0];
        let spell = if stuns.len() < 3 { stun } else { verdict };
        let ready = caster.cooldowns[spell.index()] == 0
            && caster.gcd_remaining == 0
            && caster.active_cast.is_none();
        let commands: Vec<ArenaCommand> = ready
            .then_some(ArenaCommand::Cast {
                actor: 0,
                spell,
                target: Some(1),
            })
            .into_iter()
            .collect();
        let health = arena.fighters()[1].health;
        for event in arena.step(&commands) {
            match event {
                ArenaEvent::ControlApplied {
                    target: 1,
                    spell,
                    duration_ticks,
                    ..
                } if spell == stun => stuns.push(StunOutcome::Landed {
                    tick,
                    duration_ticks,
                }),
                ArenaEvent::ControlResisted {
                    target: 1,
                    spell,
                    reason: Resisted::Diminished,
                    ..
                } if spell == stun => stuns.push(StunOutcome::Resisted { tick }),
                ArenaEvent::Hit {
                    target: 1,
                    damage,
                    source: Source::Spell(spell),
                    ..
                } if spell == verdict => hits.push((health, damage)),
                ArenaEvent::Rejected { actor: 0, reason } => refused = Some(reason),
                _ => {}
            }
            log.push((tick, event));
        }
    }
    Ok(MechanicsReport {
        stuns,
        conditional: ConditionalOutcome { hits, refused },
        log,
    })
}

/// Checks a report against the data: stuns at the DR steps (full, the
/// second step, then resisted) and the verdict's first hit at its
/// above-threshold branch with the class passive, the second refused by its
/// gate.
pub fn check(report: &MechanicsReport) -> Result<(), String> {
    let data = CombatData::embedded();
    let rules = data.rules();
    let stun = SpellId::named(STUN_SPELL).spell();
    let full = stun
        .leaves()
        .into_iter()
        .find_map(|effect| match *effect {
            SpellEffect::CrowdControl {
                control: Control::Stun,
                duration_ticks,
                ..
            } => Some(duration_ticks),
            _ => None,
        })
        .ok_or("the stun spell stuns")?;
    let expected: Vec<Option<u32>> = (0..3)
        .map(|prior| Some(cc_duration_ticks(rules, full, prior)).filter(|&t| t > 0))
        .collect();
    let seen: Vec<Option<u32>> = report
        .stuns
        .iter()
        .map(|outcome| match *outcome {
            StunOutcome::Landed { duration_ticks, .. } => Some(duration_ticks),
            StunOutcome::Resisted { .. } => None,
        })
        .collect();
    if seen != expected {
        return Err(format!("stuns {seen:?}, the data gives {expected:?}"));
    }
    // Each verdict hit its above-80% branch, the class passive applied;
    // the cast after the target fell to 80% or below was refused.
    let verdict = SpellId::named(CONDITIONAL_SPELL);
    let Some(SpellEffect::Conditional { effects, .. }) = verdict.spell().effects.first() else {
        return Err("the verdict leads with a conditional".into());
    };
    let Some(SpellEffect::Damage {
        amount, categories, ..
    }) = effects.first()
    else {
        return Err("the verdict's branch deals damage".into());
    };
    let class = arena_sim::classes::Class::DEFAULT;
    let expected = arena_sim::spells::class_kit(class).passives.damage(
        verdict,
        categories.as_slice(),
        *amount,
    );
    let max = arena_sim::arena::max_health(class);
    let hits = &report.conditional.hits;
    if hits.is_empty() || hits.iter().any(|&(_, damage)| damage != expected) {
        return Err(format!(
            "verdict hits {hits:?}, the data gives {expected} each"
        ));
    }
    if hits.iter().any(|&(health, _)| health * 100 <= max * 80) {
        return Err(format!("a verdict hit at 80% health or below: {hits:?}"));
    }
    if report.conditional.refused != Some(Rejection::InvalidTarget) {
        return Err(format!(
            "the last verdict was {:?}, not refused by its gate",
            report.conditional.refused
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mechanics_scenario_diminishes_stuns_and_gates_the_verdict() {
        let layout = arena_map::colosseum().layout;
        let report = run(&layout).unwrap();
        check(&report).unwrap();
        // The third stun lands inside the window of the second.
        let ticks: Vec<u64> = report
            .stuns
            .iter()
            .map(|outcome| match *outcome {
                StunOutcome::Landed { tick, .. } | StunOutcome::Resisted { tick } => tick,
            })
            .collect();
        let window = arena_sim::data::ticks(
            CombatData::embedded()
                .rules()
                .diminishing_returns
                .reset_window_ms,
        );
        assert!(u64::from(window) > ticks[2] - ticks[1], "{ticks:?}");
        // Deterministic: a second run is the same.
        assert_eq!(run(&layout).unwrap(), report);
    }
}
