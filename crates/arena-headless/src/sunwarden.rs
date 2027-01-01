//! The Sunwarden's headless scenario (docs/classes/sunwarden.md, as
//! redesigned in ADR 0231): a scripted Sunwarden against a fixed opponent,
//! the default test class, using all fourteen spells the way the kit means
//! them. A resting ally of the default class walks out to stand behind it,
//! and the opponent's partner waits in its room.
//!
//! **Walking in.** Long Shadow and Thrown Hammer, then the hammer engages.
//! **Getting hot.** Slagburn, Crucible Blow, Chainsweep and Anvil Blows until
//! Searbrand opens; the brand set off by an Anvil Blow. **Near the edge.**
//! Burn Clean takes the opponent's Blight; above 80 Heat, Sun Tithe for the
//! ally, which tempers the hammer; Slagskin; Unshackle out of the opponent's
//! Thornbind. **The big moment.** Molten Vigil at 80 or more, in which even
//! Anvilfall leaves 80. **Finish.** Sundown, then blows until it falls.
//! While a step waits the Sunwarden presses Anvil Blow. The opponent mends
//! itself below half health until the finish.
//!
//! It runs on the embedded data and the colosseum with no other input,
//! deterministically, and the check reads its numbers from the data.

use arena_sim::arena::{Arena, ArenaCommand, ArenaEvent, Combatant, Position, Source};
use arena_sim::classes::{Class, Resource};
use arena_sim::map::Layout;
use arena_sim::spells::{GcdType, SpellCondition, SpellEffect, SpellId, SpellTarget};

pub const SUNWARDEN: Class = Class::Sunwarden;
/// The fixed opponent: the default test class.
pub const OPPONENT: Class = Class::Test;

/// The Sunwarden (0), the opponent (1), the Sunwarden's resting ally (2)
/// and the opponent's partner (3), which stays in its room.
const SEATS: [Class; 4] = [SUNWARDEN, OPPONENT, OPPONENT, OPPONENT];
const ME: usize = 0;
const FOE: usize = 1;
const ALLY: usize = 2;

/// How long the scenario may run before it is called stuck (150 s).
const MAX_TICKS: u64 = 150 * arena_sim::TICKS_PER_SECOND;
/// The opponent walks out of its room until this far from the center line.
const OPPONENT_STOPS_Z: i32 = -10_000;
/// The ally walks out until this near the Sunwarden.
const ALLY_STOPS_MM: i64 = 8_000;
/// Heat the Sunwarden waits for before it vents or opens the Vigil: above
/// the edge, where Sun Tithe and Unshackle do more.
const HOT: u32 = 81;

/// One step of the Sunwarden's script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// `key` at its natural target: the ally for Sun Tithe, the Sunwarden
    /// for its other helping spells, else the opponent.
    Cast(&'static str),
    /// The attack input at the opponent (ADR 0125).
    Attack,
    /// Sundown and blows until the opponent falls.
    Finish,
}

/// The script, in order.
pub const SCRIPT: [Step; 16] = [
    Step::Cast("long_shadow"),
    Step::Cast("thrown_hammer"),
    Step::Attack,
    Step::Cast("slagburn"),
    Step::Cast("crucible_blow"),
    Step::Cast("chainsweep"),
    Step::Cast("searbrand"),
    Step::Cast("anvil_blow"),
    Step::Cast("burn_clean"),
    Step::Cast("sun_tithe"),
    Step::Cast("slagskin"),
    Step::Cast("unshackle"),
    Step::Cast("molten_vigil"),
    Step::Cast("anvilfall"),
    Step::Cast("sundown"),
    Step::Finish,
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SunwardenReport {
    /// The tick each script step was accepted, in order.
    pub steps: Vec<(u64, Step)>,
    /// The hammer's swings that landed.
    pub swings: u32,
    /// Heat as Searbrand was cast, and the blow that set its brand off.
    pub brand_heat: u32,
    pub branded_blow: u32,
    /// Burn Clean took the opponent's Blight.
    pub cleansed: bool,
    /// Sun Tithe's shield on the ally, and Tempering's level after it.
    pub shield: u32,
    pub tempered: u32,
    /// Unshackle broke the opponent's Thornbind.
    pub freed: bool,
    /// Heat left after Anvilfall in the Vigil, and its stun in ticks.
    pub vigil_heat: u32,
    pub stun: u32,
    /// White Heat held at some tick.
    pub white_heat: bool,
    /// Sundown's blow and the opponent's health before it.
    pub sundown: (u32, u32),
    /// The killing blow's tick and dealer, if the opponent fell.
    pub died: Option<(u64, Option<usize>)>,
    /// The final state hash, for the replay check.
    pub hash: u64,
    /// Every event, tick-tagged, for printing.
    pub log: Vec<(u64, ArenaEvent)>,
}

fn spell(key: &str) -> SpellId {
    SpellId::named(key)
}

fn heat(fighter: &Combatant) -> u32 {
    fighter.resource(Resource::Heat)
}

fn distance(a: Position, b: Position) -> i64 {
    a.distance_squared(b).isqrt()
}

fn holds(fighter: &Combatant, key: &str) -> bool {
    fighter.auras.iter().any(|aura| aura.spell == spell(key))
}

/// The unit `key` is cast at.
fn target_of(key: &str) -> usize {
    match spell(key).spell().target {
        _ if key == "sun_tithe" => ALLY,
        SpellTarget::SelfTarget | SpellTarget::Friendly => ME,
        _ => FOE,
    }
}

/// Whether the Sunwarden may press `key` at `target` now.
fn ready(arena: &Arena, key: &str, target: usize) -> bool {
    let me = &arena.fighters()[ME];
    (me.gcd_remaining == 0 || spell(key).spell().gcd == GcdType::OffGcd)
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
        .effects
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Conditional {
                condition: SpellCondition::TargetHealthBelow(percent),
                ..
            } => Some(u32::from(*percent)),
            _ => None,
        })
        .unwrap_or(0)
}

/// What a step waits for besides the cast itself.
fn due(arena: &Arena, key: &str) -> bool {
    let me = &arena.fighters()[ME];
    match key {
        "burn_clean" => holds(me, "blight"),
        "unshackle" => holds(me, "thornbind") && heat(me) >= HOT,
        "sun_tithe" | "molten_vigil" => heat(me) >= HOT,
        "anvil_blow" => holds(&arena.fighters()[FOE], "searbrand"),
        "sundown" => {
            let foe = &arena.fighters()[FOE];
            foe.health < foe.max_health() * sundown_below() / 100
        }
        _ => true,
    }
}

/// The Sunwarden's command this tick for `step`, if it presses one, and
/// whether it is the step itself (else a filler).
fn press(arena: &Arena, step: Step) -> Option<(ArenaCommand, bool)> {
    let me = &arena.fighters()[ME];
    let cast = |key: &str| ArenaCommand::Cast {
        actor: ME,
        spell: spell(key),
        target: Some(target_of(key)),
    };
    let can = |key: &str| ready(arena, key, target_of(key));
    // Blows while a step waits, but none that reaches 100 Heat.
    let filler = || {
        ["chainsweep", "anvil_blow"]
            .into_iter()
            .find(|key| heat(me) <= 88 && can(key))
            .map(|key| (cast(key), false))
    };
    match step {
        Step::Attack => arena.can_attack(ME, FOE).is_ok().then_some((
            ArenaCommand::Attack {
                actor: ME,
                target: FOE,
            },
            true,
        )),
        // Walking in nothing else is pressed.
        Step::Cast(key @ ("long_shadow" | "thrown_hammer")) => can(key).then(|| (cast(key), true)),
        Step::Cast(key) if due(arena, key) && can(key) => Some((cast(key), true)),
        Step::Finish if can("sundown") => Some((cast("sundown"), false)),
        // The brand is kept for its Anvil Blow.
        Step::Cast("anvil_blow") => None,
        Step::Cast(_) | Step::Finish => filler(),
    }
}

/// Axes from `from` toward `to`, for a move command.
fn toward(from: Position, to: Position) -> (i16, i16) {
    let gap = distance(from, to).max(1);
    let axis = |by: i32| (i64::from(by) * 1_000 / gap) as i16;
    (axis(to.x - from.x), axis(to.z - from.z))
}

/// The opponent's command this tick, if any, for the script's `current`
/// step: Blight for Burn Clean, Thornbind for Unshackle, Mend when hurt.
fn opponent_acts(arena: &Arena, current: Option<Step>) -> Option<ArenaCommand> {
    let me = &arena.fighters()[ME];
    let opponent = &arena.fighters()[FOE];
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
    if opponent.active_cast.is_some() || opponent.gcd_remaining > 0 {
        return None;
    }
    let asked = match current {
        Some(Step::Cast("burn_clean")) if !holds(me, "blight") => cast("blight", ME),
        Some(Step::Cast("unshackle")) if heat(me) >= HOT && !holds(me, "thornbind") => {
            cast("thornbind", ME)
        }
        _ => None,
    };
    let finishing = matches!(current, Some(Step::Cast("sundown") | Step::Finish));
    asked.or_else(|| {
        (!finishing && opponent.health < opponent.max_health() / 2)
            .then(|| cast("mend", FOE))
            .flatten()
    })
}

/// Runs the scenario on `layout` (the colosseum's shape: rooms north and
/// south on the center line, open floor between).
pub fn run(layout: &Layout) -> Result<SunwardenReport, String> {
    let mut arena = Arena::trial(layout.clone(), &SEATS).ok_or("no Sunwarden trial")?;
    let mut report = SunwardenReport::default();
    let mut step = 0;
    let reach = melee_reach();
    while arena.tick() < MAX_TICKS && report.died.is_none() {
        let tick = arena.tick();
        let mut commands = Vec::new();
        let current = SCRIPT.get(step).copied();
        let (me, opponent, ally) = (
            &arena.fighters()[ME],
            &arena.fighters()[FOE],
            &arena.fighters()[ALLY],
        );
        if step == 0 && opponent.position.z < OPPONENT_STOPS_Z {
            commands.push(ArenaCommand::Move {
                actor: FOE,
                x: 0,
                z: 1_000,
            });
        }
        if distance(ally.position, me.position) > ALLY_STOPS_MM {
            let (x, z) = toward(ally.position, me.position);
            commands.push(ArenaCommand::Move { actor: ALLY, x, z });
        }
        // It faces the opponent, as its melee blows need (ADR 0167), and
        // closes on it when out of reach.
        commands.push(ArenaCommand::Face {
            actor: ME,
            facing: crate::policy::heading(me.position, opponent.position),
        });
        if distance(me.position, opponent.position) > reach * 4 / 5 {
            let (x, z) = toward(me.position, opponent.position);
            commands.push(ArenaCommand::Move { actor: ME, x, z });
        }
        commands.extend(opponent_acts(&arena, current));
        let pressed = current.and_then(|current| press(&arena, current));
        let before = arena.fighters().to_vec();
        commands.extend(pressed.map(|(command, _)| command));
        let events = arena.step(&commands);
        report.log.extend(events.iter().map(|event| (tick, *event)));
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
        observe(&mut report, &arena, &events, tick);
    }
    report.hash = arena.state_hash();
    Ok(report)
}

/// What the Sunwarden's `key` dealt the opponent in `events`.
fn struck(events: &[ArenaEvent], key: &str) -> u32 {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit {
                actor: ME,
                target: FOE,
                damage,
                source: Source::Spell(of),
                ..
            } if of == spell(key) => Some(damage),
            _ => None,
        })
        .sum()
}

/// Notes what the accepted `step` did.
fn record(
    report: &mut SunwardenReport,
    arena: &Arena,
    before: &[Combatant],
    step: Step,
    events: &[ArenaEvent],
) {
    let me = &arena.fighters()[ME];
    match step {
        Step::Cast("searbrand") => report.brand_heat = heat(&before[ME]),
        Step::Cast("anvil_blow") => report.branded_blow = struck(events, "anvil_blow"),
        Step::Cast("burn_clean") => report.cleansed = !holds(me, "blight"),
        Step::Cast("sun_tithe") => {
            report.shield = arena.fighters()[ALLY]
                .auras
                .iter()
                .filter(|aura| aura.spell == spell("sun_tithe"))
                .map(|aura| aura.amount)
                .sum();
            report.tempered = me
                .auras
                .iter()
                .find(|aura| aura.spell == spell("tempering"))
                .map_or(0, |aura| aura.amount);
        }
        Step::Cast("unshackle") => {
            report.freed = before[ME].auras.snared() && !me.auras.snared();
        }
        Step::Cast("anvilfall") => {
            report.vigil_heat = heat(me);
            report.stun = events
                .iter()
                .find_map(|event| match *event {
                    ArenaEvent::ControlApplied {
                        target: FOE,
                        duration_ticks,
                        ..
                    } => Some(duration_ticks),
                    _ => None,
                })
                .unwrap_or(0);
        }
        Step::Cast("sundown") => {
            report.sundown = (struck(events, "sundown"), before[FOE].health);
        }
        _ => {}
    }
}

/// Notes what any tick shows.
fn observe(report: &mut SunwardenReport, arena: &Arena, events: &[ArenaEvent], tick: u64) {
    report.white_heat |= holds(&arena.fighters()[ME], "white_heat");
    for event in events {
        match *event {
            ArenaEvent::Hit {
                actor: ME,
                source: Source::AutoAttack,
                ..
            } => report.swings += 1,
            ArenaEvent::Died {
                actor: FOE, killer, ..
            } => report.died = Some((tick, killer)),
            _ => {}
        }
    }
}

/// `key`'s conditional amount when its condition holds (a branded blow, a
/// shield from above 80 Heat).
fn stronger(key: &str) -> u32 {
    spell(key)
        .spell()
        .effects
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Conditional { effects, .. } => {
                effects.iter().find_map(|effect| match effect {
                    SpellEffect::Damage { amount, .. } | SpellEffect::Shield { amount, .. } => {
                        Some(*amount)
                    }
                    _ => None,
                })
            }
            _ => None,
        })
        .unwrap_or(0)
}

/// The scenario's expectations, every number read from the data.
pub fn check(report: &SunwardenReport) -> Result<(), String> {
    let pressed: Vec<Step> = report.steps.iter().map(|&(_, step)| step).collect();
    let wanted = SCRIPT.len() - 1;
    if pressed != SCRIPT[..wanted] {
        return Err(format!("the script stopped: steps {pressed:?}"));
    }
    if report.swings == 0 {
        return Err("the hammer never swung".into());
    }
    if report.branded_blow < stronger("anvil_blow") {
        return Err(format!(
            "the brand set off for {} at {} Heat",
            report.branded_blow, report.brand_heat
        ));
    }
    if !report.cleansed || !report.freed {
        return Err(format!(
            "Burn Clean {}, Unshackle {}",
            report.cleansed, report.freed
        ));
    }
    if report.shield != stronger("sun_tithe") || report.tempered == 0 {
        return Err(format!(
            "Sun Tithe {}, tempered {}",
            report.shield, report.tempered
        ));
    }
    let held = spell("molten_vigil")
        .spell()
        .effects
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::ResourceRates { rates, .. } => Some(rates.min_held),
            _ => None,
        })
        .unwrap_or(0);
    let stun = spell("anvilfall")
        .spell()
        .effects
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::CrowdControl { duration_ticks, .. } => Some(*duration_ticks),
            _ => None,
        })
        .unwrap_or(0);
    if report.vigil_heat != held || report.stun != stun {
        return Err(format!(
            "Anvilfall in the Vigil left {} Heat and stunned for {} ticks",
            report.vigil_heat, report.stun
        ));
    }
    let threshold = arena_sim::spells::class_kit(OPPONENT).max_health * sundown_below() / 100;
    let (blow, health) = report.sundown;
    if blow == 0 || health >= threshold {
        return Err(format!("Sundown {:?}", report.sundown));
    }
    match report.died {
        Some((_, Some(ME))) => Ok(()),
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
