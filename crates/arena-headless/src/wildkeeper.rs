//! The Wildkeeper's headless scenario (Phase 3 step b of
//! planning/CLASS-KITS-PLAN.md, docs/classes/wildkeeper.md): a scripted
//! Wildkeeper and its Rootbound Hound against a fixed opponent, the default
//! test class, using every ability of its kit. A resting ally of the
//! default class walks out to stand beside the keeper; the opponent's
//! partner stays in its room.
//!
//! **Opener.** The keeper walks out to 10 m of the opponent and presses its
//! attack input (Briarcut), Gnawing Brambles, and Sends the Hound to Harry
//! the opponent (its bites slow it and give Life Essence). **Trade.** Sharp
//! Bark stops the opponent's Rift Bolt from the hound; Gnaw Away tears its
//! Bulwark off; Bowl Over stuns it; Drowsing Pollen puts it to sleep;
//! Bristling Howl fears it from the hound; Draw Out the Venom takes its
//! Blight off the keeper and Loping Stride its Hobble; Heaving Roots throw
//! it back as it walks in. **Saves.** The opponent bolts the keeper below
//! 30% and Stand Over saves it (the keeper itself, decided 2026-12-14,
//! proposed); Seedbloom, Heartwood Mend on its own Seedbloom, Sap Draught,
//! Mossguard, Lichen Mantle on the ally, Pack Oath around the hound,
//! Sheltering Canopy over the ally; the hound Guards the ally; Trade Ground
//! swaps the keeper and the hound; Sink to the Roots shelters the keeper,
//! which rises beside the hound; the hound comes to Heel. **Finish.**
//! Briarcut and Gnawing Brambles until the opponent falls. While a step
//! waits, the keeper presses Briarcut (its builder).
//!
//! It runs on the embedded data and the colosseum with no other input,
//! deterministically, and the check reads every number from the data, so
//! retuning keeps it true.

use arena_sim::arena::{
    Arena, ArenaCommand, ArenaEvent, Combatant, InterruptReason, Position, Source,
};
use arena_sim::classes::{Class, Resource};
use arena_sim::map::Layout;
use arena_sim::spells::{Control, GcdType, SpellCondition, SpellEffect, SpellId, SpellTarget};
use arena_sim::summons::Order;

pub const WILDKEEPER: Class = Class::Wildkeeper;
/// The fixed opponent: the default test class (a caster with a cast to
/// interrupt, a Magic buff, a damage over time and a slow).
pub const OPPONENT: Class = Class::Test;

/// The keeper (0), the opponent (1), the keeper's resting ally (2) and the
/// opponent's partner (3), which stays in its room; the hound is the
/// fifth fighter, raised at the seat.
const SEATS: [Class; 4] = [WILDKEEPER, OPPONENT, OPPONENT, OPPONENT];
const ME: usize = 0;
const FOE: usize = 1;
const ALLY: usize = 2;

/// How long the scenario may run before it is called stuck (240 s).
const MAX_TICKS: u64 = 240 * arena_sim::TICKS_PER_SECOND;
/// The opponent walks out of its room until this far from the centre line.
const OPPONENT_STOPS_Z: i32 = -6_000;
/// The keeper keeps this near the opponent: inside the opponent's Rift
/// Bolt, Blight and Hobble.
const KEEP_MM: i64 = 10_000;
/// The ally walks out until this near the keeper.
const ALLY_STOPS_MM: i64 = 4_000;
/// The opponent walks in for Heaving Roots until this near.
const ROOTS_AT_MM: i64 = 4_000;

/// One step of the keeper's script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// `key` at its natural target: the keeper for a self or friendly
    /// ability, else the opponent.
    Cast(&'static str),
    /// `key` at the ally.
    OnAlly(&'static str),
    /// The attack input at the opponent (ADR 0125): Briarcut.
    Attack,
    /// Send the Hound at the opponent (Harry), the ally (Guard) or the
    /// keeper (Heel).
    Harry,
    Guard,
    Heel,
    /// Sheltering Canopy at the ally's feet.
    Canopy,
    /// Briarcut and Gnawing Brambles until the opponent falls.
    Finish,
}

/// The script, in order.
pub const SCRIPT: [Step; 27] = [
    // Opener.
    Step::Attack,
    Step::Cast("gnawing_brambles"),
    Step::Harry,
    // Trade.
    Step::Cast("sharp_bark"),
    Step::Cast("gnaw_away"),
    Step::Cast("bowl_over"),
    Step::Cast("drowsing_pollen"),
    Step::Cast("bristling_howl"),
    Step::Cast("draw_out_the_venom"),
    Step::Cast("loping_stride"),
    Step::Cast("heaving_roots"),
    // Saves.
    Step::Cast("stand_over"),
    Step::Cast("seedbloom"),
    Step::Cast("heartwood_mend"),
    Step::Cast("sap_draught"),
    // The hound leaves the opponent standing for the rest of the script.
    Step::Guard,
    Step::Cast("mossguard"),
    Step::OnAlly("lichen_mantle"),
    Step::Cast("pack_oath"),
    Step::Canopy,
    Step::Cast("trade_ground"),
    Step::Cast("sink_to_the_roots"),
    Step::Heel,
    // Finish.
    Step::Attack,
    Step::Cast("gnawing_brambles"),
    Step::Attack,
    Step::Finish,
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WildkeeperReport {
    /// The tick each script step was accepted, in order.
    pub steps: Vec<(u64, Step)>,
    /// Briarcut's first blow and the Life Essence it built.
    pub briar: (u32, u32),
    /// Gnawing Brambles' pulses on the opponent.
    pub brambles: Vec<u32>,
    /// The hound's orders after Harry, Guard and Heel.
    pub orders: Vec<Order>,
    /// Harry's slows on the opponent and the hound's bites on it.
    pub harried: u32,
    pub bites: u32,
    /// Ticks a bite of the hound came with Life Essence.
    pub bite_essence: u32,
    /// The opponent's Rift Bolt stopped by Sharp Bark, and the hound's
    /// distance to it and the keeper's then.
    pub barked: bool,
    pub bark_reach: (i64, i64),
    /// Gnaw Away took the opponent's Bulwark.
    pub gnawed: bool,
    /// Bowl Over's stun, Drowsing Pollen's incapacitate and Bristling
    /// Howl's fear on the opponent, ticks.
    pub stun: u32,
    pub slept: u32,
    pub feared: u32,
    /// The Blight Draw Out the Venom took, and Loping Stride's freedom
    /// and haste.
    pub drawn: bool,
    pub loped: (bool, i32, i32),
    /// Heaving Roots: the opponent's gap before and after, and its root.
    pub heaved: (i64, i64, bool),
    /// Stand Over: the keeper's health before, its heal, the hound's gap
    /// as it landed, and the damage its link moved onto the hound.
    pub stood: (u32, u32, i64, u32),
    /// Seedbloom's pulses on the keeper, Heartwood Mend's heal, Sap
    /// Draught's.
    pub bloomed: Vec<u32>,
    pub mended: u32,
    pub sapped: u32,
    /// Mossguard held, Lichen Mantle's absorb on the ally.
    pub mossguard: bool,
    pub mantle: u32,
    /// Pack Oath sat on the hound, which bore its reduction, and healed
    /// the keeper.
    pub oath: (bool, bool, u32),
    /// Sheltering Canopy over the ally.
    pub canopy: bool,
    /// Trade Ground's gaps (keeper to the hound's old place, hound to the
    /// keeper's).
    pub traded: (i64, i64),
    /// Sink to the Roots: untargetable, its heal, and the gap to the
    /// hound as it rose.
    pub sunk: (bool, u32, i64),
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

fn essence(fighter: &Combatant) -> u32 {
    fighter.resource(Resource::LifeEssence)
}

fn distance(a: Position, b: Position) -> i64 {
    (a.distance_squared(b) as f64).sqrt() as i64
}

fn holds(fighter: &Combatant, key: &str) -> bool {
    fighter.auras.iter().any(|aura| aura.spell == spell(key))
}

/// The keeper's hound.
fn hound(arena: &Arena) -> usize {
    arena
        .fighters()
        .iter()
        .position(|fighter| {
            fighter
                .unit
                .is_some_and(|unit| unit.owner == ME && unit.kind.unit().is_companion())
        })
        .expect("the seat raised the hound")
}

fn order(arena: &Arena) -> Order {
    arena.fighters()[hound(arena)]
        .unit
        .map_or(Order::Free, |unit| unit.order_at(arena.tick()))
}

/// The unit `key` is cast at.
fn target_of(key: &str) -> usize {
    match spell(key).spell().target {
        SpellTarget::SelfTarget | SpellTarget::Friendly => ME,
        SpellTarget::FriendlyNotSelf => ALLY,
        _ => FOE,
    }
}

/// Whether the keeper may press `key` at `target` now.
fn ready(arena: &Arena, key: &str, target: usize) -> bool {
    let me = &arena.fighters()[ME];
    let def = spell(key).spell();
    me.active_cast.is_none()
        && (me.gcd_remaining == 0 || def.gcd == GcdType::OffGcd)
        && arena.can_cast(ME, spell(key), Some(target)).is_ok()
}

/// Stand Over's threshold, in percent of health.
fn stand_below() -> u32 {
    spell("stand_over")
        .spell()
        .conditions
        .iter()
        .find_map(|condition| match condition {
            SpellCondition::TargetHealthBelow(percent) => Some(u32::from(*percent)),
            _ => None,
        })
        .unwrap_or(0)
}

/// The keeper's command this tick for `step`, if it presses one, and
/// whether a press of `step` itself (else a filler) was sent.
fn press(arena: &Arena, step: Step) -> Option<(ArenaCommand, bool)> {
    let me = &arena.fighters()[ME];
    let opponent = &arena.fighters()[FOE];
    let cast = |key: &'static str, target: usize| ArenaCommand::Cast {
        actor: ME,
        spell: spell(key),
        target: Some(target),
    };
    // The builder, while a step waits.
    let filler = || ready(arena, "briarcut", FOE).then(|| (cast("briarcut", FOE), false));
    // Seedbloom on its own wounds, while a step waits for Life Essence
    // without hurting the opponent (ADR 0191: slow in combat).
    let mending = || {
        (me.health < me.max_health() && !holds(me, "seedbloom") && ready(arena, "seedbloom", ME))
            .then(|| (cast("seedbloom", ME), false))
    };
    let on = |key: &'static str, target: usize| {
        ready(arena, key, target).then(|| (cast(key, target), true))
    };
    let own = |key: &'static str| on(key, target_of(key));
    let when = |go: bool, key: &'static str| if go { own(key) } else { filler() };
    let send = |target: usize| on("send_the_hound", target);
    match step {
        Step::Attack => on("briarcut", FOE),
        Step::Harry => send(FOE),
        Step::Guard => send(ALLY),
        Step::Heel => send(ME),
        Step::OnAlly(key) => on(key, ALLY).or_else(mending),
        Step::Canopy => {
            let point = arena.fighters()[ALLY].position;
            (me.active_cast.is_none()
                && me.gcd_remaining == 0
                && arena
                    .can_cast_at(ME, spell("sheltering_canopy"), point)
                    .is_ok())
            .then(|| {
                (
                    ArenaCommand::CastAt {
                        actor: ME,
                        spell: spell("sheltering_canopy"),
                        point,
                    },
                    true,
                )
            })
            .or_else(mending)
        }
        // Sharp Bark waits for a cast to stop (not the keeper's own).
        Step::Cast("sharp_bark") => opponent
            .active_cast
            .is_some()
            .then(|| own("sharp_bark"))
            .flatten(),
        // Gnaw Away waits for the opponent's Bulwark.
        Step::Cast("gnaw_away") => when(holds(opponent, "bulwark"), "gnaw_away"),
        // The cleanses wait for what they take.
        Step::Cast("draw_out_the_venom") => holds(me, "blight")
            .then(|| own("draw_out_the_venom"))
            .flatten(),
        Step::Cast("loping_stride") => holds(me, "hobble").then(|| own("loping_stride")).flatten(),
        // Heaving Roots once the opponent has walked in.
        Step::Cast("heaving_roots") => (distance(me.position, opponent.position) <= ROOTS_AT_MM)
            .then(|| own("heaving_roots"))
            .flatten(),
        // Stand Over once the opponent's bolts bring it below 30%; it
        // casts nothing meanwhile (no heal of its own in the way).
        Step::Cast("stand_over") => (me.health < me.max_health() * stand_below() / 100)
            .then(|| own("stand_over"))
            .flatten(),
        Step::Cast(key @ ("mossguard" | "pack_oath")) => own(key).or_else(mending),
        // Sink to the Roots waits for a wound to heal.
        Step::Cast("sink_to_the_roots") => (me.health < me.max_health())
            .then(|| own("sink_to_the_roots"))
            .flatten(),
        Step::Cast(key) => own(key).or_else(filler),
        Step::Finish => {
            for key in ["gnawing_brambles", "briarcut"] {
                if ready(arena, key, FOE) && (key != "gnawing_brambles" || !holds(opponent, key)) {
                    return Some((cast(key, FOE), false));
                }
            }
            None
        }
    }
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
    bolted: bool,
    bulwark: bool,
    blight: bool,
    hobble: bool,
    linked: bool,
}

/// The opponent's command this tick, if any, for the script's `current`
/// step: Rift Bolt for Sharp Bark, Bulwark for Gnaw Away, Blight and
/// Hobble for the cleanses, Rift Bolts and Pulses at the keeper until it
/// is low enough for Stand Over, one Rift Bolt into its link, and a blow
/// on an unhurt keeper for Sink to the Roots to heal.
fn opponent_acts(arena: &Arena, current: Option<Step>, foe: &mut Foe) -> Option<ArenaCommand> {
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
    let once = |done: &mut bool, key: &str, target: usize| {
        (!*done && can(key, target)).then(|| {
            *done = true;
            cast(key, target)
        })
    };
    let strike = || {
        ["rift_bolt", "pulse"]
            .into_iter()
            .find(|key| can(key, ME))
            .map(|key| cast(key, ME))
    };
    // One Rift Bolt into Stand Over's link, for the hound's share.
    if holds(me, "stand_over") && !foe.linked {
        return once(&mut foe.linked, "rift_bolt", ME);
    }
    match current {
        Some(Step::Cast("sharp_bark")) => once(&mut foe.bolted, "rift_bolt", ME),
        Some(Step::Cast("gnaw_away")) => once(&mut foe.bulwark, "bulwark", FOE),
        Some(Step::Cast("draw_out_the_venom")) => once(&mut foe.blight, "blight", ME),
        Some(Step::Cast("loping_stride")) => once(&mut foe.hobble, "hobble", ME),
        Some(Step::Cast("stand_over")) if me.health >= me.max_health() * stand_below() / 100 => {
            strike()
        }
        Some(Step::Cast("sink_to_the_roots")) if me.health == me.max_health() => strike(),
        _ => None,
    }
}

/// Runs the scenario on `layout` (the colosseum's shape: rooms north and
/// south on the centre line, open floor between).
pub fn run(layout: &Layout) -> Result<WildkeeperReport, String> {
    let mut arena = Arena::trial(layout.clone(), &SEATS).ok_or("no Wildkeeper trial")?;
    let mut report = WildkeeperReport::default();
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
        // The ally walks out to stand beside the keeper.
        if distance(ally.position, me.position) > ALLY_STOPS_MM && ally.motion.is_none() {
            let (x, z) = toward(ally.position, me.position);
            commands.push(ArenaCommand::Move { actor: ALLY, x, z });
        }
        let rooting = current == Some(Step::Cast("heaving_roots"));
        // The opponent walks in for Heaving Roots.
        if rooting
            && distance(me.position, opponent.position) > ROOTS_AT_MM
            && !opponent.auras.controls().cannot_walk()
        {
            let (x, z) = toward(opponent.position, me.position);
            commands.push(ArenaCommand::Move { actor: FOE, x, z });
        }
        // The keeper keeps to 10 m of the opponent (not while casting, nor
        // while the opponent walks in).
        if !rooting
            && me.active_cast.is_none()
            && me.motion.is_none()
            && !me.auras.controls().cannot_walk()
            && distance(me.position, opponent.position) > KEEP_MM
        {
            let (x, z) = toward(me.position, opponent.position);
            commands.push(ArenaCommand::Move { actor: ME, x, z });
        }
        if let Some(command) = opponent_acts(&arena, current, &mut foe) {
            commands.push(command);
        }
        let pressed = current.and_then(|current| press(&arena, current));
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
        observe(&mut report, &arena, &before, &events, tick);
    }
    report.hash = arena.state_hash();
    Ok(report)
}

/// What a step's own press did.
fn record(
    report: &mut WildkeeperReport,
    arena: &Arena,
    before: &[Combatant],
    step: Step,
    events: &[ArenaEvent],
) {
    let me = &arena.fighters()[ME];
    let hound = hound(arena);
    match step {
        Step::Harry | Step::Guard | Step::Heel => report.orders.push(order(arena)),
        Step::Cast("sharp_bark") => {
            report.barked = events.iter().any(|event| {
                matches!(
                    event,
                    ArenaEvent::CastInterrupted {
                        actor: FOE,
                        reason: InterruptReason::Interrupted,
                        ..
                    }
                )
            });
            report.bark_reach = (
                distance(before[hound].position, before[FOE].position),
                distance(before[ME].position, before[FOE].position),
            );
        }
        Step::Cast("gnaw_away") => {
            report.gnawed = events.iter().any(|event| {
                matches!(*event, ArenaEvent::Dispelled { target: FOE, aura, .. }
                    if aura == spell("bulwark"))
            });
        }
        Step::Cast("draw_out_the_venom") => report.drawn = !holds(me, "blight"),
        Step::Cast("loping_stride") => {
            report.loped = (
                !holds(me, "hobble"),
                me.auras.speed_percent(),
                arena.fighters()[hound].auras.speed_percent(),
            );
        }
        Step::Cast("heaving_roots") => {
            report.heaved.0 = distance(before[ME].position, before[FOE].position);
        }
        Step::Cast("stand_over") => report.stood.0 = before[ME].health,
        Step::Cast("mossguard") => report.mossguard = holds(me, "mossguard"),
        Step::OnAlly("lichen_mantle") => {
            report.mantle = arena.fighters()[ALLY].auras.absorb_total();
        }
        Step::Cast("pack_oath") => {
            report.oath.0 = me
                .areas
                .iter()
                .any(|area| area.spell == spell("pack_oath") && area.anchor == Some(hound));
        }
        Step::Cast("trade_ground") => {
            report.traded = (
                distance(me.position, before[hound].position),
                distance(arena.fighters()[hound].position, before[ME].position),
            );
        }
        Step::Cast("sink_to_the_roots") => report.sunk.0 = me.untargetable(),
        _ => {}
    }
}

/// What every tick shows: blows and heals landing after their casts, the
/// controls, Harry's bites and slows, Stand Over's leap and share, the
/// rise from the roots, the death.
fn observe(
    report: &mut WildkeeperReport,
    arena: &Arena,
    before: &[Combatant],
    events: &[ArenaEvent],
    tick: u64,
) {
    let me = &arena.fighters()[ME];
    let hound = hound(arena);
    let since = |key: &'static str| {
        report
            .steps
            .iter()
            .any(|&(_, step)| step == Step::Cast(key) || step == Step::OnAlly(key))
    };
    let mut bit = false;
    for event in events {
        match *event {
            ArenaEvent::Hit {
                actor: ME,
                target: FOE,
                damage,
                source: Source::Spell(s),
                ..
            } if s == spell("briarcut") && report.briar.0 == 0 => {
                report.briar = (damage, essence(me).saturating_sub(essence(&before[ME])));
            }
            ArenaEvent::Hit {
                actor: ME,
                target: FOE,
                damage,
                source: Source::Periodic(s),
                ..
            } if s == spell("gnawing_brambles") && report.brambles.len() < 6 => {
                report.brambles.push(damage);
            }
            ArenaEvent::Hit {
                actor,
                target: FOE,
                source: Source::AutoAttack,
                ..
            } if actor == hound => {
                report.bites += 1;
                bit = true;
            }
            ArenaEvent::Transferred {
                from: ME,
                to,
                amount,
                link: Some(s),
                ..
            } if to == hound && s == spell("stand_over") => report.stood.3 += amount,
            ArenaEvent::AuraApplied {
                target: FOE,
                spell: s,
                ..
            } if s == spell("harry_bite") => report.harried += 1,
            ArenaEvent::ControlApplied {
                actor: ME,
                target: FOE,
                spell: s,
                control,
                duration_ticks,
            } => {
                if s == spell("bowl_over") && control == Control::Stun {
                    report.stun = duration_ticks;
                } else if s == spell("drowsing_pollen") && control == Control::Incapacitate {
                    report.slept = duration_ticks;
                } else if s == spell("bristling_howl") && control == Control::Fear {
                    report.feared = duration_ticks;
                } else if s == spell("heaving_roots") && control == Control::Root {
                    report.heaved.2 = true;
                }
            }
            ArenaEvent::Healed {
                actor: ME,
                target: ME,
                amount,
                source,
                ..
            } => {
                if source == Source::Spell(spell("stand_over")) {
                    report.stood.1 = amount;
                } else if source == Source::Periodic(spell("seedbloom")) {
                    report.bloomed.push(amount);
                } else if source == Source::Spell(spell("heartwood_mend")) {
                    report.mended += amount;
                } else if source == Source::Spell(spell("sap_draught")) {
                    report.sapped = amount;
                } else if source == Source::Periodic(spell("sink_to_the_roots")) {
                    report.sunk.1 += amount;
                } else if source.spell() == Some(spell("pack_oath")) {
                    report.oath.2 += amount;
                }
            }
            // Where Heaving Roots throws the opponent.
            ArenaEvent::Displaced {
                actor: ME,
                target: FOE,
                spell: s,
                to,
                ..
            } if s == spell("heaving_roots") => report.heaved.1 = distance(me.position, to),
            ArenaEvent::Died {
                actor: FOE, source, ..
            } => report.died = Some((tick, source)),
            _ => {}
        }
    }
    if bit {
        let gained = essence(me).saturating_sub(essence(&before[ME]));
        report.bite_essence += u32::from(gained > 0);
    }
    // Stand Over's landing: the hound's gap to the keeper once the leap
    // ends.
    if since("stand_over")
        && report.stood.2 == 0
        && before[hound].motion.is_some()
        && arena.fighters()[hound].motion.is_none()
    {
        report.stood.2 = distance(arena.fighters()[hound].position, me.position);
    }
    report.oath.1 |= holds(&arena.fighters()[hound], "pack_oath");
    report.canopy |= holds(&arena.fighters()[ALLY], "sheltering_canopy");
    // The rise: the keeper comes up as the sink ends.
    if before[ME].untargetable() && !me.untargetable() && report.sunk.2 == 0 {
        report.sunk.2 = distance(me.position, arena.fighters()[hound].position);
    }
}

fn effects(key: &str) -> &'static [SpellEffect] {
    &spell(key).spell().effects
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

/// The first `Heal` amount of `key`.
fn heal(key: &str) -> u32 {
    effects(key)
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Heal { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap_or(0)
}

/// The Life Essence `key` grants by a plain effect.
fn gain(key: &str) -> u32 {
    effects(key)
        .iter()
        .map(|effect| match effect {
            SpellEffect::GainResource {
                resource: Resource::LifeEssence,
                amount,
            } => *amount,
            _ => 0,
        })
        .sum()
}

/// The duration of `key`'s first control, ticks.
fn control(key: &str) -> u32 {
    effects(key)
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::CrowdControl { duration_ticks, .. } => Some(*duration_ticks),
            _ => None,
        })
        .unwrap_or(0)
}

/// Checks the report against the data: every step pressed and each did
/// what its ability says.
pub fn check(report: &WildkeeperReport) -> Result<(), String> {
    let pressed: Vec<Step> = report.steps.iter().map(|&(_, step)| step).collect();
    // Every step through Heel; the opponent may fall before the finish's
    // own presses.
    let wanted = SCRIPT
        .iter()
        .position(|&step| step == Step::Heel)
        .unwrap_or(0)
        + 1;
    if pressed.len() < wanted || pressed[..wanted] != SCRIPT[..wanted] {
        return Err(format!("the script stopped: steps {pressed:?}"));
    }
    // Every ability of the kit (but the shared Break Free and the passive
    // bite) is in the script.
    for &id in &arena_sim::spells::class_kit(WILDKEEPER).spells {
        let key = id.key();
        let def = id.spell();
        if def.spell_type == arena_sim::spells::SpellType::Passive || key == "break_free" {
            continue;
        }
        let scripted = SCRIPT.iter().any(|&step| match step {
            Step::Cast(k) | Step::OnAlly(k) => k == key,
            Step::Attack | Step::Finish => key == "briarcut",
            Step::Harry | Step::Guard | Step::Heel => key == "send_the_hound",
            Step::Canopy => key == "sheltering_canopy",
        });
        if !scripted {
            return Err(format!("{key} is not in the script"));
        }
    }
    // The opener.
    if report.briar != (damage("briarcut"), gain("briarcut")) {
        return Err(format!("Briarcut {:?}", report.briar));
    }
    if report.brambles.len() < 3 {
        return Err(format!("Gnawing Brambles pulsed {:?}", report.brambles));
    }
    if report.orders
        != [
            Order::Attack { target: FOE },
            Order::Guard { ally: ALLY },
            Order::Free,
        ]
    {
        return Err(format!("the hound's orders {:?}", report.orders));
    }
    if report.harried == 0 || report.bites <= report.harried || report.bite_essence == 0 {
        return Err(format!(
            "{} bites, {} slowed by Harry, {} gave essence",
            report.bites, report.harried, report.bite_essence
        ));
    }
    // The trade.
    let bark = u32::from(spell("sharp_bark").spell().range) as i64;
    if !report.barked || report.bark_reach.0 > bark {
        return Err(format!(
            "Sharp Bark interrupted {} from the hound {:?}",
            report.barked, report.bark_reach
        ));
    }
    if !report.gnawed {
        return Err("Gnaw Away left the Bulwark".into());
    }
    for (key, got) in [
        ("bowl_over", report.stun),
        ("drowsing_pollen", report.slept),
        ("bristling_howl", report.feared),
    ] {
        if got == 0 || got > control(key) {
            return Err(format!("{key} held {got} ticks"));
        }
    }
    if !report.drawn || !report.loped.0 || report.loped.1 <= 100 || report.loped.2 <= 100 {
        return Err(format!(
            "Draw Out the Venom {}; Loping Stride {:?}",
            report.drawn, report.loped
        ));
    }
    if !report.heaved.2 || report.heaved.1 <= report.heaved.0 {
        return Err(format!("Heaving Roots {:?}", report.heaved));
    }
    // The saves.
    let low = arena_sim::arena::max_health(WILDKEEPER) * stand_below() / 100;
    if report.stood.0 >= low || report.stood.1 == 0 || report.stood.1 > heal("stand_over") {
        return Err(format!("Stand Over {:?} below {low}", report.stood));
    }
    if report.stood.2 == 0 || report.stood.2 > 3_000 || report.stood.3 == 0 {
        return Err(format!(
            "the hound landed {} mm from the keeper and took {}",
            report.stood.2, report.stood.3
        ));
    }
    if report.bloomed.is_empty() || report.mended == 0 || report.sapped == 0 {
        return Err(format!(
            "Seedbloom {:?}, Heartwood Mend {}, Sap Draught {}",
            report.bloomed, report.mended, report.sapped
        ));
    }
    let absorb = effects("lichen_mantle")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Shield { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap_or(0);
    if !report.mossguard || report.mantle != absorb {
        return Err(format!(
            "Mossguard {}, Lichen Mantle {}",
            report.mossguard, report.mantle
        ));
    }
    if report.oath != (true, true, report.oath.2) || report.oath.2 == 0 {
        return Err(format!("Pack Oath {:?}", report.oath));
    }
    if !report.canopy {
        return Err("Sheltering Canopy never sheltered the ally".into());
    }
    if report.traded.0 > 2_000 || report.traded.1 > 2_000 {
        return Err(format!("Trade Ground {:?}", report.traded));
    }
    if !report.sunk.0 || report.sunk.1 == 0 || report.sunk.2 == 0 || report.sunk.2 > 3_000 {
        return Err(format!("Sink to the Roots {:?}", report.sunk));
    }
    if report.died.is_none() {
        return Err("the opponent never fell".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_wildkeeper_scenario_holds_and_replays() {
        let layout = arena_map::colosseum().layout;
        let report = super::run(&layout).unwrap();
        super::check(&report).unwrap();
        assert_eq!(super::run(&layout).unwrap(), report);
    }
}
