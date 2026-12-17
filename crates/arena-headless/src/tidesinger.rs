//! The Tidesinger's headless scenario (Phase 3 step b of
//! planning/CLASS-KITS-PLAN.md, docs/classes/tidesinger.md): a scripted
//! Tidesinger against a fixed opponent, the default test class, using
//! every ability of its kit. A resting ally of the default class walks out
//! to stand near it, and the opponent's partner walks out beside the
//! opponent and mends it until the finish.
//!
//! **Opener.** Lilting Rill, then the attack input (Saltlash) on the
//! beat. **The partner's trade.** The opponent's Rift Bolts at the ally:
//! Mounting Swell, Brimwater at its feet, Breakwater Veil, Hollow of the
//! Wave; its Blights: Clearwater Rinse, Clearing Refrain over both, and
//! Floodtide Canticle sung to the end, which rinses one more. **Control.**
//! Drowned Note stops a Rift Bolt; Sunken Bell, Saltmouth, Shoalsleep Air
//! on the partner, Dragging Eddy beside the opponent, Rolling Breaker and
//! Spindrift Ring push it away. **Its own trade.** Break Free out of the
//! opponent's Clout, Flowing Stride out of its Thornbind, Nacre Mantle,
//! Freshet and Sink Beneath against its Pulses, Wavecrest Glide away.
//! **The save.** The ally stands off; the opponent bolts it below 30% and
//! Drawn Ashore heals it and carries it in. **Finish.** The partner stops
//! mending and the ally bolts the opponent: Saltlash until it falls. While
//! a step waits the Tidesinger alternates Lilting Rill on itself and
//! Saltlash, keeping the beat.
//!
//! It runs on the embedded data and the colosseum with no other input,
//! deterministically, and the check reads every number it needs from the
//! data, so retuning keeps it true.

use std::collections::BTreeMap;

use arena_sim::arena::{
    Arena, ArenaCommand, ArenaEvent, Combatant, InterruptReason, Position, Source,
};
use arena_sim::classes::{Class, Resource};
use arena_sim::diminishing::DrKind;
use arena_sim::map::Layout;
use arena_sim::spells::{Control, GcdType, SpellId, SpellTarget};

pub const TIDESINGER: Class = Class::Tidesinger;
/// The fixed opponent: the default test class (a caster with a big bolt
/// to interrupt, a stun, a root, a Poison damage over time and a heal).
pub const OPPONENT: Class = Class::Test;

/// The Tidesinger (0), the opponent (1), its ally (2) and the opponent's
/// partner (3).
const SEATS: [Class; 4] = [TIDESINGER, OPPONENT, OPPONENT, OPPONENT];
const ME: usize = 0;
const FOE: usize = 1;
const ALLY: usize = 2;
const PARTNER: usize = 3;

/// How long the scenario may run before it is called stuck.
const MAX_TICKS: u64 = 300 * arena_sim::TICKS_PER_SECOND;
/// The opponent walks out of its room until this far from the centre line.
const OPPONENT_STOPS_Z: i32 = -8_000;
/// The Tidesinger walks toward the opponent until this near: inside
/// Spindrift Ring's reach and the opponent's Pulse.
const STAND_MM: i64 = 5_000;
/// The ally walks out until this near the Tidesinger.
const ALLY_STOPS_MM: i64 = 4_000;
/// For the save the ally stands this far to the Tidesinger's side.
const ALLY_OFF_MM: i32 = 9_000;
/// The partner walks out until this near the opponent.
const PARTNER_STOPS_MM: i64 = 4_000;

/// One step of the Tidesinger's script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// `key` at its natural target: the Tidesinger for a self ability,
    /// the ally for a friendly one, else the opponent.
    Cast(&'static str),
    /// The attack input at the opponent (ADR 0125): Saltlash.
    Attack,
    /// Brimwater at the ally's feet.
    Brimwater,
    /// Clearing Refrain between the Tidesinger and its ally.
    Refrain,
    /// Dragging Eddy 3 m from the opponent, toward the Tidesinger.
    Eddy,
    /// Shoalsleep Air on the opponent's partner.
    Sleep,
    /// Saltlash until the opponent falls.
    Finish,
}

/// The script, in order.
pub const SCRIPT: [Step; 26] = [
    // Opener.
    Step::Cast("lilting_rill"),
    Step::Attack,
    // The partner's trade.
    Step::Cast("mounting_swell"),
    Step::Brimwater,
    Step::Cast("breakwater_veil"),
    Step::Cast("hollow_of_the_wave"),
    Step::Cast("clearwater_rinse"),
    Step::Refrain,
    Step::Cast("floodtide_canticle"),
    // Control.
    Step::Cast("drowned_note"),
    Step::Cast("sunken_bell"),
    Step::Cast("saltmouth"),
    Step::Sleep,
    Step::Eddy,
    Step::Cast("rolling_breaker"),
    Step::Cast("spindrift_ring"),
    // Its own trade.
    Step::Cast("break_free"),
    Step::Cast("flowing_stride"),
    Step::Cast("nacre_mantle"),
    Step::Cast("freshet"),
    Step::Cast("sink_beneath"),
    Step::Cast("wavecrest_glide"),
    // The save.
    Step::Cast("drawn_ashore"),
    // Finish.
    Step::Attack,
    Step::Cast("saltlash"),
    Step::Finish,
];

/// The first step of the finish: the partner stops mending from here.
const FINISH_FROM: usize = 23;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TidesingerReport {
    /// The tick each script step was accepted, in order.
    pub steps: Vec<(u64, Step)>,
    /// Spells the Tidesinger used, by key: an instant as it is accepted,
    /// a timed cast as it completes.
    pub completed: BTreeMap<&'static str, u32>,
    /// Healing its spells did, by key.
    pub healed: BTreeMap<&'static str, u32>,
    /// Damage its spells did, by key.
    pub damage: BTreeMap<&'static str, u32>,
    /// Controls its spells landed, by key.
    pub controls: BTreeMap<&'static str, u32>,
    /// Effects its spells took off, by key.
    pub dispels: BTreeMap<&'static str, u32>,
    /// Units its spells moved (itself included), by key.
    pub moved: BTreeMap<&'static str, u32>,
    /// Breakwater Veil's absorbed damage.
    pub absorbed: u32,
    /// Drowned Note stopped the opponent's cast.
    pub drowned: bool,
    /// Blows on the Tidesinger refused by Sink Beneath.
    pub sunk: u32,
    /// The most Cadence it held.
    pub cadence_peak: u32,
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

/// The unit `key` is cast at.
fn target_of(key: &str) -> usize {
    match spell(key).spell().target {
        SpellTarget::SelfTarget => ME,
        SpellTarget::Friendly | SpellTarget::FriendlyNotSelf => ALLY,
        _ => FOE,
    }
}

/// Whether the Tidesinger may press `key` at `target` now.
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

fn below(fighter: &Combatant, percent: u32) -> bool {
    u64::from(fighter.health) * 100 < u64::from(fighter.max_health()) * u64::from(percent)
}

/// The point `mm` from `from` toward `to`.
fn step_toward(from: Position, to: Position, mm: i64) -> Position {
    let gap = distance(from, to).max(1);
    Position {
        x: from.x + ((i64::from(to.x - from.x) * mm) / gap) as i32,
        z: from.z + ((i64::from(to.z - from.z) * mm) / gap) as i32,
    }
}

/// The Tidesinger's command this tick for `step`, if it presses one,
/// and whether a press of `step` itself (else a filler) was sent.
fn press(arena: &Arena, step: Step) -> Option<(ArenaCommand, bool)> {
    let me = &arena.fighters()[ME];
    let opponent = &arena.fighters()[FOE];
    let ally = &arena.fighters()[ALLY];
    let cast = |key: &'static str, target: usize| ArenaCommand::Cast {
        actor: ME,
        spell: spell(key),
        target: Some(target),
    };
    // While a step waits: Saltlash (Tide) after a Song spell, else Lilting
    // Rill (Song) on itself: the beat, and Cadence for the Tide spells.
    let song_beat = me
        .tempo
        .beat
        .is_some_and(|beat| Some(beat.school) == spell("lilting_rill").spell().school);
    let filler = || {
        if song_beat && !holds(opponent, "shoalsleep_air") && ready(arena, "saltlash", FOE) {
            Some((cast("saltlash", FOE), false))
        } else {
            ready(arena, "lilting_rill", ME).then(|| (cast("lilting_rill", ME), false))
        }
    };
    let own = |key: &'static str| {
        let target = target_of(key);
        ready(arena, key, target).then(|| (cast(key, target), true))
    };
    let when = |wait: bool, key: &'static str| if wait { own(key) } else { None };
    let at = |key: &'static str, point: Position| {
        (me.active_cast.is_none()
            && me.gcd_remaining == 0
            && arena.can_cast_at(ME, spell(key), point).is_ok())
        .then_some((
            ArenaCommand::CastAt {
                actor: ME,
                spell: spell(key),
                point,
            },
            true,
        ))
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
                .or_else(filler)
        }
        // The heals wait for a hurt ally.
        Step::Cast("mounting_swell") => when(below(ally, 90), "mounting_swell").or_else(filler),
        Step::Brimwater => below(ally, 95)
            .then(|| at("brimwater", ally.position))
            .flatten()
            .or_else(filler),
        // The cleanses wait for the Blight.
        Step::Cast("clearwater_rinse") => {
            when(holds(ally, "blight"), "clearwater_rinse").or_else(filler)
        }
        Step::Refrain => (holds(ally, "blight") && holds(me, "blight"))
            .then(|| {
                let mid = Position {
                    x: (me.position.x + ally.position.x) / 2,
                    z: (me.position.z + ally.position.z) / 2,
                };
                at("clearing_refrain", mid)
            })
            .flatten()
            .or_else(filler),
        // Floodtide Canticle once the ally is hurt and blighted.
        Step::Cast("floodtide_canticle") => when(
            holds(ally, "blight") && below(ally, 90),
            "floodtide_canticle",
        )
        .or_else(filler),
        // Drowned Note once the opponent's bolt is under way.
        Step::Cast("drowned_note") => {
            when(opponent.active_cast.is_some(), "drowned_note").or_else(filler)
        }
        // Saltmouth once Sunken Bell is over.
        Step::Cast("saltmouth") => {
            when(!opponent.auras.controls().lost_control(), "saltmouth").or_else(filler)
        }
        Step::Sleep => ready(arena, "shoalsleep_air", PARTNER)
            .then(|| (cast("shoalsleep_air", PARTNER), true))
            .or_else(filler),
        Step::Eddy => at(
            "dragging_eddy",
            step_toward(opponent.position, me.position, 3_000),
        )
        .or_else(filler),
        // Spindrift Ring once the opponent stands within its reach and its
        // Displacement diminishing returns have reset (the Eddy's pull and
        // the Breaker's push were its first two).
        Step::Cast("spindrift_ring") => when(
            distance(me.position, opponent.position) < 7_000
                && !opponent
                    .diminishing
                    .active()
                    .any(|(kind, _)| kind == DrKind::Displacement),
            "spindrift_ring",
        )
        .or_else(filler),
        // Break Free once the Clout has held a moment.
        Step::Cast("break_free") => when(
            holds(me, "clout") && me.auras.controls().has(Control::Stun),
            "break_free",
        ),
        // Flowing Stride once the Thornbind holds it.
        Step::Cast("flowing_stride") => when(holds(me, "thornbind"), "flowing_stride"),
        Step::Cast("freshet") => when(below(me, 95), "freshet").or_else(filler),
        // Wavecrest Glide once Sink Beneath is over and it walks away.
        Step::Cast("wavecrest_glide") => when(!holds(me, "sink_beneath"), "wavecrest_glide"),
        // Drawn Ashore once the standing-off ally is below its gate.
        Step::Cast("drawn_ashore") => {
            when(distance(ally.position, me.position) > 7_000, "drawn_ashore").or_else(filler)
        }
        // Rolling Breaker once Dragging Eddy's zone has ended (its pull
        // drags the opponent first).
        Step::Cast("rolling_breaker") => when(eddy_over(me), "rolling_breaker").or_else(filler),
        Step::Cast(key) => own(key).or_else(filler),
        Step::Finish => (!holds(opponent, "shoalsleep_air") && ready(arena, "saltlash", FOE))
            .then(|| (cast("saltlash", FOE), false))
            .or_else(|| {
                ready(arena, "lilting_rill", ME).then(|| (cast("lilting_rill", ME), false))
            }),
    }
}

/// Whether the Tidesinger's last Dragging Eddy has ended: its cooldown
/// has run longer than its zone lasts.
fn eddy_over(me: &Combatant) -> bool {
    let def = spell("dragging_eddy").spell();
    let zone = def
        .area
        .as_ref()
        .and_then(|area| area.zone.as_ref())
        .map_or(0, |zone| zone.duration_ticks);
    let left = me.cooldown_remaining(spell("dragging_eddy"));
    u64::from(left) + u64::from(zone) + 2 <= u64::from(def.cooldown_ticks)
}

/// What the opponent has done for the script so far.
#[derive(Default)]
struct Foe {
    bolted_ally: u32,
    blighted: u32,
    clouted: bool,
    bound: bool,
}

/// The opponent's command this tick, if any, for the script's `current`
/// step: Rift Bolts at the ally for the heals, Blights for the cleanses,
/// a Rift Bolt for Drowned Note, a Clout and a Thornbind on the
/// Tidesinger, Pulses at it through its defensives, Rift Bolts at the
/// standing-off ally for the save; Mend below half health until the
/// finish.
fn opponent_acts(
    arena: &Arena,
    current: Option<Step>,
    finishing: bool,
    foe: &mut Foe,
) -> Option<ArenaCommand> {
    let opponent = &arena.fighters()[FOE];
    let me = &arena.fighters()[ME];
    let ally = &arena.fighters()[ALLY];
    let cast = |key: &str, target: usize| ArenaCommand::Cast {
        actor: FOE,
        spell: spell(key),
        target: Some(target),
    };
    let can = |key: &str, target: usize| {
        opponent.gcd_remaining == 0 && arena.can_cast(FOE, spell(key), Some(target)).is_ok()
    };
    if opponent.active_cast.is_some() || opponent.auras.controls().lost_control() {
        return None;
    }
    let wanted = match current {
        // Rift Bolts at the ally while it is high, for the heals.
        Some(Step::Cast("mounting_swell") | Step::Brimwater | Step::Cast("breakwater_veil"))
            if !below(ally, 70) && can("rift_bolt", ALLY) =>
        {
            foe.bolted_ally += 1;
            Some(cast("rift_bolt", ALLY))
        }
        // Blights for the cleanses: the ally, then both for the Refrain.
        Some(Step::Cast("clearwater_rinse") | Step::Cast("floodtide_canticle"))
            if !holds(ally, "blight") && can("blight", ALLY) =>
        {
            foe.blighted += 1;
            Some(cast("blight", ALLY))
        }
        Some(Step::Refrain) if !holds(ally, "blight") && can("blight", ALLY) => {
            foe.blighted += 1;
            Some(cast("blight", ALLY))
        }
        Some(Step::Refrain) if !holds(me, "blight") && can("blight", ME) => {
            foe.blighted += 1;
            Some(cast("blight", ME))
        }
        // A Pulse at the ally for Floodtide's heals once it is blighted.
        Some(Step::Cast("floodtide_canticle")) if !below(ally, 90) && can("rift_bolt", ALLY) => {
            Some(cast("rift_bolt", ALLY))
        }
        // A Rift Bolt for Drowned Note to stop.
        Some(Step::Cast("drowned_note")) if can("rift_bolt", ME) => Some(cast("rift_bolt", ME)),
        Some(Step::Cast("break_free")) if !foe.clouted && can("clout", ME) => {
            foe.clouted = true;
            Some(cast("clout", ME))
        }
        Some(Step::Cast("flowing_stride")) if !foe.bound && can("thornbind", ME) => {
            foe.bound = true;
            Some(cast("thornbind", ME))
        }
        // Pulses at the Tidesinger through its defensives.
        Some(Step::Cast("nacre_mantle" | "freshet" | "sink_beneath" | "wavecrest_glide"))
            if can("pulse", ME) =>
        {
            Some(cast("pulse", ME))
        }
        // Rift Bolts at the standing-off ally until it is below 30%.
        Some(Step::Cast("drawn_ashore"))
            if distance(ally.position, me.position) > 7_000
                && !below(ally, 30)
                && can("rift_bolt", ALLY) =>
        {
            Some(cast("rift_bolt", ALLY))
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
pub fn run(layout: &Layout) -> Result<TidesingerReport, String> {
    let mut arena = Arena::trial(layout.clone(), &SEATS).ok_or("no Tidesinger trial")?;
    let mut report = TidesingerReport::default();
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
        // The opponent walks a little way out of its room, then stands.
        let opponent_walks =
            opponent.position.z < OPPONENT_STOPS_Z && tick < 30 * arena_sim::TICKS_PER_SECOND;
        commands.push(ArenaCommand::Move {
            actor: FOE,
            x: 0,
            z: if opponent_walks { 1_000 } else { 0 },
        });
        // The Tidesinger walks to stand near it (not while casting or
        // moved), and faces it otherwise; for Wavecrest Glide it walks
        // away, so the wave carries it off.
        // (It stands its ground while sunk, so the Pulses meet the pool.)
        let gliding = current == Some(Step::Cast("wavecrest_glide")) && !holds(me, "sink_beneath");
        if gliding && me.motion.is_none() {
            let (x, z) = toward(opponent.position, me.position);
            commands.push(ArenaCommand::Move { actor: ME, x, z });
        } else if me.active_cast.is_none()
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
        // The ally walks out to stand near it, except for the save, when
        // it stands off to the side until Drawn Ashore carries it in.
        let saving = current == Some(Step::Cast("drawn_ashore"));
        let (ally_goal, ally_stops) = if saving {
            (
                Position {
                    x: me.position.x + ALLY_OFF_MM,
                    z: me.position.z,
                },
                1_000,
            )
        } else {
            (me.position, ALLY_STOPS_MM)
        };
        if distance(ally.position, ally_goal) > ally_stops
            && ally.motion.is_none()
            && ally.active_cast.is_none()
        {
            let (x, z) = toward(ally.position, ally_goal);
            commands.push(ArenaCommand::Move { actor: ALLY, x, z });
        } else {
            commands.push(ArenaCommand::Move {
                actor: ALLY,
                x: 0,
                z: 0,
            });
            // In the finish the ally bolts the opponent.
            if finishing
                && ally.active_cast.is_none()
                && arena.can_cast(ALLY, spell("rift_bolt"), Some(FOE)).is_ok()
            {
                commands.push(ArenaCommand::Cast {
                    actor: ALLY,
                    spell: spell("rift_bolt"),
                    target: Some(FOE),
                });
            }
        }
        // The partner walks out beside the opponent and mends it.
        let partner = &arena.fighters()[PARTNER];
        if distance(partner.position, opponent.position) > PARTNER_STOPS_MM
            && partner.motion.is_none()
        {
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
        let pressed = current.and_then(|current| press(&arena, current));
        if let Some((command, _)) = pressed {
            commands.push(command);
        }
        let events = arena.step(&commands);
        let refused = events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Rejected { actor: ME, .. }));
        // An instant counts as used when accepted; a timed cast when it
        // completes (`observe`).
        if let Some((command, _)) = pressed
            && !refused
        {
            let used = match command {
                ArenaCommand::Cast { spell, .. } | ArenaCommand::CastAt { spell, .. } => {
                    Some(spell)
                }
                ArenaCommand::Attack { .. } => Some(self::spell("saltlash")),
                _ => None,
            };
            if let Some(used) = used.filter(|used| used.spell().cast_ticks == 0)
                && let Some(key) = key_of(used)
            {
                *report.completed.entry(key).or_default() += 1;
            }
        }
        if let (Some(current), Some((_, true))) = (current, pressed)
            && !refused
        {
            report.steps.push((tick, current));
            if current != Step::Finish {
                step += 1;
            }
        }
        observe(&mut report, &arena, &events, tick);
    }
    report.hash = arena.state_hash();
    Ok(report)
}

/// The kit's key for a spell of the Tidesinger's kit, or `None`.
fn key_of(spell: SpellId) -> Option<&'static str> {
    arena_sim::spells::class_kit(TIDESINGER)
        .spells
        .contains(&spell)
        .then(|| spell.key())
}

/// What every tick shows.
fn observe(report: &mut TidesingerReport, arena: &Arena, events: &[ArenaEvent], tick: u64) {
    let me = &arena.fighters()[ME];
    report.cadence_peak = report.cadence_peak.max(me.resource(Resource::Cadence));
    let add = |map: &mut BTreeMap<&'static str, u32>, spell: SpellId, amount: u32| {
        if let Some(key) = key_of(spell) {
            *map.entry(key).or_default() += amount;
        }
    };
    let sunk = holds(me, "sink_beneath");
    for event in events {
        match *event {
            ArenaEvent::CastCompleted {
                actor: ME, spell, ..
            } => {
                add(&mut report.completed, spell, 1);
            }
            ArenaEvent::Healed {
                actor: ME,
                amount,
                source: Source::Spell(spell) | Source::Periodic(spell),
                ..
            } => add(&mut report.healed, spell, amount),
            ArenaEvent::Hit {
                actor: ME,
                damage,
                source: Source::Spell(spell),
                ..
            } => add(&mut report.damage, spell, damage),
            ArenaEvent::ControlApplied {
                actor: ME, spell, ..
            } => add(&mut report.controls, spell, 1),
            ArenaEvent::Dispelled {
                actor: ME, spell, ..
            } => add(&mut report.dispels, spell, 1),
            ArenaEvent::Displaced {
                actor: ME, spell, ..
            } => add(&mut report.moved, spell, 1),
            ArenaEvent::Absorbed { amount, shield, .. } if shield == spell("breakwater_veil") => {
                report.absorbed += amount
            }
            ArenaEvent::CastInterrupted {
                actor: FOE,
                reason: InterruptReason::Interrupted,
                ..
            } => report.drowned = true,
            ArenaEvent::Immune { target: ME, .. } if sunk => report.sunk += 1,
            ArenaEvent::Died {
                actor: FOE,
                killer,
                source,
            } => report.died = Some((tick, killer, source)),
            _ => {}
        }
    }
}

/// Checks the report: every ability of the kit was used, each did what it
/// says, and the opponent fell.
pub fn check(report: &TidesingerReport) -> Result<(), String> {
    for &id in &arena_sim::spells::class_kit(TIDESINGER).spells {
        let key = id.key();
        if report.completed.get(key).copied().unwrap_or(0) == 0 {
            return Err(format!("{key} was never completed"));
        }
    }
    let need = |map: &BTreeMap<&'static str, u32>, what: &str, keys: &[&str]| {
        for key in keys {
            if map.get(key).copied().unwrap_or(0) == 0 {
                return Err(format!("{key}: no {what}"));
            }
        }
        Ok(())
    };
    need(
        &report.healed,
        "heal",
        &[
            "lilting_rill",
            "mounting_swell",
            "brimwater",
            "floodtide_canticle",
            "drawn_ashore",
            "freshet",
            "clearwater_rinse",
        ],
    )?;
    need(&report.damage, "damage", &["saltlash", "rolling_breaker"])?;
    need(
        &report.controls,
        "control",
        &["sunken_bell", "saltmouth", "shoalsleep_air"],
    )?;
    need(
        &report.dispels,
        "dispel",
        &["clearwater_rinse", "clearing_refrain", "floodtide_canticle"],
    )?;
    need(
        &report.moved,
        "move",
        &[
            "dragging_eddy",
            "spindrift_ring",
            "rolling_breaker",
            "drawn_ashore",
            "wavecrest_glide",
        ],
    )?;
    if report.absorbed == 0 {
        return Err("Breakwater Veil absorbed nothing".into());
    }
    if !report.drowned {
        return Err("Drowned Note stopped no cast".into());
    }
    if report.sunk == 0 {
        return Err("Sink Beneath refused no blow".into());
    }
    if report.cadence_peak <= 30 {
        return Err("Cadence never rose".into());
    }
    match report.died {
        Some((_, Some(ME | ALLY), _)) => Ok(()),
        other => Err(format!(
            "the opponent did not fall to the Tidesinger's side: {other:?}"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tidesinger_scenario_holds_and_replays() {
        let layout = arena_map::colosseum().layout;
        let report = run(&layout).unwrap();
        assert_eq!(check(&report), Ok(()), "{report:#?}");
        assert_eq!(run(&layout).unwrap(), report);
    }
}
