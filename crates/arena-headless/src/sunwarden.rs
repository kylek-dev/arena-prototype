//! The Sunwarden's headless scenario (Phase 3 step b of
//! planning/CLASS-KITS-PLAN.md, docs/classes/sunwarden.md): a scripted
//! Sunwarden against a fixed opponent, the default test class, playing the
//! kit's gameplay loop from its class file. A resting ally of the default
//! class walks out to stand behind it for its team abilities, and the
//! opponent's partner waits in its room.
//!
//! **Opener.** The Sunwarden walks out and Chainvaults onto the opponent,
//! its attack input engages the forge hammer, Hobbling Chain slows it so
//! Chainsweep gains its larger Zeal, Anvil Blow builds more and Slagburn
//! goes on early. **Burst.** Anvilfall,
//! Molten Vigil (every Zeal gain raised), Crucible Blow, Searbrand; Scour
//! purges the opponent's Bulwark. **Trade.** Chainbite stops the
//! opponent's Rift Bolt; Slagskin takes its Pulse; Tempered Hide shields;
//! Kindled Stride breaks its Thornbind; Shackle Wrap; the
//! opponent steps back and Chain Haul drags it in; Kiln Flash; Ember Mend
//! once hurt; Burn Clean takes the opponent's Blight. **Team.** Rescue
//! Chain pulls the ally in and Hearthring covers both. **Finish.** Sundown
//! once the opponent is below its threshold, then builders and Searbrand
//! until it falls. Sun Tithe shields the ally from every Radiant blow while
//! it is in reach, never the Sunwarden; White Heat burns at high Zeal.
//! While a step waits the Sunwarden presses Anvil Blow, its builder; it
//! walks back into reach when out of it. From the burst to the team step
//! the opponent mends itself below half health, so it lives to the finish.
//! In the Vigil, Searbrand spends Zeal before Crucible Blow so its raised
//! gain has room.
//!
//! It runs on the embedded data and the colosseum with no other input,
//! deterministically, and the check reads every number from the data, so
//! retuning keeps it true.

use arena_sim::arena::{
    Arena, ArenaCommand, ArenaEvent, Combatant, InterruptReason, Position, Source,
};
use arena_sim::classes::{Class, Resource};
use arena_sim::map::Layout;
use arena_sim::spells::{
    Control, GcdType, ShieldScale, SpellCondition, SpellEffect, SpellId, SpellTarget,
};

pub const SUNWARDEN: Class = Class::Sunwarden;
/// The fixed opponent: the default test class (a caster: its attack input
/// casts its basic spell, Pulse).
pub const OPPONENT: Class = Class::Test;

/// The Sunwarden (0), the opponent (1), the Sunwarden's resting ally (2)
/// and the opponent's partner (3), which stays in its room.
const SEATS: [Class; 4] = [SUNWARDEN, OPPONENT, OPPONENT, OPPONENT];
const ME: usize = 0;
const FOE: usize = 1;
const ALLY: usize = 2;

/// How long the scenario may run before it is called stuck (150 s).
const MAX_TICKS: u64 = 150 * arena_sim::TICKS_PER_SECOND;
/// The opponent walks out of its room until this far from the centre line.
const OPPONENT_STOPS_Z: i32 = -10_000;
/// The ally walks out until this near the Sunwarden: within Sun Tithe's
/// reach, beyond Rescue Chain's stop.
const ALLY_STOPS_MM: i64 = 8_000;
/// The Sunwarden Chainvaults once this much nearer than the vault's range.
const VAULT_MARGIN_MM: i64 = 3_000;
/// The opponent steps back for Chain Haul until this far away.
const HAUL_FROM_MM: i64 = 10_000;

/// One step of the Sunwarden's script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// `key` at its natural target: the Sunwarden for a self ability, the
    /// ally for an ally's, else the opponent.
    Cast(&'static str),
    /// The attack input at the opponent (ADR 0125).
    Attack,
    /// Hearthring at the ally's feet.
    Hearthring,
    /// Builders, Searbrand and Sundown until the opponent falls.
    Finish,
}

/// The script, in order.
pub const SCRIPT: [Step; 24] = [
    // Opener.
    Step::Cast("chainvault"),
    Step::Attack,
    Step::Cast("hobbling_chain"),
    Step::Cast("chainsweep"),
    Step::Cast("anvil_blow"),
    Step::Cast("slagburn"),
    // Burst.
    Step::Cast("anvilfall"),
    Step::Cast("molten_vigil"),
    Step::Cast("crucible_blow"),
    Step::Cast("searbrand"),
    Step::Cast("scour"),
    // Trade.
    Step::Cast("chainbite"),
    Step::Cast("slagskin"),
    Step::Cast("tempered_hide"),
    Step::Cast("kindled_stride"),
    Step::Cast("shackle_wrap"),
    Step::Cast("chain_haul"),
    Step::Cast("kiln_flash"),
    Step::Cast("ember_mend"),
    Step::Cast("burn_clean"),
    // Team.
    Step::Cast("rescue_chain"),
    Step::Hearthring,
    // Finish.
    Step::Cast("sundown"),
    Step::Finish,
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SunwardenReport {
    /// The tick each script step was accepted, in order.
    pub steps: Vec<(u64, Step)>,
    /// Chainvault's Zeal, and the gap to the opponent when the hammer was
    /// engaged.
    pub vault_zeal: u32,
    pub engaged_gap: i64,
    /// The hammer engaged by the attack input, and its swings.
    pub engaged: bool,
    pub swings: u32,
    /// Anvilfall's stun, ticks.
    pub stun: u32,
    /// Crucible Blow's Zeal in Molten Vigil, and its Radiant debuff.
    pub vigil_zeal: u32,
    pub opened: bool,
    /// Searbrand's blow in the Vigil.
    pub vigil_brand: u32,
    /// Scour purged the opponent's Bulwark.
    pub purged: bool,
    /// The opponent's Rift Bolt stopped by Chainbite.
    pub interrupted: bool,
    /// The opponent's Pulse in Slagskin: health lost and absorbed.
    pub skin_pulse: u32,
    /// Tempered Hide's shield.
    pub hide: u32,
    /// The opponent's Thornbind broken by Kindled Stride.
    pub unrooted: bool,
    /// Chainsweep's Zeal and whether its target was slowed or rooted.
    pub sweep: (u32, bool),
    /// The opponent disarmed by Shackle Wrap.
    pub disarmed: bool,
    /// The opponent's gap before Chain Haul and after, and its root.
    pub haul: (i64, i64),
    pub haul_rooted: bool,
    /// Kiln Flash's incapacitate on the opponent.
    pub flashed: bool,
    /// Ember Mend's heal and the health it found missing.
    pub mend: (u32, u32),
    /// Burn Clean took the opponent's Blight.
    pub cleansed: bool,
    /// The ally's gap before Rescue Chain and after.
    pub rescue: (i64, i64),
    /// Hearthring over the ally and the Sunwarden.
    pub ring_covers: (bool, bool),
    /// Sundown's blow and the opponent's health before it.
    pub sundown: (u32, u32),
    /// Sun Tithe's shields: on the ally, and on the Sunwarden while the
    /// ally stood in reach (the user's decision: never).
    pub tithes_to_ally: u32,
    pub tithes_to_me_with_ally_near: u32,
    /// White Heat held at some tick.
    pub white_heat: bool,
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

fn zeal(fighter: &Combatant) -> u32 {
    fighter.resource(Resource::Zeal)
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

/// Whether the Sunwarden may press `key` at `target` now.
fn ready(arena: &Arena, key: &str, target: usize) -> bool {
    let me = &arena.fighters()[ME];
    let def = spell(key).spell();
    me.active_cast.is_none()
        && (me.gcd_remaining == 0 || def.gcd == GcdType::OffGcd)
        && arena.can_cast(ME, spell(key), Some(target)).is_ok()
}

/// The melee reach, from the rules.
fn melee_reach() -> i64 {
    i64::from(
        arena_sim::data::CombatData::embedded()
            .rules()
            .melee_reach_mm,
    )
}

/// Sundown's threshold, in percent of health.
fn sundown_below() -> u32 {
    spell("sundown")
        .spell()
        .conditions
        .iter()
        .find_map(|condition| match condition {
            SpellCondition::TargetHealthBelow(percent) => Some(u32::from(*percent)),
            _ => None,
        })
        .unwrap_or(0)
}

fn below_sundown(fighter: &Combatant) -> bool {
    fighter.health < fighter.max_health() * sundown_below() / 100
}

/// What the opponent has done for the script so far.
#[derive(Default)]
struct Foe {
    bulwark: bool,
    bolted: bool,
    pulsed: bool,
    bound: bool,
    blighted: bool,
}

/// The Sunwarden's command this tick for `step`, if it presses one, and
/// whether a press of `step` itself (else a filler) was sent.
fn press(arena: &Arena, step: Step, foe: &Foe) -> Option<(ArenaCommand, bool)> {
    let me = &arena.fighters()[ME];
    let opponent = &arena.fighters()[FOE];
    let cast = |key: &'static str, target: usize| ArenaCommand::Cast {
        actor: ME,
        spell: spell(key),
        target: Some(target),
    };
    // The builder, while a step waits.
    let filler = || ready(arena, "anvil_blow", FOE).then(|| (cast("anvil_blow", FOE), false));
    let own = |key: &'static str| {
        let target = target_of(key);
        ready(arena, key, target).then(|| (cast(key, target), true))
    };
    let after = |done: bool, key: &'static str| if done { own(key) } else { filler() };
    match step {
        // Once the vault has landed it within reach.
        Step::Attack => (me.motion.is_none()
            && distance(me.position, opponent.position) <= melee_reach()
            && arena.can_attack(ME, FOE).is_ok())
        .then_some((
            ArenaCommand::Attack {
                actor: ME,
                target: FOE,
            },
            true,
        )),
        // The opener's vault, from near its range.
        Step::Cast("chainvault") => {
            let range = i64::from(spell("chainvault").spell().range);
            (distance(me.position, opponent.position) <= range - VAULT_MARGIN_MM)
                .then(|| own("chainvault"))
                .flatten()
        }
        // Scour waits for the opponent's Bulwark.
        Step::Cast("scour") => after(holds(opponent, "bulwark"), "scour"),
        // Chainbite waits for a cast to stop.
        Step::Cast("chainbite") => {
            if opponent.active_cast.is_some() {
                own("chainbite")
            } else {
                None
            }
        }
        // Tempered Hide after the opponent's Pulse met Slagskin.
        Step::Cast("tempered_hide") => after(foe.pulsed, "tempered_hide"),
        // Kindled Stride once the opponent's Thornbind holds it.
        Step::Cast("kindled_stride") => holds(me, "thornbind")
            .then(|| own("kindled_stride"))
            .flatten(),
        // Chain Haul once the opponent stepped back.
        Step::Cast("chain_haul") => (distance(me.position, opponent.position) >= HAUL_FROM_MM)
            .then(|| own("chain_haul"))
            .flatten(),
        // Crucible Blow with room for its raised Zeal: Searbrand spends
        // first (it is the Vigil's spender).
        Step::Cast("crucible_blow") => {
            let room =
                arena_sim::spells::max_resource(SUNWARDEN, Resource::Zeal).saturating_sub(zeal(me));
            if room >= 2 * zeal_of("crucible_blow") {
                own("crucible_blow")
            } else {
                ready(arena, "searbrand", FOE).then(|| (cast("searbrand", FOE), false))
            }
        }
        // Ember Mend once hurt.
        Step::Cast("ember_mend") => after(me.health < me.max_health(), "ember_mend"),
        // Burn Clean once the opponent's Blight burns it.
        Step::Cast("burn_clean") => holds(me, "blight").then(|| own("burn_clean")).flatten(),
        Step::Hearthring => {
            let point = arena.fighters()[ALLY].position;
            (me.active_cast.is_none()
                && me.gcd_remaining == 0
                && arena.can_cast_at(ME, spell("hearthring"), point).is_ok())
            .then_some((
                ArenaCommand::CastAt {
                    actor: ME,
                    spell: spell("hearthring"),
                    point,
                },
                true,
            ))
        }
        // Sundown once the opponent is below its threshold.
        Step::Cast("sundown") => after(below_sundown(opponent), "sundown"),
        Step::Cast(key) => own(key).or_else(filler),
        Step::Finish => {
            for key in ["sundown", "searbrand", "crucible_blow", "chainsweep"] {
                if ready(arena, key, FOE) {
                    return Some((cast(key, FOE), false));
                }
            }
            filler()
        }
    }
}

/// Whether the opponent mends itself at `step`: from the burst until the
/// team step.
fn mends(step: usize) -> bool {
    let from = SCRIPT
        .iter()
        .position(|&step| step == Step::Cast("anvilfall"))
        .unwrap_or(0);
    let until = SCRIPT
        .iter()
        .position(|&step| step == Step::Cast("rescue_chain"))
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
/// step: Bulwark for Scour, Rift Bolt for Chainbite, its Pulse at the
/// Sunwarden in Slagskin and while it is unhurt for Ember Mend, Thornbind
/// for Kindled Stride, Blight for Burn Clean, Mend through the middle.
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
        Some(Step::Cast("scour")) if !foe.bulwark && can("bulwark", FOE) => {
            foe.bulwark = true;
            return Some(cast("bulwark", FOE));
        }
        Some(Step::Cast("chainbite")) if !foe.bolted && can("rift_bolt", ME) => {
            foe.bolted = true;
            return Some(cast("rift_bolt", ME));
        }
        Some(Step::Cast("tempered_hide"))
            if !foe.pulsed && holds(me, "slagskin") && arena.can_attack(FOE, ME).is_ok() =>
        {
            foe.pulsed = true;
            return Some(ArenaCommand::Attack {
                actor: FOE,
                target: ME,
            });
        }
        Some(Step::Cast("ember_mend"))
            if me.health == me.max_health() && arena.can_attack(FOE, ME).is_ok() =>
        {
            return Some(ArenaCommand::Attack {
                actor: FOE,
                target: ME,
            });
        }
        Some(Step::Cast("kindled_stride")) if !foe.bound && can("thornbind", ME) => {
            foe.bound = true;
            return Some(cast("thornbind", ME));
        }
        Some(Step::Cast("burn_clean")) if !foe.blighted && can("blight", ME) => {
            foe.blighted = true;
            return Some(cast("blight", ME));
        }
        _ => {}
    }
    (mends(step) && opponent.health < opponent.max_health() / 2 && can("mend", FOE))
        .then(|| cast("mend", FOE))
}

/// Runs the scenario on `layout` (the colosseum's shape: rooms north and
/// south on the centre line, open floor between).
pub fn run(layout: &Layout) -> Result<SunwardenReport, String> {
    let mut arena = Arena::trial(layout.clone(), &SEATS).ok_or("no Sunwarden trial")?;
    let mut report = SunwardenReport::default();
    let mut step = 0;
    let mut foe = Foe::default();
    let reach = melee_reach();
    let tithe_reach = i64::from(tithe_reach());
    while arena.tick() < MAX_TICKS && report.died.is_none() {
        let tick = arena.tick();
        let mut commands = Vec::new();
        let current = SCRIPT.get(step).copied();
        let (me, opponent, ally) = (
            &arena.fighters()[ME],
            &arena.fighters()[FOE],
            &arena.fighters()[ALLY],
        );
        // Out of the rooms: the Sunwarden walks toward the opponent until
        // it vaults; the opponent walks a little way out.
        if step == 0 {
            let (x, z) = toward(me.position, opponent.position);
            commands.push(ArenaCommand::Move { actor: ME, x, z });
            if opponent.position.z < OPPONENT_STOPS_Z {
                commands.push(ArenaCommand::Move {
                    actor: FOE,
                    x: 0,
                    z: 1_000,
                });
            }
        }
        // The ally walks out to stand behind the Sunwarden.
        if distance(ally.position, me.position) > ALLY_STOPS_MM && ally.motion.is_none() {
            let (x, z) = toward(ally.position, me.position);
            commands.push(ArenaCommand::Move { actor: ALLY, x, z });
        }
        let hauling = current == Some(Step::Cast("chain_haul"));
        // The opponent steps back for Chain Haul.
        if hauling && distance(me.position, opponent.position) < HAUL_FROM_MM {
            let (x, z) = toward(me.position, opponent.position);
            commands.push(ArenaCommand::Move { actor: FOE, x, z });
        }
        // After the opener it closes on the opponent when out of reach
        // (not while casting, nor while it waits to haul).
        if step >= 1
            && !hauling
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
        let ally_near = distance(before[ME].position, before[ALLY].position) <= tithe_reach;
        observe(&mut report, &arena, &before, &events, tick, ally_near);
    }
    report.hash = arena.state_hash();
    Ok(report)
}

/// Sun Tithe's reach, from the data.
fn tithe_reach() -> u32 {
    spell("sun_tithe")
        .spell()
        .effects
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Proc { rule, .. } => Some(rule.range_mm),
            _ => None,
        })
        .unwrap_or(0)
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
            } if by == actor && to == target && s == spell(key) => Some(damage),
            _ => None,
        })
        .sum()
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

/// What a step's own press did.
fn record(
    report: &mut SunwardenReport,
    arena: &Arena,
    before: &[Combatant],
    step: Step,
    events: &[ArenaEvent],
) {
    let me = &arena.fighters()[ME];
    let opponent = &arena.fighters()[FOE];
    let gained = zeal(me).saturating_sub(zeal(&before[ME]));
    let dispelled = |aura: &str, from: usize| {
        events.iter().any(|event| {
            matches!(*event, ArenaEvent::Dispelled { target, aura: a, .. }
                if target == from && a == spell(aura))
        })
    };
    match step {
        Step::Cast("chainvault") => report.vault_zeal = gained,
        Step::Attack => {
            report.engaged = me
                .engaged
                .is_some_and(|engaged| engaged.actor == FOE && engaged.chosen);
            report.engaged_gap = distance(me.position, opponent.position);
        }
        Step::Cast("anvilfall") => {
            report.stun = controlled(events, "anvilfall", Control::Stun).unwrap_or(0);
        }
        Step::Cast("crucible_blow") => {
            report.vigil_zeal = gained;
            report.opened = holds(opponent, "crucible_blow");
        }
        Step::Cast("searbrand") if report.vigil_brand == 0 => {
            report.vigil_brand = struck(events, ME, FOE, "searbrand");
        }
        Step::Cast("scour") => report.purged = dispelled("bulwark", FOE),
        Step::Cast("chainbite") => {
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
        Step::Cast("tempered_hide") => {
            report.hide = me
                .auras
                .iter()
                .filter(|aura| aura.spell == spell("tempered_hide") && aura.is_shield())
                .map(|aura| aura.amount)
                .sum();
        }
        Step::Cast("kindled_stride") => report.unrooted = !holds(me, "thornbind"),
        Step::Cast("chainsweep") => {
            report.sweep = (gained, before[FOE].auras.snared());
        }
        Step::Cast("shackle_wrap") => {
            report.disarmed = controlled(events, "shackle_wrap", Control::Disarm).is_some();
        }
        Step::Cast("chain_haul") => {
            report.haul.0 = distance(before[ME].position, before[FOE].position);
        }
        Step::Cast("ember_mend") => {
            report.mend.1 = before[ME].max_health() - before[ME].health;
        }
        Step::Cast("burn_clean") => report.cleansed = dispelled("blight", ME),
        Step::Cast("rescue_chain") => {
            report.rescue.0 = distance(before[ME].position, before[ALLY].position);
        }
        Step::Cast("sundown") => {
            report.sundown = (struck(events, ME, FOE, "sundown"), before[FOE].health);
        }
        _ => {}
    }
}

/// What every tick shows: swings, the Pulse in Slagskin, Ember Mend
/// landing, where the pulls land, controls, Sun Tithe's shields, the ring, White Heat,
/// the death.
fn observe(
    report: &mut SunwardenReport,
    arena: &Arena,
    before: &[Combatant],
    events: &[ArenaEvent],
    tick: u64,
    ally_near: bool,
) {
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
                actor: FOE,
                target: ME,
                damage,
                source: Source::Spell(s),
            } if s == SpellId::attack() && holds(&before[ME], "slagskin") => {
                if report.skin_pulse == 0 {
                    report.skin_pulse = damage + absorbed(events);
                }
            }
            ArenaEvent::Healed {
                actor: ME,
                target: ME,
                amount,
                source: Source::Spell(s),
            } if s == spell("ember_mend") => report.mend.0 = amount,
            ArenaEvent::ControlApplied {
                actor: ME,
                target: FOE,
                control: Control::Incapacitate,
                spell: s,
                ..
            } if s == spell("kiln_flash") => report.flashed = true,
            ArenaEvent::ControlApplied {
                actor: ME,
                target: FOE,
                control: Control::Root,
                spell: s,
                ..
            } if s == spell("chain_haul") => report.haul_rooted = true,
            // Where the pulls land, from where the Sunwarden stands.
            ArenaEvent::Displaced {
                actor: ME,
                target,
                spell: s,
                to,
                ..
            } if s == spell("chain_haul") || s == spell("rescue_chain") => {
                let gap = distance(before[ME].position, to);
                if target == FOE {
                    report.haul.1 = gap;
                } else if target == ALLY {
                    report.rescue.1 = gap;
                }
            }
            ArenaEvent::AuraApplied {
                actor: ME,
                target,
                spell: s,
                ..
            } if s == spell("sun_tithe") => {
                if target == ALLY {
                    report.tithes_to_ally += 1;
                } else if target == ME && ally_near {
                    report.tithes_to_me_with_ally_near += 1;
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
    report.white_heat |= holds(me, "white_heat");
    report.ring_covers.0 |= holds(&arena.fighters()[ALLY], "hearthring");
    report.ring_covers.1 |= holds(me, "hearthring");
}

/// Damage the Sunwarden's shields took from the opponent's blows in
/// `events`.
fn absorbed(events: &[ArenaEvent]) -> u32 {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Absorbed {
                actor: FOE,
                target: ME,
                amount,
                ..
            } => Some(amount),
            _ => None,
        })
        .sum()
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

/// The Zeal `key` grants: its plain gains, and the larger branch of a
/// conditional one.
fn zeal_of(key: &str) -> u32 {
    fn sum(list: &[SpellEffect]) -> u32 {
        list.iter()
            .map(|effect| match effect {
                SpellEffect::GainResource {
                    resource: Resource::Zeal,
                    amount,
                    ..
                } => *amount,
                SpellEffect::Conditional {
                    effects, otherwise, ..
                } => sum(effects).max(sum(otherwise)),
                _ => 0,
            })
            .sum()
    }
    sum(effects(key))
}

/// Chainsweep's Zeal: `(slowed or rooted target, free one)`.
fn sweep_gains() -> (u32, u32) {
    let sum = |list: &[SpellEffect]| {
        list.iter()
            .map(|effect| match effect {
                SpellEffect::GainResource { amount, .. } => *amount,
                _ => 0,
            })
            .sum()
    };
    effects("chainsweep")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Conditional {
                condition: SpellCondition::TargetSlowedOrRooted,
                effects,
                otherwise,
            } => Some((sum(effects), sum(otherwise))),
            _ => None,
        })
        .unwrap_or((0, 0))
}

/// The first `Damage` amount of `key`.
fn damage(key: &str) -> u32 {
    effects(key)
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Damage { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap_or(0)
}

/// The scenario's expectations, every number read from the data.
pub fn check(report: &SunwardenReport) -> Result<(), String> {
    let pressed: Vec<Step> = report.steps.iter().map(|&(_, step)| step).collect();
    let wanted = SCRIPT.len() - 1;
    if pressed.len() < wanted || pressed[..wanted] != SCRIPT[..wanted] {
        return Err(format!("the script stopped: steps {pressed:?}"));
    }
    let reach = melee_reach();
    let max_health = arena_sim::spells::class_kit(SUNWARDEN).max_health;
    // The opener.
    if report.vault_zeal < zeal_of("chainvault") || report.engaged_gap > reach {
        return Err(format!(
            "Chainvault {} Zeal, then {} mm from the opponent",
            report.vault_zeal, report.engaged_gap
        ));
    }
    if !report.engaged || report.swings == 0 {
        return Err(format!(
            "hammer engaged {}, {} swing(s)",
            report.engaged, report.swings
        ));
    }
    // The burst.
    let (_, stun) = effects("anvilfall")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::CrowdControl {
                control,
                duration_ticks,
                ..
            } => Some((*control, *duration_ticks)),
            _ => None,
        })
        .unwrap_or((Control::Stun, 0));
    if report.stun == 0 || report.stun > stun {
        return Err(format!("Anvilfall stunned for {} ticks", report.stun));
    }
    let rates = effects("molten_vigil")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::ResourceRates { rates, .. } => Some(rates.gain_percent),
            _ => None,
        })
        .unwrap_or(0);
    if report.vigil_zeal < scaled(zeal_of("crucible_blow"), i32::from(rates)) || !report.opened {
        return Err(format!(
            "Crucible Blow in the Vigil {} Zeal, opened {}",
            report.vigil_zeal, report.opened
        ));
    }
    let vigil = percent("molten_vigil", |effect| match effect {
        SpellEffect::DamageDone { percentage, .. } => Some(*percentage),
        _ => None,
    });
    if report.vigil_brand < scaled(damage("searbrand"), vigil) {
        return Err(format!("Searbrand in the Vigil {}", report.vigil_brand));
    }
    if !report.purged {
        return Err("Scour left the Bulwark".into());
    }
    // The trade.
    if !report.interrupted {
        return Err("Chainbite missed the Rift Bolt".into());
    }
    let skin = percent("slagskin", |effect| match effect {
        SpellEffect::DamageTaken { percentage, .. } => Some(*percentage),
        _ => None,
    });
    let pulse = SpellId::attack();
    let pulse = pulse
        .spell()
        .effects
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Damage { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap_or(0);
    if report.skin_pulse != scaled(pulse, skin) {
        return Err(format!(
            "the Pulse in Slagskin {} (of {pulse})",
            report.skin_pulse
        ));
    }
    let hide = effects("tempered_hide")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Shield {
                scale: Some(ShieldScale::CasterMaxHealth(percent)),
                ..
            } => Some(max_health * percent / 100),
            _ => None,
        })
        .unwrap_or(0);
    if report.hide != hide || !report.unrooted {
        return Err(format!(
            "Tempered Hide {}; unrooted {}",
            report.hide, report.unrooted
        ));
    }
    let (snared, _) = sweep_gains();
    if report.sweep != (snared, true) || !report.disarmed {
        return Err(format!(
            "Chainsweep {:?}; disarmed {}",
            report.sweep, report.disarmed
        ));
    }
    let haul_stop = effects("chain_haul")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Pull { stop_mm, .. } => Some(i64::from(*stop_mm)),
            _ => None,
        })
        .unwrap_or(0);
    if report.haul.0 < HAUL_FROM_MM
        || report.haul.1.abs_diff(haul_stop) > 500
        || !report.haul_rooted
    {
        return Err(format!(
            "Chain Haul {:?}, rooted {}",
            report.haul, report.haul_rooted
        ));
    }
    let mend = effects("ember_mend")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Heal { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap_or(0);
    if !report.flashed || report.mend.0 == 0 || report.mend.0 > mend || !report.cleansed {
        return Err(format!(
            "Kiln Flash {}; Ember Mend {:?}; Burn Clean {}",
            report.flashed, report.mend, report.cleansed
        ));
    }
    // The team.
    let rescue_stop = effects("rescue_chain")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Pull { stop_mm, .. } => Some(i64::from(*stop_mm)),
            _ => None,
        })
        .unwrap_or(0);
    if report.rescue.0 <= rescue_stop || report.rescue.1.abs_diff(rescue_stop) > 500 {
        return Err(format!("Rescue Chain {:?}", report.rescue));
    }
    if report.ring_covers != (true, true) {
        return Err(format!("Hearthring {:?}", report.ring_covers));
    }
    if report.tithes_to_ally == 0 || report.tithes_to_me_with_ally_near > 0 {
        return Err(format!(
            "Sun Tithe {} to the ally, {} to the Sunwarden with the ally near",
            report.tithes_to_ally, report.tithes_to_me_with_ally_near
        ));
    }
    if !report.white_heat {
        return Err("White Heat never burned".into());
    }
    // The finish.
    let threshold = arena_sim::spells::class_kit(OPPONENT).max_health * sundown_below() / 100;
    // Its blow, or the health left when that was less.
    let (blow, health) = report.sundown;
    if blow < damage("sundown").min(health) || health >= threshold {
        return Err(format!("Sundown {:?}", report.sundown));
    }
    match report.died {
        Some((_, _, Some(ME))) => Ok(()),
        other => Err(format!("the opponent did not fall to it: {other:?}")),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_sunwarden_scenario_holds_and_replays() {
        let layout = arena_map::colosseum().layout;
        let report = super::run(&layout).unwrap();
        super::check(&report).unwrap();
        assert_eq!(super::run(&layout).unwrap(), report);
    }
}
