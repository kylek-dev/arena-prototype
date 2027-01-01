//! Behavior tests for the Necromancer's kit (the class redesign, ADR 0231;
//! docs/classes/necromancer.md): every spell's numbers as the user approved
//! them (planning/class-redesign-spec.txt), what a player weighs between
//! them (Souls held or spent, Soulwither renewed, Knell filled, the Ghoul
//! fed, Restless Soul's three uses, the voices of the Dirge), and what must
//! not be had for free (a swap of stance, a proc used twice, a seventh
//! Soul). The rules themselves are tested on the fixture in
//! `kit_rules_tests`; here the shipped kit is played.
//!
//! A Necromancer is seated by hand in a match of the melee fixture, whose
//! kit has the blows, casts, shields, heals and controls the tests need
//! from an opponent. `a_minute_on_a_still_target` at the end measures how much of its full
//! damage a Necromancer does with few buttons and on the move.

use super::*;
use crate::data::ticks;
use crate::map::fixture;
use crate::spells::SpellTarget;

const NECROMANCER: Class = Class::Necromancer;
/// Where the Necromancer stands, mid-floor of the fixture with open floor
/// 15 m around; it faces −Z (facing 0), so "in front" is toward −Z.
const AT: Position = Position { x: 0, z: 0 };
/// How far in front its enemies stand: within Reap and Choir of the
/// Unburied, outside melee reach.
const FRONT: i32 = 6_000;

fn spell(key: &str) -> SpellId {
    SpellId::named(key)
}

/// `AT` moved by `(dx, dz)` millimetres.
fn near(dx: i32, dz: i32) -> Position {
    Position {
        x: AT.x + dx,
        z: AT.z + dz,
    }
}

/// A `team_size` match (up to three a side) of the melee fixture with a
/// Necromancer in seat 0 at `AT` facing −Z, auto attacks off. Its allies
/// (even actors) stand 4 m behind it and its enemies (odd actors) `FRONT`
/// in front, side by side 1.2 m apart and facing it.
fn duel(team_size: usize) -> Arena {
    let classes = vec![Class::TestMelee; team_size * 2];
    let mut arena = Arena::seated(fixture(), &classes).unwrap();
    arena.set_auto_attacks(false);
    // Exact health in every test (ADR 0191 has its own).
    arena.health_permille = 0;
    arena.fighters[0] = Combatant::of_class(NECROMANCER, AT, 0);
    for actor in 1..arena.fighters.len() {
        arena.fighters[actor].position = if actor % 2 == 1 {
            near([0, 1_200, -1_200][actor / 2], -FRONT)
        } else {
            near(1_000 * actor as i32, 4_000)
        };
        // Enemies face the Necromancer (+Z).
        arena.fighters[actor].facing = if actor % 2 == 1 { HALF_TURN } else { 0 };
    }
    arena
}

/// Casts with the GCD cleared, everything else as it stands.
fn press(arena: &mut Arena, actor: usize, key: &str, target: usize) -> Vec<ArenaEvent> {
    arena.fighters[actor].gcd_remaining = 0;
    arena.step(&[ArenaCommand::Cast {
        actor,
        spell: spell(key),
        target: Some(target),
    }])
}

/// Casts with the GCD and the cooldown cleared; it must not be refused. A
/// Necromancer without the Soul it costs is given one first.
fn cast(arena: &mut Arena, actor: usize, key: &str, target: usize) -> Vec<ArenaEvent> {
    arena.fighters[actor].cooldowns[spell(key).index()] = 0;
    if arena.fighters[actor].class == NECROMANCER && souls(arena) == 0 && costs_a_soul(key) {
        set_souls(arena, 1);
    }
    let events = press(arena, actor, key, target);
    assert_eq!(rejected(&events), None, "{key}: {events:?}");
    events
}

/// As [`cast`] for a timed cast, run until it completes.
fn cast_through(arena: &mut Arena, actor: usize, key: &str, target: usize) -> Vec<ArenaEvent> {
    let mut events = cast(arena, actor, key, target);
    events.extend(idle(arena, spell(key).spell().cast_ticks + 1));
    events
}

/// Casts the ground ability `key` at `point`.
fn cast_at(arena: &mut Arena, key: &str, point: Position) -> Vec<ArenaEvent> {
    arena.fighters[0].gcd_remaining = 0;
    arena.fighters[0].cooldowns[spell(key).index()] = 0;
    let events = arena.step(&[ArenaCommand::CastAt {
        actor: 0,
        spell: spell(key),
        point,
    }]);
    assert_eq!(rejected(&events), None, "{key}: {events:?}");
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

/// What `key` dealt `target`, direct or by pulse, in order.
fn dealt(events: &[ArenaEvent], key: &str, target: usize) -> Vec<u32> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit {
                actor: 0,
                target: unit,
                damage,
                source: Source::Spell(of) | Source::Periodic(of),
                ..
            } if of == spell(key) && unit == target => Some(damage),
            _ => None,
        })
        .collect()
}

/// `(target, control, duration)` of each control `key` put on.
fn controls(events: &[ArenaEvent], key: &str) -> Vec<(usize, Control, u32)> {
    let mut found: Vec<_> = events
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
        .collect();
    found.sort_by_key(|&(target, _, _)| target);
    found
}

/// `(target, aura)` of each aura removed by a dispel in `events`.
fn dispelled(events: &[ArenaEvent]) -> Vec<(usize, SpellId)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Dispelled { target, aura, .. } => Some((target, aura)),
            _ => None,
        })
        .collect()
}

fn souls(arena: &Arena) -> u32 {
    arena.fighters[0].resource(Resource::Souls)
}

fn set_souls(arena: &mut Arena, value: u32) {
    arena.fighters[0].set_resource(Resource::Souls, value);
}

fn costs_a_soul(key: &str) -> bool {
    !spell(key).spell().resource_costs.is_empty()
}

fn aura(arena: &Arena, unit: usize, key: &str) -> Option<Aura> {
    arena.fighters[unit]
        .auras
        .iter()
        .find(|aura| aura.spell == spell(key))
        .copied()
}

fn holds(arena: &Arena, unit: usize, key: &str) -> bool {
    aura(arena, unit, key).is_some()
}

/// Gives the Necromancer Restless Soul for its full time.
fn loosen(arena: &mut Arena) {
    arena.fighters[0].auras.apply(Aura {
        spell: spell("restless_soul"),
        effect: 0,
        caster: 0,
        remaining_ticks: ticks(8_000),
        amount: 0,
    });
}

/// Takes a Restless Soul a pulse happened to break loose away again.
fn settle(arena: &mut Arena) {
    arena.fighters[0]
        .auras
        .remove_where(|aura| aura.spell == spell("restless_soul"));
}

/// Every unit but the Necromancer at full health again.
fn mend(arena: &mut Arena) {
    for fighter in arena.fighters.iter_mut().skip(1) {
        fighter.health = fighter.max_health();
    }
}

/// How many voices the Dirge has.
fn voices(arena: &Arena) -> u32 {
    aura(arena, 0, "dirge").map_or(0, |aura| aura.amount)
}

/// `voices` voices at once.
fn sing(arena: &mut Arena, voices: u32) {
    arena.fighters[0].auras.apply(Aura {
        spell: spell("dirge"),
        effect: 0,
        caster: 0,
        remaining_ticks: crate::links::UNTIL_BROKEN_TICKS,
        amount: voices,
    });
}

/// Straight-line distance between two units, millimetres.
fn gap(arena: &Arena, a: usize, b: usize) -> i64 {
    arena.fighters[a]
        .position
        .distance_squared(arena.fighters[b].position)
        .isqrt()
}

/// The arena restored from its state steps and hashes as it does.
fn replays(arena: &Arena, ticks: u32) {
    let mut a = arena.clone();
    let mut b = Arena::restore(fixture(), a.tick(), a.fighters.clone(), None)
        .expect("a state the rules reach is valid");
    b.set_auto_attacks(false);
    b.health_permille = 0;
    assert_eq!(a.state_hash(), b.state_hash());
    for _ in 0..ticks {
        assert_eq!(a.step(&[]), b.step(&[]));
        assert_eq!(a.state_hash(), b.state_hash());
    }
}

// ---- Souls and the stance ---------------------------------------------------

/// Souls start at 3, stop at 6 whatever gives them, and do not fade.
#[test]
fn souls_start_at_three_stop_at_six_and_do_not_fade() {
    let mut arena = duel(2);
    assert_eq!(souls(&arena), 3);
    idle(&mut arena, ticks(30_000));
    assert_eq!(souls(&arena), 3, "nothing fades out of combat");
    // At the cap neither a purge, a renewal, a bearer nor a dispelled Knell
    // gives a seventh.
    set_souls(&mut arena, 6);
    cast(&mut arena, 1, "test_ward", 1);
    let events = cast(&mut arena, 0, "rend_the_ward", 1);
    assert_eq!(dispelled(&events), [(1, spell("test_ward"))]);
    assert_eq!(souls(&arena), 6);
    cast(&mut arena, 0, "knell", 1);
    cast(&mut arena, 3, "test_shoulder", 1);
    assert!(!holds(&arena, 1, "knell"));
    assert_eq!(souls(&arena), 6);
    cast(&mut arena, 0, "soulwither", 1);
    idle(&mut arena, ticks(10_000));
    cast(&mut arena, 0, "soulwither", 1);
    assert_eq!(souls(&arena), 6);
    // And none is owed for later.
    set_souls(&mut arena, 0);
    idle(&mut arena, 10);
    assert_eq!(souls(&arena), 0);
}

/// Each enemy with the caster's Soulwither gives a Soul every 8 seconds,
/// on two enemies twice as many.
#[test]
fn every_cursed_enemy_loses_a_soul_every_eight_seconds() {
    let mut arena = duel(2);
    set_souls(&mut arena, 0);
    cast(&mut arena, 0, "soulwither", 1);
    idle(&mut arena, ticks(8_000) - 1);
    assert_eq!(souls(&arena), 0);
    idle(&mut arena, 1);
    assert_eq!(souls(&arena), 1);
    let mut arena = duel(2);
    set_souls(&mut arena, 0);
    cast(&mut arena, 0, "soulwither", 1);
    cast(&mut arena, 0, "soulwither", 3);
    idle(&mut arena, ticks(8_000));
    assert_eq!(souls(&arena), 2);
}

/// In Boneplate each Soul held is 3% less damage taken, in Coldstare 3%
/// more dealt, never both; read from what is held as the blow is struck.
#[test]
fn each_soul_held_guards_in_boneplate_and_strikes_in_coldstare() {
    let mut arena = duel(1);
    let both = |arena: &mut Arena, held: u32| {
        settle(arena);
        set_souls(arena, held);
        let shard = dealt(&cast(arena, 0, "marrow_shard", 1), "marrow_shard", 1)[0];
        let before = arena.fighters[0].health;
        cast(arena, 1, "test_strike", 0);
        let taken = before - arena.fighters[0].health;
        arena.fighters[0].health = arena.fighters[0].max_health();
        mend(arena);
        (shard, taken)
    };
    assert_eq!(both(&mut arena, 0), (1_200, 7_500));
    assert_eq!(both(&mut arena, 6), (1_200, 7_500 * 82 / 100));
    set_souls(&mut arena, 1);
    cast(&mut arena, 0, "coldstare", 0);
    assert_eq!(both(&mut arena, 0), (1_200, 7_500));
    assert_eq!(both(&mut arena, 6), (1_200 * 118 / 100, 7_500));
    replays(&arena, 30);
}

/// A swap is free and holds nothing up (the user, 2027-01-01), but not at
/// every blow: its own cooldown stands between two, and canceling the buff
/// is no way round it.
#[test]
fn a_swap_of_stance_is_free_and_at_once_but_not_at_every_blow() {
    let mut arena = duel(1);
    set_souls(&mut arena, 0);
    press(&mut arena, 0, "coldstare", 0);
    assert!(holds(&arena, 0, "coldstare"));
    assert!(!crate::auras::cancellable(spell("coldstare"), 0));
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "no global cooldown");
    let events = press(&mut arena, 0, "coldstare", 0);
    assert_eq!(rejected(&events), Some(Rejection::Cooldown));
    for _ in 0..3 * crate::TICKS_PER_SECOND {
        arena.step(&[]);
    }
    press(&mut arena, 0, "coldstare", 0);
    assert!(!holds(&arena, 0, "coldstare"));
    assert_eq!(souls(&arena), 0);
}

// ---- Damage -------------------------------------------------------------------

/// Pallid Bolt: 1.5 seconds for 1,800, a fifth more on the caster's own
/// Soulwither only. It is the attack.
#[test]
fn pallid_bolt_hits_a_fifth_harder_on_its_casters_soulwither() {
    assert_eq!(spell("pallid_bolt").spell().cast_ticks, ticks(1_500));
    assert_eq!(
        crate::spells::class_kit(NECROMANCER).attack,
        Some(crate::spells::Attack::Spell(spell("pallid_bolt")))
    );
    let mut arena = duel(1);
    let bolt = |arena: &mut Arena| {
        settle(arena);
        dealt(&cast_through(arena, 0, "pallid_bolt", 1), "pallid_bolt", 1)
    };
    assert_eq!(bolt(&mut arena), [1_800]);
    cast(&mut arena, 0, "knell", 1);
    assert_eq!(bolt(&mut arena), [1_800], "another curse is not enough");
    cast(&mut arena, 0, "soulwither", 1);
    assert_eq!(bolt(&mut arena), [2_160]);
}

/// Soulwither: 6,000 over 12 seconds in six pulses. Renewed in its last 3
/// seconds it loses no time and gives a Soul, once; earlier it only starts
/// over.
#[test]
fn soulwither_deals_its_damage_and_a_renewal_in_time_tears_out_a_soul() {
    let mut arena = duel(1);
    let mut events = cast(&mut arena, 0, "soulwither", 1);
    events.extend(idle(&mut arena, ticks(12_000) + 2));
    assert_eq!(dealt(&events, "soulwither", 1), [1_000; 6]);
    assert!(!holds(&arena, 1, "soulwither"));

    for (after, gained, left) in [(8_000, 0, 12_000), (9_000, 1, 15_000), (11_000, 1, 13_000)] {
        let mut arena = duel(1);
        cast(&mut arena, 0, "soulwither", 1);
        idle(&mut arena, ticks(after) - 1);
        set_souls(&mut arena, 0);
        // Its own 8 seconds may end in the same tick; not at these.
        cast(&mut arena, 0, "soulwither", 1);
        let bearing = u32::from(after == 8_000);
        assert_eq!(souls(&arena), gained + bearing, "after {after}");
        let held = aura(&arena, 1, "soulwither").unwrap().remaining_ticks;
        assert!(held.abs_diff(ticks(left)) <= 1, "after {after}: {held}");
        // Pressed again at once it gives nothing more.
        cast(&mut arena, 0, "soulwither", 1);
        assert_eq!(souls(&arena), gained + bearing, "after {after}");
    }
}

/// Knell: after 8 seconds 1,500 and a fifth of what its caster dealt that
/// enemy meanwhile, pulses included; not what an ally dealt, nor what
/// landed on someone else.
#[test]
fn knell_remembers_its_casters_damage_and_tolls_for_a_fifth_of_it() {
    assert_eq!(spell("knell").spell().cooldown_ticks, ticks(20_000));
    let mut arena = duel(2);
    let mut events = cast(&mut arena, 0, "knell", 1);
    events.extend(idle(&mut arena, ticks(8_000) + 1));
    assert_eq!(dealt(&events, "knell", 1), [1_500], "empty");

    let mut arena = duel(2);
    cast(&mut arena, 0, "soulwither", 1);
    cast(&mut arena, 0, "knell", 1);
    let mut events = cast(&mut arena, 0, "soul_spike", 1);
    events.extend(cast(&mut arena, 0, "marrow_shard", 1));
    events.extend(cast(&mut arena, 0, "soul_spike", 3));
    cast(&mut arena, 2, "test_strike", 1);
    mend(&mut arena);
    events.extend(idle(&mut arena, ticks(8_000)));
    let filled: u32 = ["soul_spike", "marrow_shard", "soulwither"]
        .iter()
        .flat_map(|key| dealt(&events, key, 1))
        .sum();
    assert!(filled >= 4_800 + 1_200 + 1_000 * 4, "{filled}");
    assert_eq!(dealt(&events, "knell", 1), [1_500 + filled / 5]);
}

/// A healer may dispel Knell: it deals nothing, and its caster gets a Soul.
#[test]
fn a_dispelled_knell_deals_nothing_and_gives_a_soul() {
    let mut arena = duel(2);
    set_souls(&mut arena, 0);
    cast(&mut arena, 0, "knell", 1);
    let events = cast(&mut arena, 3, "test_shoulder", 1);
    assert!(dispelled(&events).contains(&(1, spell("knell"))));
    assert_eq!(souls(&arena), 1);
    let events = idle(&mut arena, ticks(8_000) + 2);
    assert!(dealt(&events, "knell", 1).is_empty());
    assert!(dealt(&events, "knell", 3).is_empty());
    assert_eq!(souls(&arena), 1, "once");
}

/// Requiem Spike: 2 seconds for 4,400, a quarter more for each of its
/// caster's curses: Soulwither, Knell and Burden.
#[test]
fn requiem_spike_hits_harder_for_each_curse_on_the_target() {
    let def = spell("requiem_spike").spell();
    assert_eq!(
        (def.cast_ticks, def.cooldown_ticks),
        (ticks(2_000), ticks(10_000))
    );
    let mut arena = duel(1);
    let spike = |arena: &mut Arena| {
        mend(arena);
        dealt(
            &cast_through(arena, 0, "requiem_spike", 1),
            "requiem_spike",
            1,
        )
    };
    assert_eq!(spike(&mut arena), [4_400]);
    cast(&mut arena, 0, "soulwither", 1);
    assert_eq!(spike(&mut arena), [5_500]);
    cast(&mut arena, 0, "knell", 1);
    assert_eq!(spike(&mut arena), [6_600]);
    cast(&mut arena, 0, "burden", 1);
    assert_eq!(spike(&mut arena), [7_700]);
}

/// Marrow Shard: 1,200, three uses, one back every 10 seconds; on the
/// caster's Soulwither it also lands one pulse at once, which Knell
/// remembers, and leaves Soulwither its time.
#[test]
fn marrow_shard_makes_soulwither_hurt_once_more() {
    let mut arena = duel(1);
    for _ in 0..3 {
        let events = press(&mut arena, 0, "marrow_shard", 1);
        assert_eq!(dealt(&events, "marrow_shard", 1), [1_200]);
        assert!(dealt(&events, "soulwither", 1).is_empty(), "no curse");
    }
    let events = press(&mut arena, 0, "marrow_shard", 1);
    assert_eq!(rejected(&events), Some(Rejection::Cooldown));
    idle(&mut arena, ticks(10_000) - 6);
    assert_eq!(arena.fighters[0].charges(spell("marrow_shard")), 0);
    idle(&mut arena, 4);
    assert_eq!(arena.fighters[0].charges(spell("marrow_shard")), 1);

    cast(&mut arena, 0, "knell", 1);
    cast(&mut arena, 0, "soulwither", 1);
    let left = aura(&arena, 1, "soulwither").unwrap().remaining_ticks;
    let events = press(&mut arena, 0, "marrow_shard", 1);
    assert_eq!(dealt(&events, "marrow_shard", 1), [1_200]);
    assert_eq!(dealt(&events, "soulwither", 1), [1_000]);
    assert_eq!(aura(&arena, 1, "knell").unwrap().amount, 2_200);
    assert_eq!(
        aura(&arena, 1, "soulwither").unwrap().remaining_ticks,
        left - 1
    );
}

/// Soul Spike: a Soul for 4,000, 4,800 on any of its caster's curses, and
/// 30% less healing for 8 seconds, which never stacks.
#[test]
fn soul_spike_hits_the_cursed_harder_and_cuts_their_healing() {
    assert_eq!(
        spell("soul_spike").spell().cooldown_ticks,
        ticks(3_000),
        "a 3-second cooldown"
    );
    for (curse, damage) in [
        (None, 4_000),
        (Some("soulwither"), 4_800),
        (Some("knell"), 4_800),
        (Some("burden"), 4_800),
    ] {
        let mut arena = duel(1);
        if let Some(curse) = curse {
            cast(&mut arena, 0, curse, 1);
        }
        let held = souls(&arena);
        let events = cast(&mut arena, 0, "soul_spike", 1);
        assert_eq!(dealt(&events, "soul_spike", 1), [damage], "{curse:?}");
        assert_eq!(souls(&arena), held - 1);
    }
    let healed = |arena: &mut Arena| {
        arena.fighters[1].health = 10_000;
        arena.fighters[1].set_resource(Resource::Mana, 100);
        cast_through(arena, 1, "mend", 1);
        arena.fighters[1].health - 10_000
    };
    let mut arena = duel(1);
    let full = healed(&mut arena);
    cast(&mut arena, 0, "soul_spike", 1);
    assert_eq!(healed(&mut arena), full * 70 / 100);
    cast(&mut arena, 0, "soul_spike", 1);
    assert_eq!(healed(&mut arena), full * 70 / 100, "never twice");
    idle(&mut arena, ticks(8_000));
    assert_eq!(healed(&mut arena), full);
}

/// On an enemy in the caster's Gravemire, half of Soul Spike also hits
/// everyone else in it, without the wound.
#[test]
fn soul_spike_reaches_everyone_in_gravemire_for_half() {
    let mut arena = duel(3);
    arena.fighters[5].position = near(-12_000, -FRONT);
    cast(&mut arena, 0, "soulwither", 1);
    cast_at(&mut arena, "gravemire", near(0, -FRONT));
    idle(&mut arena, 2);
    let events = cast(&mut arena, 0, "soul_spike", 1);
    assert_eq!(dealt(&events, "soul_spike", 1), [4_800]);
    assert_eq!(dealt(&events, "soul_spike", 3), [2_000], "not cursed");
    assert!(dealt(&events, "soul_spike", 5).is_empty(), "outside");
    assert!(holds(&arena, 1, "soul_spike"));
    assert!(!holds(&arena, 3, "soul_spike"));
    // At someone outside nobody else is hit.
    let events = cast(&mut arena, 0, "soul_spike", 5);
    assert_eq!(dealt(&events, "soul_spike", 5), [4_000]);
    assert!(dealt(&events, "soul_spike", 1).is_empty());
    replays(&arena, 30);
}

/// Reap: a Soul, within 8 meters, 2,400 damage and as much healing.
#[test]
fn reap_heals_for_what_it_deals_within_eight_meters() {
    assert_eq!(spell("reap").spell().cooldown_ticks, ticks(15_000));
    let mut arena = duel(1);
    arena.fighters[0].health = 10_000;
    let events = press(&mut arena, 0, "reap", 1);
    assert_eq!(dealt(&events, "reap", 1), [2_400]);
    assert_eq!(arena.fighters[0].health, 12_400);
    assert_eq!(souls(&arena), 2);
    // Coldstare's Souls raise both.
    cast(&mut arena, 0, "coldstare", 0);
    set_souls(&mut arena, 5);
    arena.fighters[0].health = 10_000;
    let events = cast(&mut arena, 0, "reap", 1);
    let damage = dealt(&events, "reap", 1)[0];
    assert!(damage > 2_400);
    assert_eq!(arena.fighters[0].health, 10_000 + damage);
    arena.fighters[1].position = near(0, -9_500);
    arena.fighters[0].cooldowns[spell("reap").index()] = 0;
    let events = press(&mut arena, 0, "reap", 1);
    assert_eq!(rejected(&events), Some(Rejection::OutOfRange));
}

/// Gravemire: 3,000 over 6 seconds to those who stay in it, and nothing
/// that holds or slows them.
#[test]
fn gravemire_deals_its_damage_to_those_who_stay() {
    assert_eq!(spell("gravemire").spell().cooldown_ticks, ticks(30_000));
    let mut arena = duel(2);
    let mut events = cast_at(&mut arena, "gravemire", near(0, -FRONT));
    events.extend(idle(&mut arena, ticks(3_000)));
    assert!(arena.fighters[1].auras.is_empty());
    arena.fighters[3].position = near(14_000, -FRONT);
    events.extend(idle(&mut arena, ticks(3_000) + 5));
    assert_eq!(dealt(&events, "gravemire", 1), [500; 6]);
    assert_eq!(dealt(&events, "gravemire", 3).len(), 3);
}

/// Unleash the Starved: 6,000 over 6 seconds with no unit to target, and a
/// bite of 900 for each Soul its caster spends on that enemy meanwhile,
/// whatever spell it pays for; a free spell feeds it nothing.
#[test]
fn the_ghoul_bites_again_for_each_soul_spent_on_its_victim() {
    assert_eq!(
        spell("unleash_the_starved").spell().cooldown_ticks,
        ticks(90_000)
    );
    let mut arena = duel(2);
    let units = arena.fighters.len();
    let mut events = cast(&mut arena, 0, "unleash_the_starved", 1);
    events.extend(idle(&mut arena, ticks(6_000) + 2));
    assert_eq!(dealt(&events, "unleash_the_starved", 1), [1_000; 6]);
    assert_eq!(arena.fighters.len(), units, "nobody to target");
    mend(&mut arena);

    let bites = |events: &[ArenaEvent]| {
        dealt(events, "unleash_the_starved", 1)
            .into_iter()
            .filter(|&damage| damage == 900)
            .count()
    };
    cast(&mut arena, 0, "unleash_the_starved", 1);
    set_souls(&mut arena, 6);
    for key in ["soul_spike", "reap", "burden"] {
        assert_eq!(bites(&cast(&mut arena, 0, key, 1)), 1, "{key}");
    }
    assert_eq!(bites(&cast(&mut arena, 0, "soul_spike", 3)), 0, "elsewhere");
    assert_eq!(bites(&cast(&mut arena, 0, "marrow_shard", 1)), 0);
    assert_eq!(bites(&cast(&mut arena, 0, "coldstare", 0)), 0);
    loosen(&mut arena);
    assert_eq!(bites(&cast(&mut arena, 0, "burden", 1)), 0, "free");
    replays(&arena, 30);
}

// ---- Restless Soul ------------------------------------------------------------

/// Each of Soulwither's pulses, Marrow Shard's extra one too, breaks a
/// Soul loose about 15 times in 100, and nothing else does.
#[test]
fn about_one_pulse_in_seven_breaks_a_soul_loose() {
    let (mut pulses, mut loose) = (0, 0);
    for seed in 1..=40 {
        let mut arena = duel(1);
        arena.set_seed(seed);
        for _ in 0..5 {
            settle(&mut arena);
            mend(&mut arena);
            let events = cast(&mut arena, 0, "pallid_bolt", 1);
            assert!(!holds(&arena, 0, "restless_soul"), "{events:?}");
            idle(&mut arena, 50);
            let mut events = cast(&mut arena, 0, "soulwither", 1);
            events.extend(cast(&mut arena, 0, "marrow_shard", 1));
            events.extend(idle(&mut arena, ticks(12_000) + 2));
            pulses += dealt(&events, "soulwither", 1).len();
            loose += events
                .iter()
                .filter(|event| {
                    matches!(event, ArenaEvent::AuraApplied { spell: of, .. } | ArenaEvent::AuraRefreshed { spell: of, .. } if *of == spell("restless_soul"))
                })
                .count();
        }
    }
    assert_eq!(pulses, 40 * 5 * 7);
    let percent = loose * 100 / pulses;
    assert!((12..=18).contains(&percent), "{loose} of {pulses}");
}

/// A Restless Soul makes the next Pallid Bolt instant and double, or Reap
/// or Burden free: one of them, once, within 8 seconds.
#[test]
fn a_restless_soul_is_used_once_on_one_of_three() {
    let ready = || {
        let mut arena = duel(1);
        cast(&mut arena, 0, "soulwither", 1);
        settle(&mut arena);
        loosen(&mut arena);
        set_souls(&mut arena, 0);
        arena
    };
    // The bolt: instant, on the move too, doubled with its fifth.
    let mut arena = ready();
    arena.fighters[0].gcd_remaining = 0;
    let events = arena.step(&[
        ArenaCommand::Move {
            actor: 0,
            x: 1_000,
            z: 0,
        },
        ArenaCommand::Cast {
            actor: 0,
            spell: spell("pallid_bolt"),
            target: Some(1),
        },
    ]);
    let bolt = dealt(&events, "pallid_bolt", 1);
    assert!(bolt == [4_320] || bolt == [3_960], "{bolt:?}");
    assert!(!holds(&arena, 0, "restless_soul"));
    // Used: the others cost again, and the next bolt is cast.
    for key in ["reap", "burden"] {
        let events = press(&mut arena, 0, key, 1);
        assert_eq!(
            rejected(&events),
            Some(Rejection::NotEnoughResource),
            "{key}"
        );
    }
    arena.step(&[ArenaCommand::Move {
        actor: 0,
        x: 0,
        z: 0,
    }]);
    press(&mut arena, 0, "pallid_bolt", 1);
    assert!(arena.fighters[0].active_cast.is_some());

    for key in ["reap", "burden"] {
        let mut arena = ready();
        let events = press(&mut arena, 0, key, 1);
        assert_eq!(rejected(&events), None, "{key}");
        assert!(!holds(&arena, 0, "restless_soul"), "{key}");
        assert_eq!(souls(&arena), 0);
        arena.fighters[0].cooldowns[spell(key).index()] = 0;
        let events = press(&mut arena, 0, key, 1);
        assert_eq!(
            rejected(&events),
            Some(Rejection::NotEnoughResource),
            "{key}"
        );
    }
    // Two pressed in one tick: one of them uses it.
    let mut arena = ready();
    arena.fighters[0].gcd_remaining = 0;
    let both = ["burden", "reap"].map(|key| ArenaCommand::Cast {
        actor: 0,
        spell: spell(key),
        target: Some(1),
    });
    arena.step(&both);
    idle(&mut arena, ticks(1_500));
    assert!(
        !(holds(&arena, 1, "burden") && arena.fighters[0].cooldown_remaining(spell("reap")) > 0),
        "never both"
    );
    // Left alone it is gone after 8 seconds.
    let mut arena = duel(1);
    loosen(&mut arena);
    idle(&mut arena, ticks(8_000) - 1);
    assert!(holds(&arena, 0, "restless_soul"));
    idle(&mut arena, 2);
    assert!(!holds(&arena, 0, "restless_soul"));
}

/// Another spell leaves a Restless Soul for later.
#[test]
fn a_spell_outside_the_choice_keeps_the_restless_soul() {
    let mut arena = duel(1);
    loosen(&mut arena);
    for key in ["soul_spike", "marrow_shard", "knell"] {
        cast(&mut arena, 0, key, 1);
        assert!(holds(&arena, 0, "restless_soul"), "{key}");
    }
}

// ---- The Dirge ----------------------------------------------------------------

/// Keeps Soulwither on enemy 1 for `time` ms, renewed every 10 seconds.
fn keep_soulwither(arena: &mut Arena, time: u32) {
    for tick in 0..ticks(time) {
        if tick % ticks(10_000) == 0 {
            cast(arena, 0, "soulwither", 1);
        } else {
            idle(arena, 1);
        }
        mend(arena);
    }
}

/// A voice for every 12 seconds of Soulwither without a gap, up to five;
/// each makes casts 4% faster, all but the fear's.
#[test]
fn a_voice_joins_for_every_twelve_seconds_up_to_five() {
    let mut arena = duel(1);
    let bolt = |arena: &Arena| arena.fighters[0].cast_ticks(spell("pallid_bolt"));
    assert_eq!(bolt(&arena), 45);
    keep_soulwither(&mut arena, 12_000);
    idle(&mut arena, 1);
    assert_eq!(voices(&arena), 1);
    let mut arena = duel(1);
    keep_soulwither(&mut arena, 61_000);
    assert_eq!(voices(&arena), 5);
    settle(&mut arena);
    assert_eq!(bolt(&arena), 38, "45 ticks at 120%");
    let dread = arena.fighters[0].cast_ticks(spell("inflict_dread"));
    assert_eq!(dread, ticks(1_800), "a fear keeps its cast time");
    keep_soulwither(&mut arena, 13_000);
    assert_eq!(voices(&arena), 5, "never a sixth");
    assert!(!crate::auras::cancellable(spell("dirge"), 0));
}

/// A voice is lost when Soulwither runs out and when a cast is
/// interrupted; not when it is dispelled or its bearer falls.
#[test]
fn running_out_and_interrupts_cost_a_voice_a_dispel_does_not() {
    let mut arena = duel(2);
    sing(&mut arena, 3);
    cast(&mut arena, 0, "soulwither", 1);
    idle(&mut arena, ticks(12_000) + 2);
    assert_eq!(voices(&arena), 2, "ran out");
    cast(&mut arena, 0, "pallid_bolt", 1);
    arena.fighters[3].position = near(0, -2_000);
    cast(&mut arena, 3, "test_kick", 0);
    assert_eq!(voices(&arena), 1, "interrupted");
    idle(&mut arena, ticks(5_000));
    cast(&mut arena, 0, "soulwither", 1);
    cast(&mut arena, 3, "test_shoulder", 1);
    assert!(!holds(&arena, 1, "soulwither"));
    idle(&mut arena, 5);
    assert_eq!(voices(&arena), 1, "dispelled");
}

/// With five voices Pallid Bolt also hits the second cursed enemy, never
/// one without the curse; with four it does not.
#[test]
fn with_five_voices_pallid_bolt_hits_the_second_cursed_enemy() {
    for (held, second) in [(4, vec![]), (5, vec![2_160])] {
        let mut arena = duel(3);
        cast(&mut arena, 0, "soulwither", 1);
        cast(&mut arena, 0, "soulwither", 5);
        settle(&mut arena);
        sing(&mut arena, held);
        let events = cast_through(&mut arena, 0, "pallid_bolt", 1);
        assert_eq!(dealt(&events, "pallid_bolt", 1), [2_160]);
        assert_eq!(dealt(&events, "pallid_bolt", 5), second, "{held} voices");
        assert!(dealt(&events, "pallid_bolt", 3).is_empty());
    }
}

// ---- Control ------------------------------------------------------------------

/// Inflict Dread: 1.8 seconds for a fear of 8, which the target runs under.
/// The caster's own curses wait on it, so they never end it, and go on
/// after; an ally's blow still breaks it.
#[test]
fn inflict_dread_holds_eight_seconds_with_its_casters_curses_waiting() {
    assert_eq!(spell("inflict_dread").spell().cast_ticks, ticks(1_800));
    let mut arena = duel(2);
    cast(&mut arena, 0, "soulwither", 1);
    cast(&mut arena, 0, "knell", 1);
    let events = cast_through(&mut arena, 0, "inflict_dread", 1);
    assert_eq!(
        controls(&events, "inflict_dread"),
        [(1, Control::Fear, ticks(8_000))]
    );
    let left = |arena: &Arena| {
        ["soulwither", "knell"].map(|key| aura(arena, 1, key).unwrap().remaining_ticks)
    };
    let before = left(&arena);
    let apart = gap(&arena, 0, 1);
    let events = idle(&mut arena, ticks(7_500));
    assert!(arena.fighters[1].auras.controls().has(Control::Fear));
    assert!(dealt(&events, "soulwither", 1).is_empty());
    assert_eq!(left(&arena), before);
    assert!(gap(&arena, 0, 1) > apart + 1_000, "it runs away");
    replays(&arena, 60);
    let events = idle(&mut arena, ticks(3_000));
    assert!(!arena.fighters[1].auras.controls().has(Control::Fear));
    assert!(!dealt(&events, "soulwither", 1).is_empty());

    let mut arena = duel(2);
    cast_through(&mut arena, 0, "inflict_dread", 1);
    idle(&mut arena, ticks(1_000));
    arena.fighters[1].position = near(0, 2_500);
    cast(&mut arena, 2, "test_strike", 1);
    idle(&mut arena, 1);
    assert!(!arena.fighters[1].auras.controls().has(Control::Fear));
}

/// Choir of the Unburied: a fear of 8 seconds on everyone within 8 meters,
/// each with its own diminishing returns, shared with Inflict Dread. The
/// caster's Soulwither does not pause for it: its second pulse ends the fear.
#[test]
fn choir_of_the_unburied_fears_everyone_near_sharing_returns_with_dread() {
    assert_eq!(
        spell("choir_of_the_unburied").spell().cooldown_ticks,
        ticks(90_000)
    );
    let mut arena = duel(3);
    cast_through(&mut arena, 0, "inflict_dread", 1);
    arena.fighters[1]
        .auras
        .remove_where(|aura| aura.spell == spell("inflict_dread"));
    arena.fighters[1].position = near(0, -FRONT);
    arena.fighters[5].position = near(0, -9_000);
    cast(&mut arena, 0, "soulwither", 3);
    let events = cast(&mut arena, 0, "choir_of_the_unburied", 0);
    assert_eq!(
        controls(&events, "choir_of_the_unburied"),
        [
            (1, Control::Fear, ticks(4_000)),
            (3, Control::Fear, ticks(8_000))
        ]
    );
    idle(&mut arena, ticks(3_500));
    assert!(arena.fighters[3].auras.controls().has(Control::Fear));
    idle(&mut arena, ticks(1_000));
    assert!(!arena.fighters[3].auras.controls().has(Control::Fear));
    // On an enemy without it the fear holds its full time.
    let mut arena = duel(1);
    cast(&mut arena, 0, "choir_of_the_unburied", 0);
    idle(&mut arena, ticks(7_900));
    assert!(arena.fighters[1].auras.controls().has(Control::Fear));
}

/// Burden: a Soul for half speed over 8 seconds; a curse.
#[test]
fn burden_slows_by_half_for_a_soul() {
    let mut arena = duel(1);
    press(&mut arena, 0, "burden", 1);
    assert_eq!(souls(&arena), 2);
    let held = aura(&arena, 1, "burden").unwrap();
    assert!(held.remaining_ticks.abs_diff(ticks(8_000)) <= 1);
    assert_eq!(arena.fighters[1].auras.speed_percent(), 50);
    set_souls(&mut arena, 0);
    let events = press(&mut arena, 0, "burden", 1);
    assert_eq!(rejected(&events), Some(Rejection::NotEnoughResource));
}

/// Rend the Ward: one Magic buff, a shield first; a Soul only when it
/// takes one.
#[test]
fn rend_the_ward_gives_a_soul_only_for_what_it_takes() {
    assert_eq!(spell("rend_the_ward").spell().cooldown_ticks, ticks(12_000));
    let mut arena = duel(1);
    set_souls(&mut arena, 0);
    cast(&mut arena, 1, "test_ward", 1);
    cast(&mut arena, 1, "test_renew", 1);
    let events = cast(&mut arena, 0, "rend_the_ward", 1);
    assert_eq!(dispelled(&events), [(1, spell("test_ward"))]);
    assert_eq!(souls(&arena), 1);
    let events = cast(&mut arena, 0, "rend_the_ward", 1);
    assert_eq!(dispelled(&events), [(1, spell("test_renew"))]);
    assert_eq!(souls(&arena), 2);
    let events = cast(&mut arena, 0, "rend_the_ward", 1);
    assert!(dispelled(&events).is_empty());
    assert_eq!(souls(&arena), 2);
}

/// Ossuary: after half a second a wall of bone 8 meters wide stands for 5
/// seconds: a spell at someone behind it is refused, and 6,000 damage
/// breaks it.
#[test]
fn ossuary_raises_a_wall_that_hides_who_is_behind_it() {
    assert_eq!(spell("ossuary").spell().cooldown_ticks, ticks(45_000));
    let mut arena = duel(1);
    arena.fighters[1].position = near(0, -10_000);
    let sees = |arena: &mut Arena| {
        arena.fighters[1].gcd_remaining = 0;
        arena.can_cast(1, spell("test_wither"), Some(0))
    };
    assert_eq!(sees(&mut arena), Ok(()));
    cast_at(&mut arena, "ossuary", near(0, -5_000));
    assert_eq!(sees(&mut arena), Ok(()), "still rising");
    idle(&mut arena, ticks(500) + 1);
    assert_eq!(sees(&mut arena), Err(Rejection::LineOfSight));
    replays(&arena, 60);
    let wall = arena.fighters[0].wall.expect("it stands");
    assert_eq!(wall.health, 6_000);
    let mut broken = arena.clone();
    cast(&mut broken, 1, "test_strike", 0);
    assert_eq!(broken.fighters[0].health, broken.fighters[0].max_health());
    idle(&mut broken, ticks(200) + 2);
    assert_eq!(sees(&mut broken), Ok(()), "broken");
    idle(&mut arena, ticks(5_000) - 5);
    assert_eq!(sees(&mut arena), Err(Rejection::LineOfSight));
    idle(&mut arena, 10);
    assert_eq!(sees(&mut arena), Ok(()), "over");
}

// ---- Defense and movement -------------------------------------------------------

/// Wall of Flesh: absorbs 6,000 on the caster or an ally.
#[test]
fn wall_of_flesh_shields_the_caster_or_an_ally() {
    assert_eq!(spell("wall_of_flesh").spell().cooldown_ticks, ticks(45_000));
    let mut arena = duel(2);
    for unit in [0, 2] {
        cast(&mut arena, 0, "wall_of_flesh", unit);
        let shield = aura(&arena, unit, "wall_of_flesh").unwrap();
        assert_eq!(shield.amount, 6_000);
    }
    let before = arena.fighters[2].health;
    cast(&mut arena, 1, "test_strike", 2);
    assert_eq!(before - arena.fighters[2].health, 1_500);
}

/// Sealed Phylactery: for 10 seconds 15% less damage, and neither an
/// interrupt nor a silence stops its bearer's fear; a stun still does.
#[test]
fn sealed_phylactery_keeps_the_fear_from_interrupts_and_silences() {
    let def = spell("sealed_phylactery").spell();
    assert_eq!(def.cooldown_ticks, ticks(90_000));
    let ready = |sealed: bool| {
        let mut arena = duel(2);
        arena.fighters[1] = Combatant::of_class(Class::Test, near(0, -FRONT), HALF_TURN);
        arena.fighters[3].position = near(0, -2_000);
        if sealed {
            cast(&mut arena, 0, "sealed_phylactery", 0);
        }
        cast(&mut arena, 0, "inflict_dread", 1);
        assert!(arena.fighters[0].active_cast.is_some());
        arena
    };
    for (enemy, key) in [(3, "test_kick"), (1, "hush")] {
        let mut arena = ready(false);
        cast(&mut arena, enemy, key, 0);
        idle(&mut arena, 1);
        assert!(arena.fighters[0].active_cast.is_none(), "{key} stops it");
        let mut arena = ready(true);
        let mut events = cast(&mut arena, enemy, key, 0);
        assert!(
            events.iter().any(|event| matches!(
                event,
                ArenaEvent::Immune { target: 0, .. }
                    | ArenaEvent::ControlResisted { target: 0, .. }
            )),
            "{key}: {events:?}"
        );
        assert!(!arena.fighters[0].auras.controls().has(Control::Silence));
        events.extend(idle(&mut arena, ticks(1_800) + 1));
        assert_eq!(controls(&events, "inflict_dread").len(), 1, "{key}");
        replays(&arena, 30);
    }
    // It is no immunity to the rest.
    let mut arena = ready(true);
    cast(&mut arena, 3, "test_bash", 0);
    idle(&mut arena, 1);
    assert!(arena.fighters[0].active_cast.is_none());
    // 15% less, beside Boneplate's (none held here).
    let mut arena = duel(1);
    set_souls(&mut arena, 0);
    cast(&mut arena, 0, "sealed_phylactery", 0);
    let before = arena.fighters[0].health;
    cast(&mut arena, 1, "test_strike", 0);
    assert_eq!(before - arena.fighters[0].health, 7_500 * 85 / 100);
    idle(&mut arena, ticks(10_000));
    assert!(!holds(&arena, 0, "sealed_phylactery"));
}

/// Ashen Flight: 14 meters the way it walks (its facing when still),
/// untargetable on the way, usable while rooted and freeing it.
#[test]
fn ashen_flight_drifts_untargetable_usable_rooted_and_frees_roots() {
    assert_eq!(spell("ashen_flight").spell().cooldown_ticks, ticks(25_000));
    let mut arena = duel(1);
    arena.fighters[1].position = near(9_000, 0);
    cast(&mut arena, 1, "test_pin", 0);
    assert!(arena.fighters[0].auras.controls().has(Control::Root));
    let start = arena.fighters[0].position;
    cast(&mut arena, 0, "ashen_flight", 0);
    assert!(!arena.fighters[0].auras.controls().has(Control::Root));
    arena.fighters[1].gcd_remaining = 0;
    assert_eq!(
        arena.can_cast(1, spell("test_strike"), Some(0)),
        Err(Rejection::Untargetable)
    );
    idle(&mut arena, 30);
    let moved = start.distance_squared(arena.fighters[0].position).isqrt();
    assert!((moved - 14_000).abs() <= 500, "{moved}");
}

// ---- The whole kit --------------------------------------------------------------

/// Every spell of the kit a player casts, not the shared Break Free, with
/// a target for a duel of two: enemies 1 and 3, ally 2.
fn every_spell() -> Vec<(SpellId, Option<usize>)> {
    let shared: Vec<SpellId> = crate::data::CombatData::embedded().shared().collect();
    class_kit(NECROMANCER)
        .spells
        .iter()
        .filter(|id| !shared.contains(id))
        .filter(|id| id.spell().spell_type != crate::spells::SpellType::Passive)
        .map(|&id| {
            let target = match id.spell().target {
                SpellTarget::SelfTarget | SpellTarget::Friendly => Some(0),
                SpellTarget::FriendlyNotSelf => Some(2),
                SpellTarget::Ground => None,
                _ => Some(1),
            };
            (id, target)
        })
        .collect()
}

/// A silence stops every spell of the kit and a disarm none; a lock on
/// Shadow leaves the bone.
#[test]
fn a_silence_stops_every_spell_and_a_disarm_none() {
    assert_eq!(every_spell().len(), 18);
    for (hindrance, stops) in [("wrench", None), ("hush", Some(Rejection::Silenced))] {
        let mut arena = duel(2);
        arena.fighters[1] = Combatant::of_class(Class::Test, near(0, -FRONT), HALF_TURN);
        cast(&mut arena, 1, hindrance, 0);
        arena.fighters[0].gcd_remaining = 0;
        for (id, target) in every_spell() {
            let name = &id.spell().name;
            let refused = match target {
                Some(target) => arena.can_cast(0, id, Some(target)),
                None => arena.can_cast_at(0, id, near(0, -FRONT)),
            };
            assert_eq!(refused, stops.map_or(Ok(()), Err), "{hindrance}: {name}");
        }
    }
}

/// Each spell leaves auras of one dispel type: the curses Curse, the fears
/// and the shield Magic, the rest nothing may take.
#[test]
fn curses_are_curse_fears_and_the_shield_magic_and_the_rest_stays() {
    use crate::dispel::DispelType;
    for (id, _) in every_spell() {
        let def = id.spell();
        let expected = match id.key() {
            "soulwither" | "knell" | "burden" => DispelType::Curse,
            "inflict_dread" | "choir_of_the_unburied" | "wall_of_flesh" => DispelType::Magic,
            _ => DispelType::Undispellable,
        };
        for leaf in 0..def.leaves().len() as u8 {
            if crate::auras::aura_spec(id, leaf).is_some() {
                assert_eq!(def.dispel_of(leaf), Some(expected), "{}", def.name);
            }
        }
    }
}

// ---- Balance ------------------------------------------------------------------

/// What a player of the measurement presses, beside Soulwither and (standing
/// still) Pallid Bolt.
#[derive(Clone, Copy)]
struct Play {
    name: &'static str,
    /// The further spells it uses.
    uses: &'static [&'static str],
    /// Renews Soulwither in its last 3 seconds; otherwise only once it ran
    /// out.
    renews: bool,
    /// Never stands still: only what is instant.
    moving: bool,
}

const EVERYTHING: &[&str] = &[
    "coldstare",
    "knell",
    "requiem_spike",
    "marrow_shard",
    "soul_spike",
    "reap",
    "gravemire",
    "unleash_the_starved",
];

/// The next key of `play` and its target, as the class is meant to be
/// played: the curse first, Souls and shards kept for Knell.
fn choose(arena: &Arena, play: Play) -> Option<(&'static str, usize)> {
    let me = &arena.fighters[0];
    let uses = |key: &str| play.uses.contains(&key);
    let ready = |key: &str| uses(key) && me.cooldown_remaining(spell(key)) == 0;
    let curse = aura(arena, 1, "soulwither").map_or(0, |aura| aura.remaining_ticks);
    let knell = holds(arena, 1, "knell");
    let knell_in = me.cooldown_remaining(spell("knell"));
    let fills = knell || !uses("knell");
    let held = souls(arena);
    if uses("coldstare") && !holds(arena, 0, "coldstare") {
        return Some(("coldstare", 0));
    }
    if curse <= if play.renews { ticks(3_000) - 1 } else { 0 } {
        return Some(("soulwither", 1));
    }
    if ready("knell") {
        return Some(("knell", 1));
    }
    if ready("unleash_the_starved") && fills {
        return Some(("unleash_the_starved", 1));
    }
    if ready("requiem_spike") && !play.moving && (fills || knell_in > ticks(3_000)) {
        return Some(("requiem_spike", 1));
    }
    if holds(arena, 0, "restless_soul") {
        return Some(("pallid_bolt", 1));
    }
    if ready("soul_spike") && held >= if fills || play.moving { 1 } else { 3 } {
        return Some(("soul_spike", 1));
    }
    if ready("gravemire") {
        return Some(("gravemire", 1));
    }
    if ready("reap") && play.moving && held >= 1 {
        return Some(("reap", 1));
    }
    let shards = me.charges(spell("marrow_shard"));
    if uses("marrow_shard") && shards >= 1 && (fills || play.moving || shards == 3) {
        return Some(("marrow_shard", 1));
    }
    (!play.moving).then_some(("pallid_bolt", 1))
}

/// Damage a second of `play` on an enemy that stands still for a minute, its
/// health filled up every tick, averaged over 20 seeds.
fn damage_a_second(play: Play) -> u64 {
    const SEEDS: u64 = 20;
    let mut total = 0;
    for seed in 1..=SEEDS {
        let mut arena = duel(1);
        arena.set_seed(seed);
        for _ in 0..ticks(60_000) {
            mend(&mut arena);
            let free =
                arena.fighters[0].gcd_remaining == 0 && arena.fighters[0].active_cast.is_none();
            let command = free
                .then(|| choose(&arena, play))
                .flatten()
                .map(|(key, target)| {
                    if key == "gravemire" {
                        ArenaCommand::CastAt {
                            actor: 0,
                            spell: spell(key),
                            point: arena.fighters[1].position,
                        }
                    } else {
                        ArenaCommand::Cast {
                            actor: 0,
                            spell: spell(key),
                            target: Some(target),
                        }
                    }
                });
            let events = arena.step(&command.into_iter().collect::<Vec<_>>());
            assert_eq!(rejected(&events), None, "{}: {command:?}", play.name);
            for event in &events {
                if let ArenaEvent::Hit {
                    actor: 0,
                    target: 1,
                    damage,
                    ..
                } = *event
                {
                    total += u64::from(damage);
                }
            }
        }
    }
    total / SEEDS / 60
}

/// A minute of damage with the real rules (the user's aim: a few buttons do
/// 50–75% of full play, moving about 75%), all in Coldstare: the swap is free. Run with `--nocapture` for the
/// numbers docs/classes/necromancer.md lists; the bounds only catch a
/// retune that changes how the kit plays.
#[test]
fn a_minute_on_a_still_target() {
    let play = |name, uses, renews, moving| Play {
        name,
        uses,
        renews,
        moving,
    };
    let full = damage_a_second(play("everything", EVERYTHING, true, false));
    let share = |play: Play| {
        let dealt = damage_a_second(play);
        let percent = dealt * 100 / full;
        println!("{}: {dealt} a second, {percent}%", play.name);
        percent
    };
    println!("everything: {full} a second");
    let two = share(play(
        "Soulwither, Pallid Bolt",
        &["coldstare"],
        false,
        false,
    ));
    let three = share(play(
        "Soulwither, Pallid Bolt, Soul Spike",
        &["coldstare", "soul_spike"],
        false,
        false,
    ));
    let spike = share(play(
        "Soulwither, Pallid Bolt, Requiem Spike",
        &["coldstare", "requiem_spike"],
        false,
        false,
    ));
    let careless = share(play("everything, never renewed", EVERYTHING, false, false));
    let moving = share(play("everything on the move", EVERYTHING, true, true));
    for few in [two, three, spike] {
        assert!((50..=80).contains(&few), "{few}%");
    }
    assert!((60..=85).contains(&moving), "{moving}%");
    assert!(careless < 100, "renewing pays");
}
