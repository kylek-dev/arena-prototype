//! A scripted rules scenario for slice 1.4 (ADR 0103): in a 2v2 of the
//! melee test fixture (`test_melee`, which carries the shield test spells)
//! unit 0 is shielded twice, struck through both shields, stripped of what
//! is left, its healing cut, and healed.
//!
//! It runs on the embedded data and the colosseum with no other input. The
//! check reads every amount from the data, so retuning keeps it true:
//! the blow drains the oldest shield first and reaches health only past
//! both, each absorb named; the drained clot ward pays its caster its
//! refund (depletion), the strip removes the ward with a `Dispelled` and
//! fires no refund, its blow reaches health whole; the healing reduction
//! cuts the heal by its percent.

use arena_sim::arena::{Arena, ArenaCommand, ArenaEvent, AuraRemoval, Position, Source};
use arena_sim::auras::modified_amount;
use arena_sim::classes::{Class, Resource};
use arena_sim::map::Layout;
use arena_sim::spells::{SpellEffect, SpellId};

/// Everyone plays the fixture.
pub const CLASS: Class = Class::TestMelee;

/// Everyone a few metres apart, inside every fixture spell's range.
const PLACES: [(i32, i32); 4] = [(0, 0), (0, 3_000), (2_000, -1_000), (-2_000, 3_000)];

/// The script: (actor, spell, target), each cast when its caster is free.
const SCRIPT: [(usize, &str, usize); 6] = [
    (2, "test_clot_ward", 0),
    (0, "test_ward", 0),
    (1, "test_strike", 0),
    (3, "test_guardbreak", 0),
    (1, "test_sear", 0),
    (2, "test_succor", 0),
];

/// How long the scenario may run before it is called stuck (30 s).
const MAX_TICKS: u64 = 30 * arena_sim::TICKS_PER_SECOND;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShieldReport {
    /// The tick each scripted cast was issued.
    pub casts: Vec<u64>,
    /// (target, amount, shield, shield caster) of each absorb.
    pub absorbed: Vec<(usize, u32, SpellId, usize)>,
    /// (actor, target, spell, health damage) of each spell hit on unit 0.
    pub hits: Vec<(usize, SpellId, u32)>,
    /// (stripper, aura, aura caster) of each shield removed.
    pub dispelled: Vec<(usize, SpellId, usize)>,
    /// (spell, reason) of each shield that went away.
    pub ended: Vec<(SpellId, AuraRemoval)>,
    /// Unit 2's Energy before and after the blow.
    pub refund: (u32, u32),
    /// Unit 3's Energy before and after the strip (no refund).
    pub stripped_refund: (u32, u32),
    /// (target, amount) of each heal.
    pub heals: Vec<(usize, u32)>,
    /// Every event, tick-tagged, for printing.
    pub log: Vec<(u64, ArenaEvent)>,
}

/// Runs the scenario on `layout` (the middle of the floor must be open).
pub fn run(layout: &Layout) -> Result<ShieldReport, String> {
    let arena = Arena::seated(layout.clone(), &[CLASS; 4]).ok_or("no 2v2 of the fixture")?;
    let mut fighters = arena.fighters().to_vec();
    for (actor, fighter) in fighters.iter_mut().enumerate() {
        let (x, z) = PLACES[actor];
        fighter.position = Position { x, z };
    }
    let mut arena =
        Arena::restore(layout.clone(), 0, fighters, None).ok_or("the placed fighters are valid")?;
    // Swings would build Energy and muddy the refund.
    arena.set_auto_attacks(false);
    let mut report = ShieldReport {
        casts: Vec::new(),
        absorbed: Vec::new(),
        hits: Vec::new(),
        dispelled: Vec::new(),
        ended: Vec::new(),
        refund: (0, 0),
        stripped_refund: (0, 0),
        heals: Vec::new(),
        log: Vec::new(),
    };
    let energy = |arena: &Arena, unit: usize| arena.fighters()[unit].resource(Resource::Energy);
    while arena.tick() < MAX_TICKS {
        let tick = arena.tick();
        let Some(&(actor, spell, target)) = SCRIPT.get(report.casts.len()) else {
            return Ok(report);
        };
        let caster = &arena.fighters()[actor];
        let free = caster.gcd_remaining == 0 && caster.active_cast.is_none();
        let spell = SpellId::named(spell);
        let commands = if free {
            report.casts.push(tick);
            vec![ArenaCommand::Cast {
                actor,
                spell,
                target: Some(target),
            }]
        } else {
            Vec::new()
        };
        let before = (energy(&arena, 2), energy(&arena, 3));
        let events = arena.step(&commands);
        if free && spell == SpellId::named("test_strike") {
            report.refund = (before.0, energy(&arena, 2));
        }
        if free && spell == SpellId::named("test_guardbreak") {
            report.stripped_refund = (before.1, energy(&arena, 3));
        }
        for event in events {
            match event {
                ArenaEvent::Absorbed {
                    target,
                    amount,
                    shield,
                    shield_caster,
                    ..
                } => report
                    .absorbed
                    .push((target, amount, shield, shield_caster)),
                ArenaEvent::Hit {
                    actor,
                    target: 0,
                    damage,
                    source: Source::Spell(spell),
                    ..
                } => report.hits.push((actor, spell, damage)),
                ArenaEvent::Dispelled {
                    actor,
                    aura,
                    aura_caster,
                    ..
                } => report.dispelled.push((actor, aura, aura_caster)),
                ArenaEvent::AuraRemoved {
                    target: 0,
                    spell,
                    reason,
                    ..
                } if spell
                    .spell()
                    .effects
                    .iter()
                    .any(|effect| matches!(effect, SpellEffect::Shield { .. })) =>
                {
                    report.ended.push((spell, reason));
                }
                ArenaEvent::Healed { target, amount, .. } => report.heals.push((target, amount)),
                ArenaEvent::Rejected { actor, reason } => {
                    return Err(format!(
                        "{actor}'s cast at tick {tick} was refused: {reason:?}"
                    ));
                }
                _ => {}
            }
            report.log.push((tick, event));
        }
    }
    Err(format!("the scenario ran past {MAX_TICKS} ticks"))
}

fn shield_amount(spell: SpellId) -> Result<u32, String> {
    spell
        .spell()
        .effects
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Shield { amount, .. } => Some(*amount),
            _ => None,
        })
        .ok_or_else(|| format!("{} holds no shield", spell.key()))
}

fn damage(spell: SpellId) -> Result<u32, String> {
    spell
        .spell()
        .effects
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Damage { amount, .. } => Some(*amount),
            _ => None,
        })
        .ok_or_else(|| format!("{} deals no damage", spell.key()))
}

/// Checks a report against the data, as the module says.
pub fn check(report: &ShieldReport) -> Result<(), String> {
    let clot = SpellId::named("test_clot_ward");
    let ward = SpellId::named("test_ward");
    let strike = SpellId::named("test_strike");
    let breaker = SpellId::named("test_guardbreak");
    let (clot_amount, ward_amount) = (shield_amount(clot)?, shield_amount(ward)?);
    let blow = damage(strike)?;
    if blow <= clot_amount || blow >= clot_amount + ward_amount {
        return Err("the fixture's blow must drain the clot ward and not the ward".into());
    }
    // Oldest first: the clot ward (landed first), then the ward.
    let expected = [(0, clot_amount, clot, 2), (0, blow - clot_amount, ward, 0)];
    if report.absorbed != expected {
        return Err(format!(
            "absorbed {:?}, expected {expected:?}",
            report.absorbed
        ));
    }
    // Shields took the blow whole; the strip's blow reached health whole.
    let expected = [(1, strike, 0), (3, breaker, damage(breaker)?)];
    if report.hits != expected {
        return Err(format!("hits {:?}, expected {expected:?}", report.hits));
    }
    let expected = [(clot, AuraRemoval::Broken), (ward, AuraRemoval::Dispelled)];
    if report.ended != expected {
        return Err(format!(
            "shields ended {:?}, expected {expected:?}",
            report.ended
        ));
    }
    if report.dispelled != [(3, ward, 0)] {
        return Err(format!("dispelled {:?}", report.dispelled));
    }
    // Depletion paid the clot ward's caster its refund; the strip paid
    // nothing (the ward has no triggers, and expiry or removal is no
    // depletion).
    let refund = match clot.spell().effects.first() {
        Some(SpellEffect::Shield {
            on_depleted: Some(trigger),
            ..
        }) => trigger
            .effects
            .iter()
            .find_map(|effect| match effect {
                SpellEffect::GainResource { amount, .. } => Some(*amount),
                _ => None,
            })
            .ok_or("the clot ward refunds nothing")?,
        _ => return Err("the clot ward has no depletion trigger".into()),
    };
    if report.refund != (0, refund) || report.stripped_refund.0 != report.stripped_refund.1 {
        return Err(format!(
            "refunds {:?} and {:?}, expected (0, {refund})",
            report.refund, report.stripped_refund
        ));
    }
    // The heal, cut by the sear's percent.
    let cut = match SpellId::named("test_sear").spell().effects.first() {
        Some(SpellEffect::HealingTaken { percentage, .. }) => i32::from(*percentage),
        other => return Err(format!("the sear leads with {other:?}")),
    };
    let succor = SpellId::named("test_succor")
        .spell()
        .effects
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Heal { amount, .. } => Some(*amount),
            _ => None,
        })
        .ok_or("the succor heals nothing")?;
    let expected = [(0, modified_amount(succor, 0, cut))];
    if cut >= 0 || report.heals != expected {
        return Err(format!("heals {:?}, expected {expected:?}", report.heals));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shield_scenario_drains_strips_and_cuts_as_the_data_says() {
        let layout = arena_map::colosseum().layout;
        let report = run(&layout).unwrap();
        check(&report).unwrap();
        assert_eq!(report.casts.len(), SCRIPT.len());
        // Deterministic: a second run is the same.
        assert_eq!(run(&layout).unwrap(), report);
        // The check refuses newest-first draining and a refund on removal.
        let mut broken = report.clone();
        broken.absorbed.reverse();
        assert!(check(&broken).is_err());
        let mut broken = report;
        broken.stripped_refund.1 += 1;
        assert!(check(&broken).is_err());
    }
}
