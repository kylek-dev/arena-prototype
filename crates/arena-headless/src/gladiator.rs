//! The Gladiator's headless scenario (Phase 3 step b of
//! planning/CLASS-KITS-PLAN.md, docs/classes/gladiator.md): a scripted
//! Gladiator against a fixed opponent, the default test class, playing the
//! kit's gameplay loop from its class file. The two walk out of their
//! rooms; the Gladiator opens with Headlong, its attack input (ADR 0125:
//! the greatsword engages), Sweeping Cut and Decapitate's opener (its upper window); Grit
//! takes the opponent's Pulse; Serrated Draw; Pommel Crack stops the
//! opponent's Rift Bolt; Skull Ringer into a stunned Crowd-Pleaser;
//! Victor's Draught heals once the opponent's Pulses have taken at least a
//! Draught's worth of health; Broadside knocks it
//! back; Roar of the Stands, then Vaulting Strike lands on it with damage;
//! Heel Cutter, Millwheel, and Sweeping Cuts until Decapitate finishes it
//! in its lower window (once its lower blow kills). While a step waits for Momentum the Gladiator presses
//! Sweeping Cut, its builder; its weapon swings throughout, and it walks
//! back into reach when out of it. Through the middle of the script the
//! opponent mends itself below half health, so it lives to the finish.
//!
//! The Gladiator is playable since its bots play its kit (step c, ADR
//! 0126), so the scenario seats it as a match does. It runs on the embedded data and the colosseum
//! with no other input, deterministically, and the check reads every
//! number from the data, so retuning keeps it true.

use arena_sim::arena::{
    Arena, ArenaCommand, ArenaEvent, Combatant, InterruptReason, Position, Source,
};
use arena_sim::classes::{Class, Resource};
use arena_sim::map::Layout;
use arena_sim::spells::{Control, SpellCondition, SpellEffect, SpellId};

pub const GLADIATOR: Class = Class::Gladiator;
/// The fixed opponent: the default test class (a caster: its attack input
/// casts its basic spell, Pulse).
pub const OPPONENT: Class = Class::Test;

/// How long the scenario may run before it is called stuck (120 s).
const MAX_TICKS: u64 = 120 * arena_sim::TICKS_PER_SECOND;
/// Headlong is pressed once the two are this close (within its range).
const CHARGE_AT_MM: i64 = 18_000;
/// The opponent walks out of its room until this far from the centre line.
const OPPONENT_STOPS_Z: i32 = -10_000;

/// One step of the Gladiator's script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Cast(&'static str),
    /// The attack input at the opponent (ADR 0125).
    Attack,
    /// Vaulting Strike at a point beside the opponent.
    Vault,
    /// Sweeping Cuts and swings until Decapitate finishes the opponent.
    Finish,
}

/// The script, in order.
pub const SCRIPT: [Step; 16] = [
    Step::Cast("headlong"),
    Step::Attack,
    Step::Cast("sweeping_cut"),
    Step::Cast("decapitate"),
    Step::Cast("grit"),
    Step::Cast("serrated_draw"),
    Step::Cast("pommel_crack"),
    Step::Cast("skull_ringer"),
    Step::Cast("crowd_pleaser"),
    Step::Cast("victors_draught"),
    Step::Cast("broadside"),
    Step::Cast("roar_of_the_stands"),
    Step::Vault,
    Step::Cast("heel_cutter"),
    Step::Cast("millwheel"),
    Step::Finish,
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GladiatorReport {
    /// The tick each script step was accepted, in order.
    pub steps: Vec<(u64, Step)>,
    /// Momentum Headlong granted, and how far from the opponent it ended.
    pub headlong_momentum: u32,
    pub headlong_gap_mm: i64,
    /// The Gladiator's weapon engaged with the opponent by its attack input.
    pub engaged: bool,
    /// Its swings that struck the opponent.
    pub swings: u32,
    /// Decapitate's opener blow.
    pub opener: u32,
    /// The opponent's Pulse under Grit.
    pub pulse_under_grit: u32,
    /// The opponent's Rift Bolt stopped by Pommel Crack.
    pub interrupted: bool,
    /// Skull Ringer's stun landed, and Crowd-Pleaser's blow into it.
    pub stunned: bool,
    pub crowd_pleaser: u32,
    /// Victor's Draught's heal at once.
    pub draught: u32,
    /// The opponent knocked back by Broadside.
    pub knocked_back: bool,
    /// Vaulting Strike's landing blow during Roar of the Stands.
    pub vault: u32,
    /// The opponent slowed by Heel Cutter when Millwheel started.
    pub slowed: bool,
    /// Millwheel's pulses that struck the opponent.
    pub millwheel: u32,
    /// The killing blow's tick and source, if the opponent fell.
    pub died: Option<(u64, Option<Source>)>,
    /// The final state hash, for the replay check.
    pub hash: u64,
    /// Every event, tick-tagged, for printing.
    pub log: Vec<(u64, ArenaEvent)>,
}

fn spell(key: &str) -> SpellId {
    SpellId::named(key)
}

fn momentum(fighter: &Combatant) -> u32 {
    fighter.resource(Resource::Momentum)
}

fn distance(a: Position, b: Position) -> i64 {
    (a.distance_squared(b) as f64).sqrt() as i64
}

/// Whether the Gladiator may press `key` at `target` now.
fn ready(arena: &Arena, key: &str, target: usize) -> bool {
    let me = &arena.fighters()[0];
    let def = spell(key).spell();
    me.active_cast.is_none()
        && me.cooldown_remaining(spell(key)) == 0
        && (me.gcd_remaining == 0 || def.gcd == arena_sim::spells::GcdType::OffGcd)
        && arena.can_cast(0, spell(key), Some(target)).is_ok()
}

/// Decapitate's lower health window, from its cast conditions.
fn lower_window() -> u32 {
    fn scan(conditions: &[SpellCondition]) -> Option<u32> {
        conditions.iter().find_map(|condition| match condition {
            SpellCondition::TargetHealthBelow(percent) => Some(u32::from(*percent)),
            SpellCondition::Any(inner) | SpellCondition::All(inner) => scan(inner),
            _ => None,
        })
    }
    scan(&spell("decapitate").spell().conditions).expect("Decapitate has a lower window")
}

fn pool_percent(arena: &Arena, unit: usize, percent: u32) -> u32 {
    arena.fighters()[unit].max_health() * percent / 100
}

/// The Gladiator's command this tick for `step`, if it presses it, and
/// whether a press of `step` itself (else a filler) was sent.
fn press(arena: &Arena, step: Step) -> Option<(ArenaCommand, bool)> {
    let me = &arena.fighters()[0];
    let opponent = &arena.fighters()[1];
    let cast = |key: &'static str, target: usize| ArenaCommand::Cast {
        actor: 0,
        spell: spell(key),
        target: Some(target),
    };
    let target_of = |key: &str| match spell(key).spell().target {
        arena_sim::spells::SpellTarget::SelfTarget => 0,
        _ => 1,
    };
    let filler = || ready(arena, "sweeping_cut", 1).then(|| (cast("sweeping_cut", 1), false));
    match step {
        Step::Attack => arena.can_attack(0, 1).is_ok().then_some((
            ArenaCommand::Attack {
                actor: 0,
                target: 1,
            },
            true,
        )),
        Step::Cast("headlong") => (distance(me.position, opponent.position) <= CHARGE_AT_MM
            && ready(arena, "headlong", 1))
        .then(|| (cast("headlong", 1), true)),
        Step::Cast("pommel_crack") => {
            if opponent.active_cast.is_some() && ready(arena, "pommel_crack", 1) {
                Some((cast("pommel_crack", 1), true))
            } else {
                None
            }
        }
        // Enough Momentum for the stun and the Crowd-Pleaser after it.
        Step::Cast("skull_ringer") => {
            let both = spell("skull_ringer")
                .spell()
                .resource_costs
                .iter()
                .chain(&spell("crowd_pleaser").spell().resource_costs)
                .map(|cost| cost.amount)
                .sum::<u32>();
            if momentum(me) >= both && ready(arena, "skull_ringer", 1) {
                Some((cast("skull_ringer", 1), true))
            } else {
                filler()
            }
        }
        // Once the opponent's Pulses took a whole Draught's worth.
        Step::Cast("victors_draught") => {
            if me.max_health() - me.health >= draught_heal() && ready(arena, "victors_draught", 0) {
                Some((cast("victors_draught", 0), true))
            } else {
                filler()
            }
        }
        Step::Cast(key) => {
            let target = target_of(key);
            if ready(arena, key, target) {
                Some((cast(key, target), true))
            } else if key == "roar_of_the_stands" || key == "decapitate" {
                None
            } else {
                filler()
            }
        }
        Step::Vault => {
            let point = vault_point(me.position, opponent.position)?;
            (me.active_cast.is_none()
                && me.gcd_remaining == 0
                && me.cooldown_remaining(spell("vaulting_strike")) == 0
                && arena
                    .can_cast_at(0, spell("vaulting_strike"), point)
                    .is_ok())
            .then_some((
                ArenaCommand::CastAt {
                    actor: 0,
                    spell: spell("vaulting_strike"),
                    point,
                },
                true,
            ))
        }
        Step::Finish => {
            // Decapitate once the opponent is in its lower window and its
            // lower blow kills; the swings take it there.
            let finish = pool_percent(arena, 1, lower_window());
            if opponent.health < finish
                && opponent.health <= branch("decapitate", false)
                && ready(arena, "decapitate", 1)
            {
                Some((cast("decapitate", 1), true))
            } else if opponent.health > finish + damage_of("sweeping_cut").unwrap_or(0) {
                filler()
            } else {
                None
            }
        }
    }
}

/// A metre past the opponent on the line from the Gladiator, so the
/// landing area holds it; `None` while that point is nearer than Vaulting
/// Strike's minimum range.
fn vault_point(from: Position, opponent: Position) -> Option<Position> {
    let min = i64::from(spell("vaulting_strike").spell().min_range);
    let gap = distance(from, opponent).max(1);
    let scale = (gap + 1_000) as f64 / gap as f64;
    let point = Position {
        x: from.x + (f64::from(opponent.x - from.x) * scale) as i32,
        z: from.z + (f64::from(opponent.z - from.z) * scale) as i32,
    };
    (distance(from, point) > min).then_some(point)
}

/// Whether the opponent heals itself with Mend at `step`: after Pommel
/// Crack has had its Rift Bolt, until the finish.
fn mends(step: usize) -> bool {
    let after = SCRIPT
        .iter()
        .position(|&step| step == Step::Cast("pommel_crack"))
        .unwrap_or(0);
    step > after && step < SCRIPT.len() - 1
}

/// Axes from `from` toward `to`, for a move command.
fn toward(from: Position, to: Position) -> (i16, i16) {
    let gap = distance(from, to).max(1) as f64;
    (
        (f64::from(to.x - from.x) / gap * 1_000.0) as i16,
        (f64::from(to.z - from.z) / gap * 1_000.0) as i16,
    )
}

/// The amount of `key`'s first direct damage effect, or its conditional
/// blow's branch `then` (else `otherwise`).
fn damage_of(key: &str) -> Option<u32> {
    spell(key)
        .spell()
        .effects
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Damage { amount, .. } => Some(*amount),
            _ => None,
        })
}

fn branch(key: &str, then: bool) -> u32 {
    let first = |list: &[SpellEffect]| {
        list.iter().find_map(|effect| match effect {
            SpellEffect::Damage { amount, .. } => Some(*amount),
            _ => None,
        })
    };
    spell(key)
        .spell()
        .effects
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Conditional {
                effects, otherwise, ..
            } => first(if then { effects } else { otherwise }),
            _ => None,
        })
        .unwrap_or(0)
}

fn percent(key: &str, of: fn(&SpellEffect) -> Option<i16>) -> i64 {
    spell(key)
        .spell()
        .effects
        .iter()
        .find_map(of)
        .map_or(0, i64::from)
}

fn scaled(amount: u32, by: i64) -> u32 {
    (i64::from(amount) * (100 + by) / 100) as u32
}

/// Runs the scenario on `layout` (the colosseum's shape: rooms north and
/// south on the centre line, open floor between).
pub fn run(layout: &Layout) -> Result<GladiatorReport, String> {
    let mut arena =
        Arena::seated(layout.clone(), &[GLADIATOR, OPPONENT]).ok_or("no Gladiator match")?;
    let mut report = GladiatorReport::default();
    let mut step = 0;
    // The opponent's Pulses: once under Grit, and before the Draught.
    let mut pulses = [false; 2];
    let mut bolted = false;
    let mut rushing = false;
    while arena.tick() < MAX_TICKS && report.died.is_none() {
        let tick = arena.tick();
        let mut commands = Vec::new();
        let (me, opponent) = (&arena.fighters()[0], &arena.fighters()[1]);
        // Out of the rooms: the Gladiator walks until Headlong reaches,
        // the opponent a little way onto the floor.
        if step == 0 && distance(me.position, opponent.position) > CHARGE_AT_MM {
            commands.push(ArenaCommand::Move {
                actor: 0,
                x: 0,
                z: -1_000,
            });
        }
        // It faces the opponent, as its melee blows need (ADR 0167).
        commands.push(ArenaCommand::Face {
            actor: 0,
            facing: crate::policy::heading(me.position, opponent.position),
        });
        // After the opening it closes on the opponent when out of reach
        // (not while it casts, nor while it waits to vault).
        let reach = i64::from(
            arena_sim::data::CombatData::embedded()
                .rules()
                .melee_reach_mm,
        );
        let chases = step >= 2 && !matches!(SCRIPT.get(step), Some(Step::Vault));
        if chases
            && me.active_cast.is_none()
            && me.motion.is_none()
            && distance(me.position, opponent.position) > reach * 4 / 5
        {
            let (x, z) = toward(me.position, opponent.position);
            commands.push(ArenaCommand::Move { actor: 0, x, z });
        }
        // The opponent walks onto the floor only for the opening.
        if step == 0 && opponent.position.z < OPPONENT_STOPS_Z {
            commands.push(ArenaCommand::Move {
                actor: 1,
                x: 0,
                z: 1_000,
            });
        }
        let current = SCRIPT.get(step).copied();
        // The opponent: Pulse (its attack input) once under Grit, and before
        // the Draught until the Gladiator misses a Draught's worth; Rift Bolt
        // when Pommel Crack waits for a cast.
        let wants_pulse = match current {
            Some(Step::Cast("serrated_draw")) if !pulses[0] => Some(0),
            Some(Step::Cast("victors_draught")) if me.max_health() - me.health < draught_heal() => {
                Some(1)
            }
            _ => None,
        };
        if let Some(which) = wants_pulse
            && arena.can_attack(1, 0).is_ok()
        {
            commands.push(ArenaCommand::Attack {
                actor: 1,
                target: 0,
            });
            pulses[which] = true;
        } else if mends(step)
            && opponent.health < opponent.max_health() / 2
            && arena.can_cast(1, spell("mend"), Some(1)).is_ok()
        {
            // It keeps itself standing through the middle of the script.
            commands.push(ArenaCommand::Cast {
                actor: 1,
                spell: spell("mend"),
                target: Some(1),
            });
        } else if current == Some(Step::Cast("pommel_crack"))
            && !bolted
            && arena.can_cast(1, spell("rift_bolt"), Some(0)).is_ok()
        {
            commands.push(ArenaCommand::Cast {
                actor: 1,
                spell: spell("rift_bolt"),
                target: Some(0),
            });
            bolted = true;
        }
        let pressed = current.and_then(|current| press(&arena, current));
        let gladiator_before = arena.fighters()[0].clone();
        if let Some((command, _)) = pressed {
            commands.push(command);
        }
        let events = arena.step(&commands);
        for event in &events {
            report.log.push((tick, *event));
        }
        let refused = events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Rejected { actor: 0, .. }));
        if let (Some(current), Some((_, true))) = (current, pressed)
            && !refused
        {
            record(&mut report, &arena, &gladiator_before, current, &events);
            report.steps.push((tick, current));
            if current != Step::Finish {
                step += 1;
            }
        }
        observe(&mut report, &arena, &events, tick);
        // Headlong's stop, measured as its rush ends.
        rushing |= events.iter().any(|event| {
            matches!(
                event,
                ArenaEvent::Displaced { actor: 0, target: 0, spell: s, .. }
                    if *s == spell("headlong")
            )
        });
        if rushing && arena.fighters()[0].motion.is_none() {
            report.headlong_gap_mm =
                distance(arena.fighters()[0].position, arena.fighters()[1].position);
            rushing = false;
        }
    }
    report.hash = arena.state_hash();
    Ok(report)
}

/// What a step's own press did.
fn record(
    report: &mut GladiatorReport,
    arena: &Arena,
    before: &Combatant,
    step: Step,
    events: &[ArenaEvent],
) {
    let hit = |key: &str| {
        events
            .iter()
            .filter_map(|event| match *event {
                ArenaEvent::Hit {
                    actor: 0,
                    target: 1,
                    damage,
                    source: Source::Spell(s),
                    ..
                } if s == spell(key) => Some(damage),
                _ => None,
            })
            .sum::<u32>()
    };
    let me = &arena.fighters()[0];
    match step {
        Step::Cast("headlong") => {
            report.headlong_momentum = momentum(me).saturating_sub(momentum(before));
        }
        Step::Attack => {
            report.engaged = me
                .engaged
                .is_some_and(|engaged| engaged.actor == 1 && engaged.chosen);
        }
        Step::Cast("decapitate") => report.opener = hit("decapitate"),
        Step::Cast("pommel_crack") => {
            report.interrupted = events.iter().any(|event| {
                matches!(
                    event,
                    ArenaEvent::CastInterrupted {
                        actor: 1,
                        reason: InterruptReason::Interrupted,
                        ..
                    }
                )
            });
        }
        Step::Cast("skull_ringer") => {
            report.stunned = events.iter().any(|event| {
                matches!(
                    event,
                    ArenaEvent::ControlApplied {
                        actor: 0,
                        target: 1,
                        control: Control::Stun,
                        ..
                    }
                )
            });
        }
        Step::Cast("crowd_pleaser") => report.crowd_pleaser = hit("crowd_pleaser"),
        Step::Cast("victors_draught") => {
            report.draught = events
                .iter()
                .filter_map(|event| match *event {
                    ArenaEvent::Healed {
                        actor: 0,
                        target: 0,
                        amount,
                        source: Source::Spell(s),
                        ..
                    } if s == spell("victors_draught") => Some(amount),
                    _ => None,
                })
                .sum();
        }
        Step::Cast("millwheel") => {
            report.slowed = arena.fighters()[1]
                .auras
                .iter()
                .any(|aura| aura.spell == spell("heel_cutter"));
        }
        _ => {}
    }
}

/// What every tick shows: swings, the opponent's Pulse under Grit, the
/// knockback, the vault's landing, Millwheel's pulses, the death.
fn observe(report: &mut GladiatorReport, arena: &Arena, events: &[ArenaEvent], tick: u64) {
    for event in events {
        match *event {
            ArenaEvent::Hit {
                actor: 0,
                target: 1,
                source: Source::AutoAttack,
                ..
            } => report.swings += 1,
            ArenaEvent::Hit {
                actor: 1,
                target: 0,
                damage,
                source: Source::Spell(s),
                ..
            } if s == SpellId::attack()
                && arena.fighters()[0]
                    .auras
                    .iter()
                    .any(|aura| aura.spell == spell("grit"))
                && report.pulse_under_grit == 0 =>
            {
                report.pulse_under_grit = damage;
            }
            ArenaEvent::Displaced {
                actor: 0,
                target: 1,
                spell: s,
                ..
            } if s == spell("broadside") => report.knocked_back = true,
            ArenaEvent::Hit {
                actor: 0,
                target: 1,
                damage,
                source: Source::Spell(s),
                ..
            } if s == spell("vaulting_strike") => report.vault += damage,
            ArenaEvent::Hit {
                actor: 0,
                target: 1,
                source: Source::Spell(s),
                ..
            } if s == spell("millwheel") => report.millwheel += 1,
            ArenaEvent::Died {
                actor: 1, source, ..
            } => report.died = Some((tick, source)),
            _ => {}
        }
    }
}

/// The scenario's expectations, every number read from the data.
pub fn check(report: &GladiatorReport) -> Result<(), String> {
    let pressed: Vec<Step> = report.steps.iter().map(|&(_, step)| step).collect();
    let script_done = SCRIPT[..SCRIPT.len() - 1]
        .iter()
        .all(|step| pressed.contains(step));
    if !script_done {
        return Err(format!("the script stopped: steps {pressed:?}"));
    }
    let headlong = spell("headlong")
        .spell()
        .effects
        .iter()
        .map(|effect| match effect {
            SpellEffect::GainResource { amount, .. } => *amount,
            _ => 0,
        })
        .sum::<u32>();
    if report.headlong_momentum != headlong {
        return Err(format!(
            "Headlong granted {} Momentum, not {headlong}",
            report.headlong_momentum
        ));
    }
    let reach = i64::from(
        arena_sim::data::CombatData::embedded()
            .rules()
            .melee_reach_mm,
    );
    if report.headlong_gap_mm == 0 || report.headlong_gap_mm > reach {
        return Err(format!(
            "Headlong stopped {} mm away, beyond melee reach",
            report.headlong_gap_mm
        ));
    }
    if !report.engaged || report.swings == 0 {
        return Err(format!(
            "the attack input engaged {}; {} swings",
            report.engaged, report.swings
        ));
    }
    if report.opener != branch("decapitate", true) {
        return Err(format!("Decapitate's opener dealt {}", report.opener));
    }
    let grit = percent("grit", |effect| match effect {
        SpellEffect::DamageTaken { percentage, .. } => Some(*percentage),
        _ => None,
    });
    let pulse = SpellId::attack().spell().damage();
    if report.pulse_under_grit != scaled(pulse, grit) {
        return Err(format!(
            "Pulse under Grit dealt {}, not {}",
            report.pulse_under_grit,
            scaled(pulse, grit)
        ));
    }
    if !report.interrupted || !report.stunned {
        return Err(format!(
            "Pommel Crack interrupted {}; Skull Ringer stunned {}",
            report.interrupted, report.stunned
        ));
    }
    if report.crowd_pleaser != branch("crowd_pleaser", true) {
        return Err(format!(
            "Crowd-Pleaser into the stun dealt {}",
            report.crowd_pleaser
        ));
    }
    let heal = draught_heal();
    if report.draught != heal {
        return Err(format!(
            "Victor's Draught healed {} at once",
            report.draught
        ));
    }
    let roar = percent("roar_of_the_stands", |effect| match effect {
        SpellEffect::DamageDone { percentage, .. } => Some(*percentage),
        _ => None,
    });
    let vault = scaled(branch("vaulting_strike", true), roar);
    if !report.knocked_back || report.vault != vault {
        return Err(format!(
            "Broadside knocked back {}; Vaulting Strike dealt {}, not {vault}",
            report.knocked_back, report.vault
        ));
    }
    let pulses = spell("millwheel")
        .spell()
        .channel
        .as_ref()
        .map_or(0, |channel| channel.pulses);
    if !report.slowed || report.millwheel != pulses {
        return Err(format!(
            "slowed {}; Millwheel struck {} of {pulses} pulses",
            report.slowed, report.millwheel
        ));
    }
    match report.died {
        Some((_, Some(Source::Spell(s)))) if s == spell("decapitate") => Ok(()),
        other => Err(format!(
            "the opponent's end: {other:?}, not Decapitate in its lower window"
        )),
    }
}

/// Victor's Draught's heal at once, from the data.
fn draught_heal() -> u32 {
    spell("victors_draught")
        .spell()
        .effects
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Heal { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_gladiator_scenario_holds_and_replays() {
        let layout = arena_map::colosseum().layout;
        let report = super::run(&layout).unwrap();
        super::check(&report).unwrap();
        assert_eq!(super::run(&layout).unwrap(), report);
    }
}
