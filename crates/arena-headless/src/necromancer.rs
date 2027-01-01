//! The Necromancer's headless scenario (docs/classes/necromancer.md, the
//! class redesign, ADR 0231): a scripted Necromancer against a fixed
//! opponent, the default test class, using every spell of its kit. The
//! opponent's partner walks out to mend the opponent until the finish, so
//! it outlives the script.
//!
//! **Opener.** The Necromancer walks out to 6.5 m and presses its attack
//! input (Pallid Bolt), then Soulwither, Knell, Requiem Spike while both
//! are up, a Marrow Shard for one more pulse and a Soul Spike. **Trade.**
//! A swap to Coldstare; Rend the Ward takes the opponent's Bulwark for a
//! Soul; Burden slows it; Sealed Phylactery, and the Inflict Dread under it
//! that the opponent's Quell does not stop; Choir of the Unburied fears it
//! again for half as long; Ashen Flight breaks its Thornbind; Wall of Flesh.
//! **Burst.** Gravemire at its feet, the Ghoul, a Soul Spike and a Reap that
//! make it bite again, and Ossuary between the two. **Finish.** Everything
//! that deals damage until the opponent falls. While a step waits the
//! Necromancer casts Pallid Bolt; until the finish the opponent mends
//! itself below half health and its partner mends it below 75%.
//!
//! It runs on the embedded data and the colosseum with no other input,
//! deterministically, and the check reads every number from the data, so
//! retuning keeps it true.

use arena_sim::arena::{
    Arena, ArenaCommand, ArenaEvent, Combatant, InterruptReason, Position, Source,
};
use arena_sim::classes::{Class, Resource};
use arena_sim::map::Layout;
use arena_sim::spells::{Control, GcdType, SpellEffect, SpellId, SpellTarget};

pub const NECROMANCER: Class = Class::Necromancer;
/// The fixed opponent: the default test class (a caster with a Magic buff,
/// an interrupt and a root).
pub const OPPONENT: Class = Class::Test;

/// The Necromancer (0), the opponent (1), the Necromancer's resting ally
/// (2) and the opponent's partner (3), which walks out behind the opponent
/// to mend it until the finish.
const SEATS: [Class; 4] = [NECROMANCER, OPPONENT, OPPONENT, OPPONENT];
const ME: usize = 0;
const FOE: usize = 1;
const PARTNER: usize = 3;

/// How long the scenario may run before it is called stuck (150 s).
const MAX_TICKS: u64 = 150 * arena_sim::TICKS_PER_SECOND;
/// The opponent walks out of its room until this far from the centre line.
const OPPONENT_STOPS_Z: i32 = -8_000;
/// The Necromancer walks toward the opponent until this near: within Reap,
/// its Choir and every range of its kit.
const STAND_MM: i64 = 6_500;
/// The opponent's partner walks out until this near the opponent.
const PARTNER_STOPS_MM: i64 = 9_000;

/// One step of the Necromancer's script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// `key` at its natural target: the Necromancer for a spell of its own
    /// or a friend's, else the opponent, or its feet for a ground spell
    /// (Ossuary half way to it).
    Cast(&'static str),
    /// The attack input at the opponent (ADR 0125): Pallid Bolt.
    Attack,
    /// Everything that deals damage until the opponent falls.
    Finish,
}

/// The script, in order.
pub const SCRIPT: [Step; 20] = [
    // Opener.
    Step::Attack,
    Step::Cast("soulwither"),
    Step::Cast("knell"),
    Step::Cast("requiem_spike"),
    Step::Cast("marrow_shard"),
    Step::Cast("soul_spike"),
    // Trade.
    Step::Cast("coldstare"),
    Step::Cast("rend_the_ward"),
    Step::Cast("burden"),
    Step::Cast("sealed_phylactery"),
    Step::Cast("inflict_dread"),
    Step::Cast("choir_of_the_unburied"),
    Step::Cast("ashen_flight"),
    Step::Cast("wall_of_flesh"),
    // Burst.
    Step::Cast("gravemire"),
    Step::Cast("unleash_the_starved"),
    Step::Cast("soul_spike"),
    Step::Cast("reap"),
    Step::Cast("ossuary"),
    Step::Finish,
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NecromancerReport {
    /// The tick each script step was accepted, in order.
    pub steps: Vec<(u64, Step)>,
    /// The attack input's Pallid Bolt.
    pub bolt: u32,
    /// Souls gained on a tick without a press (Ledger of Souls).
    pub torn: u32,
    /// Knell's toll and Requiem Spike's first blow.
    pub knell: u32,
    pub spike: u32,
    /// Marrow Shard made Soulwither pulse at once.
    pub shard: bool,
    /// Soul Spike's wound on the opponent.
    pub wound: bool,
    /// Coldstare up after the swap.
    pub coldstare: bool,
    /// Rend the Ward took the Bulwark, the Souls it gained and the room
    /// there was for them.
    pub rent: (bool, u32, u32),
    /// Burden's slow on the opponent, in percent of its speed.
    pub slowed: i32,
    /// The opponent's Quell struck during Inflict Dread, and stopped it.
    pub quelled: (bool, bool),
    /// Inflict Dread's and Choir of the Unburied's fears, ticks.
    pub dread: u32,
    pub choir: u32,
    /// The opponent's Thornbind broken by Ashen Flight.
    pub flown: bool,
    /// Wall of Flesh's shield.
    pub wall_of_flesh: u32,
    /// Gravemire's and the Ghoul's blows on the opponent.
    pub mired: u32,
    pub bites: u32,
    /// The Ghoul's further bites, for Souls spent on the opponent.
    pub fed: u32,
    /// What Reap dealt and healed.
    pub reaped: (u32, u32),
    /// Ossuary raised.
    pub ossuary: bool,
    /// The opponent's fall: its tick, killer and source.
    pub died: Option<(u64, Option<usize>, Option<Source>)>,
    /// The final state hash, for the replay check.
    pub hash: u64,
}

fn spell(key: &str) -> SpellId {
    SpellId::named(key)
}

fn distance(a: Position, b: Position) -> i64 {
    a.distance_squared(b).isqrt()
}

fn holds(fighter: &Combatant, key: &str) -> bool {
    fighter.auras.iter().any(|aura| aura.spell == spell(key))
}

fn effects(key: &str) -> &'static [SpellEffect] {
    &spell(key).spell().effects
}

fn souls(fighter: &Combatant) -> u32 {
    fighter.resource(Resource::Souls)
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

/// The command that presses `key` at its natural target, if it may be
/// pressed now.
fn cast(arena: &Arena, key: &str) -> Option<ArenaCommand> {
    let (me, opponent) = (&arena.fighters()[ME], &arena.fighters()[FOE]);
    let id = spell(key);
    let def = id.spell();
    if me.active_cast.is_some() || (me.gcd_remaining > 0 && def.gcd != GcdType::OffGcd) {
        return None;
    }
    if def.target == SpellTarget::Ground {
        let point = if key == "ossuary" {
            Position {
                x: me.position.x.midpoint(opponent.position.x),
                z: me.position.z.midpoint(opponent.position.z),
            }
        } else {
            opponent.position
        };
        return arena
            .can_cast_at(ME, id, point)
            .is_ok()
            .then_some(ArenaCommand::CastAt {
                actor: ME,
                spell: id,
                point,
            });
    }
    let target = match def.target {
        SpellTarget::SelfTarget | SpellTarget::Friendly => ME,
        _ => FOE,
    };
    arena
        .can_cast(ME, id, Some(target))
        .is_ok()
        .then_some(ArenaCommand::Cast {
            actor: ME,
            spell: id,
            target: Some(target),
        })
}

/// The Necromancer's command this tick for `step`, if it presses one, and
/// whether a press of `step` itself (else a filler) was sent.
fn press(arena: &Arena, step: Step) -> Option<(ArenaCommand, bool)> {
    let me = &arena.fighters()[ME];
    let opponent = &arena.fighters()[FOE];
    let filler = || cast(arena, "pallid_bolt").map(|command| (command, false));
    let own = |key: &str| cast(arena, key).map(|command| (command, true));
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
        // Rend the Ward once the opponent's Bulwark is up, the Choir once
        // the first fear is over, Ashen Flight once its Thornbind holds.
        Step::Cast("rend_the_ward") if !holds(opponent, "bulwark") => None,
        Step::Cast("choir_of_the_unburied") if opponent.auras.controls().has(Control::Fear) => None,
        Step::Cast("ashen_flight") if !holds(me, "thornbind") => None,
        // Wall of Flesh once hurt, so Reap has something to heal.
        Step::Cast("wall_of_flesh") if me.health == me.max_health() => None,
        Step::Cast(key) => own(key).or_else(filler),
        Step::Finish => {
            if !holds(opponent, "soulwither")
                && let Some(command) = cast(arena, "soulwither")
            {
                return Some((command, false));
            }
            ["knell", "requiem_spike", "soul_spike", "marrow_shard"]
                .into_iter()
                .find_map(|key| cast(arena, key))
                .map(|command| (command, false))
                .or_else(filler)
        }
    }
}

/// The opponent's command this tick, if any, for the script's `current`
/// step: Bulwark for Rend the Ward, Quell against Inflict Dread, Thornbind
/// for Ashen Flight, Pulse before Wall of Flesh, Mend below half health until the finish.
fn opponent_acts(arena: &Arena, current: Option<Step>) -> Option<ArenaCommand> {
    let (me, opponent) = (&arena.fighters()[ME], &arena.fighters()[FOE]);
    if opponent.active_cast.is_some() {
        return None;
    }
    let cast = |key: &str, target: usize| {
        arena
            .can_cast(FOE, spell(key), Some(target))
            .is_ok()
            .then(|| ArenaCommand::Cast {
                actor: FOE,
                spell: spell(key),
                target: Some(target),
            })
    };
    let dreads = me
        .active_cast
        .is_some_and(|cast| cast.spell == spell("inflict_dread"));
    let wanted = match current {
        _ if dreads => cast("quell", ME),
        Some(Step::Cast("rend_the_ward")) if !holds(opponent, "bulwark") => cast("bulwark", FOE),
        Some(Step::Cast("ashen_flight")) if !holds(me, "thornbind") => cast("thornbind", ME),
        Some(Step::Cast("wall_of_flesh")) if me.health == me.max_health() => cast("pulse", ME),
        _ => None,
    };
    wanted.or_else(|| {
        (current != Some(Step::Finish) && opponent.health < opponent.max_health() / 2)
            .then(|| cast("mend", FOE))
            .flatten()
    })
}

/// Runs the scenario on `layout` (the colosseum's shape: rooms north and
/// south on the centre line, open floor between).
pub fn run(layout: &Layout) -> Result<NecromancerReport, String> {
    let mut arena = Arena::trial(layout.clone(), &SEATS).ok_or("no Necromancer trial")?;
    let mut report = NecromancerReport::default();
    let mut step = 0;
    while arena.tick() < MAX_TICKS && report.died.is_none() {
        let tick = arena.tick();
        let mut commands = Vec::new();
        let current = SCRIPT.get(step).copied();
        let (me, opponent) = (&arena.fighters()[ME], &arena.fighters()[FOE]);
        // The opponent walks a little way out of its room.
        if opponent.position.z < OPPONENT_STOPS_Z && tick < 30 * arena_sim::TICKS_PER_SECOND {
            commands.push(ArenaCommand::Move {
                actor: FOE,
                x: 0,
                z: 1_000,
            });
        }
        // The Necromancer walks to stand near it (not while casting or
        // drifting), and faces it otherwise.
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
        // The partner walks out behind the opponent and mends it.
        let partner = &arena.fighters()[PARTNER];
        let (x, z) = if distance(partner.position, opponent.position) > PARTNER_STOPS_MM {
            toward(partner.position, opponent.position)
        } else {
            (0, 0)
        };
        commands.push(ArenaCommand::Move {
            actor: PARTNER,
            x,
            z,
        });
        if (x, z) == (0, 0)
            && current != Some(Step::Finish)
            && partner.active_cast.is_none()
            && opponent.health < opponent.max_health() * 3 / 4
            && arena.can_cast(PARTNER, spell("mend"), Some(FOE)).is_ok()
        {
            commands.push(ArenaCommand::Cast {
                actor: PARTNER,
                spell: spell("mend"),
                target: Some(FOE),
            });
        }
        commands.extend(opponent_acts(&arena, current));
        let pressed = current.and_then(|current| press(&arena, current));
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
            step += 1;
        }
        if pressed.is_none() {
            report.torn += souls(&arena.fighters()[ME]).saturating_sub(souls(&before[ME]));
        }
        observe(&mut report, &events, tick);
    }
    report.hash = arena.state_hash();
    Ok(report)
}

/// What a step's own press did.
fn record(
    report: &mut NecromancerReport,
    arena: &Arena,
    before: &[Combatant],
    step: Step,
    events: &[ArenaEvent],
) {
    let (me, opponent) = (&arena.fighters()[ME], &arena.fighters()[FOE]);
    match step {
        Step::Cast("marrow_shard") => {
            report.shard = events.iter().any(|event| {
                matches!(*event, ArenaEvent::Hit { actor: ME, source: Source::Periodic(s), .. }
                    if s == spell("soulwither"))
            });
        }
        Step::Cast("soul_spike") => report.wound |= holds(opponent, "soul_spike"),
        Step::Cast("coldstare") => report.coldstare = holds(me, "coldstare"),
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
        Step::Cast("burden") => report.slowed = opponent.auras.speed_percent() - 100,
        Step::Cast("ashen_flight") => report.flown = !holds(me, "thornbind"),
        Step::Cast("wall_of_flesh") => {
            report.wall_of_flesh = me
                .auras
                .iter()
                .filter(|aura| aura.spell == spell("wall_of_flesh") && aura.is_shield())
                .map(|aura| aura.amount)
                .sum();
        }
        Step::Cast("ossuary") => report.ossuary = me.wall.is_some(),
        _ => {}
    }
}

/// What every tick shows: the blows as they land, the fears, the Quell, the
/// death.
fn observe(report: &mut NecromancerReport, events: &[ArenaEvent], tick: u64) {
    let first = |slot: &mut u32, damage: u32| {
        if *slot == 0 {
            *slot = damage;
        }
    };
    for event in events {
        match *event {
            ArenaEvent::Hit {
                actor: ME,
                target: FOE,
                damage,
                source: source @ (Source::Spell(s) | Source::Periodic(s)),
                ..
            } => match s.key() {
                "pallid_bolt" => first(&mut report.bolt, damage),
                "knell" => first(&mut report.knell, damage),
                "requiem_spike" => first(&mut report.spike, damage),
                "gravemire" => report.mired += 1,
                "reap" => first(&mut report.reaped.0, damage),
                // The further bite is a blow, the others pulses.
                "unleash_the_starved" if matches!(source, Source::Spell(_)) => report.fed += 1,
                "unleash_the_starved" => report.bites += 1,
                _ => {}
            },
            ArenaEvent::Healed {
                actor: ME,
                target: ME,
                amount,
                source: Source::Spell(s),
                ..
            } if s == spell("reap") => first(&mut report.reaped.1, amount),
            ArenaEvent::ControlApplied {
                actor: ME,
                target: FOE,
                spell: s,
                control: Control::Fear,
                duration_ticks,
            } => {
                if s == spell("inflict_dread") {
                    report.dread = duration_ticks;
                } else {
                    report.choir = duration_ticks;
                }
            }
            ArenaEvent::CastCompleted {
                actor: FOE,
                spell: s,
                ..
            } if s == spell("quell") => report.quelled.0 = true,
            ArenaEvent::CastInterrupted {
                actor: ME,
                reason: InterruptReason::Interrupted,
                ..
            } => report.quelled.1 = true,
            ArenaEvent::Died {
                actor: FOE,
                killer,
                source,
            } => report.died = Some((tick, killer, source)),
            _ => {}
        }
    }
}

/// The smallest `Damage` amount of `key`, in a conditional's branches too.
fn damage(key: &str) -> u32 {
    fn least(list: &[SpellEffect]) -> Option<u32> {
        list.iter()
            .filter_map(|effect| match effect {
                SpellEffect::Damage { amount, .. } | SpellEffect::Mark { amount, .. } => {
                    Some(*amount)
                }
                SpellEffect::Conditional {
                    effects, otherwise, ..
                } => least(effects).into_iter().chain(least(otherwise)).min(),
                _ => None,
            })
            .min()
    }
    least(effects(key)).unwrap_or(0)
}

/// The scenario's expectations, every number read from the data.
pub fn check(report: &NecromancerReport) -> Result<(), String> {
    let pressed: Vec<Step> = report.steps.iter().map(|&(_, step)| step).collect();
    let wanted = SCRIPT.len() - 1;
    if pressed != SCRIPT[..wanted] {
        return Err(format!("the script stopped: steps {pressed:?}"));
    }
    // Every spell of the kit pressed by its own step.
    let file = arena_sim::data::CombatData::embedded()
        .class_of(NECROMANCER)
        .ok_or("no Necromancer data")?;
    for ability in file.abilities.iter().filter(|ability| !ability.passive) {
        let key = ability.id.as_str();
        let used = SCRIPT.iter().any(|step| match step {
            Step::Cast(cast) => *cast == key,
            Step::Attack => key == "pallid_bolt",
            Step::Finish => false,
        });
        if !used {
            return Err(format!("no step uses {key}"));
        }
    }
    let fear = |key: &str| {
        effects(key)
            .iter()
            .find_map(|effect| match effect {
                SpellEffect::CrowdControl { duration_ticks, .. } => Some(*duration_ticks),
                _ => None,
            })
            .unwrap_or(0)
    };
    let slow = effects("burden")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::MovementSpeed { percentage, .. } => Some(i32::from(*percentage)),
            _ => None,
        })
        .unwrap_or(0);
    let shield = effects("wall_of_flesh")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Shield { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap_or(0);
    let (took, gained, room) = report.rent;
    let wrong: Vec<&str> = [
        ("Pallid Bolt", report.bolt >= damage("pallid_bolt")),
        ("Souls from Soulwither", report.torn > 0),
        ("Knell", report.knell > damage("knell")),
        ("Requiem Spike", report.spike > damage("requiem_spike")),
        ("Marrow Shard", report.shard),
        ("Soul Spike's wound", report.wound),
        ("Coldstare", report.coldstare),
        ("Rend the Ward", took && gained == room.min(1)),
        ("Burden", report.slowed == slow),
        ("the Quell under the seal", report.quelled == (true, false)),
        ("Inflict Dread", report.dread == fear("inflict_dread")),
        (
            "Choir of the Unburied",
            report.choir > 0 && report.choir < fear("choir_of_the_unburied"),
        ),
        ("Ashen Flight", report.flown),
        ("Wall of Flesh", report.wall_of_flesh == shield),
        ("Gravemire", report.mired > 0),
        ("the Ghoul", report.bites > 0 && report.fed > 0),
        (
            "Reap",
            report.reaped.0 >= damage("reap") && report.reaped.1 > 0,
        ),
        ("Ossuary", report.ossuary),
        (
            "the opponent's fall",
            matches!(report.died, Some((_, Some(ME), _))),
        ),
    ]
    .into_iter()
    .filter_map(|(name, right)| (!right).then_some(name))
    .collect();
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(format!("{}: {report:?}", wrong.join(", ")))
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
