//! The Bloodbinder's headless scenario (Phase 3 step b of
//! planning/CLASS-KITS-PLAN.md, docs/classes/bloodbinder.md): a scripted
//! Bloodbinder against a fixed opponent, the default test class, using
//! every ability of its kit. A resting ally of the default class walks out
//! to stand near it (its Kinbond partner), and the opponent's partner
//! walks out beside the opponent and mends it until the finish.
//!
//! **Opener.** Kinbond on the ally, the attack input (Vein Hook), Thinned
//! Blood and Leaden Veins on the opponent. **The partner's trade.** The
//! opponent's Rift Bolt at the ally moves a fifth onto the Bloodbinder;
//! Clotting Ward, Vital Offering and Crimson Font answer it; Shoulder the
//! Wound takes the opponent's Blight off the ally; Communion of Blood
//! splits the next bolt three ways; Red Wellspring heals the ally;
//! Exchanged Hearts swaps the Bloodbinder's health for the hurt ally's.
//! **Control.** Curdle stops the opponent's Rift Bolt at the ally; Heartseize stuns it; Bloodless Swoon takes the partner;
//! Vertigo Bloom and Congealing Pool hold the opponent; Bursting Vessels
//! bursts it. **Its own trade.** Coagulant Skin and Blood Tithe
//! against the opponent's bolts, Reclaim the Spilled after them,
//! Quickened Pulse out of its Thornbind, Threadwalk to the ally, and
//! Opened Artery once its shared cooldown is over and the ally is below
//! 30%. **Finish.** The partner stops mending: Bursting Vessels and Vein
//! Hook until the opponent falls. While a step waits the Bloodbinder casts
//! Vein Hook (its builder and leech).
//!
//! It runs on the embedded data and the colosseum with no other input,
//! deterministically, and the check reads every number from the data, so
//! retuning keeps it true.

use arena_sim::arena::{
    Arena, ArenaCommand, ArenaEvent, Combatant, InterruptReason, Position, Source,
};
use arena_sim::classes::{Class, Resource};
use arena_sim::links::Transfer;
use arena_sim::map::Layout;
use arena_sim::spells::{Control, GcdType, SpellEffect, SpellId, SpellTarget};

pub const BLOODBINDER: Class = Class::Bloodbinder;
/// The fixed opponent: the default test class (a caster with a big bolt
/// to interrupt, a root, a Poison damage over time and a heal).
pub const OPPONENT: Class = Class::Test;

/// The Bloodbinder (0), the opponent (1), the Bloodbinder's ally (2) and
/// the opponent's partner (3).
const SEATS: [Class; 4] = [BLOODBINDER, OPPONENT, OPPONENT, OPPONENT];
const ME: usize = 0;
const FOE: usize = 1;
const ALLY: usize = 2;
const PARTNER: usize = 3;

/// How long the scenario may run before it is called stuck (280 s: the
/// saves' shared cooldown is long).
const MAX_TICKS: u64 = 280 * arena_sim::TICKS_PER_SECOND;
/// The opponent walks out of its room until this far from the centre line.
const OPPONENT_STOPS_Z: i32 = -8_000;
/// The Bloodbinder walks toward the opponent until this near: within
/// Vertigo Bloom's reach.
const STAND_MM: i64 = 5_000;
/// The ally walks out until this near the Bloodbinder.
const ALLY_STOPS_MM: i64 = 4_000;
/// The partner walks out until this near the opponent.
const PARTNER_STOPS_MM: i64 = 4_000;

/// One step of the Bloodbinder's script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// `key` at its natural target: the Bloodbinder for a self ability,
    /// the ally for a friendly one, else the opponent.
    Cast(&'static str),
    /// The attack input at the opponent (ADR 0125): Vein Hook.
    Attack,
    /// Crimson Font at the ally's feet.
    Font,
    /// Congealing Pool at the opponent's feet.
    Pool,
    /// Bloodless Swoon on the opponent's partner.
    Swoon,
    /// Bursting Vessels and Vein Hook until the opponent falls.
    Finish,
}

/// The script, in order.
pub const SCRIPT: [Step; 26] = [
    // Opener.
    Step::Cast("kinbond"),
    Step::Attack,
    Step::Cast("thinned_blood"),
    Step::Cast("leaden_veins"),
    // The partner's trade.
    Step::Cast("clotting_ward"),
    Step::Cast("vital_offering"),
    Step::Font,
    Step::Cast("shoulder_the_wound"),
    Step::Cast("communion_of_blood"),
    Step::Cast("red_wellspring"),
    Step::Cast("exchanged_hearts"),
    // Control.
    Step::Cast("curdle"),
    Step::Cast("heartseize"),
    Step::Swoon,
    Step::Cast("vertigo_bloom"),
    Step::Pool,
    Step::Cast("bursting_vessels"),
    // Its own trade.
    Step::Cast("coagulant_skin"),
    Step::Cast("ichor_carapace"),
    Step::Cast("reclaim_the_spilled"),
    Step::Cast("quickened_pulse"),
    Step::Cast("threadwalk"),
    Step::Cast("opened_artery"),
    // Finish.
    Step::Attack,
    Step::Cast("bursting_vessels"),
    Step::Finish,
];

/// The first step of the finish: the opponent and its partner stop
/// mending from here.
const FINISH_FROM: usize = 23;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BloodbinderReport {
    /// The tick each script step was accepted, in order.
    pub steps: Vec<(u64, Step)>,
    /// Vein Hook's first blow on the opponent.
    pub hook: u32,
    /// Kinbond's first redirected part onto the Bloodbinder.
    pub bonded: u32,
    /// Thinned Blood and Leaden Veins on the opponent.
    pub thinned: bool,
    pub leaden: bool,
    /// Clotting Ward's shield on the ally.
    pub ward: u32,
    /// Vital Offering's heal on the ally, and the health it cost.
    pub offering: (u32, u32),
    /// Crimson Font's heals on the ally, and on the Bloodbinder (which it
    /// may heal since 2026-12-21, the user's request).
    pub font: (u32, u32),
    /// Shoulder the Wound moved the Blight onto the Bloodbinder.
    pub shouldered: bool,
    /// Communion of Blood's shared parts.
    pub shared: u32,
    /// Red Wellspring's heal on the ally.
    pub wellspring: u32,
    /// Exchanged Hearts: the Bloodbinder's health after, the ally's before.
    pub hearts: (u32, u32),
    /// Curdle stopped the opponent's cast; Heartseize's stun (ticks).
    pub curdled: bool,
    pub seized: u32,
    /// Bloodless Swoon on the partner, Vertigo Bloom and Congealing Pool
    /// on the opponent.
    pub swooned: bool,
    pub bloomed: bool,
    pub pooled: bool,
    /// Bursting Vessels' first blow.
    pub vessels: u32,
    /// Coagulant Skin and Blood Tithe on the Bloodbinder.
    pub skin: bool,
    pub carapace: bool,
    /// Reclaim the Spilled's heal; Quickened Pulse freed it.
    pub reclaimed: u32,
    pub quickened: bool,
    /// How near the ally Threadwalk landed.
    pub threadwalk: i64,
    /// Opened Artery's heal on the ally.
    pub artery: u32,
    /// Blood gained from health paid, over the match.
    pub blood_paid: u32,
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

fn effects(key: &str) -> &'static [SpellEffect] {
    &spell(key).spell().effects
}

/// The unit `key` is cast at.
fn target_of(key: &str) -> usize {
    let def = spell(key).spell();
    if def.bond_partner {
        return ALLY;
    }
    match def.target {
        SpellTarget::SelfTarget => ME,
        SpellTarget::Friendly | SpellTarget::FriendlyNotSelf => ALLY,
        _ => FOE,
    }
}

/// Whether the Bloodbinder may press `key` at `target` now.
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

/// The Bloodbinder's command this tick for `step`, if it presses one,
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
    // While a step waits: Red Wellspring on itself below half health,
    // else Vein Hook (never into its own Swoon).
    let mend = || {
        (below(me, 50) && ready(arena, "red_wellspring", ME))
            .then(|| (cast("red_wellspring", ME), false))
    };
    let filler = || {
        mend().or_else(|| {
            (!holds(opponent, "bloodless_swoon") && ready(arena, "vein_hook", FOE))
                .then(|| (cast("vein_hook", FOE), false))
        })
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
        }
        // The heals wait for a hurt ally.
        Step::Cast("clotting_ward") => when(below(ally, 95), "clotting_ward").or_else(filler),
        Step::Cast("vital_offering") => when(below(ally, 95), "vital_offering").or_else(filler),
        Step::Font => at("crimson_font", ally.position).or_else(filler),
        // Shoulder the Wound once the Blight is on the ally.
        Step::Cast("shoulder_the_wound") => {
            when(holds(ally, "blight"), "shoulder_the_wound").or_else(filler)
        }
        // Red Wellspring once the ally is hurt past what it heals.
        Step::Cast("red_wellspring") => when(below(ally, 60), "red_wellspring").or_else(filler),
        // Exchanged Hearts once the ally is lower than it.
        Step::Cast("exchanged_hearts") => {
            when(ally.health + 3_000 < me.health, "exchanged_hearts").or_else(filler)
        }
        // Curdle once the opponent's cast is under way.
        Step::Cast("curdle") => when(opponent.active_cast.is_some(), "curdle").or_else(mend),
        Step::Swoon => ready(arena, "bloodless_swoon", PARTNER)
            .then(|| (cast("bloodless_swoon", PARTNER), true))
            .or_else(filler),
        // Vertigo Bloom once its Heartseize is over, the opponent in reach.
        Step::Cast("vertigo_bloom") => {
            when(!opponent.auras.controls().lost_control(), "vertigo_bloom")
        }
        Step::Pool => (!opponent.auras.controls().lost_control())
            .then(|| at("congealing_pool", opponent.position))
            .flatten(),
        // Reclaim the Spilled once hurt.
        Step::Cast("reclaim_the_spilled") => {
            when(below(me, 85), "reclaim_the_spilled").or_else(filler)
        }
        // Quickened Pulse once the Thornbind holds it.
        Step::Cast("quickened_pulse") => when(holds(me, "thornbind"), "quickened_pulse"),
        // Opened Artery once the ally is below its gate (and the shared
        // cooldown over).
        Step::Cast("opened_artery") => own("opened_artery").or_else(filler),
        Step::Cast(key) => own(key).or_else(filler),
        Step::Finish => finisher(arena),
    }
}

/// The finish's rotation: Bursting Vessels, then Vein Hook.
fn finisher(arena: &Arena) -> Option<(ArenaCommand, bool)> {
    for key in ["bursting_vessels", "vein_hook"] {
        if ready(arena, key, FOE) {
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

/// What the opponent has done for the script so far.
#[derive(Default)]
struct Foe {
    bolted_ally: bool,
    blighted: bool,
    bolted: bool,
    struck_me: u32,
    bound: bool,
}

/// The opponent's command this tick, if any, for the script's `current`
/// step: Rift Bolt at the ally for Kinbond and the heals, Blight for
/// Shoulder the Wound, Rift Bolts at the ally for Communion and Exchanged
/// Hearts, Rift Bolt at the ally for Curdle, Pulses at the Bloodbinder
/// through its defensives,
/// Thornbind for Quickened Pulse, Rift Bolts at the ally until Opened
/// Artery's gate; Mend below half health until the finish.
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
        Some(Step::Cast("thinned_blood" | "leaden_veins")) => {
            once(&mut foe.bolted_ally, "rift_bolt", ALLY)
        }
        Some(Step::Cast("shoulder_the_wound")) => once(&mut foe.blighted, "blight", ALLY),
        // Rift Bolts at the ally (shared while Communion holds) until it is
        // hurt enough for Red Wellspring, then for Exchanged Hearts.
        Some(Step::Cast("red_wellspring")) if !below(ally, 60) && can("rift_bolt", ALLY) => {
            Some(cast("rift_bolt", ALLY))
        }
        Some(Step::Cast("exchanged_hearts"))
            if ally.health + 3_000 >= me.health && !below(ally, 50) && can("rift_bolt", ALLY) =>
        {
            Some(cast("rift_bolt", ALLY))
        }
        // A Rift Bolt at the ally (the Bloodbinder is low after the swap)
        // for Curdle to stop.
        Some(Step::Cast("curdle")) if me.active_cast.is_none() && !below(me, 50) => {
            once(&mut foe.bolted, "rift_bolt", ALLY)
        }
        // Pulses at the Bloodbinder through its defensives, for Reclaim
        // the Spilled to heal: four, and more while Vein Hook's leech
        // (stronger since 2026-12-21) keeps it above Reclaim's gate.
        Some(Step::Cast("ichor_carapace" | "reclaim_the_spilled"))
            if (foe.struck_me < 4 || !below(me, 85)) && can("pulse", ME) =>
        {
            foe.struck_me += 1;
            Some(cast("pulse", ME))
        }
        Some(Step::Cast("quickened_pulse")) => once(&mut foe.bound, "thornbind", ME),
        // Once Opened Artery's shared cooldown is over: Rift Bolts at the
        // ally while it is high, smaller blows near the gate, until it is
        // below the gate.
        Some(Step::Cast("opened_artery"))
            if me.cooldown_remaining(spell("opened_artery")) == 0 && !below(ally, 30) =>
        {
            if !below(ally, 65) && can("rift_bolt", ALLY) {
                Some(cast("rift_bolt", ALLY))
            } else if below(ally, 65) && can("test_mercy", ALLY) {
                Some(cast("test_mercy", ALLY))
            } else {
                None
            }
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
pub fn run(layout: &Layout) -> Result<BloodbinderReport, String> {
    let mut arena = Arena::trial(layout.clone(), &SEATS).ok_or("no Bloodbinder trial")?;
    let mut report = BloodbinderReport::default();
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
        } else {
            commands.push(ArenaCommand::Move {
                actor: FOE,
                x: 0,
                z: 0,
            });
        }
        // The Bloodbinder walks to stand near it (not while casting or
        // moved), and faces it otherwise.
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
        // The ally walks out to stand near it, except for Threadwalk's
        // step, when it stands off to the side.
        let ally_goal = if current == Some(Step::Cast("threadwalk")) {
            Position {
                x: me.position.x + 12_000,
                z: me.position.z,
            }
        } else {
            me.position
        };
        let ally_stops = if current == Some(Step::Cast("threadwalk")) {
            1_000
        } else {
            ALLY_STOPS_MM
        };
        if distance(ally.position, ally_goal) > ally_stops && ally.motion.is_none() {
            let (x, z) = toward(ally.position, ally_goal);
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
        // Threadwalk waits until the ally stands off.
        let pressed = current
            .filter(|&current| {
                current != Step::Cast("threadwalk")
                    || distance(
                        arena.fighters()[ALLY].position,
                        arena.fighters()[ME].position,
                    ) > 9_000
            })
            .and_then(|current| press(&arena, current));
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
            record(&mut report, &arena, &before, current);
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

/// What a step's own press did.
fn record(report: &mut BloodbinderReport, arena: &Arena, before: &[Combatant], step: Step) {
    let me = &arena.fighters()[ME];
    match step {
        Step::Cast("clotting_ward") => {
            report.ward = arena.fighters()[ALLY]
                .auras
                .iter()
                .filter(|aura| aura.spell == spell("clotting_ward") && aura.is_shield())
                .map(|aura| aura.amount)
                .sum();
        }
        Step::Cast("shoulder_the_wound") => {
            report.shouldered = holds(me, "blight") && !holds(&arena.fighters()[ALLY], "blight");
        }
        Step::Cast("exchanged_hearts") => {
            report.hearts.1 = before[ALLY].health;
        }
        Step::Cast("coagulant_skin") => report.skin = holds(me, "coagulant_skin"),
        Step::Cast("ichor_carapace") => report.carapace = holds(me, "ichor_carapace"),
        Step::Cast("quickened_pulse") => {
            report.quickened = !holds(me, "thornbind") && holds(me, "quickened_pulse");
        }
        _ => {}
    }
}

/// What every tick shows.
fn observe(
    report: &mut BloodbinderReport,
    arena: &Arena,
    before: &[Combatant],
    events: &[ArenaEvent],
    tick: u64,
) {
    let me = &arena.fighters()[ME];
    // Exchanged Hearts lands after the tick's damage and healing: its
    // health once it has.
    if report.hearts.1 > 0 && report.hearts.0 == 0 {
        report.hearts.0 = me.health;
    }
    // Threadwalk: how near the ally it landed.
    if report.threadwalk == 0
        && report
            .steps
            .iter()
            .any(|&(_, step)| step == Step::Cast("threadwalk"))
        && me.motion.is_none()
    {
        report.threadwalk = distance(me.position, arena.fighters()[ALLY].position);
    }
    for event in events {
        match *event {
            ArenaEvent::Hit {
                actor: ME,
                target: FOE,
                damage,
                source: Source::Spell(s),
                ..
            } if s == spell("vein_hook") && report.hook == 0 => report.hook = damage,
            ArenaEvent::Hit {
                actor: ME,
                target: FOE,
                damage,
                source: Source::Spell(s),
                ..
            } if s == spell("bursting_vessels") && report.vessels == 0 => report.vessels = damage,
            ArenaEvent::Transferred {
                to: ME,
                amount,
                kind: Transfer::Redirected,
                ..
            } if report.bonded == 0 => report.bonded = amount,
            ArenaEvent::Transferred {
                amount,
                kind: Transfer::Shared,
                ..
            } => report.shared += amount,
            ArenaEvent::AuraApplied {
                actor: ME,
                target: FOE,
                spell: s,
                ..
            } if s == spell("thinned_blood") => report.thinned = true,
            ArenaEvent::AuraApplied {
                actor: ME,
                target: FOE,
                spell: s,
                ..
            } if s == spell("leaden_veins") => report.leaden = true,
            ArenaEvent::Healed {
                actor: ME,
                target,
                amount,
                source: Source::Spell(s),
                ..
            } => {
                if s == spell("vital_offering") && target == ALLY && report.offering.0 == 0 {
                    report.offering = (
                        amount,
                        before[ME]
                            .health
                            .saturating_sub(me.health.min(before[ME].health)),
                    );
                } else if s == spell("red_wellspring") && target == ALLY && report.wellspring == 0 {
                    report.wellspring = amount;
                } else if s == spell("reclaim_the_spilled") && report.reclaimed == 0 {
                    report.reclaimed = amount;
                } else if s == spell("opened_artery") && report.artery == 0 {
                    report.artery = amount;
                }
            }
            ArenaEvent::Healed {
                actor: ME,
                target,
                amount,
                source: Source::Periodic(s),
                ..
            } if s == spell("crimson_font") => {
                if target == ME {
                    report.font.1 += amount;
                } else if target == ALLY {
                    report.font.0 += amount;
                }
            }
            ArenaEvent::CastInterrupted {
                actor: FOE,
                reason: InterruptReason::Interrupted,
                ..
            } => report.curdled = true,
            ArenaEvent::ControlApplied {
                actor: ME,
                target,
                spell: s,
                control,
                duration_ticks,
            } => {
                if s == spell("heartseize") && control == Control::Stun {
                    report.seized = duration_ticks;
                } else if s == spell("bloodless_swoon") && target == PARTNER {
                    report.swooned = true;
                } else if s == spell("vertigo_bloom") && target == FOE {
                    report.bloomed = true;
                } else if s == spell("congealing_pool") && target == FOE && control == Control::Root
                {
                    report.pooled = true;
                }
            }
            ArenaEvent::Died {
                actor: FOE,
                killer,
                source,
            } => report.died = Some((tick, killer, source)),
            _ => {}
        }
    }
    // Blood from health paid: what its health-cost spells cost this tick.
    for event in events {
        if let ArenaEvent::CastCompleted {
            actor: ME,
            spell: s,
            ..
        } = *event
        {
            let cost = s.spell().health_cost;
            if cost > 0 && !holds(&before[ME], "ichor_carapace") {
                report.blood_paid += cost * 100 / me.max_health();
            }
        }
    }
}

/// `key`'s first direct damage (a `Conditional`'s plain branch for one
/// that holds it: Vein Hook's since 2026-12-21).
fn damage(key: &str) -> u32 {
    effects(key)
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Damage { amount, .. } => Some(*amount),
            SpellEffect::Conditional { otherwise, .. } => {
                otherwise.iter().find_map(|effect| match effect {
                    SpellEffect::Damage { amount, .. } => Some(*amount),
                    _ => None,
                })
            }
            _ => None,
        })
        .unwrap_or(0)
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

fn shield_of(key: &str) -> u32 {
    effects(key)
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Shield { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap_or(0)
}

/// The scenario's expectations, every number read from the data.
pub fn check(report: &BloodbinderReport) -> Result<(), String> {
    let pressed: Vec<Step> = report.steps.iter().map(|&(_, step)| step).collect();
    let wanted = SCRIPT.len() - 1;
    if pressed.len() < wanted || pressed[..wanted] != SCRIPT[..wanted] {
        return Err(format!("the script stopped: steps {pressed:?}"));
    }
    // Every ability of the kit pressed by its own step.
    let file = arena_sim::data::CombatData::embedded()
        .class_of(BLOODBINDER)
        .ok_or("no Bloodbinder data")?;
    for ability in file.abilities.iter().filter(|ability| !ability.passive) {
        let key = ability.id.as_str();
        let used = SCRIPT.iter().any(|step| match step {
            Step::Cast(cast) => *cast == key,
            Step::Attack => key == "vein_hook",
            Step::Font => key == "crimson_font",
            Step::Pool => key == "congealing_pool",
            Step::Swoon => key == "bloodless_swoon",
            Step::Finish => false,
        });
        if !used {
            return Err(format!("no step uses {key}"));
        }
    }
    if report.hook != damage("vein_hook") || report.bonded == 0 {
        return Err(format!(
            "Vein Hook {}, Kinbond's part {}",
            report.hook, report.bonded
        ));
    }
    if !(report.thinned && report.leaden) {
        return Err(format!(
            "Thinned Blood {}, Leaden Veins {}",
            report.thinned, report.leaden
        ));
    }
    if report.ward != shield_of("clotting_ward") {
        return Err(format!("Clotting Ward {}", report.ward));
    }
    if report.offering.0 < heal_of("vital_offering") {
        return Err(format!("Vital Offering {:?}", report.offering));
    }
    if report.font.0 == 0 {
        return Err(format!(
            "Crimson Font on the ally {}, on itself {}",
            report.font.0, report.font.1
        ));
    }
    if !report.shouldered || report.shared == 0 {
        return Err(format!(
            "Shoulder the Wound {}, Communion's shared parts {}",
            report.shouldered, report.shared
        ));
    }
    if report.wellspring < heal_of("red_wellspring") {
        return Err(format!("Red Wellspring {}", report.wellspring));
    }
    if report.hearts.0 != report.hearts.1 || report.hearts.1 == 0 {
        return Err(format!("Exchanged Hearts {:?}", report.hearts));
    }
    let stun = effects("heartseize")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::CrowdControl { duration_ticks, .. } => Some(*duration_ticks),
            _ => None,
        })
        .unwrap_or(0);
    if !(report.curdled && report.swooned && report.bloomed && report.pooled)
        || report.seized != stun
    {
        return Err(format!(
            "Curdle {}, Heartseize {} (of {stun}), Swoon {}, Vertigo {}, Pool {}",
            report.curdled, report.seized, report.swooned, report.bloomed, report.pooled
        ));
    }
    if report.vessels < damage("bursting_vessels") {
        return Err(format!("Bursting Vessels {}", report.vessels));
    }
    if !(report.skin && report.carapace && report.quickened) || report.reclaimed == 0 {
        return Err(format!(
            "Coagulant Skin {}, Blood Tithe {}, Reclaim {}, Quickened Pulse {}",
            report.skin, report.carapace, report.reclaimed, report.quickened
        ));
    }
    if report.threadwalk == 0 || report.threadwalk > 3_000 {
        return Err(format!("Threadwalk landed {} mm off", report.threadwalk));
    }
    if report.artery < heal_of("opened_artery") {
        return Err(format!("Opened Artery {}", report.artery));
    }
    if report.blood_paid == 0 {
        return Err("no Blood from health paid".into());
    }
    let _ = Resource::Blood;
    match report.died {
        Some((_, Some(ME), _)) => Ok(()),
        other => Err(format!("the opponent did not fall to it: {other:?}")),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_bloodbinder_scenario_holds_and_replays() {
        let layout = arena_map::colosseum().layout;
        let report = super::run(&layout).unwrap();
        super::check(&report).unwrap();
        assert_eq!(super::run(&layout).unwrap(), report);
    }
}
