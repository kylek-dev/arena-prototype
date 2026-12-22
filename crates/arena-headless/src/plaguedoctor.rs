//! The PlagueDoctor's headless scenario (Phase 3 step b of
//! planning/CLASS-KITS-PLAN.md, docs/classes/plaguedoctor.md): a scripted
//! PlagueDoctor against a fixed opponent, the default test class, using
//! every ability of its kit. A resting ally of the default class walks out
//! to stand near it for Quarantine Shroud, and the opponent's partner
//! walks out to stand beside the opponent (within a strain's reach) and
//! mend it until the finish.
//!
//! **Opener.** The PlagueDoctor walks in close and presses its attack
//! input (Bile Needle), then Toxic Dart, Wasting Ague, a second needle
//! (raised by Virulent Load on a target carrying both strains) and
//! Numbroot Dart; Catching Fever carries the strains to the partner.
//! **Trade.** Lye Wash strips the opponent's Bulwark; Throat Needle stops
//! its Rift Bolt; Quicksilver Tonic breaks its Thornbind; Purging Salts
//! take a second Thornbind and its Blight; Mithridate cures a second
//! Blight; Waxed Coat shields; Theriac heals what the opponent's Rift
//! Bolts took; Quarantine Shroud goes on the ally, and the opponent's Rift
//! Bolt at the ally weakens it. **Control.** Choke Spores silence it,
//! Resin Bloom roots it, Censer Vault leaps away leaving smoke on it,
//! Rigor Dart stuns it, Toxic Dart goes on again and Slumber Phial puts it
//! to sleep, curing the dart. **Burst.** Toxic Dart and Wasting Ague
//! again, Fume Flask at its feet, Plague Bell, Caustic Rupture bursting
//! the dart. **Finish.** Once the partner stops mending: Mercy Dose below
//! 30% health, then the strains, Caustic Rupture and needles until it
//! falls. While a step waits the PlagueDoctor casts Bile Needle (its
//! builder), keeping the Mana the step needs.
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

pub const PLAGUEDOCTOR: Class = Class::PlagueDoctor;
/// The fixed opponent: the default test class (a caster with a buff, a
/// cast to interrupt, a root, a slow and a Poison damage over time).
pub const OPPONENT: Class = Class::Test;

/// The PlagueDoctor (0), the opponent (1), the PlagueDoctor's resting
/// ally (2) and the opponent's partner (3).
const SEATS: [Class; 4] = [PLAGUEDOCTOR, OPPONENT, OPPONENT, OPPONENT];
const ME: usize = 0;
const FOE: usize = 1;
const ALLY: usize = 2;
const PARTNER: usize = 3;

/// How long the scenario may run before it is called stuck (170 s).
const MAX_TICKS: u64 = 170 * arena_sim::TICKS_PER_SECOND;
/// The opponent walks out of its room until this far from the centre line.
const OPPONENT_STOPS_Z: i32 = -8_000;
/// The PlagueDoctor walks toward the opponent until this near: within
/// Resin Bloom's ring, Censer Vault's smoke and Choke Spores' cone.
const STAND_MM: i64 = 3_000;
/// The ally walks out until this near the PlagueDoctor.
const ALLY_STOPS_MM: i64 = 5_000;
/// The partner walks out until this near the opponent: within a strain's
/// reach.
const PARTNER_STOPS_MM: i64 = 3_000;

/// One step of the PlagueDoctor's script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// `key` at its natural target: the PlagueDoctor for a self ability,
    /// the ally for an ally's, else the opponent.
    Cast(&'static str),
    /// The attack input at the opponent (ADR 0125): Bile Needle.
    Attack,
    /// Fume Flask at the opponent's feet.
    FumeFlask,
    /// The strains, Caustic Rupture and needles until the opponent falls.
    Finish,
}

/// The script, in order.
pub const SCRIPT: [Step; 26] = [
    // Opener.
    Step::Attack,
    Step::Cast("toxic_dart"),
    Step::Cast("wasting_ague"),
    Step::Attack,
    Step::Cast("numbroot_dart"),
    // Trade.
    Step::Cast("lye_wash"),
    Step::Cast("throat_needle"),
    Step::Cast("quicksilver_tonic"),
    Step::Cast("purging_salts"),
    Step::Cast("mithridate"),
    Step::Cast("waxed_coat"),
    Step::Cast("theriac"),
    Step::Cast("quarantine_shroud"),
    // Control.
    Step::Cast("choke_spores"),
    Step::Cast("resin_bloom"),
    Step::Cast("censer_vault"),
    Step::Cast("rigor_dart"),
    Step::Cast("toxic_dart"),
    Step::Cast("slumber_phial"),
    // Burst.
    Step::Cast("toxic_dart"),
    Step::Cast("wasting_ague"),
    Step::FumeFlask,
    Step::Cast("plague_bell"),
    Step::Cast("caustic_rupture"),
    // Finish.
    Step::Cast("mercy_dose"),
    Step::Finish,
];

/// The first step of the finish: the opponent and its partner stop
/// mending from here.
const FINISH_FROM: usize = 24;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlagueDoctorReport {
    /// The tick each script step was accepted, in order.
    pub steps: Vec<(u64, Step)>,
    /// The attack input's Bile Needle: its blow and its Toxicity.
    pub needle: (u32, u32),
    /// Toxic Dart's first pulse on the opponent and the Toxicity it gave.
    pub dart_pulse: (u32, u32),
    /// Catching Fever's jumps, and of the first tick with jumps its jumps
    /// and the Toxicity gained.
    pub jumps: (u32, u32, u32),
    /// A needle on the opponent bearing both strains, without Plague Bell
    /// or Bulwark (Virulent Load).
    pub virulent: u32,
    /// Numbroot Dart's slow, in percent of the opponent's speed.
    pub numbed: i32,
    /// Lye Wash took the Bulwark; Throat Needle stopped the Rift Bolt.
    pub washed: bool,
    pub needled: bool,
    /// Quicksilver Tonic broke the Thornbind; Purging Salts took the
    /// second and the Blight; Mithridate the second Blight.
    pub tonic: bool,
    pub salts: bool,
    pub mithridate: bool,
    /// Waxed Coat's shield and Theriac's heal.
    pub coat: u32,
    pub theriac: u32,
    /// The opponent weakened by the ally's Quarantine Shroud.
    pub shrouded: bool,
    /// Choke Spores' silence, Resin Bloom's root, Rigor Dart's stun
    /// (ticks) and Slumber Phial's sleep on the opponent.
    pub choked: bool,
    pub rooted: bool,
    pub stunned: u32,
    pub slept: bool,
    /// Slumber Phial cured the PlagueDoctor's own Toxic Dart.
    pub cured: bool,
    /// Censer Vault: how far it leapt, and the smoke on the opponent.
    pub vault: (i64, bool),
    /// Fume Flask's cloud on the opponent and the Toxic Dart it left.
    pub fumes: (u32, bool),
    /// Caustic Rupture under Plague Bell: its blows (the hit and the
    /// burst of the consumed dart).
    pub rupture: (u32, u32),
    /// Mercy Dose's blow.
    pub mercy: u32,
    /// The opponent's fall: its tick, killer and source.
    pub died: Option<(u64, Option<usize>, Option<Source>)>,
    /// The final state hash, for the replay check.
    pub hash: u64,
}

fn spell(key: &str) -> SpellId {
    SpellId::named(key)
}

fn distance(a: Position, b: Position) -> i64 {
    (a.distance_squared(b) as f64).sqrt() as i64
}

fn holds(fighter: &Combatant, key: &str) -> bool {
    fighter.auras.iter().any(|aura| aura.spell == spell(key))
}

fn holds_mine(fighter: &Combatant, key: &str) -> bool {
    fighter
        .auras
        .iter()
        .any(|aura| aura.spell == spell(key) && aura.caster == ME)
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

/// Whether the PlagueDoctor may press `key` at `target` now.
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

/// What the opponent has done for the script so far.
#[derive(Default)]
struct Foe {
    bulwark: bool,
    bolted: bool,
    bound: bool,
    bound_again: bool,
    blighted: bool,
    blighted_again: bool,
    struck_ally: bool,
}

/// The PlagueDoctor's command this tick for `step`, if it presses one,
/// and whether a press of `step` itself (else a filler) was sent.
fn press(arena: &Arena, step: Step, report: &PlagueDoctorReport) -> Option<(ArenaCommand, bool)> {
    let me = &arena.fighters()[ME];
    let opponent = &arena.fighters()[FOE];
    let cast = |key: &'static str, target: usize| ArenaCommand::Cast {
        actor: ME,
        spell: spell(key),
        target: Some(target),
    };
    // The builder, while a step waits, keeping the Mana the step needs.
    let keep = match step {
        Step::Cast(key) => mana_of(key),
        _ => 0,
    };
    let filler = || {
        (me.resource(Resource::Mana) >= keep + mana_of("bile_needle")
            && ready(arena, "bile_needle", FOE))
        .then(|| (cast("bile_needle", FOE), false))
    };
    let own = |key: &'static str| {
        let target = target_of(key);
        ready(arena, key, target).then(|| (cast(key, target), true))
    };
    let when = |wait: bool, key: &'static str| if wait { own(key) } else { None };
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
        // Lye Wash once the opponent's Bulwark is up.
        Step::Cast("lye_wash") => when(holds(opponent, "bulwark"), "lye_wash"),
        // Throat Needle once the opponent's cast is under way.
        Step::Cast("throat_needle") => when(opponent.active_cast.is_some(), "throat_needle"),
        // Quicksilver Tonic once the Thornbind holds it.
        Step::Cast("quicksilver_tonic") => when(holds(me, "thornbind"), "quicksilver_tonic"),
        // Purging Salts once a second Thornbind and Blight are on it.
        Step::Cast("purging_salts") => when(
            holds(me, "thornbind") && holds(me, "blight"),
            "purging_salts",
        ),
        // Mithridate once the second Blight is on it.
        Step::Cast("mithridate") => when(holds(me, "blight"), "mithridate"),
        // Theriac once hurt by its whole heal.
        Step::Cast("theriac") => {
            let heal = heal_of("theriac");
            when(me.health + heal <= me.max_health(), "theriac").or_else(filler)
        }
        // Choke Spores once the opponent has struck the shrouded ally and
        // is not casting.
        Step::Cast("choke_spores") => when(
            report.shrouded && opponent.active_cast.is_none(),
            "choke_spores",
        ),
        // Fume Flask at the opponent's feet.
        Step::FumeFlask => {
            let point = opponent.position;
            (me.active_cast.is_none()
                && me.gcd_remaining == 0
                && arena.can_cast_at(ME, spell("fume_flask"), point).is_ok())
            .then_some((
                ArenaCommand::CastAt {
                    actor: ME,
                    spell: spell("fume_flask"),
                    point,
                },
                true,
            ))
            .or_else(filler)
        }
        // Caustic Rupture under Plague Bell, on the dart.
        Step::Cast("caustic_rupture") => own("caustic_rupture").or_else(filler),
        Step::Cast("mercy_dose") => own("mercy_dose").or_else(|| finisher(arena)),
        Step::Cast(key) => own(key).or_else(filler),
        Step::Finish => finisher(arena),
    }
}

/// The finish's rotation: the strains when off, Caustic Rupture, needles.
fn finisher(arena: &Arena) -> Option<(ArenaCommand, bool)> {
    let opponent = &arena.fighters()[FOE];
    for key in [
        "toxic_dart",
        "wasting_ague",
        "caustic_rupture",
        "bile_needle",
    ] {
        let missing = !matches!(key, "toxic_dart" | "wasting_ague") || !holds_mine(opponent, key);
        if missing && ready(arena, key, FOE) {
            return Some((
                ArenaCommand::Cast {
                    actor: ME,
                    spell: spell(key),
                    target: Some(FOE),
                },
                false,
            ));
        }
    }
    None
}

/// The opponent's command this tick, if any, for the script's `current`
/// step: Bulwark for Lye Wash, Rift Bolt for Throat Needle, Thornbind for
/// Quicksilver Tonic, Thornbind and Blight for Purging Salts, Blight for
/// Mithridate, Rift Bolts for Theriac to heal, Rift Bolt at the shrouded
/// ally; Mend below half health
/// until the finish.
fn opponent_acts(
    arena: &Arena,
    current: Option<Step>,
    finishing: bool,
    foe: &mut Foe,
) -> Option<ArenaCommand> {
    let opponent = &arena.fighters()[FOE];
    let cast = |key: &str, target: usize| ArenaCommand::Cast {
        actor: FOE,
        spell: spell(key),
        target: Some(target),
    };
    let can = |key: &str, target: usize| {
        opponent.gcd_remaining == 0 && arena.can_cast(FOE, spell(key), Some(target)).is_ok()
    };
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
        Some(Step::Cast("lye_wash")) => once(&mut foe.bulwark, "bulwark", FOE),
        Some(Step::Cast("throat_needle")) => once(&mut foe.bolted, "rift_bolt", ME),
        Some(Step::Cast("quicksilver_tonic")) => once(&mut foe.bound, "thornbind", ME),
        // Once Quicksilver Tonic's ward is off.
        Some(Step::Cast("purging_salts")) if !holds(&arena.fighters()[ME], "quicksilver_tonic") => {
            once(&mut foe.bound_again, "thornbind", ME)
                .or_else(|| once(&mut foe.blighted, "blight", ME))
        }
        Some(Step::Cast("mithridate")) => once(&mut foe.blighted_again, "blight", ME),
        // A Rift Bolt through Waxed Coat, for Theriac to heal.
        Some(Step::Cast("theriac")) if can("rift_bolt", ME) => Some(cast("rift_bolt", ME)),
        Some(Step::Cast("choke_spores")) if holds(&arena.fighters()[ALLY], "quarantine_shroud") => {
            once(&mut foe.struck_ally, "rift_bolt", ALLY)
        }
        _ => None,
    };
    wanted.or_else(|| {
        (!finishing && opponent.health < opponent.max_health() / 2 && can("mend", FOE))
            .then(|| cast("mend", FOE))
    })
}

/// Runs the scenario on `layout` (the colosseum's shape: rooms north and
/// south on the centre line, open floor between).
pub fn run(layout: &Layout) -> Result<PlagueDoctorReport, String> {
    let mut arena = Arena::trial(layout.clone(), &SEATS).ok_or("no PlagueDoctor trial")?;
    let mut report = PlagueDoctorReport::default();
    let mut step = 0;
    let mut foe = Foe::default();
    while arena.tick() < MAX_TICKS && report.died.is_none() {
        let tick = arena.tick();
        let mut commands = Vec::new();
        let current = SCRIPT.get(step).copied();
        let finishing = step >= FINISH_FROM;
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
        // The PlagueDoctor walks to stand near it (not while casting or
        // leaping), and faces it otherwise, for its cone.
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
        // The ally walks out to stand near it.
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
        // The partner walks out beside the opponent and mends it.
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
            if !finishing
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
        if let Some(command) = opponent_acts(&arena, current, finishing, &mut foe) {
            commands.push(command);
        }
        let pressed = current.and_then(|current| press(&arena, current, &report));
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

fn toxicity(fighter: &Combatant) -> u32 {
    fighter.resource(Resource::Toxicity)
}

/// What a step's own press did.
fn record(
    report: &mut PlagueDoctorReport,
    arena: &Arena,
    before: &[Combatant],
    step: Step,
    events: &[ArenaEvent],
) {
    let me = &arena.fighters()[ME];
    match step {
        Step::Cast("lye_wash") => {
            report.washed = events.iter().any(|event| {
                matches!(*event, ArenaEvent::Dispelled { target: FOE, aura, .. }
                    if aura == spell("bulwark"))
            });
        }
        Step::Cast("quicksilver_tonic") => {
            report.tonic = !holds(me, "thornbind") && holds(me, "quicksilver_tonic");
        }
        Step::Cast("purging_salts") => {
            report.salts = !holds(me, "thornbind") && !holds(me, "blight");
        }
        Step::Cast("mithridate") => {
            report.mithridate = !holds(me, "blight") && holds(me, "mithridate");
        }
        Step::Cast("waxed_coat") => {
            report.coat = me
                .auras
                .iter()
                .filter(|aura| aura.spell == spell("waxed_coat") && aura.is_shield())
                .map(|aura| aura.amount)
                .sum();
        }
        Step::Cast("choke_spores") => {
            report.choked = controlled(events, "choke_spores", Control::Silence).is_some();
        }
        Step::Cast("resin_bloom") => {
            report.rooted = controlled(events, "resin_bloom", Control::Root).is_some();
        }
        Step::Cast("rigor_dart") => {
            report.stunned = controlled(events, "rigor_dart", Control::Stun).unwrap_or(0);
        }
        Step::Cast("censer_vault") => {
            report.vault.0 = -distance(before[ME].position, before[FOE].position);
        }
        _ => {}
    }
}

/// What every tick shows.
fn observe(
    report: &mut PlagueDoctorReport,
    arena: &Arena,
    before: &[Combatant],
    events: &[ArenaEvent],
    tick: u64,
) {
    let me = &arena.fighters()[ME];
    let gained = toxicity(me).saturating_sub(toxicity(&before[ME]));
    // Censer Vault's leap: the distance gained from the opponent once the
    // leap lands (recorded as minus the start distance).
    if report.vault.0 < 0 && me.motion.is_none() && before[ME].motion.is_some() {
        report.vault.0 += distance(me.position, arena.fighters()[FOE].position);
    }
    let jumped = events
        .iter()
        .filter(|event| matches!(event, ArenaEvent::Spread { actor: ME, .. }))
        .count() as u32;
    if jumped > 0 {
        if report.jumps.0 == 0 {
            (report.jumps.1, report.jumps.2) = (jumped, gained);
        }
        report.jumps.0 += jumped;
    }
    for event in events {
        match *event {
            ArenaEvent::Hit {
                actor: ME,
                target: FOE,
                damage,
                source: Source::Spell(s),
                ..
            } if s == spell("bile_needle") => {
                if report.needle.0 == 0 {
                    report.needle = (damage, gained);
                }
                let foe = &before[FOE];
                if report.virulent == 0
                    && holds_mine(foe, "toxic_dart")
                    && holds_mine(foe, "wasting_ague")
                    && !holds(foe, "bulwark")
                    && !holds(&before[ME], "plague_bell")
                {
                    report.virulent = damage;
                }
            }
            ArenaEvent::Hit {
                actor: ME,
                target: FOE,
                damage,
                source: Source::Periodic(s),
                ..
            } if s == spell("toxic_dart") && report.dart_pulse.0 == 0 => {
                report.dart_pulse = (damage, gained);
            }
            ArenaEvent::Hit {
                actor: ME,
                target: FOE,
                damage,
                source: Source::Spell(s) | Source::Periodic(s),
                ..
            } if s == spell("fume_flask") => {
                report.fumes.0 += damage;
            }
            ArenaEvent::Hit {
                actor: ME,
                target: FOE,
                damage,
                source: Source::Spell(s),
                ..
            } if s == spell("caustic_rupture")
                && holds(&before[ME], "plague_bell")
                && report.rupture.1 < 2 =>
            {
                report.rupture.0 += damage;
                report.rupture.1 += 1;
            }
            ArenaEvent::Hit {
                actor: ME,
                target: FOE,
                damage,
                source: Source::Spell(s),
                ..
            } if s == spell("mercy_dose") && report.mercy == 0 => report.mercy = damage,
            ArenaEvent::AuraApplied {
                actor: ME,
                target: FOE,
                spell: s,
                ..
            } if s == spell("numbroot_dart") && report.numbed == 0 => {
                report.numbed = arena.fighters()[FOE].auras.speed_percent() - 100;
            }
            ArenaEvent::AuraApplied {
                target: FOE,
                spell: s,
                ..
            } if s == spell("quarantine_shroud") => report.shrouded = true,
            ArenaEvent::AuraApplied {
                actor: ME,
                target: FOE,
                spell: s,
                ..
            } if s == spell("censer_vault") => report.vault.1 = true,
            ArenaEvent::AuraApplied {
                actor: ME,
                target: FOE,
                spell: s,
                ..
            } if s == spell("toxic_dart")
                && events.iter().any(|event| {
                    matches!(*event, ArenaEvent::Hit { actor: ME, target: FOE,
                        source: Source::Spell(f) | Source::Periodic(f), .. }
                        if f == spell("fume_flask"))
                }) =>
            {
                report.fumes.1 = true;
            }
            ArenaEvent::CastInterrupted {
                actor: FOE,
                spell: s,
                reason: InterruptReason::Interrupted,
                ..
            } if s == spell("rift_bolt") => report.needled = true,
            ArenaEvent::ControlApplied {
                actor: ME,
                target: FOE,
                control: Control::Incapacitate,
                spell: s,
                ..
            } if s == spell("slumber_phial") => {
                report.slept = true;
                report.cured = holds_mine(&before[FOE], "toxic_dart")
                    && !holds_mine(&arena.fighters()[FOE], "toxic_dart");
            }
            ArenaEvent::Healed {
                actor: ME,
                target: ME,
                amount,
                source: Source::Spell(s),
                ..
            } if s == spell("theriac") => report.theriac = amount,
            ArenaEvent::Died {
                actor: FOE,
                killer,
                source,
            } => report.died = Some((tick, killer, source)),
            _ => {}
        }
    }
}

fn damage(key: &str) -> u32 {
    effects(key)
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Damage { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap_or(0)
}

/// What `key` costs in Mana.
fn mana_of(key: &str) -> u32 {
    spell(key)
        .spell()
        .resource_costs
        .iter()
        .filter(|cost| cost.resource == Resource::Mana)
        .map(|cost| cost.amount)
        .sum()
}

fn heal_of(key: &str) -> u32 {
    effects(key)
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Heal { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap_or(0)
}

fn toxicity_of(key: &str) -> u32 {
    effects(key)
        .iter()
        .map(|effect| match effect {
            SpellEffect::GainResource {
                resource: Resource::Toxicity,
                amount,
            } => *amount,
            _ => 0,
        })
        .sum()
}

/// The Toxicity Catching Fever gives a jump.
fn jump_toxicity() -> u32 {
    use arena_sim::data::{CombatData, GainTrigger, PassiveEffectData};
    CombatData::embedded()
        .class_of(PLAGUEDOCTOR)
        .into_iter()
        .flat_map(|file| &file.passives)
        .flat_map(|passive| &passive.effects)
        .find_map(|effect| match effect {
            PassiveEffectData::ResourceGain { resource, gain }
                if resource == "Toxicity" && gain.trigger == GainTrigger::OnStrainJump =>
            {
                Some(gain.amount)
            }
            _ => None,
        })
        .unwrap_or(0)
}

/// Virulent Load's percent.
fn virulent_percent() -> i32 {
    arena_sim::spells::class_kit(PLAGUEDOCTOR)
        .aura_damage
        .first()
        .map_or(0, |bonus| bonus.percent as i32)
}

/// The scenario's expectations, every number read from the data.
pub fn check(report: &PlagueDoctorReport) -> Result<(), String> {
    let pressed: Vec<Step> = report.steps.iter().map(|&(_, step)| step).collect();
    let wanted = SCRIPT.len() - 1;
    if pressed.len() < wanted || pressed[..wanted] != SCRIPT[..wanted] {
        return Err(format!("the script stopped: steps {pressed:?}"));
    }
    // Every ability of the kit pressed by its own step.
    let file = arena_sim::data::CombatData::embedded()
        .class_of(PLAGUEDOCTOR)
        .ok_or("no PlagueDoctor data")?;
    for ability in file.abilities.iter().filter(|ability| !ability.passive) {
        let key = ability.id.as_str();
        let used = SCRIPT.iter().any(|step| match step {
            Step::Cast(cast) => *cast == key,
            Step::Attack => key == "bile_needle",
            Step::FumeFlask => key == "fume_flask",
            Step::Finish => false,
        });
        if !used {
            return Err(format!("no step uses {key}"));
        }
    }
    // The opener and the passives.
    if report.needle.0 < damage("bile_needle") || report.needle.1 < toxicity_of("bile_needle") {
        return Err(format!("Bile Needle {:?}", report.needle));
    }
    if report.dart_pulse.0 == 0 || report.dart_pulse.1 == 0 {
        return Err(format!("Toxic Dart's pulse {:?}", report.dart_pulse));
    }
    let per_jump = jump_toxicity();
    if report.jumps.0 == 0 || report.jumps.2 < per_jump * report.jumps.1 {
        return Err(format!("Catching Fever {:?}", report.jumps));
    }
    let raised = arena_sim::auras::rated(damage("bile_needle"), virulent_percent());
    if report.virulent != raised {
        return Err(format!(
            "Virulent Load: a needle of {} (wanted {raised})",
            report.virulent
        ));
    }
    let slow = effects("numbroot_dart")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::MovementSpeed { percentage, .. } => Some(i32::from(*percentage)),
            _ => None,
        })
        .unwrap_or(0);
    if report.numbed != slow {
        return Err(format!("Numbroot Dart {}% (of {slow}%)", report.numbed));
    }
    // The trade.
    if !(report.washed && report.needled && report.tonic && report.salts && report.mithridate) {
        return Err(format!(
            "Lye Wash {}, Throat Needle {}, Tonic {}, Salts {}, Mithridate {}",
            report.washed, report.needled, report.tonic, report.salts, report.mithridate
        ));
    }
    let coat = arena_sim::arena::max_health(PLAGUEDOCTOR) * 15 / 100;
    if report.coat != coat || report.theriac != heal_of("theriac") || !report.shrouded {
        return Err(format!(
            "Waxed Coat {} (of {coat}), Theriac {}, shrouded {}",
            report.coat, report.theriac, report.shrouded
        ));
    }
    // The control.
    let stun = effects("rigor_dart")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::CrowdControl { duration_ticks, .. } => Some(*duration_ticks),
            _ => None,
        })
        .unwrap_or(0);
    if !(report.choked && report.rooted && report.slept && report.cured) || report.stunned != stun {
        return Err(format!(
            "Choke {}, Resin {}, Rigor {} (of {stun}), Slumber {} curing {}",
            report.choked, report.rooted, report.stunned, report.slept, report.cured
        ));
    }
    if report.vault.0 < 8_000 || !report.vault.1 {
        return Err(format!("Censer Vault {:?}", report.vault));
    }
    // The burst.
    if report.fumes.0 == 0 || !report.fumes.1 {
        return Err(format!("Fume Flask {:?}", report.fumes));
    }
    if report.rupture.1 < 2 || report.rupture.0 <= damage("caustic_rupture") {
        return Err(format!(
            "Caustic Rupture under Plague Bell {:?}",
            report.rupture
        ));
    }
    if report.mercy < damage("mercy_dose") {
        return Err(format!("Mercy Dose {}", report.mercy));
    }
    match report.died {
        Some((_, Some(ME), _)) => Ok(()),
        other => Err(format!("the opponent did not fall to it: {other:?}")),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_plaguedoctor_scenario_holds_and_replays() {
        let layout = arena_map::colosseum().layout;
        let report = super::run(&layout).unwrap();
        super::check(&report).unwrap();
        assert_eq!(super::run(&layout).unwrap(), report);
    }
}
