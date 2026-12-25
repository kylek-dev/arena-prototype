//! Behaviour tests for the Wildkeeper's kit (Phase 3 step b,
//! docs/classes/wildkeeper.md): one test per ability proving its main
//! effect, the passives (The Rootbound Hound raised at the seat, at half
//! the reference pool, its reductions, healing grown while it is down and
//! Harry's slowing bite at most once every 6 s; Through the Hound's relays
//! on the four single-target heals), Life Essence (its start, Seedbloom's
//! gain only on pulses that restore health, a bite's gain, Briarcut's), and
//! the user's decisions taken while they slept (2026-12-14, proposed):
//! Stand Over on the keeper, Pack Oath's 30% on the hound (the zone rule
//! `on_anchor`) adding to its own, Guard's 15% share, Sink to the Roots
//! rising beside the hound.
//!
//! As the other kits' tests do, the Wildkeeper is seated in a match of
//! the melee fixture, whose kit has the blows, casts, shields, slows and
//! controls the tests need from an opponent; where the hound must bite
//! (auto attacks on), the opponents are the default test class, with no
//! weapon of their own. They run on the shipped data and read every number
//! from it, so retuning the class keeps them true; only the kit's design
//! (what each ability does) is fixed here.

use super::*;
use crate::data::CombatData;
use crate::map::fixture;
use crate::spells::SummonId;
use crate::summons::Order;

const KEEPER: Class = Class::Wildkeeper;
/// Where the keeper stands on the fixture's long open line (x = 45 m),
/// with 55 m of open floor along it.
const LINE_X: i32 = 45_000;
const START_Z: i32 = -30_000;

fn spell(key: &str) -> SpellId {
    SpellId::named(key)
}

fn hound_kind() -> SummonId {
    class_kit(KEEPER)
        .companion
        .expect("the keeper has its hound")
}

/// A `team_size` match of the melee fixture with the Wildkeeper in seat 0,
/// the others of `others`, auto attacks off, everyone on the open line 1.2 m
/// apart; with the keeper's hound, which the seat raised.
fn seat(team_size: usize, others: Class) -> (Arena, usize) {
    let mut classes = vec![others; team_size * 2];
    classes[0] = KEEPER;
    let mut arena = Arena::seated(fixture(), &classes).unwrap();
    arena.set_auto_attacks(false);
    let hound = hound_of(&arena).expect("the seat raised the hound");
    for actor in 0..arena.fighters.len() {
        let z = if actor == hound {
            0
        } else {
            actor as i32 * 1_200
        };
        place(&mut arena, actor, LINE_X, START_Z + z);
    }
    place(&mut arena, hound, LINE_X + 2_000, START_Z);
    (arena, hound)
}

fn duel(team_size: usize) -> (Arena, usize) {
    seat(team_size, Class::TestMelee)
}

fn hound_of(arena: &Arena) -> Option<usize> {
    (0..arena.fighters.len()).find(|&index| {
        arena.fighters[index]
            .unit
            .is_some_and(|unit| unit.owner == 0 && unit.kind == hound_kind())
    })
}

fn place(arena: &mut Arena, actor: usize, x: i32, z: i32) {
    arena.fighters[actor].position = Position { x, z };
    arena.position_history.clear();
    arena.position_history.push(&arena.fighters);
}

fn gap(arena: &Arena, a: usize, b: usize) -> u64 {
    arena.fighters[a]
        .position
        .distance_squared(arena.fighters[b].position)
        .unsigned_abs()
        .isqrt()
}

fn essence(arena: &Arena) -> u32 {
    arena.fighters[0].resource(Resource::LifeEssence)
}

fn set_essence(arena: &mut Arena, value: u32) {
    arena.fighters[0].set_resource(Resource::LifeEssence, value);
}

fn cost(key: &str) -> u32 {
    spell(key)
        .spell()
        .resource_costs
        .iter()
        .filter(|cost| cost.resource == Resource::LifeEssence)
        .map(|cost| cost.amount)
        .sum()
}

/// Clears `actor`'s GCD and `key`'s cooldown and casts it at `target`
/// this tick; this tick's events, refusing any rejection.
fn cast(arena: &mut Arena, actor: usize, key: &str, target: usize) -> Vec<ArenaEvent> {
    let events = try_cast(arena, actor, key, target);
    assert_eq!(rejected(&events), None, "{key}: {events:?}");
    events
}

/// As [`cast`], refusals allowed. The keeper is given what `key` costs
/// first (only its cost).
fn try_cast(arena: &mut Arena, actor: usize, key: &str, target: usize) -> Vec<ArenaEvent> {
    let fighter = &mut arena.fighters[actor];
    fighter.gcd_remaining = 0;
    fighter.cooldowns[spell(key).index()] = 0;
    if fighter.class == KEEPER && fighter.resource(Resource::LifeEssence) < cost(key) {
        fighter.set_resource(Resource::LifeEssence, cost(key));
    }
    arena.step(&[ArenaCommand::Cast {
        actor,
        spell: spell(key),
        target: Some(target),
    }])
}

/// As [`cast`] for a timed cast, run until it completes.
fn cast_through(arena: &mut Arena, actor: usize, key: &str, target: usize) -> Vec<ArenaEvent> {
    let mut events = cast(arena, actor, key, target);
    events.extend(idle(arena, spell(key).spell().cast_ticks + 1));
    events
}

fn rejected(events: &[ArenaEvent]) -> Option<Rejection> {
    events.iter().find_map(|event| match *event {
        ArenaEvent::Rejected { reason, .. } => Some(reason),
        _ => None,
    })
}

fn idle(arena: &mut Arena, ticks: u32) -> Vec<ArenaEvent> {
    (0..ticks).flat_map(|_| arena.step(&[])).collect()
}

/// The health `target` was healed in `events`.
fn heals(events: &[ArenaEvent], target: usize) -> u32 {
    events
        .iter()
        .map(|event| match *event {
            ArenaEvent::Healed {
                target: t, amount, ..
            } if t == target => amount,
            _ => 0,
        })
        .sum()
}

/// The damage `target` took in `events`.
fn damage_to(events: &[ArenaEvent], target: usize) -> u32 {
    events
        .iter()
        .map(|event| match *event {
            ArenaEvent::Hit {
                target: t, damage, ..
            } if t == target => damage,
            _ => 0,
        })
        .sum()
}

/// `(target, control, duration)` of each control `key` put on.
fn controls(events: &[ArenaEvent], key: &str) -> Vec<(usize, Control, u32)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::ControlApplied {
                target,
                spell: s,
                control,
                duration_ticks,
                ..
            } if s == spell(key) => Some((target, control, duration_ticks)),
            _ => None,
        })
        .collect()
}

fn effects(key: &str) -> Vec<SpellEffect> {
    spell(key).spell().effects.clone()
}

/// The amount of `key`'s first plain heal.
fn heal_of(key: &str) -> u32 {
    effects(key)
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Heal { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{key} heals"))
}

fn damage_of(key: &str) -> u32 {
    effects(key)
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Damage { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{key} deals damage"))
}

fn control_ticks(key: &str) -> u32 {
    effects(key)
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::CrowdControl { duration_ticks, .. } => Some(*duration_ticks),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{key} controls"))
}

/// The percentage of `key`'s first `DamageTaken`, among its effects and
/// its zone's.
fn damage_taken_of(key: &str) -> i32 {
    let def = spell(key).spell();
    let zone: Vec<SpellEffect> = def
        .area
        .as_ref()
        .and_then(|area| area.zone.as_ref())
        .map(|zone| {
            zone.rules
                .iter()
                .flat_map(|rule| rule.effects.clone())
                .collect()
        })
        .unwrap_or_default();
    def.effects
        .iter()
        .chain(&zone)
        .find_map(|effect| match effect {
            SpellEffect::DamageTaken { percentage, .. } => Some(i32::from(*percentage)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{key} changes damage taken"))
}

/// Whether `actor` bears an aura of `key`.
fn bears(arena: &Arena, actor: usize, key: &str) -> bool {
    arena.fighters[actor]
        .auras
        .iter()
        .any(|aura| aura.spell == spell(key))
}

/// Hits `target` with the fixture's Test Strike (one target, no area) from `from` and returns the
/// damage it took.
fn burst(arena: &mut Arena, from: usize, target: usize) -> u32 {
    damage_to(&cast(arena, from, "test_strike", target), target)
}

/// `value` changed by `percent`.
fn scaled(value: u32, percent: i32) -> u32 {
    (i64::from(value) * i64::from(100 + percent) / 100) as u32
}

// ---- The Rootbound Hound, Life Essence --------------------------------------

#[test]
fn the_seat_raises_the_hound_at_its_share_of_the_pool_with_its_reductions() {
    let (mut arena, hound) = duel(1);
    let kind = hound_kind().unit();
    let unit = CombatData::embedded()
        .class_of(KEEPER)
        .unwrap()
        .units
        .iter()
        .find(|unit| unit.id == kind.id)
        .unwrap();
    let reference = CombatData::embedded().rules().summons.reference_health;
    assert_eq!(kind.max_health, reference * unit.health_percent / 100);
    assert_eq!(arena.fighters[hound].health, kind.max_health);
    assert_eq!(arena.fighters[hound].max_health(), kind.max_health);
    // It takes its own reduction from single-target blows.
    let full = damage_of("test_strike");
    assert_eq!(
        burst(&mut arena, 1, hound),
        scaled(full, kind.damage_taken_percent)
    );
    // And its own from areas.
    let area = kind.companion.unwrap().area_taken_percent;
    assert!(area < kind.damage_taken_percent);
    // A Wildkeeper starts with its Life Essence.
    let start = CombatData::embedded()
        .class_of(KEEPER)
        .unwrap()
        .resources
        .iter()
        .find(|resource| resource.id == "LifeEssence")
        .unwrap()
        .start;
    assert_eq!(essence(&arena), start);
}

#[test]
fn heals_grow_while_the_hound_is_down() {
    let heal_with = |kill: bool| {
        let (mut arena, hound) = duel(1);
        if kill {
            arena.fighters[hound].health = 1;
            cast(&mut arena, 1, "test_strike", hound);
            assert_eq!(arena.fighters[hound].health, 0);
            assert!(companion_down(&arena.fighters, 0));
        }
        arena.fighters[0].health = 10_000;
        heals(&cast(&mut arena, 0, "sap_draught", 0), 0)
    };
    let percent = class_kit(KEEPER).passives.healing_bonus_percent(1, 1, true);
    assert!(percent > 0);
    assert_eq!(heal_with(false), heal_of("sap_draught"));
    assert_eq!(heal_with(true), scaled(heal_of("sap_draught"), percent));
}

// ---- Healing & Throughput ---------------------------------------------------

#[test]
fn seedbloom_heals_over_time_and_gives_essence_only_on_pulses_that_restore_health() {
    let (mut arena, _) = duel(2);
    let (per_tick, ticks, interval) = effects("seedbloom")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::HealOverTime {
                total_heal,
                duration_ticks,
                tick_interval_ticks,
            } => Some((
                total_heal / (duration_ticks / tick_interval_ticks),
                *duration_ticks,
                *tick_interval_ticks,
            )),
            _ => None,
        })
        .unwrap();
    // A full ally: the pulses heal nothing and give nothing.
    set_essence(&mut arena, 0);
    cast(&mut arena, 0, "seedbloom", 2);
    // Out of combat, its faster rate.
    let rate = class_kit(KEEPER).resources[0].regen_out_of_combat.unwrap();
    let regen = |ticks: u32| (ticks / rate.every_ticks as u32 + 1) * rate.amount;
    idle(&mut arena, ticks + 1);
    assert!(essence(&arena) <= regen(ticks + 2), "{}", essence(&arena));
    // A hurt ally: each pulse heals and gives its essence.
    arena.fighters[2].health = 10_000;
    set_essence(&mut arena, 0);
    cast(&mut arena, 0, "seedbloom", 2);
    let events = idle(&mut arena, interval * 3 + 1);
    assert_eq!(heals(&events, 2), per_tick * 3);
    let gain = CombatData::embedded()
        .class_of(KEEPER)
        .unwrap()
        .resources
        .iter()
        .find(|resource| resource.id == "LifeEssence")
        .unwrap()
        .gains[0]
        .amount;
    assert!(
        essence(&arena) >= 3 * gain,
        "{} essence after three healing pulses",
        essence(&arena)
    );
}

#[test]
fn heartwood_mend_heals_and_more_on_the_keepers_seedbloom() {
    let (mut arena, _) = duel(2);
    let extra = effects("heartwood_mend")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Conditional { effects, .. } => effects.iter().find_map(|e| match e {
                SpellEffect::Heal { amount, .. } => Some(*amount),
                _ => None,
            }),
            _ => None,
        })
        .unwrap();
    arena.fighters[2].health = 5_000;
    let events = cast_through(&mut arena, 0, "heartwood_mend", 2);
    let plain: u32 = events
        .iter()
        .map(|event| match *event {
            ArenaEvent::Healed {
                target: 2,
                amount,
                source: Source::Spell(s),
                ..
            } if s == spell("heartwood_mend") => amount,
            _ => 0,
        })
        .sum();
    assert_eq!(plain, heal_of("heartwood_mend"));
    // On its own Seedbloom it heals the extra too.
    arena.fighters[2].health = 5_000;
    cast(&mut arena, 0, "seedbloom", 2);
    let events = cast_through(&mut arena, 0, "heartwood_mend", 2);
    let bloomed: u32 = events
        .iter()
        .map(|event| match *event {
            ArenaEvent::Healed {
                target: 2,
                amount,
                source: Source::Spell(s),
                ..
            } if s == spell("heartwood_mend") => amount,
            _ => 0,
        })
        .sum();
    assert_eq!(bloomed, heal_of("heartwood_mend") + extra);
}

#[test]
fn heals_relay_through_the_hound_past_the_keepers_reach() {
    let (mut arena, hound) = duel(2);
    // The ally 40 m off, the hound guarding it (so it stays) beside it.
    cast(&mut arena, 0, "send_the_hound", 2);
    place(&mut arena, 2, LINE_X, START_Z + 45_000);
    place(&mut arena, hound, LINE_X, START_Z + 40_000);
    arena.fighters[2].health = 10_000;
    for key in ["seedbloom", "lichen_mantle", "draw_out_the_venom"] {
        cast(&mut arena, 0, key, 2);
    }
    assert!(bears(&arena, 2, "seedbloom"));
    assert!(bears(&arena, 2, "lichen_mantle"));
    arena.fighters[2].health = 1_000;
    let events = cast_through(&mut arena, 0, "heartwood_mend", 2);
    assert!(heals(&events, 2) >= heal_of("heartwood_mend"), "{events:?}");
    // Out of the hound's reach too: refused.
    place(&mut arena, hound, LINE_X, START_Z + 20_000);
    let events = try_cast(&mut arena, 0, "seedbloom", 2);
    assert_eq!(rejected(&events), Some(Rejection::OutOfRange));
}

#[test]
fn pack_oath_heals_around_the_hound_and_shields_it_while_the_ring_is_on_it() {
    let (mut arena, hound) = duel(2);
    for actor in [0, 2, hound] {
        arena.fighters[actor].health -= 5_000;
    }
    place(&mut arena, 2, LINE_X + 2_000, START_Z + 2_000);
    cast(&mut arena, 0, "pack_oath", 0);
    let area = arena.fighters[0].areas[0];
    assert_eq!(area.anchor, Some(hound));
    let events = idle(&mut arena, 31);
    assert!(
        heals(&events, 0) > 0,
        "the keeper within the ring is healed"
    );
    assert!(heals(&events, 2) > 0);
    assert_eq!(heals(&events, hound), 0, "the ring never heals its anchor");
    // The hound takes the ring's reduction on top of its own.
    assert!(bears(&arena, hound, "pack_oath"));
    let own = hound_kind().unit().damage_taken_percent;
    let ring = damage_taken_of("pack_oath");
    let taken = burst(&mut arena, 1, hound);
    let full = damage_of("test_strike");
    assert_eq!(taken, scaled(full, own + ring), "the two add");
    // Nobody else bears it: only the anchor.
    assert!(!bears(&arena, 0, "pack_oath"));
    assert!(!bears(&arena, 2, "pack_oath"));
    // The ring ends: so does the hound's reduction.
    let zone = spell("pack_oath").spell().area.as_ref().unwrap();
    idle(&mut arena, zone.zone.as_ref().unwrap().duration_ticks + 30);
    assert!(!bears(&arena, hound, "pack_oath"));
}

#[test]
fn lichen_mantle_absorbs_and_gives_essence_when_drained() {
    let (mut arena, _) = duel(1);
    let absorb = effects("lichen_mantle")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Shield { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap();
    cast(&mut arena, 0, "lichen_mantle", 0);
    assert_eq!(arena.fighters[0].auras.absorb_total(), absorb);
    set_essence(&mut arena, 0);
    let before = arena.fighters[0].health;
    let mut taken = 0;
    while arena.fighters[0].auras.absorb_total() > 0 {
        cast(&mut arena, 1, "test_strike", 0);
        taken += 1;
        assert!(taken < 20);
    }
    assert!(before - arena.fighters[0].health < damage_of("test_strike") * taken);
    assert!(essence(&arena) >= 5, "{}", essence(&arena));
}

#[test]
fn stand_over_saves_the_keeper_below_its_threshold_and_the_hound_shares_its_blows() {
    let (mut arena, hound) = duel(1);
    place(&mut arena, hound, LINE_X, START_Z + 20_000);
    // Above the threshold: refused.
    let events = try_cast(&mut arena, 0, "stand_over", 0);
    assert!(rejected(&events).is_some());
    arena.fighters[0].health = arena.fighters[0].max_health() / 4;
    let before = arena.fighters[0].health;
    let events = cast(&mut arena, 0, "stand_over", 0);
    assert_eq!(heals(&events, 0) + before, arena.fighters[0].health);
    assert!(heals(&events, 0) >= heal_of("stand_over"));
    idle(&mut arena, 15);
    assert!(
        gap(&arena, hound, 0) <= 1_000 + 2 * BODY_RADIUS as u64 + 100,
        "{}",
        gap(&arena, hound, 0)
    );
    // A blow on the keeper: part goes to the hound.
    let percent = effects("stand_over")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Link { rules, .. } => rules.redirect.map(|r| r.percent),
            _ => None,
        })
        .unwrap();
    assert!(percent > 0);
    let events = cast(&mut arena, 1, "test_strike", 0);
    assert!(damage_to(&events, hound) > 0, "{events:?}");
    assert!(damage_to(&events, 0) < damage_of("test_strike"));
}

#[test]
fn briarcut_strikes_and_builds_essence() {
    let (mut arena, _) = duel(1);
    set_essence(&mut arena, 0);
    let events = cast_through(&mut arena, 0, "briarcut", 1);
    assert_eq!(damage_to(&events, 1), damage_of("briarcut"));
    let gain = effects("briarcut")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::GainResource { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap();
    assert!(essence(&arena) >= gain);
}

#[test]
fn gnawing_brambles_pulse_for_their_total() {
    let (mut arena, _) = duel(1);
    let (total, ticks) = effects("gnawing_brambles")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::DamageOverTime {
                total_damage,
                duration_ticks,
                ..
            } => Some((*total_damage, *duration_ticks)),
            _ => None,
        })
        .unwrap();
    let mut events = cast(&mut arena, 0, "gnawing_brambles", 1);
    events.extend(idle(&mut arena, ticks + 1));
    assert_eq!(damage_to(&events, 1), total);
}

// ---- Crowd Control & Disruption ---------------------------------------------

#[test]
fn sharp_bark_interrupts_a_cast_from_the_hound_past_the_keepers_reach() {
    let (mut arena, hound) = duel(1);
    // The enemy 40 m off, the hound 5 m from it.
    place(&mut arena, 1, LINE_X, START_Z + 40_000);
    place(&mut arena, hound, LINE_X, START_Z + 35_000);
    arena.fighters[1].gcd_remaining = 0;
    arena.step(&[ArenaCommand::Cast {
        actor: 1,
        spell: spell("test_quickdraw"),
        target: Some(hound),
    }]);
    assert!(arena.fighters[1].active_cast.is_some());
    let events = cast(&mut arena, 0, "sharp_bark", 1);
    assert!(
        events
            .iter()
            .any(|event| matches!(*event, ArenaEvent::CastInterrupted { actor: 1, .. }))
    );
    assert!(arena.fighters[1].active_cast.is_none());
    // Off the global cooldown.
    assert!(spell("sharp_bark").spell().gcd == crate::spells::GcdType::OffGcd);
    // Out of the hound's reach: refused.
    place(&mut arena, hound, LINE_X, START_Z);
    let events = try_cast(&mut arena, 0, "sharp_bark", 1);
    assert_eq!(rejected(&events), Some(Rejection::OutOfRange));
}

#[test]
fn bowl_over_stuns_from_the_hound() {
    let (mut arena, hound) = duel(1);
    place(&mut arena, 1, LINE_X, START_Z + 20_000);
    let events = cast(&mut arena, 0, "bowl_over", 1);
    assert_eq!(
        controls(&events, "bowl_over"),
        vec![(1, Control::Stun, control_ticks("bowl_over"))]
    );
    idle(&mut arena, 10);
    assert!(gap(&arena, hound, 1) <= 1_000 + 2 * BODY_RADIUS as u64 + 100);
    // A controlled hound carries nothing.
    idle(&mut arena, control_ticks("bowl_over"));
    cast(&mut arena, 1, "test_bash", hound);
    let events = try_cast(&mut arena, 0, "bowl_over", 1);
    assert_eq!(rejected(&events), Some(Rejection::NoCompanion));
}

#[test]
fn drowsing_pollen_incapacitates_until_damage_wakes_it() {
    let (mut arena, _) = duel(1);
    let events = cast_through(&mut arena, 0, "drowsing_pollen", 1);
    assert_eq!(
        controls(&events, "drowsing_pollen"),
        vec![(1, Control::Incapacitate, control_ticks("drowsing_pollen"))]
    );
    assert!(
        arena.fighters[1]
            .auras
            .controls()
            .has(Control::Incapacitate)
    );
    // Damage over time wakes it once its pulses reach the incapacitate's
    // share (the user's decision 2026-12-21), before it would end.
    cast(&mut arena, 0, "gnawing_brambles", 1);
    let events = idle(&mut arena, control_ticks("drowsing_pollen") - 31);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, ArenaEvent::ControlBroken { target: 1, .. }))
    );
    assert!(
        !arena.fighters[1]
            .auras
            .controls()
            .has(Control::Incapacitate)
    );
}

#[test]
fn bristling_howl_fears_the_enemies_by_the_hound_after_its_wind_up() {
    let (mut arena, hound) = duel(2);
    // Both enemies beside the hound, 20 m from the keeper.
    place(&mut arena, hound, LINE_X, START_Z + 20_000);
    place(&mut arena, 1, LINE_X + 2_000, START_Z + 20_000);
    place(&mut arena, 3, LINE_X - 2_000, START_Z + 20_000);
    let mut events = cast(&mut arena, 0, "bristling_howl", 0);
    assert!(
        controls(&events, "bristling_howl").is_empty(),
        "it winds up"
    );
    events.extend(idle(&mut arena, 15));
    let feared: Vec<usize> = controls(&events, "bristling_howl")
        .iter()
        .map(|&(target, control, _)| {
            assert_eq!(control, Control::Fear);
            target
        })
        .collect();
    assert_eq!(feared.len(), 2, "{events:?}");
    // They flee from the hound.
    let before = gap(&arena, 1, hound);
    idle(&mut arena, 15);
    assert!(gap(&arena, 1, hound) > before + 1_000);
}

#[test]
fn send_the_hound_harries_an_enemy_guards_an_ally_and_heels_on_the_keeper() {
    let (mut arena, hound) = duel(2);
    let order = |arena: &Arena| arena.fighters[hound].unit.unwrap().order_at(arena.tick);
    cast(&mut arena, 0, "send_the_hound", 1);
    assert_eq!(order(&arena), Order::Attack { target: 1 });
    cast(&mut arena, 0, "send_the_hound", 2);
    assert_eq!(order(&arena), Order::Guard { ally: 2 });
    cast(&mut arena, 0, "send_the_hound", 0);
    assert_eq!(order(&arena), Order::Free);
    assert!(spell("send_the_hound").spell().gcd == crate::spells::GcdType::OffGcd);
}

#[test]
fn a_guarding_hound_takes_its_share_of_blows_on_the_ally() {
    let (mut arena, hound) = duel(2);
    cast(&mut arena, 0, "send_the_hound", 2);
    place(&mut arena, hound, LINE_X + 2_000, START_Z + 2_400);
    let share = u32::from(hound_kind().unit().guard.unwrap().percent);
    let events = cast(&mut arena, 1, "test_strike", 2);
    let full = damage_of("test_strike");
    assert_eq!(damage_to(&events, 2), full - full * share / 100);
    assert!(damage_to(&events, hound) > 0);
}

#[test]
fn harrying_bites_slow_at_most_once_in_their_cooldown_and_give_essence() {
    let (mut arena, hound) = seat(1, Class::Test);
    arena.set_auto_attacks(true);
    let enemy = 1;
    place(&mut arena, hound, LINE_X, START_Z + 1_200 + 1_000);
    cast(&mut arena, 0, "send_the_hound", enemy);
    let swing = hound_kind().unit().swing_ticks;
    let cooldown = effects("harry_bite")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Proc { rule, .. } => Some(rule.cooldown_ticks),
            _ => None,
        })
        .unwrap();
    assert!(cooldown > swing, "more than one bite a cooldown");
    let mut slows = 0;
    let mut bites = 0;
    set_essence(&mut arena, 0);
    for _ in 0..cooldown {
        for event in arena.step(&[]) {
            match event {
                ArenaEvent::Hit {
                    actor,
                    target,
                    source: Source::AutoAttack,
                    ..
                } if actor == hound && target == enemy => bites += 1,
                ArenaEvent::AuraApplied {
                    target, spell: s, ..
                } if target == enemy && s == spell("harry_bite") => slows += 1,
                _ => {}
            }
        }
    }
    assert!(bites >= 2, "{bites} bites");
    assert_eq!(slows, 1, "one slow a cooldown");
    // Each bite gave essence (beyond the regeneration).
    assert!(essence(&arena) >= bites);
}

#[test]
fn heaving_roots_throw_the_nearby_enemies_back_and_root_them() {
    let (mut arena, _) = duel(1);
    place(&mut arena, 1, LINE_X, START_Z + 3_000);
    let distance = effects("heaving_roots")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Knockback { distance_mm, .. } => Some(*distance_mm),
            _ => None,
        })
        .unwrap();
    cast(&mut arena, 0, "heaving_roots", 0);
    idle(&mut arena, 20);
    assert!(
        gap(&arena, 0, 1) >= u64::from(distance),
        "{}",
        gap(&arena, 0, 1)
    );
    assert!(arena.fighters[1].auras.controls().has(Control::Root));
}

// ---- Defensives & Anti-CC -----------------------------------------------------

#[test]
fn sink_to_the_roots_shelters_heals_and_rises_beside_the_hound() {
    let (mut arena, hound) = duel(1);
    place(&mut arena, hound, LINE_X, START_Z + 20_000);
    arena.fighters[0].health = 10_000;
    cast(&mut arena, 0, "sink_to_the_roots", 0);
    assert!(arena.fighters[0].untargetable());
    let events = try_cast(&mut arena, 1, "test_strike", 0);
    assert!(rejected(&events).is_some());
    let duration = effects("sink_to_the_roots")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Immunity { duration_ticks, .. } => Some(*duration_ticks),
            _ => None,
        })
        .unwrap();
    let events = idle(&mut arena, duration + 2);
    assert!(heals(&events, 0) > 0);
    assert!(!arena.fighters[0].untargetable());
    assert!(gap(&arena, 0, hound) <= 1_000 + 2 * BODY_RADIUS as u64 + 100);
}

#[test]
fn mossguard_cuts_damage_and_is_usable_while_stunned() {
    let (mut arena, _) = duel(1);
    cast(&mut arena, 1, "test_bash", 0);
    assert!(arena.fighters[0].auras.controls().has(Control::Stun));
    cast(&mut arena, 0, "mossguard", 0);
    let taken = burst(&mut arena, 1, 0);
    assert_eq!(
        taken,
        scaled(damage_of("test_strike"), damage_taken_of("mossguard"))
    );
}

#[test]
fn sap_draught_heals_the_keeper_off_the_global_cooldown() {
    let (mut arena, _) = duel(1);
    arena.fighters[0].health = 10_000;
    let events = cast(&mut arena, 0, "sap_draught", 0);
    assert_eq!(heals(&events, 0), heal_of("sap_draught"));
    assert!(spell("sap_draught").spell().gcd == crate::spells::GcdType::OffGcd);
}

// ---- Mobility & Positioning ---------------------------------------------------

#[test]
fn trade_ground_swaps_the_keeper_and_the_hound() {
    let (mut arena, hound) = duel(1);
    place(&mut arena, hound, LINE_X, START_Z + 20_000);
    let (me, it) = (arena.fighters[0].position, arena.fighters[hound].position);
    cast(&mut arena, 0, "trade_ground", 0);
    assert!(arena.fighters[0].position.distance_squared(it) <= 1_000i64.pow(2));
    assert!(arena.fighters[hound].position.distance_squared(me) <= 1_000i64.pow(2));
}

#[test]
fn loping_stride_frees_and_hastens_the_keeper_and_the_hound() {
    let (mut arena, hound) = duel(1);
    cast(&mut arena, 1, "test_pin", 0);
    cast(&mut arena, 1, "test_pin", hound);
    assert!(arena.fighters[0].auras.speed_percent() < 100);
    assert!(arena.fighters[hound].auras.speed_percent() < 100);
    cast(&mut arena, 0, "loping_stride", 0);
    assert!(arena.fighters[0].auras.speed_percent() > 100);
    assert!(arena.fighters[hound].auras.speed_percent() > 100);
    assert!(!arena.fighters[0].auras.controls().has(Control::Root));
    assert!(!arena.fighters[hound].auras.controls().has(Control::Root));
    // Immune to new roots and slows.
    cast(&mut arena, 1, "test_pin", 0);
    assert!(!arena.fighters[0].auras.controls().has(Control::Root));
    assert!(arena.fighters[0].auras.speed_percent() > 100);
}

// ---- Buffs, Debuffs & Team Utility --------------------------------------------

#[test]
fn gnaw_away_takes_a_shield_from_an_enemy_by_the_hound() {
    let (mut arena, hound) = duel(1);
    // A Magic heal over time and a Magic shield: the shield goes first.
    cast(&mut arena, 1, "test_renew", 1);
    cast(&mut arena, 1, "test_ward", 1);
    assert!(arena.fighters[1].auras.absorb_total() > 0);
    place(&mut arena, 1, LINE_X, START_Z + 40_000);
    place(&mut arena, hound, LINE_X, START_Z + 36_000);
    let events = cast(&mut arena, 0, "gnaw_away", 1);
    assert!(events.iter().any(|event| matches!(
        *event,
        ArenaEvent::Dispelled {
            actor: 0,
            target: 1,
            ..
        }
    )));
    assert_eq!(arena.fighters[1].auras.absorb_total(), 0);
    assert!(bears(&arena, 1, "test_renew"));
    // With no shield left, the next bite takes the Magic buff.
    cast(&mut arena, 0, "gnaw_away", 1);
    assert!(!bears(&arena, 1, "test_renew"));
}

#[test]
fn draw_out_the_venom_takes_poisons_and_slows_but_no_stun() {
    let (mut arena, _) = duel(2);
    cast(&mut arena, 1, "test_venom", 2);
    cast(&mut arena, 1, "test_pin", 2);
    cast(&mut arena, 1, "test_bash", 2);
    cast(&mut arena, 0, "draw_out_the_venom", 2);
    assert!(!bears(&arena, 2, "test_venom"));
    assert!(!bears(&arena, 2, "test_pin"));
    assert!(arena.fighters[2].auras.controls().has(Control::Stun));
}

#[test]
fn sheltering_canopy_cuts_damage_for_allies_inside() {
    let (mut arena, _) = duel(2);
    let point = arena.fighters[2].position;
    arena.fighters[0].gcd_remaining = 0;
    let events = arena.step(&[ArenaCommand::CastAt {
        actor: 0,
        spell: spell("sheltering_canopy"),
        point,
    }]);
    assert_eq!(rejected(&events), None, "{events:?}");
    idle(
        &mut arena,
        spell("sheltering_canopy").spell().cast_ticks + 2,
    );
    let taken = burst(&mut arena, 1, 2);
    assert_eq!(
        taken,
        scaled(
            damage_of("test_strike"),
            damage_taken_of("sheltering_canopy")
        )
    );
}
