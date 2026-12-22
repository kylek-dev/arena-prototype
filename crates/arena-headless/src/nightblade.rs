//! The Nightblade's headless scenario (Phase 3 step b of
//! planning/CLASS-KITS-PLAN.md, docs/classes/nightblade.md): a scripted
//! Nightblade against a fixed opponent, the default test class, playing the
//! kit's gameplay loop from its class file. A resting ally of the default
//! class walks out beside it for its team abilities, and the opponent's
//! partner waits in its room.
//!
//! **Opener.** The Nightblade draws the Veil in its room (out of combat:
//! no cooldown), walks out unseen and Shadeslips behind the opponent
//! (keeping the Veil); Twinfang Cut from there is the ambush from behind
//! (the builder's, the ambush's and the rear's Dread), its attack input
//! engages the paired blades, and Hiltfall spends the Dread on the stun its
//! step gives. **Burst.** Moonless Hour, Umbral Double, Gloomscar, Twinfang
//! Cut (its own Dread doubled), Quiet Severance (the shade repeats it as
//! Shadow), Crescent Toss, Twilight Reel and Hollow Rend. **Trade.**
//! Severed Word stops the opponent's Rift Bolt; Crossed Blades takes its
//! Pulse; Pinned Shadows roots it and Nightburst fears it; Moonrun breaks
//! its Thornbind; Become the Dark refuses its next Pulse; Shade Pact on
//! the ally moves part of a Pulse at the ally to the Nightblade, and frees
//! a Shadeslip to the ally right after one to the opponent; Pall of Night
//! covers both. **Reset.** Feast of Fear heals with spare Dread; once the
//! opponent is below Dusk Verdict's threshold, Shroud the Eyes takes it
//! out, the Nightblade draws the Veil in combat, and Dusk Verdict from the
//! Veil is the second ambush; then builders, Quiet Severance and Dusk
//! Verdict until it falls. While a step waits for Dread the Nightblade
//! presses Twinfang Cut, its builder; it walks back into reach when out of
//! it. Through the middle of the script the opponent mends itself below
//! half health, so it lives to the finish.
//!
//! The Nightblade is not playable until its bots play its kit (step c), so
//! the scenario seats it with [`Arena::trial`]. It runs on the embedded
//! data and the colosseum with no other input, deterministically, and the
//! check reads every number from the data, so retuning keeps it true.

use arena_sim::arena::{
    Arena, ArenaCommand, ArenaEvent, Combatant, InterruptReason, Position, Source,
};
use arena_sim::classes::{Class, Resource};
use arena_sim::data::GainTrigger;
use arena_sim::map::Layout;
use arena_sim::spells::{Control, GcdType, SpellCondition, SpellEffect, SpellId, SpellTarget};

pub const NIGHTBLADE: Class = Class::Nightblade;
/// The fixed opponent: the default test class (a caster: its attack input
/// casts its basic spell, Pulse).
pub const OPPONENT: Class = Class::Test;

/// The Nightblade (0), the opponent (1), the Nightblade's resting ally (2)
/// and the opponent's partner (3), which stays in its room.
const SEATS: [Class; 4] = [NIGHTBLADE, OPPONENT, OPPONENT, OPPONENT];
const ME: usize = 0;
const FOE: usize = 1;
const ALLY: usize = 2;

/// How long the scenario may run before it is called stuck (150 s).
const MAX_TICKS: u64 = 150 * arena_sim::TICKS_PER_SECOND;
/// The opponent walks out of its room until this far from the centre line.
const OPPONENT_STOPS_Z: i32 = -10_000;
/// The ally walks out until this near the opponent (within Pulse's reach
/// of it, so the opponent can strike it).
const ALLY_STOPS_MM: i64 = 4_000;
/// The Nightblade Shadeslips once this much nearer than the slip's range.
const SLIP_MARGIN_MM: i64 = 3_000;

/// One step of the Nightblade's script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// `key` at its natural target: the Nightblade for a self ability, the
    /// ally for an ally's, else the opponent.
    Cast(&'static str),
    /// The attack input at the opponent (ADR 0125).
    Attack,
    /// Shadeslip to the ally (free under Shade Pact).
    SlipToAlly,
    /// Pall of Night between the Nightblade and its ally.
    Pall,
    /// Builders, finishers and Dusk Verdict until the opponent falls.
    Finish,
}

/// The script, in order.
pub const SCRIPT: [Step; 28] = [
    // Opener.
    Step::Cast("draw_the_veil"),
    Step::Cast("shadeslip"),
    Step::Cast("twinfang_cut"),
    Step::Attack,
    Step::Cast("hiltfall"),
    // Burst.
    Step::Cast("moonless_hour"),
    Step::Cast("umbral_double"),
    Step::Cast("gloomscar"),
    Step::Cast("twinfang_cut"),
    Step::Cast("quiet_severance"),
    Step::Cast("crescent_toss"),
    Step::Cast("twilight_reel"),
    Step::Cast("hollow_rend"),
    // Trade.
    Step::Cast("severed_word"),
    Step::Cast("crossed_blades"),
    Step::Cast("pinned_shadows"),
    Step::Cast("nightburst"),
    Step::Cast("moonrun"),
    Step::Cast("become_the_dark"),
    Step::Cast("shade_pact"),
    Step::Cast("shadeslip"),
    Step::SlipToAlly,
    Step::Pall,
    // Reset.
    Step::Cast("feast_of_fear"),
    Step::Cast("shroud_the_eyes"),
    Step::Cast("draw_the_veil"),
    Step::Cast("dusk_verdict"),
    Step::Finish,
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NightbladeReport {
    /// The tick each script step was accepted, in order.
    pub steps: Vec<(u64, Step)>,
    /// Veiled when it Shadeslipped behind the opponent, and still after.
    pub slipped_veiled: bool,
    pub slipped_behind: bool,
    /// The opener's ambush: Twinfang Cut's blow, the Dread it gained, and
    /// whether it broke the Veil from the opponent's rear.
    pub ambush_blow: u32,
    pub ambush_dread: u32,
    pub ambush_from_behind: bool,
    /// The paired blades engaged by the attack input, and their swings.
    pub engaged: bool,
    pub swings: u32,
    /// Hiltfall's Dread spent and its stun.
    pub hiltfall_spent: u32,
    pub hiltfall_stun: u32,
    /// Twinfang Cut's Dread during Moonless Hour, and whether from behind.
    pub moonless_dread: u32,
    pub moonless_behind: bool,
    /// Quiet Severance's blow, its Dread spent, and the shade's copy.
    pub severance: u32,
    pub severance_spent: u32,
    pub severance_copy: u32,
    /// Every blow of the shade, and the Nightblade's direct hits of the
    /// abilities it mirrors while it stood.
    pub shade_hits: u32,
    pub mirrored: u32,
    /// Hollow Rend put Gloomscar on (the one already there) and pulsed.
    pub scars: usize,
    pub rend_pulses: u32,
    /// The opponent's Rift Bolt stopped by Severed Word.
    pub interrupted: bool,
    /// The opponent's Pulse under Crossed Blades.
    pub pulse_under_guard: u32,
    /// The opponent rooted by Pinned Shadows and feared by Nightburst.
    pub pinned: bool,
    pub feared: bool,
    /// The opponent's Thornbind broken by Moonrun.
    pub unrooted: bool,
    /// The opponent's Pulse refused under Become the Dark.
    pub pulse_refused: bool,
    /// The share of the opponent's Pulse at the ally that Shade Pact moved
    /// to the Nightblade, and that Pulse.
    pub pact_moved: u32,
    pub pact_pulse: u32,
    /// The slip to the ally taken while Shadeslip waited its cooldown.
    pub free_slip: bool,
    /// Pall of Night over the Nightblade and the ally.
    pub pall_covers: (bool, bool),
    /// Feast of Fear's heal, the Dread it spent and the health missing.
    pub feast: (u32, u32, u32),
    /// The opponent incapacitated by Shroud the Eyes.
    pub shrouded: bool,
    /// The Veil drawn in combat: its cooldown afterwards.
    pub veil_cooldown: u32,
    /// Dusk Verdict from the Veil: its blow, the opponent's health before
    /// it, its Dread before and after, and whether it struck from behind.
    pub verdict: u32,
    pub verdict_health: u32,
    pub verdict_dread: (u32, u32),
    pub verdict_behind: bool,
    /// The killing blow's tick and source, if the opponent fell, and its
    /// dealer.
    pub died: Option<(u64, Option<Source>, Option<usize>)>,
    /// The final state hash, for the replay check.
    pub hash: u64,
    /// Every event, tick-tagged, for printing.
    pub log: Vec<(u64, ArenaEvent)>,
}

fn spell(key: &str) -> SpellId {
    SpellId::named(key)
}

fn dread(fighter: &Combatant) -> u32 {
    fighter.resource(Resource::Dread)
}

fn distance(a: Position, b: Position) -> i64 {
    (a.distance_squared(b) as f64).sqrt() as i64
}

fn holds(fighter: &Combatant, key: &str) -> bool {
    fighter.auras.iter().any(|aura| aura.spell == spell(key))
}

fn stealthed(fighter: &Combatant) -> bool {
    arena_sim::stealth::is_stealthed(&fighter.auras)
}

/// Whether the Nightblade stands in `target`'s rear.
fn behind(me: &Combatant, target: &Combatant) -> bool {
    arena_sim::area::behind(target.position, target.facing, me.position)
}

/// The unit `key` is cast at.
fn target_of(key: &str) -> usize {
    match spell(key).spell().target {
        SpellTarget::SelfTarget => ME,
        SpellTarget::FriendlyNotSelf => ALLY,
        _ => FOE,
    }
}

/// Whether the Nightblade may press `key` at `target` now.
fn ready(arena: &Arena, key: &str, target: usize) -> bool {
    let me = &arena.fighters()[ME];
    let def = spell(key).spell();
    me.active_cast.is_none()
        && (me.gcd_remaining == 0 || def.gcd == GcdType::OffGcd)
        && arena.can_cast(ME, spell(key), Some(target)).is_ok()
}

/// The least Dread finisher `key` spends.
fn spend_min(key: &str) -> u32 {
    spell(key).spell().spend_all.map_or(0, |(_, min)| min)
}

/// Dusk Verdict's threshold, in percent of health.
fn verdict_below() -> u32 {
    spell("dusk_verdict")
        .spell()
        .conditions
        .iter()
        .find_map(|condition| match condition {
            SpellCondition::TargetHealthBelow(percent) => Some(u32::from(*percent)),
            _ => None,
        })
        .unwrap_or(0)
}

fn below_verdict(fighter: &Combatant) -> bool {
    fighter.health < fighter.max_health() * verdict_below() / 100
}

/// What the opponent has done for the script so far.
#[derive(Default)]
struct Foe {
    bolted: bool,
    /// Pulses: at the guarded Nightblade, at it in Become the Dark, at the
    /// pact-bound ally.
    pulsed: [bool; 3],
    bound: bool,
}

/// The Nightblade's command this tick for `step`, if it presses one, and
/// whether a press of `step` itself (else a filler) was sent.
fn press(arena: &Arena, step: Step, foe: &Foe) -> Option<(ArenaCommand, bool)> {
    let me = &arena.fighters()[ME];
    let opponent = &arena.fighters()[FOE];
    let cast = |key: &'static str, target: usize| ArenaCommand::Cast {
        actor: ME,
        spell: spell(key),
        target: Some(target),
    };
    // The builder, while a step waits (never from the Veil).
    let filler = || {
        (!stealthed(me) && ready(arena, "twinfang_cut", FOE))
            .then(|| (cast("twinfang_cut", FOE), false))
    };
    let own = |key: &'static str| {
        let target = target_of(key);
        ready(arena, key, target).then(|| (cast(key, target), true))
    };
    match step {
        Step::Attack => arena.can_attack(ME, FOE).is_ok().then_some((
            ArenaCommand::Attack {
                actor: ME,
                target: FOE,
            },
            true,
        )),
        // The opener's slip: veiled, from near the slip's range.
        Step::Cast("shadeslip") if stealthed(me) => {
            let range = i64::from(spell("shadeslip").spell().range);
            (distance(me.position, opponent.position) <= range - SLIP_MARGIN_MM)
                .then(|| own("shadeslip"))
                .flatten()
        }
        // The trade's slip waits for the opponent's Pulse at the ally.
        Step::SlipToAlly => (foe.pulsed[2] && ready(arena, "shadeslip", ALLY))
            .then(|| (cast("shadeslip", ALLY), true)),
        Step::Pall => {
            let ally = arena.fighters()[ALLY].position;
            let point = Position {
                x: (me.position.x + ally.x) / 2,
                z: (me.position.z + ally.z) / 2,
            };
            (me.active_cast.is_none()
                && me.gcd_remaining == 0
                && arena.can_cast_at(ME, spell("pall_of_night"), point).is_ok())
            .then_some((
                ArenaCommand::CastAt {
                    actor: ME,
                    spell: spell("pall_of_night"),
                    point,
                },
                true,
            ))
        }
        Step::Cast("severed_word") => {
            if opponent.active_cast.is_some() {
                own("severed_word")
            } else {
                None
            }
        }
        // Waits for the opponent's Pulse at it under Crossed Blades.
        Step::Cast("pinned_shadows") => foe.pulsed[0].then(|| own("pinned_shadows")).flatten(),
        // Waits for the opponent's Thornbind.
        Step::Cast("moonrun") => holds(me, "thornbind").then(|| own("moonrun")).flatten(),
        // Waits for the opponent's Pulse to meet it.
        Step::Cast("shade_pact") => foe.pulsed[1].then(|| own("shade_pact")).flatten(),
        // Feast of Fear once hurt, with Dread to spend.
        Step::Cast("feast_of_fear") => {
            if dread(me) >= spend_min("feast_of_fear") && me.health < me.max_health() {
                own("feast_of_fear")
            } else {
                filler()
            }
        }
        // Shroud once the opponent is low enough for Dusk Verdict and no
        // wound of the Nightblade's pulses on it (that would break it).
        Step::Cast("shroud_the_eyes") => {
            if below_verdict(opponent) && !holds(opponent, "hollow_rend") {
                own("shroud_the_eyes")
            } else if !below_verdict(opponent) {
                filler()
            } else {
                None
            }
        }
        Step::Cast("draw_the_veil") if !holds(opponent, "shroud_the_eyes") && arena.tick() > 0 => {
            None
        }
        Step::Cast(key) => {
            let min = spend_min(key);
            if dread(me) < min {
                filler()
            } else if let Some(pressed) = own(key) {
                Some(pressed)
            } else if key == "dusk_verdict" || stealthed(me) {
                None
            } else {
                filler()
            }
        }
        Step::Finish => {
            if below_verdict(opponent) && ready(arena, "dusk_verdict", FOE) {
                Some((cast("dusk_verdict", FOE), false))
            } else if dread(me) >= spend_min("quiet_severance")
                && ready(arena, "quiet_severance", FOE)
            {
                Some((cast("quiet_severance", FOE), false))
            } else {
                filler()
            }
        }
    }
}

/// Whether the opponent mends itself at `step`: from Severed Word, until
/// the reset.
fn mends(step: usize) -> bool {
    let from = SCRIPT
        .iter()
        .position(|&step| step == Step::Cast("severed_word"))
        .unwrap_or(0);
    let until = SCRIPT
        .iter()
        .position(|&step| step == Step::Cast("feast_of_fear"))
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
/// step: Rift Bolt for Severed Word, its Pulses at the guarded Nightblade,
/// at it in Become the Dark and at the ally under Shade Pact, Thornbind for
/// Moonrun, Mend through the middle.
fn opponent_acts(
    arena: &Arena,
    current: Option<Step>,
    step: usize,
    foe: &mut Foe,
) -> Option<ArenaCommand> {
    let me = &arena.fighters()[ME];
    let opponent = &arena.fighters()[FOE];
    let pulse = |target: usize| ArenaCommand::Attack { actor: FOE, target };
    let cast = |key: &str, target: usize| ArenaCommand::Cast {
        actor: FOE,
        spell: spell(key),
        target: Some(target),
    };
    if opponent.active_cast.is_some() {
        return None;
    }
    match current {
        Some(Step::Cast("severed_word"))
            if !foe.bolted && arena.can_cast(FOE, spell("rift_bolt"), Some(ME)).is_ok() =>
        {
            foe.bolted = true;
            return Some(cast("rift_bolt", ME));
        }
        Some(Step::Cast("pinned_shadows"))
            if !foe.pulsed[0]
                && holds(me, "crossed_blades")
                && arena.can_attack(FOE, ME).is_ok() =>
        {
            foe.pulsed[0] = true;
            return Some(pulse(ME));
        }
        Some(Step::Cast("moonrun"))
            if !foe.bound && arena.can_cast(FOE, spell("thornbind"), Some(ME)).is_ok() =>
        {
            foe.bound = true;
            return Some(cast("thornbind", ME));
        }
        Some(Step::Cast("shade_pact"))
            if !foe.pulsed[1]
                && holds(me, "become_the_dark")
                && arena.can_attack(FOE, ME).is_ok() =>
        {
            foe.pulsed[1] = true;
            return Some(pulse(ME));
        }
        Some(Step::SlipToAlly)
            if !foe.pulsed[2]
                && holds(&arena.fighters()[ALLY], "shade_pact")
                && arena.can_attack(FOE, ALLY).is_ok() =>
        {
            foe.pulsed[2] = true;
            return Some(pulse(ALLY));
        }
        _ => {}
    }
    (mends(step)
        && opponent.health < opponent.max_health() / 2
        && arena.can_cast(FOE, spell("mend"), Some(FOE)).is_ok())
    .then(|| cast("mend", FOE))
}

/// Runs the scenario on `layout` (the colosseum's shape: rooms north and
/// south on the centre line, open floor between).
pub fn run(layout: &Layout) -> Result<NightbladeReport, String> {
    let mut arena = Arena::trial(layout.clone(), &SEATS).ok_or("no Nightblade trial")?;
    let mut report = NightbladeReport::default();
    let mut step = 0;
    let mut foe = Foe::default();
    let reach = i64::from(
        arena_sim::data::CombatData::embedded()
            .rules()
            .melee_reach_mm,
    );
    while arena.tick() < MAX_TICKS && report.died.is_none() {
        let tick = arena.tick();
        let mut commands = Vec::new();
        let current = SCRIPT.get(step).copied();
        let (me, opponent, ally) = (
            &arena.fighters()[ME],
            &arena.fighters()[FOE],
            &arena.fighters()[ALLY],
        );
        // Out of the rooms: the Nightblade walks toward the opponent until
        // it slips; the opponent and the ally walk a little way out.
        let opening = step <= 1;
        if opening && step == 1 {
            let (x, z) = toward(me.position, opponent.position);
            commands.push(ArenaCommand::Move { actor: ME, x, z });
        }
        if opening && opponent.position.z < OPPONENT_STOPS_Z {
            commands.push(ArenaCommand::Move {
                actor: FOE,
                x: 0,
                z: 1_000,
            });
        }
        if distance(ally.position, opponent.position) > ALLY_STOPS_MM && ally.motion.is_none() {
            let (x, z) = toward(ally.position, opponent.position);
            commands.push(ArenaCommand::Move { actor: ALLY, x, z });
        }
        // After the opener it closes on the opponent when out of reach
        // (not while casting, nor while veiled waiting to strike).
        if step >= 2
            && me.active_cast.is_none()
            && me.motion.is_none()
            && distance(me.position, opponent.position) > reach * 4 / 5
        {
            let (x, z) = toward(me.position, opponent.position);
            commands.push(ArenaCommand::Move { actor: ME, x, z });
        }
        if let Some(command) = opponent_acts(&arena, current, step, &mut foe) {
            commands.push(command);
        }
        let pressed = current.and_then(|current| press(&arena, current, &foe));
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
        observe(&mut report, &arena, &events, tick);
    }
    report.hash = arena.state_hash();
    Ok(report)
}

fn struck(events: &[ArenaEvent], actor: usize, target: usize, key: &str) -> u32 {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit {
                actor: by,
                target: to,
                damage,
                source: Source::Spell(s),
                ..
            } if by == actor && to == target && s == spell(key) => Some(damage),
            _ => None,
        })
        .sum()
}

fn shade_of(arena: &Arena) -> Option<usize> {
    let kind = arena_sim::spells::SummonId::named("umbral_shade")?;
    // The standing shade (one that faded keeps its slot, fallen).
    arena.fighters().iter().position(|fighter| {
        fighter.health > 0
            && fighter
                .unit
                .is_some_and(|unit| unit.kind == kind && unit.owner == ME)
    })
}

/// What a step's own press did.
fn record(
    report: &mut NightbladeReport,
    arena: &Arena,
    before: &[Combatant],
    step: Step,
    events: &[ArenaEvent],
) {
    let me = &arena.fighters()[ME];
    let opponent = &arena.fighters()[FOE];
    let gained = dread(me).saturating_sub(dread(&before[ME]));
    match step {
        Step::Cast("shadeslip") if report.ambush_blow == 0 && !report.slipped_behind => {
            report.slipped_veiled = stealthed(&before[ME]) && stealthed(me);
            report.slipped_behind = behind(me, opponent);
        }
        Step::Cast("twinfang_cut") if report.ambush_blow == 0 => {
            report.ambush_blow = struck(events, ME, FOE, "twinfang_cut");
            report.ambush_dread = gained;
            report.ambush_from_behind =
                stealthed(&before[ME]) && !stealthed(me) && behind(&before[ME], &before[FOE]);
        }
        Step::Attack => {
            report.engaged = me
                .engaged
                .is_some_and(|engaged| engaged.actor == FOE && engaged.chosen);
        }
        Step::Cast("hiltfall") => {
            report.hiltfall_spent = dread(&before[ME]);
            report.hiltfall_stun = events
                .iter()
                .find_map(|event| match *event {
                    ArenaEvent::ControlApplied {
                        actor: ME,
                        target: FOE,
                        control: Control::Stun,
                        duration_ticks,
                        ..
                    } => Some(duration_ticks),
                    _ => None,
                })
                .unwrap_or(0);
        }
        Step::Cast("twinfang_cut") if holds(me, "moonless_hour") && report.moonless_dread == 0 => {
            report.moonless_dread = gained;
            report.moonless_behind = behind(&before[ME], &before[FOE]);
        }
        Step::Cast("quiet_severance") if report.severance == 0 => {
            report.severance = struck(events, ME, FOE, "quiet_severance");
            report.severance_spent = dread(&before[ME]);
            report.severance_copy =
                shade_of(arena).map_or(0, |shade| struck(events, shade, FOE, "quiet_severance"));
        }
        Step::Cast("hollow_rend") => {
            report.scars = opponent
                .auras
                .iter()
                .filter(|aura| aura.spell == spell("gloomscar"))
                .count();
        }
        Step::Cast("severed_word") => {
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
        Step::Cast("pinned_shadows") => report.pinned = holds(opponent, "pinned_shadows"),
        Step::Cast("nightburst") => report.feared = holds(opponent, "nightburst"),
        Step::Cast("moonrun") => report.unrooted = !holds(me, "thornbind"),
        Step::SlipToAlly => {
            report.free_slip = before[ME].cooldown_remaining(spell("shadeslip")) > 0;
        }
        Step::Pall => {}
        Step::Cast("feast_of_fear") => {
            let healed = events
                .iter()
                .filter_map(|event| match *event {
                    ArenaEvent::Healed {
                        actor: ME,
                        target: ME,
                        amount,
                        source: Source::Spell(s),
                        ..
                    } if s == spell("feast_of_fear") => Some(amount),
                    _ => None,
                })
                .sum();
            report.feast = (
                healed,
                dread(&before[ME]),
                before[ME].max_health() - before[ME].health,
            );
        }
        Step::Cast("draw_the_veil") if report.steps.len() > 2 => {
            report.veil_cooldown = me.cooldown_remaining(spell("draw_the_veil"));
        }
        Step::Cast("dusk_verdict") if report.verdict == 0 => {
            report.verdict = struck(events, ME, FOE, "dusk_verdict");
            report.verdict_health = before[FOE].health;
            report.verdict_dread = (dread(&before[ME]), dread(me));
            report.verdict_behind = behind(&before[ME], &before[FOE]);
        }
        _ => {}
    }
}

/// What every tick shows: swings, the shade's blows, the wound's pulses,
/// the opponent's Pulses, the controls, the zone, the death.
fn observe(report: &mut NightbladeReport, arena: &Arena, events: &[ArenaEvent], tick: u64) {
    let shade = shade_of(arena);
    let me = &arena.fighters()[ME];
    for event in events {
        match *event {
            ArenaEvent::Hit {
                actor: ME,
                target: FOE,
                source: Source::AutoAttack,
                ..
            } => report.swings += 1,
            ArenaEvent::Hit {
                actor, target: FOE, ..
            } if Some(actor) == shade => {
                report.shade_hits += 1;
            }
            ArenaEvent::Hit {
                actor: ME,
                target: FOE,
                source: Source::Spell(s),
                ..
            } if shade.is_some() && mirror().is_some_and(|(_, spells)| spells.contains(&s)) => {
                report.mirrored += 1;
            }
            ArenaEvent::Hit {
                actor: ME,
                target: FOE,
                source: Source::Periodic(s),
                ..
            } if s == spell("hollow_rend") => report.rend_pulses += 1,
            ArenaEvent::Hit {
                actor: FOE,
                target: ME,
                damage,
                source: Source::Spell(s),
                ..
            } if s == SpellId::attack()
                && holds(me, "crossed_blades")
                && report.pulse_under_guard == 0 =>
            {
                report.pulse_under_guard = damage;
            }
            ArenaEvent::Immune {
                actor: FOE,
                target: ME,
                source: Source::Spell(s),
            } if s == SpellId::attack() => report.pulse_refused = true,
            ArenaEvent::Transferred {
                actor: FOE,
                from: ALLY,
                to: ME,
                amount,
                ..
            } => report.pact_moved += amount,
            ArenaEvent::Hit {
                actor: FOE,
                target: ALLY,
                damage,
                source: Source::Spell(s),
                ..
            } if s == SpellId::attack() && holds(&arena.fighters()[ALLY], "shade_pact") => {
                report.pact_pulse += damage;
            }
            ArenaEvent::ControlApplied {
                actor: ME,
                target: FOE,
                control: Control::Incapacitate,
                spell: s,
                ..
            } if s == spell("shroud_the_eyes") => report.shrouded = true,
            ArenaEvent::Died {
                actor: FOE,
                killer,
                source,
            } => report.died = Some((tick, source, killer)),
            _ => {}
        }
    }
    report.pall_covers.0 |= holds(me, "pall_of_night");
    report.pall_covers.1 |= holds(&arena.fighters()[ALLY], "pall_of_night");
}

/// The shade's share and the abilities it mirrors, from the data.
fn mirror() -> Option<(u32, &'static [SpellId])> {
    let kind = arena_sim::spells::SummonId::named("umbral_shade")?;
    kind.unit()
        .mirror
        .as_ref()
        .map(|mirror| (mirror.percent, mirror.spells.as_slice()))
}

fn effects(key: &str) -> &'static [SpellEffect] {
    &spell(key).spell().effects
}

fn percent(key: &str, of: fn(&SpellEffect) -> Option<i16>) -> i32 {
    effects(key).iter().find_map(of).map_or(0, i32::from)
}

fn scaled(amount: u32, by: i32) -> u32 {
    (i64::from(amount) * i64::from(100 + by) / 100) as u32
}

/// A builder's own Dread: `(during Moonless Hour, otherwise)`.
fn builder_dread(key: &str) -> (u32, u32) {
    let sum = |list: &[SpellEffect]| {
        list.iter()
            .map(|effect| match effect {
                SpellEffect::GainResource {
                    resource: Resource::Dread,
                    amount,
                    ..
                } => *amount,
                _ => 0,
            })
            .sum::<u32>()
    };
    effects(key)
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Conditional {
                effects, otherwise, ..
            } => Some((sum(effects), sum(otherwise))),
            _ => None,
        })
        .unwrap_or((0, 0))
}

/// The amount of the Nightblade's one gain rule with `trigger`.
fn gain(trigger: GainTrigger) -> u32 {
    arena_sim::spells::class_kit(NIGHTBLADE)
        .gains
        .iter()
        .find(|rule| rule.trigger == trigger)
        .map_or(0, |rule| rule.amount)
}

fn per_spent(key: &str) -> u32 {
    spell(key)
        .spell()
        .leaf_rules
        .iter()
        .map(|leaf| leaf.per_spent)
        .max()
        .unwrap_or(0)
}

/// The scenario's expectations, every number read from the data.
pub fn check(report: &NightbladeReport) -> Result<(), String> {
    let pressed: Vec<Step> = report.steps.iter().map(|&(_, step)| step).collect();
    let wanted = SCRIPT.len() - 1;
    if pressed.len() < wanted || pressed[..wanted] != SCRIPT[..wanted] {
        return Err(format!("the script stopped: steps {pressed:?}"));
    }
    let ambush = arena_sim::spells::class_kit(NIGHTBLADE).ambush_percent as i32;
    let rear = gain(GainTrigger::OnSpellFromBehind);
    let ambush_dread = gain(GainTrigger::OnAmbush);
    let (doubled, plain) = builder_dread("twinfang_cut");
    // The opener.
    if !report.slipped_veiled || !report.slipped_behind || !report.ambush_from_behind {
        return Err(format!(
            "Shadeslip veiled {} behind {}; ambush from behind {}",
            report.slipped_veiled, report.slipped_behind, report.ambush_from_behind
        ));
    }
    let twinfang = effects("twinfang_cut")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Damage { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap_or(0);
    let opened = plain + ambush_dread + rear;
    if report.ambush_blow != scaled(twinfang, ambush) || report.ambush_dread != opened {
        return Err(format!(
            "the ambush dealt {} (not {}) and built {} Dread (not {opened})",
            report.ambush_blow,
            scaled(twinfang, ambush),
            report.ambush_dread
        ));
    }
    if !report.engaged || report.swings == 0 {
        return Err(format!(
            "the attack input engaged {}; {} swings",
            report.engaged, report.swings
        ));
    }
    let hiltfall = spell("hiltfall").spell();
    let base = hiltfall
        .effects
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::CrowdControl { duration_ticks, .. } => Some(*duration_ticks),
            _ => None,
        })
        .unwrap_or(0);
    let step = hiltfall.leaf(0).step_ticks(report.hiltfall_spent);
    if step == 0 {
        return Err(format!(
            "the opener's {} Dread reached no Hiltfall step",
            report.hiltfall_spent
        ));
    }
    let stun = base + step;
    if report.hiltfall_spent != opened || report.hiltfall_stun != stun {
        return Err(format!(
            "Hiltfall spent {} Dread for a {}-tick stun, not {opened} for {stun}",
            report.hiltfall_spent, report.hiltfall_stun
        ));
    }
    // The burst.
    let moonless = doubled + if report.moonless_behind { rear } else { 0 };
    if report.moonless_dread != moonless {
        return Err(format!(
            "Twinfang Cut in Moonless Hour built {} Dread, not {moonless}",
            report.moonless_dread
        ));
    }
    let raise = percent("moonless_hour", |effect| match effect {
        SpellEffect::DamageDone { percentage, .. } => Some(*percentage),
        _ => None,
    });
    let severance = scaled(per_spent("quiet_severance") * report.severance_spent, raise);
    let share = mirror().map_or(0, |(percent, _)| percent);
    if report.severance != severance || report.severance_copy != severance * share / 100 {
        return Err(format!(
            "Quiet Severance dealt {} (not {severance}), the shade's copy {}",
            report.severance, report.severance_copy
        ));
    }
    // The shade repeats every mirrored direct hit while it stands: at
    // least the script's own presses of them in its lifetime.
    let raised = report
        .steps
        .iter()
        .find(|&&(_, step)| step == Step::Cast("umbral_double"))
        .map_or(0, |&(tick, _)| tick);
    let lifetime = arena_sim::spells::SummonId::named("umbral_shade")
        .map_or(0, |kind| u64::from(kind.unit().lifetime_ticks));
    let scripted = report
        .steps
        .iter()
        .filter(|&&(tick, step)| {
            tick > raised
                && tick < raised + lifetime
                && matches!(step, Step::Cast(key)
                    if mirror().is_some_and(|(_, spells)| spells.contains(&spell(key))))
        })
        .count() as u32;
    let (duration, interval) = effects("hollow_rend")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::DamageOverTime {
                duration_ticks,
                tick_interval_ticks,
                ..
            } => Some((*duration_ticks, *tick_interval_ticks)),
            _ => None,
        })
        .unwrap_or((0, 1));
    if scripted == 0
        || report.shade_hits != report.mirrored
        || report.mirrored < scripted
        || report.scars != 1
        || report.rend_pulses != duration / interval
    {
        return Err(format!(
            "shade hits {} of {} mirrored hits ({scripted} scripted); Gloomscars after Hollow Rend {}; wound pulses {}",
            report.shade_hits, report.mirrored, report.scars, report.rend_pulses
        ));
    }
    // The trade.
    let guard = percent("crossed_blades", |effect| match effect {
        SpellEffect::DamageTaken { percentage, .. } => Some(*percentage),
        _ => None,
    });
    let pulse = SpellId::attack().spell().damage();
    if !report.interrupted || report.pulse_under_guard != scaled(pulse, guard) {
        return Err(format!(
            "interrupted {}; Pulse under Crossed Blades {} (not {})",
            report.interrupted,
            report.pulse_under_guard,
            scaled(pulse, guard)
        ));
    }
    if !report.pinned || !report.feared || !report.unrooted || !report.pulse_refused {
        return Err(format!(
            "pinned {}; feared {}; Moonrun freed {}; Pulse refused {}",
            report.pinned, report.feared, report.unrooted, report.pulse_refused
        ));
    }
    let pact = effects("shade_pact")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Link { rules, .. } => rules.redirect.map(|r| u32::from(r.percent)),
            _ => None,
        })
        .unwrap_or(0);
    let moved = pulse * pact / 100;
    if report.pact_moved != moved || report.pact_pulse != pulse - moved || !report.free_slip {
        return Err(format!(
            "Shade Pact moved {} (not {moved}) of a Pulse, the ally took {}; free slip {}",
            report.pact_moved, report.pact_pulse, report.free_slip
        ));
    }
    if report.pall_covers != (true, true) {
        return Err(format!("Pall of Night covered {:?}", report.pall_covers));
    }
    // The reset.
    let (healed, spent, missing) = report.feast;
    if spent < spend_min("feast_of_fear")
        || healed != (per_spent("feast_of_fear") * spent).min(missing)
    {
        return Err(format!(
            "Feast of Fear healed {healed} for {spent} Dread ({missing} missing)"
        ));
    }
    let cooldown = spell("draw_the_veil")
        .spell()
        .combat_cooldown_ticks
        .unwrap_or(0);
    if !report.shrouded || report.veil_cooldown + 1 < cooldown {
        return Err(format!(
            "shrouded {}; the Veil in combat left a {}-tick cooldown, not {cooldown}",
            report.shrouded, report.veil_cooldown
        ));
    }
    let strong = effects("dusk_verdict")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Conditional { effects, .. } => {
                effects.iter().find_map(|inner| match inner {
                    SpellEffect::Damage { amount, .. } => Some(*amount),
                    _ => None,
                })
            }
            _ => None,
        })
        .unwrap_or(0);
    // Its Veil blow raised by the ambush (down to the health left), and
    // the ambush's Dread with the rear's, up to the most Dread.
    let verdict = scaled(strong, ambush).min(report.verdict_health);
    let (was, now) = report.verdict_dread;
    let most = arena_sim::spells::max_resource(NIGHTBLADE, Resource::Dread);
    let dread = (was + ambush_dread + if report.verdict_behind { rear } else { 0 }).min(most);
    if report.verdict != verdict || now != dread {
        return Err(format!(
            "Dusk Verdict from the Veil dealt {} (not {verdict}) and left {now} Dread (not {dread})",
            report.verdict
        ));
    }
    match report.died {
        // Any of the finish's presses: Dusk Verdict, Quiet Severance, the
        // builder or a swing (with the user's +10% of 2026-12-14 Quiet
        // Severance lands the kill after the Veil's Verdict).
        Some((_, Some(Source::Spell(s)), Some(ME)))
            if ["dusk_verdict", "quiet_severance", "twinfang_cut"]
                .iter()
                .any(|key| s == spell(key))
                || s == SpellId::attack() =>
        {
            Ok(())
        }
        other => Err(format!(
            "the opponent's end: {other:?}, not the Nightblade's finish"
        )),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_nightblade_scenario_holds_and_replays() {
        let layout = arena_map::colosseum().layout;
        let report = super::run(&layout).unwrap();
        super::check(&report).unwrap();
        assert_eq!(super::run(&layout).unwrap(), report);
    }
}
