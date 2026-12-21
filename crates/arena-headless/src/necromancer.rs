//! The Necromancer's headless scenario (Phase 3 step b of
//! planning/CLASS-KITS-PLAN.md, docs/classes/necromancer.md): a scripted
//! Necromancer against a fixed opponent, the default test class, using
//! every ability of its kit. A resting ally of the default class walks out
//! to stand behind it for Grave Wardens, and the opponent's partner walks
//! out to mend the opponent until the finish, so it outlives the army.
//!
//! **Opener.** The Necromancer walks out to bolt range and presses its
//! attack input (Pallid Bolt), then Soulwither, Hollow Brand and Weight of
//! Years. **Trade.** Rend the Ward strips the opponent's Bulwark for a
//! Soul; Hush of the Grave stops its Rift Bolt; Choir of the Unburied
//! fears it, Gravemire roots it at its feet, Dread Visitation fears it
//! again; Ashen Flight breaks its Thornbind; Funeral March its Hobble;
//! Stitch the Vessel mends what its Blight burnt; Grave Wardens raise a
//! Ghoul beside the ally (it has none yet) to guard it; Sealed Phylactery
//! seals the Necromancer and a second press ends it. **Army.** Gravetide
//! raises two Ghouls, Reaper's Crescent at least two more, Unleash the
//! Starved sends them all at the opponent, Hollow Brand goes on again for
//! their claws to keep up, Clutching Dead stuns it longer
//! with one beside it, Requiem Spike, Carrion Bloom bursts a Ghoul and
//! Ossuary Mantle eats the rest for a larger shield. **Finish.** Spike,
//! Soulwither and bolts until the opponent falls. Ledger of Souls tears a
//! Soul from Soulwither's pulses, and the Hollow Host's claws keep Hollow
//! Brand up. While a step waits the Necromancer bolts (its builder) where
//! the step needs Suffering or Souls; until the finish the opponent mends
//! itself below half health and its partner mends it below 60%.
//!
//! It runs on the embedded data and the colosseum with no other input,
//! deterministically, and the check reads every number from the data, so
//! retuning keeps it true.

use arena_sim::arena::{
    Arena, ArenaCommand, ArenaEvent, Combatant, Despawn, InterruptReason, Position, Source,
};
use arena_sim::classes::{Class, Resource};
use arena_sim::map::Layout;
use arena_sim::spells::{
    Control, GcdType, SpellCondition, SpellEffect, SpellId, SpellTarget, SummonId,
};
use arena_sim::summons::Order;

pub const NECROMANCER: Class = Class::Necromancer;
/// The fixed opponent: the default test class (a caster with a shield, a
/// cast to interrupt, a root, a slow and a damage over time).
pub const OPPONENT: Class = Class::Test;

/// The Necromancer (0), the opponent (1), the Necromancer's resting ally
/// (2) and the opponent's partner (3), which walks out behind the opponent
/// to mend it until the finish.
const SEATS: [Class; 4] = [NECROMANCER, OPPONENT, OPPONENT, OPPONENT];
const ME: usize = 0;
const FOE: usize = 1;
const ALLY: usize = 2;
const PARTNER: usize = 3;

/// How long the scenario may run before it is called stuck (150 s).
const MAX_TICKS: u64 = 150 * arena_sim::TICKS_PER_SECOND;
/// The opponent walks out of its room until this far from the centre line.
const OPPONENT_STOPS_Z: i32 = -8_000;
/// The Necromancer walks toward the opponent until this near: within its
/// cone, its wail and every range of its kit.
const STAND_MM: i64 = 6_500;
/// The ally walks out until this near the Necromancer.
const ALLY_STOPS_MM: i64 = 6_000;
/// The opponent's partner walks out until this near the opponent.
const PARTNER_STOPS_MM: i64 = 9_000;

/// One step of the Necromancer's script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// `key` at its natural target: the Necromancer for a self ability,
    /// the ally for an ally's, else the opponent.
    Cast(&'static str),
    /// The attack input at the opponent (ADR 0125): Pallid Bolt.
    Attack,
    /// Gravemire at the opponent's feet.
    Gravemire,
    /// Sealed Phylactery pressed again, ending the seal.
    Unseal,
    /// Spike, Soulwither and bolts until the opponent falls.
    Finish,
}

/// The script, in order.
pub const SCRIPT: [Step; 26] = [
    // Opener.
    Step::Attack,
    Step::Cast("soulwither"),
    Step::Cast("hollow_brand"),
    Step::Cast("weight_of_years"),
    // Trade.
    Step::Cast("rend_the_ward"),
    Step::Cast("hush_of_the_grave"),
    Step::Cast("choir_of_the_unburied"),
    Step::Gravemire,
    Step::Cast("dread_visitation"),
    Step::Cast("ashen_flight"),
    Step::Cast("funeral_march"),
    Step::Cast("stitch_the_vessel"),
    Step::Cast("grave_wardens"),
    Step::Cast("sealed_phylactery"),
    Step::Unseal,
    // Army.
    Step::Cast("gravetide"),
    Step::Cast("reapers_crescent"),
    Step::Cast("unleash_the_starved"),
    Step::Cast("hollow_brand"),
    Step::Cast("clutching_dead"),
    Step::Cast("requiem_spike"),
    Step::Cast("carrion_bloom"),
    Step::Cast("ossuary_mantle"),
    // Finish.
    Step::Cast("soulwither"),
    Step::Cast("requiem_spike"),
    Step::Finish,
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NecromancerReport {
    /// The tick each script step was accepted, in order.
    pub steps: Vec<(u64, Step)>,
    /// The attack input's Pallid Bolt: its blow and its Suffering.
    pub bolt: (u32, u32),
    /// Souls torn from Soulwither's pulses (Ledger of Souls).
    pub pulse_souls: u32,
    /// Hollow Brand refreshed by a Ghoul's claw (the Hollow Host).
    pub brand_kept: bool,
    /// Weight of Years' slow on the opponent, in percent of its speed.
    pub weighed: i32,
    /// Rend the Ward took the Bulwark, the Souls it gained and the room
    /// there was for them.
    pub rent: (bool, u32, u32),
    /// The opponent's Rift Bolt stopped by Hush of the Grave.
    pub hushed: bool,
    /// Choir of the Unburied's fear, Gravemire's root and Dread
    /// Visitation's fear on the opponent.
    pub choir: bool,
    pub mired: bool,
    pub dread: bool,
    /// The opponent's Thornbind broken by Ashen Flight, its Hobble by
    /// Funeral March (and the march's haste held).
    pub flown: bool,
    pub marched: bool,
    /// Stitch the Vessel's heal.
    pub stitched: u32,
    /// Grave Wardens' Ghoul risen and guarding the ally.
    pub wardens: (u32, bool),
    /// Sealed Phylactery held after its press, gone after the second.
    pub sealed: (bool, bool),
    /// Ghouls risen by Gravetide and Reaper's Crescent.
    pub tide: u32,
    pub crescent: u32,
    /// Ghouls under Unleash the Starved's attack order on the opponent.
    pub unleashed: u32,
    /// Clutching Dead's stun, ticks.
    pub clutched: u32,
    /// Requiem Spike's first blow.
    pub spike: u32,
    /// Carrion Bloom's burst and the Ghoul it consumed.
    pub bloom: (u32, bool),
    /// Ossuary Mantle's shield and the Ghouls it ate.
    pub mantle: (u32, u32),
    /// Ghoul claws on the opponent.
    pub claws: u32,
    /// The opponent's fall: its tick, killer and source.
    pub died: Option<(u64, Option<usize>, Option<Source>)>,
    /// The final state hash, for the replay check.
    pub hash: u64,
}

fn spell(key: &str) -> SpellId {
    SpellId::named(key)
}

fn ghoul() -> SummonId {
    SummonId::named("ghoul").expect("the Necromancer's Ghoul")
}

fn distance(a: Position, b: Position) -> i64 {
    (a.distance_squared(b) as f64).sqrt() as i64
}

fn holds(fighter: &Combatant, key: &str) -> bool {
    fighter.auras.iter().any(|aura| aura.spell == spell(key))
}

fn effects(key: &str) -> &'static [SpellEffect] {
    &spell(key).spell().effects
}

/// The unit `key` is cast at.
fn target_of(key: &str) -> usize {
    match spell(key).spell().target {
        SpellTarget::SelfTarget | SpellTarget::Friendly => ME,
        SpellTarget::FriendlyNotSelf => ALLY,
        _ => FOE,
    }
}

/// Whether the Necromancer may press `key` at `target` now.
fn ready(arena: &Arena, key: &str, target: usize) -> bool {
    let me = &arena.fighters()[ME];
    let def = spell(key).spell();
    me.active_cast.is_none()
        && (me.gcd_remaining == 0 || def.gcd == GcdType::OffGcd)
        && arena.can_cast(ME, spell(key), Some(target)).is_ok()
}

/// The facing from `from` toward `to` (0 faces −Z, counter-clockwise).
fn facing(from: Position, to: Position) -> u16 {
    let (dx, dz) = (f64::from(to.x - from.x), f64::from(to.z - from.z));
    let yaw = (-dx).atan2(-dz);
    ((yaw / std::f64::consts::TAU).rem_euclid(1.0) * 65_536.0).round() as u32 as u16
}

/// Axes from `from` toward `to`, for a move command.
fn toward(from: Position, to: Position) -> (i16, i16) {
    let gap = distance(from, to).max(1) as f64;
    (
        (f64::from(to.x - from.x) / gap * 1_000.0) as i16,
        (f64::from(to.z - from.z) / gap * 1_000.0) as i16,
    )
}

/// The Necromancer's living Ghouls.
fn ghouls(arena: &Arena) -> Vec<usize> {
    arena.owned(ME, ghoul()).collect()
}

/// Clutching Dead's reach for its longer stun.
fn clutch_within() -> i64 {
    match effects("clutching_dead").first() {
        Some(SpellEffect::Conditional {
            condition: SpellCondition::SummonWithin { within_mm, .. },
            ..
        }) => i64::from(*within_mm),
        _ => 0,
    }
}

/// What the opponent has done for the script so far.
#[derive(Default)]
struct Foe {
    bulwark: bool,
    bolted: bool,
    bound: bool,
    hobbled: bool,
    blighted: bool,
}

/// The Necromancer's command this tick for `step`, if it presses one, and
/// whether a press of `step` itself (else a filler) was sent.
/// `since` is the tick the previous step was pressed.
fn press(arena: &Arena, step: Step, since: u64) -> Option<(ArenaCommand, bool)> {
    let me = &arena.fighters()[ME];
    let opponent = &arena.fighters()[FOE];
    let cast = |key: &'static str, target: usize| ArenaCommand::Cast {
        actor: ME,
        spell: spell(key),
        target: Some(target),
    };
    // The builder, while a step waits for Suffering or Souls.
    let filler = || ready(arena, "pallid_bolt", FOE).then(|| (cast("pallid_bolt", FOE), false));
    let own = |key: &'static str| {
        let target = target_of(key);
        ready(arena, key, target).then(|| (cast(key, target), true))
    };
    let when = |wait: bool, key: &'static str| if wait { own(key) } else { None };
    let near_foe = |within: i64| {
        ghouls(arena)
            .iter()
            .any(|&unit| distance(arena.fighters()[unit].position, opponent.position) <= within)
    };
    match step {
        Step::Attack => {
            (me.active_cast.is_none() && me.gcd_remaining == 0 && arena.can_attack(ME, FOE).is_ok())
                .then_some((
                    ArenaCommand::Attack {
                        actor: ME,
                        target: FOE,
                    },
                    true,
                ))
        }
        // Rend the Ward once the opponent's Bulwark is up.
        Step::Cast("rend_the_ward") => when(holds(opponent, "bulwark"), "rend_the_ward"),
        // Hush of the Grave once the opponent's cast is under way.
        Step::Cast("hush_of_the_grave") => {
            when(opponent.active_cast.is_some(), "hush_of_the_grave")
        }
        // Gravemire at the opponent's feet.
        Step::Gravemire => {
            let point = opponent.position;
            (me.active_cast.is_none()
                && me.gcd_remaining == 0
                && arena.can_cast_at(ME, spell("gravemire"), point).is_ok())
            .then_some((
                ArenaCommand::CastAt {
                    actor: ME,
                    spell: spell("gravemire"),
                    point,
                },
                true,
            ))
        }
        // Ashen Flight once the opponent's Thornbind holds the Necromancer.
        Step::Cast("ashen_flight") => when(holds(me, "thornbind"), "ashen_flight"),
        // Funeral March once its Hobble slows it.
        Step::Cast("funeral_march") => when(holds(me, "hobble"), "funeral_march"),
        // Stitch the Vessel once hurt.
        Step::Cast("stitch_the_vessel") if me.health < me.max_health() => {
            own("stitch_the_vessel").or_else(filler)
        }
        Step::Cast("stitch_the_vessel") => None,
        // A recast ends the seal whatever stops casting (ADR 0104), once
        // it has held a second.
        Step::Unseal => (holds(me, "sealed_phylactery")
            && arena.tick() >= since + arena_sim::TICKS_PER_SECOND)
            .then(|| (cast("sealed_phylactery", ME), true)),
        // Clutching Dead once a Ghoul stands beside the opponent.
        Step::Cast("clutching_dead") => {
            when(near_foe(clutch_within()), "clutching_dead").or_else(filler)
        }
        Step::Cast(key) => own(key).or_else(filler),
        Step::Finish => {
            for key in ["requiem_spike", "soulwither"] {
                if ready(arena, key, FOE) && (key != "soulwither" || !holds(opponent, "soulwither"))
                {
                    return Some((cast(key, FOE), false));
                }
            }
            filler()
        }
    }
}

/// The opponent's command this tick, if any, for the script's `current`
/// step: Bulwark for Rend the Ward, Rift Bolt for Hush of the Grave,
/// Thornbind for Ashen Flight, Hobble for Funeral March, Blight for Stitch
/// the Vessel, Mend below half health until the finish.
fn opponent_acts(arena: &Arena, current: Option<Step>, foe: &mut Foe) -> Option<ArenaCommand> {
    let opponent = &arena.fighters()[FOE];
    let cast = |key: &str, target: usize| ArenaCommand::Cast {
        actor: FOE,
        spell: spell(key),
        target: Some(target),
    };
    let can = |key: &str, target: usize| arena.can_cast(FOE, spell(key), Some(target)).is_ok();
    if opponent.active_cast.is_some() {
        return None;
    }
    let once = |done: &mut bool, key: &str, target: usize| {
        (!*done && can(key, target)).then(|| {
            *done = true;
            cast(key, target)
        })
    };
    let wanted = match current {
        Some(Step::Cast("rend_the_ward")) => once(&mut foe.bulwark, "bulwark", FOE),
        Some(Step::Cast("hush_of_the_grave")) => once(&mut foe.bolted, "rift_bolt", ME),
        Some(Step::Cast("ashen_flight")) => once(&mut foe.bound, "thornbind", ME),
        Some(Step::Cast("funeral_march")) => once(&mut foe.hobbled, "hobble", ME),
        Some(Step::Cast("stitch_the_vessel")) => once(&mut foe.blighted, "blight", ME),
        _ => None,
    };
    wanted.or_else(|| {
        (current != Some(Step::Finish)
            && opponent.health < opponent.max_health() / 2
            && can("mend", FOE))
        .then(|| cast("mend", FOE))
    })
}

/// Runs the scenario on `layout` (the colosseum's shape: rooms north and
/// south on the centre line, open floor between).
pub fn run(layout: &Layout) -> Result<NecromancerReport, String> {
    let mut arena = Arena::trial(layout.clone(), &SEATS).ok_or("no Necromancer trial")?;
    let mut report = NecromancerReport::default();
    let mut step = 0;
    let mut foe = Foe::default();
    while arena.tick() < MAX_TICKS && report.died.is_none() {
        let tick = arena.tick();
        let mut commands = Vec::new();
        let current = SCRIPT.get(step).copied();
        let (me, opponent, ally) = (
            &arena.fighters()[ME],
            &arena.fighters()[FOE],
            &arena.fighters()[ALLY],
        );
        // The opponent walks a little way out of its room.
        if opponent.position.z < OPPONENT_STOPS_Z && tick < 30 * arena_sim::TICKS_PER_SECOND {
            commands.push(ArenaCommand::Move {
                actor: FOE,
                x: 0,
                z: 1_000,
            });
        }
        // The Necromancer walks to stand near it (not while casting or
        // drifting), and faces it otherwise, for its cone.
        if me.active_cast.is_none()
            && me.motion.is_none()
            && distance(me.position, opponent.position) > STAND_MM
        {
            let (x, z) = toward(me.position, opponent.position);
            commands.push(ArenaCommand::Move { actor: ME, x, z });
        } else {
            commands.push(ArenaCommand::Move {
                actor: ME,
                x: 0,
                z: 0,
            });
            commands.push(ArenaCommand::Face {
                actor: ME,
                facing: facing(me.position, opponent.position),
            });
        }
        // The ally walks out to stand behind it.
        if distance(ally.position, me.position) > ALLY_STOPS_MM && ally.motion.is_none() {
            let (x, z) = toward(ally.position, me.position);
            commands.push(ArenaCommand::Move { actor: ALLY, x, z });
        } else {
            commands.push(ArenaCommand::Move {
                actor: ALLY,
                x: 0,
                z: 0,
            });
        }
        // The partner walks out behind the opponent and mends it.
        let partner = &arena.fighters()[PARTNER];
        if distance(partner.position, opponent.position) > PARTNER_STOPS_MM {
            let (x, z) = toward(partner.position, opponent.position);
            commands.push(ArenaCommand::Move {
                actor: PARTNER,
                x,
                z,
            });
        } else {
            commands.push(ArenaCommand::Move {
                actor: PARTNER,
                x: 0,
                z: 0,
            });
            if current != Some(Step::Finish)
                && partner.active_cast.is_none()
                && opponent.health < opponent.max_health() * 3 / 5
                && arena.can_cast(PARTNER, spell("mend"), Some(FOE)).is_ok()
            {
                commands.push(ArenaCommand::Cast {
                    actor: PARTNER,
                    spell: spell("mend"),
                    target: Some(FOE),
                });
            }
        }
        if let Some(command) = opponent_acts(&arena, current, &mut foe) {
            commands.push(command);
        }
        let since = report.steps.last().map_or(0, |&(tick, _)| tick);
        let pressed = current.and_then(|current| press(&arena, current, since));
        let before = arena.fighters().to_vec();
        if let Some((command, _)) = pressed {
            commands.push(command);
        }
        let events = arena.step(&commands);
        let refused = events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Rejected { actor: ME, .. }));
        if let (Some(current), Some((_, true))) = (current, pressed)
            && !refused
        {
            record(&mut report, &arena, &before, current, &events);
            report.steps.push((tick, current));
            if current != Step::Finish {
                step += 1;
            }
        }
        observe(&mut report, &arena, &before, &events, tick);
    }
    report.hash = arena.state_hash();
    Ok(report)
}

fn controlled(events: &[ArenaEvent], key: &str, control: Control) -> Option<u32> {
    events.iter().find_map(|event| match *event {
        ArenaEvent::ControlApplied {
            actor: ME,
            target: FOE,
            spell: s,
            control: c,
            duration_ticks,
        } if s == spell(key) && c == control => Some(duration_ticks),
        _ => None,
    })
}

fn summoned_by(events: &[ArenaEvent], key: &str) -> u32 {
    events
        .iter()
        .filter(|event| {
            matches!(**event, ArenaEvent::Summoned { actor: ME, spell: s, .. } if s == spell(key))
        })
        .count() as u32
}

fn souls(fighter: &Combatant) -> u32 {
    fighter.resource(Resource::Souls)
}

/// What a step's own press did.
fn record(
    report: &mut NecromancerReport,
    arena: &Arena,
    before: &[Combatant],
    step: Step,
    events: &[ArenaEvent],
) {
    let me = &arena.fighters()[ME];
    let tick = arena.tick();
    match step {
        Step::Cast("rend_the_ward") => {
            let took = events.iter().any(|event| {
                matches!(*event, ArenaEvent::Dispelled { target: FOE, aura, .. }
                    if aura == spell("bulwark"))
            });
            let max = arena_sim::spells::max_resource(NECROMANCER, Resource::Souls);
            report.rent = (
                took,
                souls(me).saturating_sub(souls(&before[ME])),
                max.saturating_sub(souls(&before[ME])),
            );
        }
        Step::Cast("choir_of_the_unburied") => {
            report.choir = controlled(events, "choir_of_the_unburied", Control::Fear).is_some();
        }
        Step::Cast("ashen_flight") => report.flown = !holds(me, "thornbind"),
        Step::Cast("funeral_march") => {
            report.marched = !holds(me, "hobble") && holds(me, "funeral_march");
        }
        Step::Cast("grave_wardens") => {
            let guarding = ghouls(arena).iter().any(|&unit| {
                arena.fighters()[unit]
                    .unit
                    .is_some_and(|state| state.order_at(tick) == Order::Guard { ally: ALLY })
            });
            report.wardens = (summoned_by(events, "grave_wardens"), guarding);
        }
        Step::Cast("sealed_phylactery") => report.sealed.0 = holds(me, "sealed_phylactery"),
        Step::Unseal => report.sealed.1 = !holds(me, "sealed_phylactery"),
        Step::Cast("gravetide") => report.tide = summoned_by(events, "gravetide"),
        Step::Cast("reapers_crescent") => report.crescent = summoned_by(events, "reapers_crescent"),
        Step::Cast("unleash_the_starved") => {
            report.unleashed = ghouls(arena)
                .iter()
                .filter(|&&unit| {
                    arena.fighters()[unit]
                        .unit
                        .is_some_and(|state| state.order_at(tick) == Order::Attack { target: FOE })
                })
                .count() as u32;
        }
        Step::Cast("clutching_dead") => {
            report.clutched = controlled(events, "clutching_dead", Control::Stun).unwrap_or(0);
        }
        Step::Cast("ossuary_mantle") => {
            let eaten = events
                .iter()
                .filter(|event| {
                    matches!(
                        event,
                        ArenaEvent::Despawned {
                            why: Despawn::Consumed,
                            ..
                        }
                    )
                })
                .count() as u32;
            let shield = me
                .auras
                .iter()
                .filter(|aura| aura.spell == spell("ossuary_mantle") && aura.is_shield())
                .map(|aura| aura.amount)
                .sum();
            report.mantle = (shield, eaten);
        }
        _ => {}
    }
}

/// What every tick shows: the bolt, Souls from pulses, the brand kept,
/// the slow, the interrupt, the root and fear, the heal, the spike and
/// bloom landing, claws, the death.
fn observe(
    report: &mut NecromancerReport,
    arena: &Arena,
    before: &[Combatant],
    events: &[ArenaEvent],
    tick: u64,
) {
    let me = &arena.fighters()[ME];
    let pulsed = events.iter().any(|event| {
        matches!(*event, ArenaEvent::Hit { actor: ME, source: Source::Periodic(s), .. }
            if s == spell("soulwither"))
    });
    let clawed = |actor: usize| {
        arena.fighters().get(actor).is_some_and(|fighter| {
            fighter
                .unit
                .is_some_and(|unit| unit.owner == ME && unit.kind == ghoul())
        })
    };
    if pulsed && souls(me) > souls(&before[ME]) {
        report.pulse_souls += souls(me) - souls(&before[ME]);
    }
    for event in events {
        match *event {
            ArenaEvent::Hit {
                actor: ME,
                target: FOE,
                damage,
                source: Source::Spell(s), ..
            } if s == spell("pallid_bolt") && report.bolt.0 == 0 => {
                report.bolt = (
                    damage,
                    me.resource(Resource::Suffering)
                        .saturating_sub(before[ME].resource(Resource::Suffering)),
                );
            }
            ArenaEvent::Hit {
                actor,
                target: FOE,
                source: Source::AutoAttack,
                ..
            } if clawed(actor) => {
                report.claws += 1;
            }
            ArenaEvent::Hit {
                actor: ME,
                target: FOE,
                damage,
                source: Source::Spell(s), ..
            } if s == spell("requiem_spike") && report.spike == 0 => report.spike = damage,
            ArenaEvent::Hit {
                actor: ME,
                target: FOE,
                damage,
                source: Source::Spell(s), ..
            } if s == spell("carrion_bloom") && report.bloom.0 == 0 => {
                report.bloom.0 = damage;
                report.bloom.1 = events.iter().any(|event| {
                    matches!(
                        event,
                        ArenaEvent::Despawned {
                            why: Despawn::Consumed,
                            ..
                        }
                    )
                });
            }
            ArenaEvent::AuraRefreshed {
                target: FOE,
                spell: s,
                ..
            } if s == spell("hollow_brand")
                && events.iter().any(|event| {
                    matches!(*event, ArenaEvent::Hit { actor, target: FOE, source: Source::AutoAttack, .. }
                        if clawed(actor))
                }) =>
            {
                report.brand_kept = true;
            }
            ArenaEvent::AuraApplied {
                actor: ME,
                target: FOE,
                spell: s,
                ..
            } if s == spell("weight_of_years") => {
                report.weighed = arena.fighters()[FOE].auras.speed_percent() - 100;
            }
            ArenaEvent::CastInterrupted {
                actor: FOE,
                spell: s,
                reason: InterruptReason::Interrupted,
                ..
            } if s == spell("rift_bolt") => report.hushed = true,
            ArenaEvent::ControlApplied {
                actor: ME,
                target: FOE,
                control,
                spell: s,
                ..
            } => {
                if s == spell("gravemire") && control == Control::Root {
                    report.mired = true;
                }
                if s == spell("dread_visitation") && control == Control::Fear {
                    report.dread = true;
                }
            }
            ArenaEvent::Healed {
                actor: ME,
                target: ME,
                amount,
                source: Source::Spell(s), ..
            } if s == spell("stitch_the_vessel") => report.stitched = amount,
            ArenaEvent::Died {
                actor: FOE,
                killer,
                source,
            } => report.died = Some((tick, killer, source)),
            _ => {}
        }
    }
}

/// The first `Damage` amount of `key`, or of a conditional's branches the
/// smallest.
fn damage(key: &str) -> u32 {
    fn first(list: &[SpellEffect]) -> Option<u32> {
        list.iter().find_map(|effect| match effect {
            SpellEffect::Damage { amount, .. } => Some(*amount),
            SpellEffect::Conditional {
                effects, otherwise, ..
            } => match (first(effects), first(otherwise)) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            },
            _ => None,
        })
    }
    first(effects(key)).unwrap_or(0)
}

fn suffering_of(key: &str) -> u32 {
    effects(key)
        .iter()
        .map(|effect| match effect {
            SpellEffect::GainResource {
                resource: Resource::Suffering,
                amount,
                ..
            } => *amount,
            _ => 0,
        })
        .sum()
}

/// The Souls Ledger of Souls gives for what Rend the Ward takes.
fn rend_souls() -> u32 {
    use arena_sim::data::{CombatData, GainTrigger, PassiveEffectData};
    CombatData::embedded()
        .class_of(NECROMANCER)
        .into_iter()
        .flat_map(|file| &file.passives)
        .flat_map(|passive| &passive.effects)
        .find_map(|effect| match effect {
            PassiveEffectData::ResourceGain { resource, gain }
                if resource == "Souls" && gain.trigger == GainTrigger::OnDispel =>
            {
                Some(gain.amount)
            }
            _ => None,
        })
        .unwrap_or(0)
}

/// The scenario's expectations, every number read from the data.
pub fn check(report: &NecromancerReport) -> Result<(), String> {
    let pressed: Vec<Step> = report.steps.iter().map(|&(_, step)| step).collect();
    let wanted = SCRIPT.len() - 1;
    if pressed.len() < wanted || pressed[..wanted] != SCRIPT[..wanted] {
        return Err(format!("the script stopped: steps {pressed:?}"));
    }
    // Every ability of the kit pressed by its own step.
    let file = arena_sim::data::CombatData::embedded()
        .class_of(NECROMANCER)
        .ok_or("no Necromancer data")?;
    for ability in file.abilities.iter().filter(|ability| !ability.passive) {
        let key = ability.id.as_str();
        let used = SCRIPT.iter().any(|step| match step {
            Step::Cast(cast) => *cast == key,
            Step::Attack => key == "pallid_bolt",
            Step::Gravemire => key == "gravemire",
            Step::Unseal | Step::Finish => false,
        });
        if !used {
            return Err(format!("no step uses {key}"));
        }
    }
    // The opener.
    if report.bolt.0 < damage("pallid_bolt") || report.bolt.1 != suffering_of("pallid_bolt") {
        return Err(format!("Pallid Bolt {:?}", report.bolt));
    }
    if report.pulse_souls == 0 || !report.brand_kept {
        return Err(format!(
            "Souls from Soulwither {}; Hollow Brand kept by claws {}",
            report.pulse_souls, report.brand_kept
        ));
    }
    let slow = effects("weight_of_years")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::MovementSpeed { percentage, .. } => Some(i32::from(*percentage)),
            _ => None,
        })
        .unwrap_or(0);
    if report.weighed != slow {
        return Err(format!("Weight of Years {}% (of {slow}%)", report.weighed));
    }
    // The trade.
    let (took, gained, room) = report.rent;
    if !took || gained != rend_souls().min(room) || !report.hushed {
        return Err(format!(
            "Rend the Ward {:?}; hushed {}",
            report.rent, report.hushed
        ));
    }
    if !(report.choir && report.mired && report.dread) {
        return Err(format!(
            "Choir {}, Gravemire {}, Dread {}",
            report.choir, report.mired, report.dread
        ));
    }
    if !(report.flown && report.marched) || report.stitched == 0 {
        return Err(format!(
            "Ashen Flight {}, Funeral March {}, Stitch {}",
            report.flown, report.marched, report.stitched
        ));
    }
    if report.wardens != (1, true) || report.sealed != (true, true) {
        return Err(format!(
            "Grave Wardens {:?}; sealed {:?}",
            report.wardens, report.sealed
        ));
    }
    // The army.
    let count = |key: &str| {
        effects(key)
            .iter()
            .find_map(|effect| match effect {
                SpellEffect::Summon { count, .. } => Some(*count),
                _ => None,
            })
            .unwrap_or(0)
    };
    let least = effects("reapers_crescent")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Summon { min_total, .. } => Some(*min_total),
            _ => None,
        })
        .unwrap_or(0);
    if report.tide != count("gravetide") || report.crescent < least {
        return Err(format!(
            "Gravetide {} Ghouls, Reaper's Crescent {}",
            report.tide, report.crescent
        ));
    }
    if report.unleashed < report.tide + report.crescent || report.claws == 0 {
        return Err(format!(
            "Unleashed {} Ghouls; {} claws",
            report.unleashed, report.claws
        ));
    }
    let long = match effects("clutching_dead").first() {
        Some(SpellEffect::Conditional { effects, .. }) => {
            effects.iter().find_map(|effect| match effect {
                SpellEffect::CrowdControl { duration_ticks, .. } => Some(*duration_ticks),
                _ => None,
            })
        }
        _ => None,
    };
    if Some(report.clutched) != long {
        return Err(format!(
            "Clutching Dead {} ticks (the longer {long:?})",
            report.clutched
        ));
    }
    if report.spike < damage("requiem_spike")
        || report.bloom.0 < damage("carrion_bloom")
        || !report.bloom.1
    {
        return Err(format!(
            "Requiem Spike {}; Carrion Bloom {:?}",
            report.spike, report.bloom
        ));
    }
    let base = effects("ossuary_mantle")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Shield { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap_or(0);
    if report.mantle.1 == 0 || report.mantle.0 <= base {
        return Err(format!("Ossuary Mantle {:?} (of {base})", report.mantle));
    }
    // The finish: the Necromancer's or one of its Ghouls' blow.
    match report.died {
        Some((_, Some(_), _)) => Ok(()),
        other => Err(format!("the opponent did not fall: {other:?}")),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_necromancer_scenario_holds_and_replays() {
        let layout = arena_map::colosseum().layout;
        let report = super::run(&layout).unwrap();
        super::check(&report).unwrap();
        assert_eq!(super::run(&layout).unwrap(), report);
    }
}
