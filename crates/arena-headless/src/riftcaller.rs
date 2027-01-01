//! The Riftcaller's headless scenario (Phase 3 step b of
//! planning/CLASS-KITS-PLAN.md, docs/classes/riftcaller.md): a scripted
//! Riftcaller against a fixed opponent, the default test class, playing
//! the kit's gameplay loop from its class file. A resting ally of the
//! default class walks out to stand beside it for its team abilities, and
//! the opponent's partner waits in its room.
//!
//! **Opener.** The Riftcaller walks out to 10 m of the opponent, opens a
//! Tear at its feet with Score the Air, builds Flux with Rift Bolt and
//! Stretched Miles it. **Burst.** Pocket Fold, Seamrend (half-price
//! spenders, more Arcane damage, a third Tear), Sundering Lance, a Tear at
//! 3 m from it and Seam Collapse pulling it in, Ashfall Breach under
//! it; Pare Away takes its Bulwark. **Control.** Unthread stops its Rift
//! Bolt, Soundless Rift, Elsewhere; a Tear beside it and Misplace throws
//! it half way there (Seam Collapse moved it moments before: the
//! Displacement diminishing returns), rooted. **Defence.** The opponent walks in and, once the
//! diminishing returns have worn off, Repulse Seam throws it back; Frictionless breaks its Thornbind; a Tear behind and
//! Stepthrough leaves for it; Warp Mantle, Reknit once hurt, Interstice
//! (the opponent's Pulse refused meanwhile). **Team.** Crossing Seam swaps
//! with the ally and Bent Haven covers it. **Finish.** Rift Bolts until
//! Brimming (80 Flux) and a Brimming Sundering Lance, Fold Shut once the
//! opponent is below its threshold, then Rift Bolt and Sundering Lance
//! until it falls. Restless Space pays Flux for every enemy moved by
//! Repulse Seam, Seam Collapse and Misplace. While a step waits the
//! Riftcaller casts Rift Bolt, its builder; it walks back to 10 m when
//! farther. From the burst to the finish the opponent mends itself below
//! half health, so it lives to the finish.
//!
//! It runs on the embedded data and the colosseum with no other input,
//! deterministically, and the check reads every number from the data, so
//! retuning keeps it true.

use arena_sim::arena::{
    Arena, ArenaCommand, ArenaEvent, Combatant, InterruptReason, Position, Rejection, Source,
};
use arena_sim::classes::{Class, Resource};
use arena_sim::map::Layout;
use arena_sim::spells::{Control, GcdType, SpellCondition, SpellEffect, SpellId, SpellTarget};

pub const RIFTCALLER: Class = Class::Riftcaller;
/// The fixed opponent: the default test class (a caster with a cast to
/// interrupt, a root, a Magic buff and a heal).
pub const OPPONENT: Class = Class::Test;

/// The Riftcaller (0), the opponent (1), the Riftcaller's resting ally (2)
/// and the opponent's partner (3), which stays in its room.
const SEATS: [Class; 4] = [RIFTCALLER, OPPONENT, OPPONENT, OPPONENT];
const ME: usize = 0;
const FOE: usize = 1;
const ALLY: usize = 2;

/// How long the scenario may run before it is called stuck (180 s).
const MAX_TICKS: u64 = 180 * arena_sim::TICKS_PER_SECOND;
/// The opponent walks out of its room until this far from the centre line.
const OPPONENT_STOPS_Z: i32 = -6_000;
/// The Riftcaller keeps this near the opponent: inside the opponent's
/// Rift Bolt and Thornbind, beyond its Pulse.
const KEEP_MM: i64 = 10_000;
/// The ally walks out until this near the Riftcaller.
const ALLY_STOPS_MM: i64 = 6_000;
/// The opponent walks in for Repulse Seam until this near.
const REPULSE_AT_MM: i64 = 4_000;
/// The Tear Seam Collapse pulls the opponent into: this far from it.
const NEAR_MM: i32 = 3_000;
/// The Tear beside the opponent for Misplace, and behind the Riftcaller
/// for Stepthrough: this far off.
const TEAR_OFF_MM: i32 = 12_000;

/// Where a step opens its Tear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// At the opponent's feet.
    Foe,
    /// 3 m from the opponent (for Seam Collapse to pull it in).
    NearFoe,
    /// Beside the opponent, away from the Riftcaller (for Misplace).
    BesideFoe,
    /// Behind the Riftcaller (for Stepthrough).
    Behind,
}

/// One step of the Riftcaller's script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// `key` at its natural target: the Riftcaller for a self ability, the
    /// ally for an ally's, else the opponent.
    Cast(&'static str),
    /// Score the Air at a spot.
    Tear(Spot),
    /// Ashfall Breach at the opponent's feet.
    Ashfall,
    /// Bent Haven at the ally's feet.
    BentHaven,
    /// Rift Bolts until Brimming, then a Sundering Lance.
    Brim,
    /// Rift Bolt and Sundering Lance until the opponent falls.
    Finish,
}

/// The script, in order.
pub const SCRIPT: [Step; 28] = [
    // Opener.
    Step::Tear(Spot::Foe),
    Step::Cast("riftcaller_rift_bolt"),
    Step::Cast("stretched_mile"),
    // Burst.
    Step::Cast("pocket_fold"),
    Step::Cast("seamrend"),
    Step::Cast("sundering_lance"),
    Step::Tear(Spot::NearFoe),
    Step::Cast("seam_collapse"),
    Step::Ashfall,
    Step::Cast("pare_away"),
    // Control.
    Step::Cast("unthread"),
    Step::Cast("soundless_rift"),
    Step::Cast("elsewhere"),
    Step::Tear(Spot::BesideFoe),
    Step::Cast("misplace"),
    // Defence.
    Step::Cast("repulse_seam"),
    Step::Cast("frictionless"),
    Step::Tear(Spot::Behind),
    Step::Cast("stepthrough"),
    Step::Cast("warp_mantle"),
    Step::Cast("reknit"),
    Step::Cast("interstice"),
    // Team.
    Step::Cast("crossing_seam"),
    Step::BentHaven,
    // Finish.
    Step::Brim,
    Step::Cast("fold_shut"),
    Step::Finish,
    Step::Finish,
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RiftcallerReport {
    /// The tick each script step was accepted, in order.
    pub steps: Vec<(u64, Step)>,
    /// Rift Bolt's first blow and the Flux it built.
    pub bolt: (u32, u32),
    /// Tears opened by Score the Air.
    pub tears: u32,
    /// Stretched Mile's slow on the opponent.
    pub slowed: bool,
    /// Pocket Fold's stun, ticks.
    pub stun: u32,
    /// Sundering Lance in Seamrend: its blow and the Flux it cost.
    pub rent_lance: (u32, u32),
    /// Seam Collapse's blow, the opponent's gap to the Tear after its
    /// pull, and the Flux Restless Space paid for it.
    pub collapse: (u32, i64, u32),
    /// Ashfall Breach's pulses on the opponent.
    pub ashfall: Vec<u32>,
    /// Pare Away purged the opponent's Bulwark.
    pub pared: bool,
    /// The opponent's Rift Bolt stopped by Unthread.
    pub interrupted: bool,
    /// Soundless Rift's silence and Elsewhere's incapacitate.
    pub silenced: bool,
    pub elsewhere: bool,
    /// Misplace: the opponent's gap to the Tear after it, its root and
    /// the Flux Restless Space paid for it.
    pub misplace: (i64, bool, u32),
    /// Repulse Seam: the opponent's gap before and after, and the Flux.
    pub repulse: (i64, i64, u32),
    /// Frictionless broke the opponent's Thornbind.
    pub freed: bool,
    /// Stepthrough's landing gap to its Tear.
    pub stepped: i64,
    /// Warp Mantle held.
    pub mantle: bool,
    /// Reknit's heal at once.
    pub reknit: u32,
    /// The opponent's Pulses refused in Interstice.
    pub shut_away: u32,
    /// Crossing Seam swapped places with the ally (gap of each to the
    /// other's old place).
    pub swapped: (i64, i64),
    /// Bent Haven over the ally.
    pub haven: bool,
    /// Brimming held, and its Sundering Lance's blow.
    pub brimming: bool,
    pub brim_lance: u32,
    /// Fold Shut's blow and the opponent's health before it.
    pub fold: (u32, u32),
    /// The killing blow's tick and source, if the opponent fell, and its
    /// dealer.
    pub died: Option<(u64, Option<Source>, Option<usize>)>,
    /// The last tick the Riftcaller moved the opponent.
    pub moved_at: Option<u64>,
    /// The final state hash, for the replay check.
    pub hash: u64,
    /// Every event, tick-tagged, for printing.
    pub log: Vec<(u64, ArenaEvent)>,
}

fn spell(key: &str) -> SpellId {
    SpellId::named(key)
}

fn flux(fighter: &Combatant) -> u32 {
    fighter.resource(Resource::Flux)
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
        SpellTarget::SelfTarget | SpellTarget::Friendly => ME,
        SpellTarget::FriendlyNotSelf => ALLY,
        _ => FOE,
    }
}

/// Whether the Riftcaller may press `key` at `target` now.
fn ready(arena: &Arena, key: &str, target: usize) -> bool {
    let me = &arena.fighters()[ME];
    let def = spell(key).spell();
    me.active_cast.is_none()
        && (me.gcd_remaining == 0 || def.gcd == GcdType::OffGcd)
        && arena.can_cast(ME, spell(key), Some(target)).is_ok()
}

/// Whether the Riftcaller may press the ground ability `key` at `point`.
fn ready_at(arena: &Arena, key: &str, point: Position) -> bool {
    let me = &arena.fighters()[ME];
    me.active_cast.is_none()
        && me.gcd_remaining == 0
        && arena.can_cast_at(ME, spell(key), point).is_ok()
}

/// Fold Shut's threshold, in percent of health.
fn fold_below() -> u32 {
    spell("fold_shut")
        .spell()
        .conditions
        .iter()
        .find_map(|condition| match condition {
            SpellCondition::TargetHealthBelow(percent) => Some(u32::from(*percent)),
            _ => None,
        })
        .unwrap_or(0)
}

fn below_fold(fighter: &Combatant) -> bool {
    fighter.health < fighter.max_health() * fold_below() / 100
}

/// `from` moved `mm` away from `away` along the line between them.
fn beyond(from: Position, away: Position, mm: i32) -> Position {
    let gap = distance(from, away).max(1) as f64;
    Position {
        x: from.x + (f64::from(from.x - away.x) / gap * f64::from(mm)) as i32,
        z: from.z + (f64::from(from.z - away.z) / gap * f64::from(mm)) as i32,
    }
}

/// Where a Tear step opens its Tear.
fn spot(arena: &Arena, spot: Spot) -> Position {
    let me = arena.fighters()[ME].position;
    let foe = arena.fighters()[FOE].position;
    match spot {
        Spot::Foe => foe,
        Spot::NearFoe => Position {
            x: foe.x + NEAR_MM,
            z: foe.z,
        },
        // Sideways from the opponent, square to the line between them.
        Spot::BesideFoe => Position {
            x: foe.x + TEAR_OFF_MM,
            z: foe.z,
        },
        Spot::Behind => beyond(me, foe, TEAR_OFF_MM),
    }
}

/// What the opponent has done for the script so far.
#[derive(Default)]
struct Foe {
    bulwark: bool,
    bolted: bool,
    bound: bool,
}

/// The Riftcaller's command this tick for `step`, if it presses one, and
/// whether a press of `step` itself (else a filler) was sent.
fn press(arena: &Arena, step: Step, quiet: bool) -> Option<(ArenaCommand, bool)> {
    let me = &arena.fighters()[ME];
    let opponent = &arena.fighters()[FOE];
    let cast = |key: &'static str, target: usize| ArenaCommand::Cast {
        actor: ME,
        spell: spell(key),
        target: Some(target),
    };
    let at = |key: &'static str, point: Position| ArenaCommand::CastAt {
        actor: ME,
        spell: spell(key),
        point,
    };
    // The builder, while a step waits.
    let filler = || {
        ready(arena, "riftcaller_rift_bolt", FOE)
            .then(|| (cast("riftcaller_rift_bolt", FOE), false))
    };
    let own = |key: &'static str| {
        let target = target_of(key);
        ready(arena, key, target).then(|| (cast(key, target), true))
    };
    let after = |done: bool, key: &'static str| if done { own(key) } else { filler() };
    match step {
        Step::Tear(where_) => {
            let point = spot(arena, where_);
            ready_at(arena, "score_the_air", point).then(|| (at("score_the_air", point), true))
        }
        Step::Ashfall => {
            let point = opponent.position;
            ready_at(arena, "ashfall_breach", point).then(|| (at("ashfall_breach", point), true))
        }
        Step::BentHaven => {
            let point = arena.fighters()[ALLY].position;
            ready_at(arena, "bent_haven", point).then(|| (at("bent_haven", point), true))
        }
        // Seamrend once the Riftcaller has Flux for its lance.
        Step::Cast("seamrend") => after(flux(me) >= 30, "seamrend"),
        // Pare Away waits for the opponent's Bulwark.
        Step::Cast("pare_away") => after(holds(opponent, "bulwark"), "pare_away"),
        // Unthread waits for a cast to stop.
        Step::Cast("unthread") => opponent
            .active_cast
            .is_some()
            .then(|| own("unthread"))
            .flatten(),
        // Repulse Seam once the opponent has walked in and its
        // Displacement diminishing returns have worn off.
        Step::Cast("repulse_seam") => (quiet
            && distance(me.position, opponent.position) <= REPULSE_AT_MM)
            .then(|| own("repulse_seam"))
            .flatten(),
        // Frictionless once the opponent's Thornbind holds it.
        Step::Cast("frictionless") => holds(me, "thornbind")
            .then(|| own("frictionless"))
            .flatten(),
        // Reknit once hurt by more than it heals.
        Step::Cast("reknit") => after(me.health + reknit_heal() <= me.max_health(), "reknit"),
        Step::Brim => {
            if holds(me, "brimming") {
                own("sundering_lance")
            } else {
                filler()
            }
        }
        // Fold Shut once the opponent is below its threshold.
        Step::Cast("fold_shut") => {
            if below_fold(opponent) {
                own("fold_shut")
            } else {
                ready(arena, "sundering_lance", FOE)
                    .then(|| (cast("sundering_lance", FOE), false))
                    .or_else(filler)
            }
        }
        Step::Cast(key) => own(key).or_else(filler),
        Step::Finish => {
            for key in ["fold_shut", "sundering_lance", "riftcaller_rift_bolt"] {
                if ready(arena, key, FOE) {
                    return Some((cast(key, FOE), false));
                }
            }
            None
        }
    }
}

/// The Displacement diminishing returns' window, ticks.
fn displacement_window() -> u64 {
    let ms = arena_sim::data::CombatData::embedded()
        .rules()
        .diminishing_returns
        .of(arena_sim::diminishing::DrKind::Displacement)
        .1;
    u64::from(ms) * arena_sim::TICKS_PER_SECOND / 1_000
}

/// Reknit's heal at once.
fn reknit_heal() -> u32 {
    effects("reknit")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Heal { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap_or(0)
}

/// Whether the opponent mends itself at `step`: from the burst until the
/// finish.
fn mends(step: usize) -> bool {
    let from = SCRIPT
        .iter()
        .position(|&step| step == Step::Cast("pocket_fold"))
        .unwrap_or(0);
    let until = SCRIPT
        .iter()
        .position(|&step| step == Step::Brim)
        .unwrap_or(0);
    (from..until).contains(&step)
}

/// Axes from `from` toward `to`, for a move command.
fn toward(from: Position, to: Position) -> (i16, i16) {
    let gap = distance(from, to).max(1) as f64;
    (
        (f64::from(to.x - from.x) / gap * 1_000.0) as i16,
        (f64::from(to.z - from.z) / gap * 1_000.0) as i16,
    )
}

/// The opponent's command this tick, if any, for the script's `current`
/// step: Bulwark for Pare Away, Rift Bolt for Unthread, Thornbind for
/// Frictionless, Pulses at the Riftcaller for Reknit and in Interstice,
/// Mend through the middle.
fn opponent_acts(
    arena: &Arena,
    current: Option<Step>,
    step: usize,
    foe: &mut Foe,
) -> Option<ArenaCommand> {
    let me = &arena.fighters()[ME];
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
    match current {
        Some(Step::Cast("pare_away")) if !foe.bulwark && can("bulwark", FOE) => {
            foe.bulwark = true;
            return Some(cast("bulwark", FOE));
        }
        Some(Step::Cast("unthread")) if !foe.bolted && can("rift_bolt", ME) => {
            foe.bolted = true;
            return Some(cast("rift_bolt", ME));
        }
        Some(Step::Cast("frictionless")) if !foe.bound && can("thornbind", ME) => {
            foe.bound = true;
            return Some(cast("thornbind", ME));
        }
        // Its Pulse while the Riftcaller is not hurt enough for Reknit,
        // and into Interstice (refused).
        Some(Step::Cast("reknit"))
            if me.health + reknit_heal() > me.max_health() && can("pulse", ME) =>
        {
            return Some(cast("pulse", ME));
        }
        Some(Step::Cast("crossing_seam")) if holds(me, "interstice") => {
            return Some(cast("pulse", ME));
        }
        _ => {}
    }
    (mends(step) && opponent.health < opponent.max_health() / 2 && can("mend", FOE))
        .then(|| cast("mend", FOE))
}

/// Runs the scenario on `layout` (the colosseum's shape: rooms north and
/// south on the centre line, open floor between).
pub fn run(layout: &Layout) -> Result<RiftcallerReport, String> {
    let mut arena = Arena::trial(layout.clone(), &SEATS).ok_or("no Riftcaller trial")?;
    let mut report = RiftcallerReport::default();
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
        if step == 0 && opponent.position.z < OPPONENT_STOPS_Z {
            commands.push(ArenaCommand::Move {
                actor: FOE,
                x: 0,
                z: 1_000,
            });
        }
        // The ally walks out to stand beside the Riftcaller.
        if distance(ally.position, me.position) > ALLY_STOPS_MM && ally.motion.is_none() {
            let (x, z) = toward(ally.position, me.position);
            commands.push(ArenaCommand::Move { actor: ALLY, x, z });
        }
        let repulsing = current == Some(Step::Cast("repulse_seam"));
        // The opponent walks in for Repulse Seam.
        if repulsing
            && distance(me.position, opponent.position) > REPULSE_AT_MM
            && !opponent.auras.controls().cannot_walk()
        {
            let (x, z) = toward(opponent.position, me.position);
            commands.push(ArenaCommand::Move { actor: FOE, x, z });
        }
        // The Riftcaller keeps to 10 m of the opponent (not while casting,
        // nor while the opponent walks in).
        if !repulsing
            && me.active_cast.is_none()
            && me.motion.is_none()
            && distance(me.position, opponent.position) > KEEP_MM
        {
            let (x, z) = toward(me.position, opponent.position);
            commands.push(ArenaCommand::Move { actor: ME, x, z });
        }
        if let Some(command) = opponent_acts(&arena, current, step, &mut foe) {
            commands.push(command);
        }
        let quiet = report
            .moved_at
            .is_none_or(|at| tick > at + displacement_window());
        let pressed = current.and_then(|current| press(&arena, current, quiet));
        let before = arena.fighters().to_vec();
        if let Some((command, _)) = pressed {
            commands.push(command);
        }
        let events = arena.step(&commands);
        for event in &events {
            report.log.push((tick, *event));
        }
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
        if current == Some(Step::Finish) && step + 1 < SCRIPT.len() {
            step = SCRIPT.len() - 1;
        }
        observe(&mut report, &arena, &before, &events, tick);
    }
    report.hash = arena.state_hash();
    Ok(report)
}

/// What a step's own press did.
fn record(
    report: &mut RiftcallerReport,
    arena: &Arena,
    before: &[Combatant],
    step: Step,
    events: &[ArenaEvent],
) {
    let me = &arena.fighters()[ME];
    let opponent = &arena.fighters()[FOE];
    let dispelled = |aura: &str, from: usize| {
        events.iter().any(|event| {
            matches!(*event, ArenaEvent::Dispelled { target, aura: a, .. }
                if target == from && a == spell(aura))
        })
    };
    match step {
        Step::Cast("stretched_mile") => report.slowed = holds(opponent, "stretched_mile"),
        Step::Cast("pocket_fold") => {
            report.stun = events
                .iter()
                .find_map(|event| match *event {
                    ArenaEvent::ControlApplied {
                        actor: ME,
                        target: FOE,
                        spell: s,
                        control: Control::Stun,
                        duration_ticks,
                    } if s == spell("pocket_fold") => Some(duration_ticks),
                    _ => None,
                })
                .unwrap_or(0);
        }
        Step::Cast("pare_away") => report.pared = dispelled("bulwark", FOE),
        Step::Cast("unthread") => {
            report.interrupted = events.iter().any(|event| {
                matches!(
                    event,
                    ArenaEvent::CastInterrupted {
                        actor: FOE,
                        reason: InterruptReason::Interrupted,
                        ..
                    }
                )
            });
        }
        Step::Cast("soundless_rift") => {
            report.silenced = opponent.auras.controls().has(Control::Silence);
        }
        Step::Cast("misplace") => {
            let tear = before[ME].anchors.last().map(|anchor| anchor.centre);
            report.misplace = (
                tear.map_or(i64::MAX, |tear| distance(opponent.position, tear)),
                opponent.auras.controls().has(Control::Root),
                flux(me).saturating_sub(flux(&before[ME])),
            );
        }
        Step::Cast("repulse_seam") => {
            report.repulse.0 = distance(before[ME].position, before[FOE].position);
        }
        Step::Cast("frictionless") => report.freed = !holds(me, "thornbind"),
        Step::Cast("stepthrough") => {
            report.stepped = before[ME]
                .anchors
                .last()
                .map_or(i64::MAX, |anchor| distance(me.position, anchor.centre));
        }
        Step::Cast("warp_mantle") => report.mantle = holds(me, "warp_mantle"),
        Step::Cast("reknit") => report.reknit = me.health.saturating_sub(before[ME].health),
        Step::Cast("crossing_seam") => {
            let ally = &arena.fighters()[ALLY];
            report.swapped = (
                distance(me.position, before[ALLY].position),
                distance(ally.position, before[ME].position),
            );
        }
        Step::Cast("fold_shut") => report.fold.1 = before[FOE].health,
        _ => {}
    }
}

/// What every tick shows: blows landing after their casts, Tears opened,
/// the pulls and throws, Ashfall's pulses, controls, Restless Space's
/// Flux, refusals in Interstice, the Haven, Brimming, the death.
fn observe(
    report: &mut RiftcallerReport,
    arena: &Arena,
    before: &[Combatant],
    events: &[ArenaEvent],
    tick: u64,
) {
    let me = &arena.fighters()[ME];
    for event in events {
        match *event {
            ArenaEvent::Hit {
                actor: ME,
                target: FOE,
                damage,
                source: Source::Spell(s),
                ..
            } => {
                if s == spell("riftcaller_rift_bolt") && report.bolt.0 == 0 {
                    report.bolt = (damage, flux(me).saturating_sub(flux(&before[ME])));
                } else if s == spell("sundering_lance") && holds(&before[ME], "seamrend") {
                    if report.rent_lance.0 == 0 {
                        // Its cost is paid as it lands.
                        report.rent_lance = (damage, flux(&before[ME]).saturating_sub(flux(me)));
                    }
                } else if s == spell("sundering_lance") && holds(&before[ME], "brimming") {
                    if report.brim_lance == 0 {
                        report.brim_lance = damage;
                    }
                } else if s == spell("seam_collapse") {
                    report.collapse.0 = damage;
                } else if s == spell("fold_shut") && report.fold.0 == 0 {
                    report.fold.0 = damage;
                }
            }
            // Ashfall's pulses, however the zone deals them.
            ArenaEvent::Hit {
                actor: ME,
                target: FOE,
                damage,
                source,
                ..
            } if source.spell() == Some(spell("ashfall_breach")) => report.ashfall.push(damage),
            ArenaEvent::Anchor {
                actor: ME,
                change: arena_sim::arena::AnchorChange::Opened(_),
                ..
            } => report.tears += 1,
            ArenaEvent::ControlApplied {
                actor: ME,
                target: FOE,
                control: Control::Incapacitate,
                spell: s,
                ..
            } if s == spell("elsewhere") => report.elsewhere = true,
            ArenaEvent::Rejected {
                actor: FOE,
                reason: Rejection::Untargetable,
            } if holds(me, "interstice") => report.shut_away += 1,
            // Where Seam Collapse's pull and Repulse Seam's throw land,
            // and the Flux Restless Space pays as they move it.
            ArenaEvent::Displaced {
                actor: ME,
                target: FOE,
                spell: s,
                to,
                ..
            } => {
                report.moved_at = Some(tick);
                let paid = flux(me).saturating_sub(flux(&before[ME]));
                if s == spell("seam_collapse") {
                    // The nearest of the Tears it closed.
                    let gap = report
                        .log
                        .iter()
                        .filter_map(|(_, event)| match *event {
                            ArenaEvent::Anchor {
                                actor: ME,
                                at,
                                change: arena_sim::arena::AnchorChange::Consumed(s),
                                ..
                            } if s == spell("seam_collapse") => Some(distance(to, at)),
                            _ => None,
                        })
                        .min()
                        .unwrap_or(i64::MAX);
                    report.collapse.1 = gap;
                    report.collapse.2 = paid;
                } else if s == spell("repulse_seam") {
                    report.repulse.1 = distance(me.position, to);
                    report.repulse.2 = paid;
                }
            }
            ArenaEvent::Died {
                actor: FOE,
                killer,
                source,
            } => report.died = Some((tick, source, killer)),
            _ => {}
        }
    }
    report.haven |= holds(&arena.fighters()[ALLY], "bent_haven");
    report.brimming |= holds(me, "brimming");
}

fn effects(key: &str) -> &'static [SpellEffect] {
    &spell(key).spell().effects
}

/// What `key` costs in Flux.
fn cost_of(key: &str) -> u32 {
    spell(key)
        .spell()
        .resource_costs
        .iter()
        .filter(|cost| cost.resource == Resource::Flux)
        .map(|cost| cost.amount)
        .sum()
}

fn percent(key: &str, of: fn(&SpellEffect) -> Option<i16>) -> i32 {
    effects(key).iter().find_map(of).map_or(0, i32::from)
}

fn scaled(amount: u32, by: i32) -> u32 {
    (i64::from(amount) * i64::from(100 + by) / 100) as u32
}

/// The first `Damage` amount of `key`, or of its zone's rules.
fn damage(key: &str) -> u32 {
    let zone = spell(key)
        .spell()
        .area
        .as_ref()
        .and_then(|area| area.zone.as_ref())
        .and_then(|zone| {
            zone.rules
                .iter()
                .flat_map(|rule| &rule.effects)
                .find_map(|effect| match effect {
                    SpellEffect::Damage { amount, .. } => Some(*amount),
                    _ => None,
                })
        });
    effects(key)
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Damage { amount, .. } => Some(*amount),
            _ => None,
        })
        .or(zone)
        .unwrap_or(0)
}

/// The Flux `key` grants by a plain effect.
fn gain(key: &str) -> u32 {
    effects(key)
        .iter()
        .map(|effect| match effect {
            SpellEffect::GainResource {
                resource: Resource::Flux,
                amount,
            } => *amount,
            _ => 0,
        })
        .sum()
}

/// Restless Space's Flux for one enemy moved.
fn restless() -> u32 {
    let kit = arena_sim::spells::class_kit(RIFTCALLER);
    kit.gains
        .iter()
        .find(|rule| rule.trigger == arena_sim::data::GainTrigger::OnUnitMoved)
        .map_or(0, |rule| rule.amount)
}

/// The scenario's expectations, every number read from the data.
pub fn check(report: &RiftcallerReport) -> Result<(), String> {
    let pressed: Vec<Step> = report.steps.iter().map(|&(_, step)| step).collect();
    let wanted = SCRIPT.len() - 2;
    if pressed.len() < wanted || pressed[..wanted] != SCRIPT[..wanted] {
        return Err(format!("the script stopped: steps {pressed:?}"));
    }
    // The opener.
    if report.bolt != (damage("riftcaller_rift_bolt"), gain("riftcaller_rift_bolt")) {
        return Err(format!("Rift Bolt {:?}", report.bolt));
    }
    if report.tears < 4 || !report.slowed {
        return Err(format!(
            "{} Tears; Stretched Mile slowed {}",
            report.tears, report.slowed
        ));
    }
    // The burst.
    let stun = effects("pocket_fold")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::CrowdControl { duration_ticks, .. } => Some(*duration_ticks),
            _ => None,
        })
        .unwrap_or(0);
    if report.stun == 0 || report.stun > stun {
        return Err(format!("Pocket Fold stunned for {} ticks", report.stun));
    }
    let rend = percent("seamrend", |effect| match effect {
        SpellEffect::DamageDone { percentage, .. } => Some(*percentage),
        _ => None,
    });
    if report.rent_lance
        != (
            scaled(damage("sundering_lance"), rend),
            cost_of("sundering_lance") / 2,
        )
    {
        return Err(format!(
            "Sundering Lance in Seamrend {:?}",
            report.rent_lance
        ));
    }
    if report.collapse.0 != scaled(damage("seam_collapse"), rend)
        || report.collapse.1 > 1_000
        || report.collapse.2 < restless()
    {
        return Err(format!("Seam Collapse {:?}", report.collapse));
    }
    let zone = spell("ashfall_breach")
        .spell()
        .area
        .as_ref()
        .and_then(|area| area.zone.as_ref())
        .map_or(0, |zone| zone.duration_ticks / zone.interval_ticks.max(1));
    // Every pulse lands (the Bulwark lowers some).
    if report.ashfall.len() < zone as usize || report.ashfall.contains(&0) {
        return Err(format!("Ashfall Breach {:?}", report.ashfall));
    }
    if !report.pared {
        return Err("Pare Away left the Bulwark".into());
    }
    // Control.
    if !report.interrupted || !report.silenced || !report.elsewhere {
        return Err(format!(
            "Unthread {}; Soundless Rift {}; Elsewhere {}",
            report.interrupted, report.silenced, report.elsewhere
        ));
    }
    // Half the way: Seam Collapse's pull moved it moments before, under the
    // Displacement diminishing returns.
    if report.misplace.0 > i64::from(TEAR_OFF_MM) / 2 + 500
        || !report.misplace.1
        || report.misplace.2 != restless()
    {
        return Err(format!("Misplace {:?}", report.misplace));
    }
    // Defence.
    let thrown = effects("repulse_seam")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Knockback { distance_mm, .. } => Some(i64::from(*distance_mm)),
            _ => None,
        })
        .unwrap_or(0);
    if report.repulse.0 > REPULSE_AT_MM
        || report.repulse.1 < thrown
        || report.repulse.2 < restless()
    {
        return Err(format!("Repulse Seam {:?}", report.repulse));
    }
    if !report.freed || report.stepped > 500 || !report.mantle {
        return Err(format!(
            "Frictionless {}; Stepthrough {} mm off; Warp Mantle {}",
            report.freed, report.stepped, report.mantle
        ));
    }
    if report.reknit < reknit_heal() || report.shut_away == 0 {
        return Err(format!(
            "Reknit {}; {} Pulse(s) refused in Interstice",
            report.reknit, report.shut_away
        ));
    }
    // The team.
    if report.swapped.0 > 500 || report.swapped.1 > 500 || !report.haven {
        return Err(format!(
            "Crossing Seam {:?}; Bent Haven {}",
            report.swapped, report.haven
        ));
    }
    // The finish.
    let brim = effects("brimming")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::ModifyAbilities { modify, .. } => Some(modify.amount_percent),
            _ => None,
        })
        .unwrap_or(0);
    if !report.brimming || report.brim_lance != scaled(damage("sundering_lance"), brim) {
        return Err(format!(
            "Brimming {}; its Sundering Lance {}",
            report.brimming, report.brim_lance
        ));
    }
    let threshold = arena_sim::spells::class_kit(OPPONENT).max_health * fold_below() / 100;
    let (blow, health) = report.fold;
    if blow < damage("fold_shut").min(health) || health >= threshold {
        return Err(format!("Fold Shut {:?}", report.fold));
    }
    match report.died {
        Some((_, _, Some(ME))) => Ok(()),
        other => Err(format!("the opponent did not fall to it: {other:?}")),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_riftcaller_scenario_holds_and_replays() {
        let layout = arena_map::colosseum().layout;
        let report = super::run(&layout).unwrap();
        super::check(&report).unwrap();
        assert_eq!(super::run(&layout).unwrap(), report);
    }
}
