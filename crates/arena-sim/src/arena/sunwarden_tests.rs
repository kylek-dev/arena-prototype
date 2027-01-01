//! Behavior tests for the Sunwarden's kit as redesigned (ADR 0231;
//! docs/classes/sunwarden.md; the user's list of 2026-12-31): every spell's
//! numbers, the things a player weighs (Slagburn's renewal, Tempering, Heat
//! and its edge at 80, the brand and the blow that sets it off, White Heat's
//! three uses, finish or protect), and what a player could try to abuse.
//!
//! A Sunwarden is seated by hand in a match of the melee fixture, whose kit
//! has the blows, cleanses, purges and controls an opponent needs. Unlike
//! the other classes' tests these name the approved numbers themselves:
//! they are the user's, so a retune should be seen here.

use super::*;
use crate::data::ticks;
use crate::map::fixture;
use crate::spells::SpellTarget;

const SUNWARDEN: Class = Class::Sunwarden;
/// Where the Sunwarden stands, mid-floor of the fixture with open floor
/// 15 m around; it faces −Z (facing 0), so "in front" is toward −Z.
const AT: Position = Position { x: 0, z: 0 };

fn spell(key: &str) -> SpellId {
    SpellId::named(key)
}

/// `AT` moved by `(dx, dz)` millimeters.
fn near(dx: i32, dz: i32) -> Position {
    Position {
        x: AT.x + dx,
        z: AT.z + dz,
    }
}

/// A `team_size` match (up to three a side) of the melee fixture with a
/// Sunwarden in seat 0 at `AT` facing −Z, auto attacks off. Its allies
/// (even actors) stand 4 m behind it and its enemies (odd actors) 1.5 m in
/// front, side by side, within hammer reach and facing it.
fn duel(team_size: usize) -> Arena {
    let classes = vec![Class::TestMelee; team_size * 2];
    let mut arena = Arena::seated(fixture(), &classes).unwrap();
    arena.set_auto_attacks(false);
    arena.fighters[0] = Combatant::of_class(SUNWARDEN, AT, 0);
    for actor in 1..arena.fighters.len() {
        arena.fighters[actor].position = if actor % 2 == 1 {
            near([0, 1_200, -1_200][actor / 2], -1_500)
        } else {
            near(1_000 * actor as i32, 4_000)
        };
        // Enemies face the Sunwarden (+Z).
        arena.fighters[actor].facing = if actor % 2 == 1 { HALF_TURN } else { 0 };
    }
    arena
}

/// Casts with the GCD cleared, the cooldown as it stands.
fn press(arena: &mut Arena, actor: usize, key: &str, target: usize) -> Vec<ArenaEvent> {
    arena.fighters[actor].gcd_remaining = 0;
    arena.step(&[ArenaCommand::Cast {
        actor,
        spell: spell(key),
        target: Some(target),
    }])
}

/// Casts with the GCD and the cooldown cleared; it must not be refused.
fn cast(arena: &mut Arena, actor: usize, key: &str, target: usize) -> Vec<ArenaEvent> {
    arena.fighters[actor].cooldowns[spell(key).index()] = 0;
    let events = press(arena, actor, key, target);
    assert_eq!(rejected(&events), None, "{key}: {events:?}");
    events
}

/// As [`cast`] with the Sunwarden's Heat set first.
fn cast_at_heat(arena: &mut Arena, held: u32, key: &str, target: usize) -> Vec<ArenaEvent> {
    set_heat(arena, held);
    cast(arena, 0, key, target)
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

/// `(actor, target, damage)` of each direct hit of `key`.
fn hits(events: &[ArenaEvent], key: &str) -> Vec<(usize, usize, u32)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit {
                actor,
                target,
                damage,
                source: Source::Spell(s),
                ..
            } if s == spell(key) => Some((actor, target, damage)),
            _ => None,
        })
        .collect()
}

/// `(actor, target, damage)` of each pulse of `key`'s damage over time.
fn pulses(events: &[ArenaEvent], key: &str) -> Vec<(usize, usize, u32)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit {
                actor,
                target,
                damage,
                source: Source::Periodic(s),
                ..
            } if s == spell(key) => Some((actor, target, damage)),
            _ => None,
        })
        .collect()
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

fn holds(arena: &Arena, unit: usize, key: &str) -> bool {
    arena.fighters[unit]
        .auras
        .iter()
        .any(|aura| aura.spell == spell(key))
}

/// What `unit`'s shields of `key` hold.
fn shield_of(arena: &Arena, unit: usize, key: &str) -> u32 {
    arena.fighters[unit]
        .auras
        .iter()
        .filter(|aura| aura.spell == spell(key) && aura.is_shield())
        .map(|aura| aura.amount)
        .sum()
}

fn heat(arena: &Arena) -> u32 {
    arena.fighters[0].resource(Resource::Heat)
}

fn set_heat(arena: &mut Arena, value: u32) {
    arena.fighters[0].set_resource(Resource::Heat, value);
}

/// `amount` raised by `percent`, rounded down as the damage rules do.
fn raised(amount: u32, percent: u32) -> u32 {
    amount * (100 + percent) / 100
}

/// The Sunwarden's level of Tempering.
fn tempered(arena: &Arena) -> u32 {
    arena.fighters[0]
        .auras
        .iter()
        .find(|aura| aura.spell == spell("tempering"))
        .map_or(0, |aura| aura.amount)
}

/// Ends the Sunwarden's White Heat, so that a chance one does not meddle.
fn cool(arena: &mut Arena) {
    arena.fighters[0]
        .auras
        .remove_where(|aura| aura.spell == spell("white_heat"));
}

/// Puts the Sunwarden's brand on `target`, with no Heat held after.
fn brand(arena: &mut Arena, target: usize) {
    cast_at_heat(arena, 61, "searbrand", target);
    assert!(holds(arena, target, "searbrand"));
    set_heat(arena, 0);
}

// ---- Blows ---------------------------------------------------------------

/// Each blow: its plain damage, its damage on a brand, and its Heat.
const BLOWS: [(&str, u32, u32, u32); 4] = [
    ("anvil_blow", 1_000, 2_200, 8),
    ("chainsweep", 1_900, 3_400, 10),
    ("crucible_blow", 3_000, 4_500, 15),
    ("thrown_hammer", 1_200, 3_600, 8),
];

#[test]
fn every_blow_deals_its_damage_and_adds_its_heat() {
    for (key, plain, _, adds) in BLOWS {
        let mut arena = duel(1);
        let events = cast(&mut arena, 0, key, 1);
        assert_eq!(hits(&events, key), [(0, 1, plain)], "{key}");
        assert_eq!(heat(&arena), adds, "{key}");
        // Never above 100.
        cast_at_heat(&mut arena, 99, key, 1);
        assert_eq!(heat(&arena), 100, "{key}");
    }
}

/// The brand: the next blow sets it off, whichever it is, and only once.
#[test]
fn each_blow_sets_the_brand_off_once() {
    for (key, plain, branded, _) in BLOWS {
        let mut arena = duel(1);
        brand(&mut arena, 1);
        let events = cast(&mut arena, 0, key, 1);
        assert_eq!(hits(&events, key), [(0, 1, branded)], "{key}");
        assert!(!holds(&arena, 1, "searbrand"), "{key} uses it up");
        arena.fighters[1].auras = Default::default();
        set_heat(&mut arena, 0);
        let events = cast(&mut arena, 0, key, 1);
        assert_eq!(hits(&events, key), [(0, 1, plain)], "{key} again");
    }
}

/// Chainsweep burns everyone in front when its target has the brand, and
/// adds its Heat once; behind and beyond 5 m it reaches nobody.
#[test]
fn a_brand_makes_chainsweep_burn_everyone_in_front() {
    let mut arena = duel(3);
    let events = cast(&mut arena, 0, "chainsweep", 1);
    let struck = |events: &[ArenaEvent], damage| {
        let mut found = hits(events, "chainsweep");
        found.sort_unstable();
        assert_eq!(found, [1, 3, 5].map(|enemy| (0, enemy, damage)));
    };
    struck(&events, 1_900);
    assert_eq!(heat(&arena), 10, "once a cast");
    brand(&mut arena, 1);
    let events = cast(&mut arena, 0, "chainsweep", 1);
    struck(&events, 3_400);
    assert!(!holds(&arena, 1, "searbrand"));
    // A brand on another enemy it strikes stays for a later blow.
    brand(&mut arena, 3);
    let events = cast(&mut arena, 0, "chainsweep", 1);
    struck(&events, 1_900);
    arena.fighters[3].position = near(0, 2_000);
    arena.fighters[5].position = near(0, -6_500);
    set_heat(&mut arena, 0);
    let events = cast(&mut arena, 0, "chainsweep", 1);
    assert_eq!(hits(&events, "chainsweep"), [(0, 1, 1_900)]);
}

/// A swing of the hammer does not set the brand off, and it lasts 6 s.
#[test]
fn a_brand_waits_6_seconds_for_a_blow() {
    let mut arena = duel(1);
    brand(&mut arena, 1);
    arena.set_auto_attacks(true);
    arena.step(&[ArenaCommand::Attack {
        actor: 0,
        target: 1,
    }]);
    idle(&mut arena, ticks(6_000) - 2);
    assert!(heat(&arena) > 0, "the hammer swung");
    assert!(holds(&arena, 1, "searbrand"));
    idle(&mut arena, 2);
    assert!(!holds(&arena, 1, "searbrand"));
}

/// A parried blow leaves the brand and adds no Heat; a brand can be
/// dispelled; another Sunwarden's brand is not one's own.
#[test]
fn a_brand_can_be_kept_by_a_parry_dispelled_and_is_ones_own() {
    let mut arena = duel(2);
    brand(&mut arena, 1);
    cast(&mut arena, 1, "test_guard", 1);
    let events = cast(&mut arena, 0, "anvil_blow", 1);
    assert!(hits(&events, "anvil_blow").is_empty(), "{events:?}");
    assert!(holds(&arena, 1, "searbrand"));
    assert_eq!(heat(&arena), 0);
    let events = cast(&mut arena, 3, "test_rinse", 1);
    assert!(dispelled(&events).contains(&(1, spell("searbrand"))));

    let mut arena = duel(2);
    arena.fighters[2] = Combatant::of_class(SUNWARDEN, near(500, 0), 0);
    brand(&mut arena, 1);
    let events = cast(&mut arena, 2, "anvil_blow", 1);
    assert_eq!(hits(&events, "anvil_blow"), [(2, 1, 1_000)]);
    assert!(holds(&arena, 1, "searbrand"));
}

/// Searbrand: only above 60 Heat, and it spends none.
#[test]
fn searbrand_needs_more_than_60_heat_and_spends_none() {
    let mut arena = duel(1);
    set_heat(&mut arena, 60);
    assert!(rejected(&press(&mut arena, 0, "searbrand", 1)).is_some());
    set_heat(&mut arena, 61);
    let events = cast(&mut arena, 0, "searbrand", 1);
    assert_eq!(hits(&events, "searbrand"), [(0, 1, raised(2_800, 12))]);
    assert_eq!(heat(&arena), 61);
    assert_eq!(
        arena.fighters[0].cooldowns[spell("searbrand").index()],
        ticks(8_000) - 1
    );
}

/// Crucible Blow: for 5 s its target takes 10% more from the whole team;
/// the blow itself does not gain from it, and it does not add up.
#[test]
fn crucible_blow_opens_its_target_to_the_team() {
    let mut arena = duel(2);
    cast(&mut arena, 0, "crucible_blow", 1);
    let plain = hits(&cast(&mut arena, 2, "test_cut", 3), "test_cut")[0].2;
    let more = hits(&cast(&mut arena, 2, "test_cut", 1), "test_cut")[0].2;
    assert_eq!(more, raised(plain, 10));
    cast(&mut arena, 0, "crucible_blow", 1);
    let twice = hits(&cast(&mut arena, 2, "test_cut", 1), "test_cut")[0].2;
    assert_eq!(twice, more);
    idle(&mut arena, ticks(5_000));
    let after = hits(&cast(&mut arena, 2, "test_cut", 1), "test_cut")[0].2;
    assert_eq!(after, plain);
}

/// Sundown: only below 30% health, for 30 Heat.
#[test]
fn sundown_finishes_an_enemy_below_30_percent() {
    let mut arena = duel(1);
    let pool = arena.fighters[1].max_health();
    set_heat(&mut arena, 40);
    arena.fighters[1].health = pool * 30 / 100;
    assert!(rejected(&press(&mut arena, 0, "sundown", 1)).is_some());
    arena.fighters[1].health -= 1;
    let events = cast(&mut arena, 0, "sundown", 1);
    assert_eq!(hits(&events, "sundown"), [(0, 1, raised(5_400, 8))]);
    assert_eq!(heat(&arena), 10);
    arena.fighters[1].health = 1_000;
    set_heat(&mut arena, 29);
    arena.fighters[0].cooldowns[spell("sundown").index()] = 0;
    assert!(rejected(&press(&mut arena, 0, "sundown", 1)).is_some());
}

// ---- Heat ----------------------------------------------------------------

#[test]
fn every_10_heat_is_2_percent_more_damage() {
    for (held, percent) in [(0, 0), (9, 0), (10, 2), (59, 10), (80, 16), (100, 20)] {
        let mut arena = duel(1);
        let events = cast_at_heat(&mut arena, held, "anvil_blow", 1);
        assert_eq!(
            hits(&events, "anvil_blow"),
            [(0, 1, raised(1_000, percent))],
            "at {held}"
        );
    }
}

/// Heat falls once no blow has landed for a while. Slagburn's pulses add
/// theirs but do not count as blows; the hammer's swings do.
#[test]
fn heat_falls_when_the_sunwarden_stops_hitting() {
    let mut arena = duel(1);
    cast_at_heat(&mut arena, 70, "anvil_blow", 1);
    assert_eq!(heat(&arena), 78);
    idle(&mut arena, ticks(5_000) - 2);
    assert_eq!(heat(&arena), 78);
    idle(&mut arena, ticks(3_000));
    assert!((48..=58).contains(&heat(&arena)), "{}", heat(&arena));
    // With only Slagburn left burning it falls too: 10 a second, 1 back.
    let mut arena = duel(1);
    cast_at_heat(&mut arena, 70, "slagburn", 1);
    idle(&mut arena, ticks(12_000));
    assert!(heat(&arena) < 30, "{}", heat(&arena));
    // While the hammer swings it only rises.
    let mut arena = duel(1);
    set_heat(&mut arena, 40);
    arena.set_auto_attacks(true);
    arena.step(&[ArenaCommand::Attack {
        actor: 0,
        target: 1,
    }]);
    let events = idle(&mut arena, ticks(12_000));
    let swings = events
        .iter()
        .filter(|event| {
            matches!(
                event,
                ArenaEvent::Hit {
                    actor: 0,
                    source: Source::AutoAttack,
                    ..
                }
            )
        })
        .count() as u32;
    assert!(swings >= 3);
    assert!(heat(&arena) >= 40 + 4 * (swings - 1));
}

/// Above 80 the Sunwarden burns for 1% of its health a second, whatever its
/// damage bonuses, and never to death. At 80 it does not burn.
#[test]
fn above_80_heat_it_burns_but_never_dies_of_it() {
    let mut arena = duel(1);
    let pool = arena.fighters[0].max_health();
    set_heat(&mut arena, 80);
    assert!(pulses(&idle(&mut arena, ticks(3_000)), "overheat").is_empty());
    set_heat(&mut arena, 95);
    let burns = pulses(&idle(&mut arena, ticks(4_000)), "overheat");
    assert!((3..=4).contains(&burns.len()), "{burns:?}");
    assert!(burns.iter().all(|&burn| burn == (0, 0, pool / 100)));
    arena.fighters[0].health = 100;
    for _ in 0..ticks(1_500) {
        set_heat(&mut arena, 95);
        idle(&mut arena, 1);
        assert!(arena.fighters[0].health >= 1);
    }
}

/// Molten Vigil: 12 s in which Heat of 80 or more cannot fall below 80 and
/// does not burn, so the team can be shielded and freed at no loss.
#[test]
fn molten_vigil_holds_heat_at_80_and_stops_the_burn() {
    let mut arena = duel(1);
    set_heat(&mut arena, 95);
    cast(&mut arena, 0, "molten_vigil", 0);
    assert!(pulses(&idle(&mut arena, ticks(3_000)), "overheat").is_empty());
    for key in ["sun_tithe", "unshackle"] {
        cast(&mut arena, 0, key, 0);
        assert_eq!(heat(&arena), 80, "{key}");
    }
    cast(&mut arena, 0, "anvilfall", 1);
    assert_eq!(heat(&arena), 80, "Anvilfall");
    idle(&mut arena, ticks(8_000));
    assert_eq!(heat(&arena), 80, "no decay below it");
    idle(&mut arena, ticks(3_000));
    assert!(heat(&arena) < 80, "over");
    // Heat already lower is not raised.
    let mut arena = duel(1);
    set_heat(&mut arena, 50);
    cast(&mut arena, 0, "molten_vigil", 0);
    assert_eq!(heat(&arena), 50);
}

/// Slagskin: 25% less damage taken for 8 s and 3 Heat for each enemy hit.
#[test]
fn slagskin_lowers_damage_taken_and_every_hit_adds_heat() {
    let mut arena = duel(1);
    let plain = hits(&cast(&mut arena, 1, "test_cut", 0), "test_cut")[0].2;
    assert_eq!(heat(&arena), 0);
    cast(&mut arena, 0, "slagskin", 0);
    let less = hits(&cast(&mut arena, 1, "test_cut", 0), "test_cut")[0].2;
    assert_eq!(less, plain * 75 / 100);
    assert_eq!(heat(&arena), 3);
    // A hit its shield takes whole counts; its own burn does not.
    cast_at_heat(&mut arena, 40, "sun_tithe", 0);
    cast(&mut arena, 1, "test_cut", 0);
    assert_eq!(heat(&arena), 3);
    let mut arena = duel(1);
    set_heat(&mut arena, 90);
    cast(&mut arena, 0, "slagskin", 0);
    assert!(!pulses(&idle(&mut arena, ticks(3_000)), "overheat").is_empty());
    assert_eq!(heat(&arena), 90);
    idle(&mut arena, ticks(5_000));
    assert!(!holds(&arena, 0, "slagskin"));
}

// ---- Slagburn and White Heat -----------------------------------------------

/// Slagburn: 300 a second for 12 s, 30% less healing received, 1 Heat a
/// pulse; one dispel takes both parts (see below).
#[test]
fn slagburn_burns_lowers_healing_and_adds_heat() {
    let mut arena = duel(2);
    arena.fighters[1].health = 10_000;
    let healed = |events: &[ArenaEvent]| {
        events
            .iter()
            .find_map(|event| match *event {
                ArenaEvent::Healed {
                    target: 1, amount, ..
                } => Some(amount),
                _ => None,
            })
            .expect("healed")
    };
    let full = healed(&cast_through(&mut arena, 1, "mend", 1));
    let mut events = cast(&mut arena, 0, "slagburn", 1);
    events.extend(idle(&mut arena, ticks(4_000)));
    assert_eq!(heat(&arena), pulses(&events, "slagburn").len() as u32);
    events.extend(idle(&mut arena, ticks(8_000) + 1));
    let burned = pulses(&events, "slagburn");
    assert_eq!(burned.len(), 12);
    assert!(burned.iter().all(|&(_, _, damage)| damage == 300));
    cast(&mut arena, 0, "slagburn", 1);
    arena.fighters[1].health = 10_000;
    assert_eq!(
        healed(&cast_through(&mut arena, 1, "mend", 1)),
        full * 70 / 100
    );
}

/// A dispel that takes one effect takes the burn and the healing reduction
/// as one debuff: one `Dispelled`, one place of its `max`, one reward.
#[test]
fn one_dispel_takes_all_of_slagburn() {
    // By type: the rinse takes two, so both parts and the brand go.
    let mut arena = duel(2);
    arena.fighters[1].health = 10_000;
    cast(&mut arena, 0, "slagburn", 1);
    cast(&mut arena, 2, "test_brand", 1);
    assert_eq!(arena.fighters[1].auras.len(), 3);
    let events = cast(&mut arena, 3, "test_rinse", 1);
    assert_eq!(dispelled(&events).len(), 2, "{events:?}");
    let rewards = events
        .iter()
        .filter(|event| matches!(event, ArenaEvent::Healed { target: 1, .. }))
        .count();
    assert_eq!(rewards, 2);
    assert!(arena.fighters[1].auras.is_empty());
    // By damage over time: Burn Clean takes one, off an ally burned by the
    // other team's Sunwarden.
    let mut arena = duel(2);
    arena.fighters[1] = Combatant::of_class(SUNWARDEN, near(1_000, 3_000), HALF_TURN);
    cast(&mut arena, 1, "slagburn", 2);
    assert!(arena.fighters[2].auras.healing_taken_percent() < 0);
    let events = cast(&mut arena, 0, "burn_clean", 2);
    assert_eq!(dispelled(&events), [(2, spell("slagburn"))]);
    assert!(!holds(&arena, 2, "slagburn"));
    assert_eq!(arena.fighters[2].auras.healing_taken_percent(), 0);
    assert!(pulses(&idle(&mut arena, ticks(3_000)), "slagburn").is_empty());
}

/// Renewed in its last 3 s it keeps what was left and gives White Heat for
/// certain; earlier it only starts over, and right after it gives nothing.
#[test]
fn renewing_slagburn_in_its_last_seconds_gives_white_heat() {
    let left = |arena: &Arena| {
        arena.fighters[1]
            .auras
            .iter()
            .filter(|aura| aura.spell == spell("slagburn"))
            .map(|aura| aura.remaining_ticks)
            .max()
            .unwrap()
    };
    let mut arena = duel(1);
    cast(&mut arena, 0, "slagburn", 1);
    idle(&mut arena, ticks(6_000));
    cool(&mut arena);
    cast(&mut arena, 0, "slagburn", 1);
    assert!(left(&arena) <= ticks(12_000));
    while left(&arena) > ticks(3_000) {
        idle(&mut arena, 1);
    }
    cool(&mut arena);
    cast(&mut arena, 0, "slagburn", 1);
    assert!(holds(&arena, 0, "white_heat"));
    assert_eq!(left(&arena), ticks(15_000) - 1);
    cool(&mut arena);
    cast(&mut arena, 0, "slagburn", 1);
    assert!(!holds(&arena, 0, "white_heat"), "no second one");
}

/// One in ten of Slagburn's pulses gives White Heat.
#[test]
fn a_tenth_of_slagburns_pulses_give_white_heat() {
    let mut arena = duel(1);
    let (mut count, mut gained) = (0, 0);
    for _ in 0..100 {
        cast(&mut arena, 0, "slagburn", 1);
        for _ in 0..ticks(8_000) {
            arena.fighters[1].health = 30_000;
            cool(&mut arena);
            count += pulses(&idle(&mut arena, 1), "slagburn").len();
            gained += usize::from(holds(&arena, 0, "white_heat"));
        }
    }
    assert!(count >= 700, "{count}");
    let percent = gained * 100 / count;
    assert!((6..=14).contains(&percent), "{gained} of {count}");
}

/// A teammate near falling below 35% gives it too, at most every 20 s.
#[test]
fn a_hurt_teammate_near_gives_white_heat_at_most_every_20_seconds() {
    let mut arena = duel(2);
    let low = arena.fighters[2].max_health() * 35 / 100;
    let fall = |arena: &mut Arena| {
        cool(arena);
        arena.fighters[2].health = low + 200;
        cast(arena, 1, "test_cut", 2);
        holds(arena, 0, "white_heat")
    };
    assert!(fall(&mut arena));
    idle(&mut arena, ticks(10_000));
    assert!(!fall(&mut arena));
    idle(&mut arena, ticks(10_000));
    arena.fighters[2].position = near(0, 20_500);
    arena.fighters[1].position = near(0, 19_000);
    assert!(!fall(&mut arena), "too far");
    arena.fighters[2].position = near(0, 4_000);
    arena.fighters[1].position = near(0, 2_500);
    assert!(fall(&mut arena));
}

/// White Heat: 8 s for one of three: a Searbrand that needs no Heat and no
/// cooldown, a free Sun Tithe or a free Unshackle. Nothing else takes it.
#[test]
fn white_heat_is_spent_on_one_of_three() {
    let flare = |arena: &mut Arena| {
        cast(arena, 0, "slagburn", 1);
        while arena.fighters[1]
            .auras
            .iter()
            .filter(|aura| aura.spell == spell("slagburn"))
            .any(|aura| aura.remaining_ticks > ticks(3_000))
        {
            idle(arena, 1);
        }
        cool(arena);
        cast(arena, 0, "slagburn", 1);
        set_heat(arena, 0);
        assert!(holds(arena, 0, "white_heat"));
    };
    let mut arena = duel(1);
    flare(&mut arena);
    arena.fighters[0].cooldowns[spell("searbrand").index()] = ticks(5_000);
    cast(&mut arena, 0, "anvil_blow", 1);
    assert!(holds(&arena, 0, "white_heat"), "not by another spell");
    set_heat(&mut arena, 0);
    let events = press(&mut arena, 0, "searbrand", 1);
    assert_eq!(hits(&events, "searbrand"), [(0, 1, 2_800)]);
    assert!(!holds(&arena, 0, "white_heat"));
    assert!(rejected(&press(&mut arena, 0, "sun_tithe", 0)).is_some());
    for (free, other) in [("sun_tithe", "unshackle"), ("unshackle", "sun_tithe")] {
        let mut arena = duel(1);
        flare(&mut arena);
        let events = press(&mut arena, 0, free, 0);
        assert_eq!(rejected(&events), None, "{free}");
        assert_eq!(heat(&arena), 0);
        assert!(!holds(&arena, 0, "white_heat"));
        assert!(rejected(&press(&mut arena, 0, other, 0)).is_some());
        set_heat(&mut arena, 50);
        assert!(rejected(&press(&mut arena, 0, "searbrand", 1)).is_some());
    }
    // Unused, it is over after 8 s.
    let mut arena = duel(1);
    flare(&mut arena);
    arena.fighters[1].auras = Default::default();
    idle(&mut arena, ticks(8_000));
    assert!(!holds(&arena, 0, "white_heat"));
}

// ---- Tempering -------------------------------------------------------------

/// Above 80 and a vent within 5 s: one level, 5% more damage and larger
/// shields, for good, up to five. Each overheating tempers once.
#[test]
fn each_overheating_vented_in_time_tempers_once() {
    let mut arena = duel(1);
    for level in 1..=6u32 {
        set_heat(&mut arena, 78);
        idle(&mut arena, 1);
        cast(&mut arena, 0, "anvil_blow", 1);
        assert_eq!(heat(&arena), 86);
        cast(&mut arena, 0, "unshackle", 0);
        assert_eq!(tempered(&arena), level.min(5));
        // A second vent of the same overheating adds nothing.
        set_heat(&mut arena, 60);
        cast(&mut arena, 0, "sun_tithe", 0);
        assert_eq!(tempered(&arena), level.min(5));
        let shield = shield_of(&arena, 0, "sun_tithe");
        assert_eq!(
            shield,
            raised(4_500, 5 * (level - 1).min(5).max(tempered(&arena)))
        );
        arena.fighters[1].auras = Default::default();
        set_heat(&mut arena, 0);
        let events = cast(&mut arena, 0, "anvil_blow", 1);
        assert_eq!(
            hits(&events, "anvil_blow"),
            [(0, 1, raised(1_000, 5 * level.min(5)))]
        );
    }
}

/// Too late, never above 80, or for free: no level. Every vent counts.
#[test]
fn only_a_real_vent_within_5_seconds_tempers() {
    let heated = |arena: &mut Arena| {
        set_heat(arena, 78);
        idle(arena, 1);
        cast(arena, 0, "anvil_blow", 1);
        assert_eq!(heat(arena), 86);
    };
    for key in ["sundown", "sun_tithe", "unshackle", "anvilfall"] {
        let mut arena = duel(1);
        arena.fighters[1].health = 8_000;
        heated(&mut arena);
        let target = usize::from(["sundown", "anvilfall"].contains(&key));
        cast(&mut arena, 0, key, target);
        assert_eq!(tempered(&arena), 1, "{key}");
    }
    let mut arena = duel(1);
    heated(&mut arena);
    idle(&mut arena, ticks(5_000));
    cast(&mut arena, 0, "unshackle", 0);
    assert_eq!(tempered(&arena), 0, "too late");
    let mut arena = duel(1);
    set_heat(&mut arena, 80);
    idle(&mut arena, 2);
    cast(&mut arena, 0, "unshackle", 0);
    assert_eq!(tempered(&arena), 0, "never above 80");
    // White Heat's free vent takes no Heat, so it tempers nothing.
    let mut arena = duel(2);
    let low = arena.fighters[2].max_health() * 35 / 100;
    arena.fighters[2].health = low + 200;
    cast(&mut arena, 1, "test_cut", 2);
    assert!(holds(&arena, 0, "white_heat"));
    heated(&mut arena);
    press(&mut arena, 0, "unshackle", 0);
    assert_eq!(heat(&arena), 86);
    assert_eq!(tempered(&arena), 0, "free");
    cast(&mut arena, 0, "unshackle", 0);
    assert_eq!(tempered(&arena), 1, "paid");
}

/// 100 Heat cracks it: two levels, once each time 100 is reached.
#[test]
fn reaching_100_heat_cracks_tempering() {
    let mut arena = duel(1);
    for _ in 0..3 {
        set_heat(&mut arena, 78);
        idle(&mut arena, 1);
        cast(&mut arena, 0, "anvil_blow", 1);
        cast(&mut arena, 0, "unshackle", 0);
    }
    assert_eq!(tempered(&arena), 3);
    set_heat(&mut arena, 95);
    cast(&mut arena, 0, "anvil_blow", 1);
    assert_eq!(heat(&arena), 100);
    assert_eq!(tempered(&arena), 1);
    cast(&mut arena, 0, "anvil_blow", 1);
    assert_eq!(tempered(&arena), 1, "held there it cracks no more");
}

// ---- The team, control and defense -------------------------------------------

/// Sun Tithe: 4,500 for 40 Heat, 6,750 from above 80, on itself or an ally.
/// Two never add up: the later takes the place of the earlier.
#[test]
fn sun_tithe_shields_more_from_above_80_and_never_twice() {
    for target in [0, 2] {
        let mut arena = duel(2);
        cast_at_heat(&mut arena, 80, "sun_tithe", target);
        assert_eq!(heat(&arena), 40);
        assert_eq!(shield_of(&arena, target, "sun_tithe"), 4_500);
        cast_at_heat(&mut arena, 81, "sun_tithe", target);
        assert_eq!(heat(&arena), 41);
        assert_eq!(shield_of(&arena, target, "sun_tithe"), 6_750);
        cast_at_heat(&mut arena, 50, "sun_tithe", target);
        assert_eq!(shield_of(&arena, target, "sun_tithe"), 4_500);
        cast(&mut arena, 1, "test_cut", target);
        assert_eq!(shield_of(&arena, target, "sun_tithe"), 3_500);
        idle(&mut arena, ticks(8_000));
        assert!(!holds(&arena, target, "sun_tithe"));
    }
    let mut arena = duel(1);
    set_heat(&mut arena, 39);
    assert!(rejected(&press(&mut arena, 0, "sun_tithe", 0)).is_some());
}

/// Unshackle: frees from roots and slows, blocks new ones for 5 s, and from
/// above 80 Heat quickens by 30%.
#[test]
fn unshackle_frees_and_from_above_80_quickens() {
    for (held, target, quick) in [(80, 2, false), (81, 2, true), (81, 0, true)] {
        let mut arena = duel(2);
        cast(&mut arena, 1, "test_pin", target);
        assert!(arena.fighters[target].auras.snared());
        cast_at_heat(&mut arena, held, "unshackle", target);
        assert_eq!(heat(&arena), held - 30);
        assert!(!arena.fighters[target].auras.snared());
        cast(&mut arena, 1, "test_pin", target);
        assert!(!arena.fighters[target].auras.snared(), "new ones blocked");
        let faster = arena.fighters[target]
            .auras
            .iter()
            .filter_map(|aura| aura.spec())
            .any(|spec| matches!(spec.effect, crate::auras::AuraEffect::MovementSpeed(30)));
        assert_eq!(faster, quick, "at {held}");
        idle(&mut arena, ticks(5_000));
        cast(&mut arena, 1, "test_pin", target);
        assert!(arena.fighters[target].auras.snared(), "5 s only");
    }
}

/// Anvilfall: a 6 s stun for all the Heat held, 50 at least.
#[test]
fn anvilfall_stuns_for_6_seconds_and_spends_all_heat() {
    let mut arena = duel(1);
    set_heat(&mut arena, 49);
    assert!(rejected(&press(&mut arena, 0, "anvilfall", 1)).is_some());
    let events = cast_at_heat(&mut arena, 77, "anvilfall", 1);
    assert_eq!(
        controls(&events, "anvilfall"),
        [(1, Control::Stun, ticks(6_000))]
    );
    assert!(hits(&events, "anvilfall").is_empty());
    assert_eq!(heat(&arena), 0);
}

/// Long Shadow: 12 s, 40% slower, only while running away.
#[test]
fn long_shadow_slows_only_an_enemy_running_away() {
    let mut arena = duel(1);
    let stride = |arena: &Arena, z: i16, facing: u16| {
        let mut arena = arena.clone();
        let from = arena.fighters[1].position;
        arena.step(&[
            ArenaCommand::Face { actor: 1, facing },
            ArenaCommand::Move { actor: 1, x: 0, z },
        ]);
        from.distance_squared(arena.fighters[1].position).isqrt()
    };
    let (away, toward) = ((-1_000, 0), (1_000, HALF_TURN));
    arena.fighters[1].position = near(0, -6_000);
    let full = stride(&arena, away.0, away.1);
    cast(&mut arena, 0, "long_shadow", 1);
    assert!((stride(&arena, away.0, away.1) - full * 60 / 100).abs() <= 1);
    assert_eq!(stride(&arena, toward.0, toward.1), full);
    idle(&mut arena, ticks(12_000));
    assert_eq!(stride(&arena, away.0, away.1), full);
}

/// Burn Clean: one damage over time off itself or an ally, a bleed too.
#[test]
fn burn_clean_takes_one_damage_over_time_from_itself_or_an_ally() {
    for target in [0, 2] {
        for only in ["test_venom", "test_gash"] {
            let mut arena = duel(2);
            cast(&mut arena, 1, only, target);
            let events = cast(&mut arena, 0, "burn_clean", target);
            assert_eq!(dispelled(&events), [(target, spell(only))]);
        }
        let mut arena = duel(2);
        cast(&mut arena, 1, "test_venom", target);
        cast(&mut arena, 1, "test_gash", target);
        let events = cast(&mut arena, 0, "burn_clean", target);
        assert_eq!(dispelled(&events).len(), 1, "one only: {events:?}");
    }
}

// ---- The kit as a whole ------------------------------------------------------

/// Every ability whose use the kit names (not the shared Break Free, not
/// the passives' hidden abilities), with a target for a duel of two.
fn every_ability() -> Vec<(SpellId, usize)> {
    let shared: Vec<SpellId> = crate::data::CombatData::embedded().shared().collect();
    class_kit(SUNWARDEN)
        .spells
        .iter()
        .filter(|id| !shared.contains(id))
        .filter(|id| id.spell().spell_type != crate::spells::SpellType::Passive)
        .map(|&id| {
            let own = matches!(
                id.spell().target,
                SpellTarget::SelfTarget | SpellTarget::Friendly
            );
            (id, usize::from(!own))
        })
        .collect()
}

/// Fourteen spells, all instant, and none that pulls, leaps or interrupts.
#[test]
fn the_kit_is_fourteen_instant_spells_without_a_gap_closer_or_interrupt() {
    let all = every_ability();
    assert_eq!(all.len(), 14);
    for (id, _) in all {
        let def = id.spell();
        assert_eq!(def.cast_ticks, 0, "{}", def.name);
        assert!(
            !def.effects.iter().any(|effect| matches!(
                effect,
                SpellEffect::SelfMove { .. }
                    | SpellEffect::Pull { .. }
                    | SpellEffect::Knockback { .. }
                    | SpellEffect::Teleport { .. }
                    | SpellEffect::TeleportTarget { .. }
                    | SpellEffect::Swap { .. }
                    | SpellEffect::Interrupt { .. }
            )),
            "{}",
            def.name
        );
    }
}

/// A disarm stops every Weapon ability and no Radiant one, a silence every
/// Radiant one and no Weapon one.
#[test]
fn disarm_stops_every_weapon_ability_and_silence_every_radiant_one() {
    let school = |name| Some(crate::schools::School::named(name));
    for (hindrance, stops, by) in [
        ("wrench", Rejection::Disarmed, "Weapon"),
        ("hush", Rejection::Silenced, "Radiant"),
    ] {
        let mut arena = duel(2);
        arena.fighters[1] = Combatant::of_class(Class::Test, near(0, -1_500), HALF_TURN);
        cast(&mut arena, 1, hindrance, 0);
        set_heat(&mut arena, 100);
        arena.fighters[1].health = 1_000;
        arena.fighters[0].gcd_remaining = 0;
        for (id, target) in every_ability() {
            let def = id.spell();
            assert_eq!(def.school == school("Weapon"), def.weapon, "{}", def.name);
            assert!(def.weapon || def.school == school("Radiant"));
            let expected = if def.school == school(by) {
                Err(stops)
            } else {
                Ok(())
            };
            assert_eq!(
                arena.can_cast(0, id, Some(target)),
                expected,
                "{hindrance}: {}",
                def.name
            );
        }
    }
}

/// What a Radiant spell leaves is Magic; what a blow leaves is never dispelled, except Crucible Blow's
/// Radiant debuff; what the passives give is never dispelled.
#[test]
fn radiant_effects_are_magic_and_weapon_effects_undispellable() {
    use crate::dispel::DispelType;
    let mut checked = 0;
    for &id in &class_kit(SUNWARDEN).spells {
        let def = id.spell();
        let passive = def.spell_type == crate::spells::SpellType::Passive;
        for leaf in 0..def.leaves().len() as u8 {
            if crate::auras::aura_spec(id, leaf).is_none() {
                continue;
            }
            let magic = !passive && (!def.weapon || id == spell("crucible_blow"));
            let expected = if magic {
                DispelType::Magic
            } else {
                DispelType::Undispellable
            };
            if crate::data::CombatData::embedded()
                .shared()
                .any(|of| of == id)
            {
                continue;
            }
            assert_eq!(def.dispel_of(leaf), Some(expected), "{} {leaf}", def.name);
            checked += 1;
        }
    }
    assert!(checked > 10, "{checked}");
    let mut arena = duel(1);
    cast(&mut arena, 0, "slagskin", 0);
    let events = cast(&mut arena, 1, "test_lye", 0);
    assert_eq!(dispelled(&events), [(0, spell("slagskin"))]);
}

/// A match in the middle of it all restores and replays the same.
#[test]
fn the_kit_replays_from_any_state() {
    let mut arena = duel(2);
    cast(&mut arena, 0, "slagburn", 1);
    cast_at_heat(&mut arena, 78, "crucible_blow", 1);
    cast(&mut arena, 0, "sun_tithe", 2);
    cast_at_heat(&mut arena, 90, "searbrand", 1);
    cast(&mut arena, 0, "long_shadow", 3);
    let mut a = arena.clone();
    let mut b = Arena::restore(fixture(), a.tick(), a.fighters.clone(), None)
        .expect("a state the rules reach is valid");
    b.set_auto_attacks(false);
    for _ in 0..ticks(15_000) {
        assert_eq!(a.step(&[]), b.step(&[]));
        assert_eq!(a.state_hash(), b.state_hash());
    }
}
