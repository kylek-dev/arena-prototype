//! Telegraphs and ground zones in matches (ADR 0102): a telegraph acts
//! exactly its delay after it lands, on the units inside it then; a zone
//! holds at most its cap of units of its side, fires its rules on enter,
//! first entry (once per cast), inside (an aura kept full and taken off on
//! leaving), on its interval and at its end, each rule on its own side;
//! a new cast replaces the old area; zones outlive their caster; the state
//! replays, restores and validates. Times, radii and caps come from the
//! data, so retuning keeps them true.

use super::*;
use crate::map::fixture;
use crate::zones::{MAX_FIGHTER_AREAS, Phase, Stage};

/// A `team_size` match whose first fighter plays the melee fixture (the
/// zone spells) and the rest the test class, auto attacks off and everyone
/// parked away from the middle of the floor.
fn arena(team_size: usize) -> Arena {
    let classes: Vec<Class> = (0..team_size * 2)
        .map(|actor| {
            if actor == 0 {
                Class::TestMelee
            } else {
                Class::Test
            }
        })
        .collect();
    let mut arena = Arena::seated(fixture(), &classes).unwrap();
    arena.set_auto_attacks(false);
    for (actor, fighter) in arena.fighters.iter_mut().enumerate() {
        fighter.position = Position {
            x: 45_000,
            z: -30_000 + actor as i32 * 3_000,
        };
    }
    arena
}

const POINT: Position = Position { x: 10_000, z: 0 };

fn at(x: i32, z: i32) -> Position {
    Position { x, z }
}

fn put(arena: &mut Arena, actor: usize, at: Position) {
    arena.fighters[actor].position = at;
}

/// Inside the circle of `spell` at [`POINT`], `offset` mm east of its centre.
fn inside(offset: i32) -> Position {
    at(POINT.x + offset, POINT.z)
}

/// Well outside every fixture's circle at [`POINT`].
fn outside(row: i32) -> Position {
    at(POINT.x, POINT.z + 15_000 + row * 1_000)
}

fn area_of(spell: &str) -> &'static crate::area::Area {
    SpellId::named(spell).spell().area.as_ref().unwrap()
}

fn zone_of(spell: &str) -> &'static crate::zones::Zone {
    area_of(spell).zone.as_ref().unwrap()
}

fn radius(spell: &str) -> i32 {
    i32::try_from(SpellId::named(spell).ground_radius().unwrap()).unwrap()
}

/// `actor` casts the ground `spell` at [`POINT`] now, its cooldown and GCD
/// cleared first; this tick's events.
fn cast(arena: &mut Arena, actor: usize, spell: &str) -> Vec<ArenaEvent> {
    let spell = SpellId::named(spell);
    let fighter = &mut arena.fighters[actor];
    fighter.gcd_remaining = 0;
    fighter.cooldowns[spell.index()] = 0;
    let events = arena.step(&[ArenaCommand::CastAt {
        actor,
        spell,
        point: POINT,
    }]);
    assert!(
        events
            .iter()
            .all(|event| !matches!(event, ArenaEvent::Rejected { .. })),
        "{events:?}"
    );
    events
}

fn idle(arena: &mut Arena) -> Vec<ArenaEvent> {
    arena.step(&[])
}

/// `(target, source)` of every hit of `spell`, in event order.
fn hits(events: &[ArenaEvent], spell: &str) -> Vec<(usize, Source)> {
    let spell = SpellId::named(spell);
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit { target, source, .. } if source.spell() == Some(spell) => {
                Some((target, source))
            }
            _ => None,
        })
        .collect()
}

fn heals(events: &[ArenaEvent], spell: &str) -> Vec<(usize, Source)> {
    let spell = SpellId::named(spell);
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Healed { target, source, .. } if source.spell() == Some(spell) => {
                Some((target, source))
            }
            _ => None,
        })
        .collect()
}

/// `(target, effect)` of every aura of `spell` applied, in event order.
fn applied(events: &[ArenaEvent], spell: &str) -> Vec<(usize, u8)> {
    let spell = SpellId::named(spell);
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::AuraApplied {
                target,
                spell: of,
                effect,
                ..
            } if of == spell => Some((target, effect)),
            _ => None,
        })
        .collect()
}

fn removed(events: &[ArenaEvent], spell: &str) -> Vec<(usize, u8)> {
    let spell = SpellId::named(spell);
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::AuraRemoved {
                target,
                spell: of,
                effect,
                reason: AuraRemoval::Expired,
                ..
            } if of == spell => Some((target, effect)),
            _ => None,
        })
        .collect()
}

fn refreshed(events: &[ArenaEvent]) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, ArenaEvent::AuraRefreshed { .. }))
        .count()
}

/// The aura index of the first effect of `spell`'s zone rules for `when`
/// (and `side`, if given).
fn leaf(spell: &str, when: crate::zones::Trigger, side: Option<crate::area::Side>) -> u8 {
    zone_of(spell)
        .rules
        .iter()
        .find(|rule| rule.when == when && side.is_none_or(|side| rule.affects == side))
        .map(|rule| rule.first_leaf as u8)
        .unwrap()
}

fn holds(arena: &Arena, actor: usize, spell: &str, effect: u8) -> Option<u32> {
    let spell = SpellId::named(spell);
    arena.fighters[actor]
        .auras
        .iter()
        .find(|aura| aura.spell == spell && aura.effect == effect)
        .map(|aura| aura.remaining_ticks)
}

#[test]
fn the_fixtures_are_telegraphs_and_zones_of_the_melee_fixture_only() {
    let kit = &class_kit(Class::TestMelee).spells;
    let lingering = kit.iter().filter(|spell| {
        spell
            .spell()
            .area
            .as_ref()
            .is_some_and(crate::area::Area::lingers)
    });
    // A fixture may hold more than a fighter holds at once (ADR 0111): its
    // oldest area gives way.
    assert!(lingering.count() > MAX_FIGHTER_AREAS);
    for class in Class::ALL
        .into_iter()
        .filter(|&class| class != Class::TestMelee)
    {
        let held = class_kit(class)
            .spells
            .iter()
            .filter(|spell| {
                spell
                    .spell()
                    .area
                    .as_ref()
                    .is_some_and(crate::area::Area::lingers)
            })
            .count();
        assert!(held <= MAX_FIGHTER_AREAS, "{class:?}");
    }
    for spell in [
        "test_ground_flare",
        "test_ground_mire",
        "test_ground_font",
        "test_ground_eddy",
    ] {
        let id = SpellId::named(spell);
        assert!(id.spell().area.as_ref().unwrap().lingers(), "{spell}");
        assert!(kit.contains(&id), "{spell}");
        assert!(!class_kit(Class::Test).spells.contains(&id), "{spell}");
    }
    assert!(area_of("test_ground_flare").zone.is_none());
    assert!(area_of("test_ground_flare").delay_ticks > 0);
    assert!(area_of("test_ground_mire").delay_ticks > 0);
    assert_eq!(area_of("test_ground_font").delay_ticks, 0);
}

#[test]
fn a_telegraph_acts_exactly_its_delay_later_on_whoever_is_inside_then() {
    let mut arena = arena(2);
    let delay = area_of("test_ground_flare").delay_ticks;
    let warn = area_of("test_ground_flare").warn_ticks;
    assert!(delay > warn && warn > 0);
    put(&mut arena, 0, at(0, 0));
    put(&mut arena, 1, inside(0));
    put(&mut arena, 3, outside(0));
    let events = cast(&mut arena, 0, "test_ground_flare");
    // Nothing lands now: the marker is put down, centred on the point.
    assert_eq!(hits(&events, "test_ground_flare"), []);
    let marker = arena.fighters[0].areas[0];
    assert_eq!(marker.stage, Stage::Telegraph);
    assert_eq!(marker.centre, POINT);
    assert_eq!(marker.remaining_ticks, delay);
    assert_eq!(marker.phase(), Phase::Telegraph);
    assert!(arena.fighters[0].is_valid(4));
    for step in 1..delay {
        let events = idle(&mut arena);
        assert_eq!(hits(&events, "test_ground_flare"), [], "tick {step}");
        let marker = arena.fighters[0].areas[0];
        assert_eq!(marker.remaining_ticks, delay - step);
        // Its last `warn` ticks are the warning phase.
        let phase = if delay - step <= warn {
            Phase::Warning
        } else {
            Phase::Telegraph
        };
        assert_eq!(marker.phase(), phase, "tick {step}");
    }
    // The units inside as it acts, not as it was cast: 1 stepped out and 3
    // stepped in.
    put(&mut arena, 1, outside(1));
    put(&mut arena, 3, inside(radius("test_ground_flare")));
    let events = idle(&mut arena);
    assert!(events.contains(&ArenaEvent::AreaResolved {
        actor: 0,
        spell: SpellId::named("test_ground_flare"),
    }));
    assert_eq!(
        hits(&events, "test_ground_flare"),
        [(3, Source::Spell(SpellId::named("test_ground_flare")))]
    );
    // A telegraph without a zone is gone once it acts.
    assert!(arena.fighters[0].areas.is_empty());
    assert_eq!(hits(&idle(&mut arena), "test_ground_flare"), []);
}

#[test]
fn a_telegraph_outlives_its_caster_and_its_marker_is_fixed() {
    let mut arena = arena(2);
    let delay = area_of("test_ground_flare").delay_ticks;
    put(&mut arena, 0, at(0, 0));
    put(&mut arena, 1, inside(0));
    cast(&mut arena, 0, "test_ground_flare");
    // The caster walks away and falls; the marker stays where it landed.
    put(&mut arena, 0, at(-20_000, 0));
    arena.fighters[0].health = 0;
    arena.fighters[0].auras.clear();
    for _ in 1..delay {
        idle(&mut arena);
        assert_eq!(arena.fighters[0].areas[0].centre, POINT);
    }
    assert_eq!(
        hits(&idle(&mut arena), "test_ground_flare")
            .iter()
            .map(|(target, _)| *target)
            .collect::<Vec<_>>(),
        [1]
    );
}

#[test]
fn a_telegraph_becomes_its_zone_and_each_rule_reaches_its_own_side() {
    use crate::area::Side;
    use crate::zones::Trigger;
    let mut arena = arena(2);
    let spell = "test_ground_mire";
    let delay = area_of(spell).delay_ticks;
    let zone = zone_of(spell);
    let slow = leaf(spell, Trigger::Inside, Some(Side::Enemies));
    let ward = leaf(spell, Trigger::Inside, Some(Side::Allies));
    let slow_ticks = zone
        .rules
        .iter()
        .find(|r| r.affects == Side::Enemies)
        .unwrap()
        .effects[0]
        .aura_duration()
        .unwrap();
    put(&mut arena, 0, at(0, 0));
    put(&mut arena, 1, inside(1_000));
    put(&mut arena, 2, inside(0));
    put(&mut arena, 3, outside(0));
    cast(&mut arena, 0, spell);
    for _ in 1..delay {
        assert_eq!(applied(&idle(&mut arena), spell), []);
    }
    // The delay ends: it acts (no effects of its own) and becomes the zone.
    let events = idle(&mut arena);
    assert!(events.contains(&ArenaEvent::AreaResolved {
        actor: 0,
        spell: SpellId::named(spell),
    }));
    let area = arena.fighters[0].areas[0];
    assert_eq!(
        (area.stage, area.remaining_ticks),
        (Stage::Zone, zone.duration_ticks)
    );
    // Its first tick: the enemy takes the slow, the ally the ward; never
    // the other way round.
    let events = idle(&mut arena);
    assert_eq!(applied(&events, spell), [(2, ward), (1, slow)]);
    assert!(arena.fighters[0].areas[0].holds(1) && arena.fighters[0].areas[0].holds(2));
    // Kept from running out while inside, quietly (no refresh events),
    // started over once half its time has gone.
    let mut lowest = slow_ticks;
    for _ in 0..slow_ticks {
        let events = idle(&mut arena);
        assert_eq!(refreshed(&events), 0);
        assert_eq!(applied(&events, spell), []);
        let left = holds(&arena, 1, spell, slow).unwrap();
        assert!(left >= slow_ticks / 2, "{left}");
        lowest = lowest.min(left);
    }
    assert!(lowest < slow_ticks - 1);
    // The enemy walks out: its slow ends at once (no linger); the ally's
    // ward stays.
    put(&mut arena, 1, outside(1));
    let events = idle(&mut arena);
    assert_eq!(removed(&events, spell), [(1, slow)]);
    assert_eq!(holds(&arena, 1, spell, slow), None);
    assert!(holds(&arena, 2, spell, ward).is_some());
    // And back in: applied again.
    put(&mut arena, 1, inside(500));
    assert_eq!(applied(&idle(&mut arena), spell), [(1, slow)]);
    // The zone lasts exactly its duration from when the telegraph acted,
    // then takes its auras with it.
    let elapsed = 1 + slow_ticks + 1 + 1;
    for _ in (elapsed + 1)..zone.duration_ticks {
        assert!(!arena.fighters[0].areas.is_empty());
        idle(&mut arena);
    }
    assert_eq!(arena.fighters[0].areas.len(), 1);
    let events = idle(&mut arena);
    assert!(arena.fighters[0].areas.is_empty());
    let mut gone = removed(&events, spell);
    gone.sort_unstable();
    assert_eq!(gone, [(1, slow), (2, ward)]);
}

#[test]
fn a_zone_holds_at_most_its_cap_nearest_first() {
    let mut arena = arena(3);
    let spell = "test_ground_mire";
    let cap = usize::from(area_of(spell).max_targets);
    assert!(cap < 5);
    put(&mut arena, 0, at(0, 0));
    // Five units inside (both sides count together in a `Both` zone).
    for (actor, offset) in [(1, 400), (2, 100), (3, 300), (4, 200), (5, 500)] {
        put(&mut arena, actor, inside(offset));
    }
    cast(&mut arena, 0, spell);
    for _ in 0..=area_of(spell).delay_ticks {
        idle(&mut arena);
    }
    let area = arena.fighters[0].areas[0];
    let nearest: Vec<usize> = [2, 4, 3, 1, 5].into_iter().take(cap).collect();
    let mut held: Vec<usize> = (0..6).filter(|&actor| area.holds(actor)).collect();
    held.sort_unstable();
    let mut expected = nearest.clone();
    expected.sort_unstable();
    assert_eq!(held, expected);
    // Nearest re-picks every tick: the farthest unit closer than a holder
    // takes its slot.
    put(&mut arena, 5, inside(0));
    idle(&mut arena);
    let area = arena.fighters[0].areas[0];
    assert!(area.holds(5));
    assert_eq!(area.holders.count_ones() as usize, cap);
}

#[test]
fn a_heal_zone_heals_its_allies_on_its_interval_only() {
    let mut arena = arena(2);
    let spell = "test_ground_font";
    let zone = zone_of(spell);
    let interval = zone.interval_ticks;
    assert!(interval > 0 && zone.duration_ticks.is_multiple_of(interval));
    put(&mut arena, 0, inside(500));
    put(&mut arena, 2, inside(0));
    put(&mut arena, 1, inside(200));
    for fighter in &mut arena.fighters {
        fighter.health = fighter.max_health() / 2;
    }
    cast(&mut arena, 0, spell);
    let mut pulses = Vec::new();
    for tick in 1..=zone.duration_ticks + 2 {
        for (target, source) in heals(&idle(&mut arena), spell) {
            assert_eq!(source, Source::Periodic(SpellId::named(spell)));
            pulses.push((tick, target));
        }
    }
    // Each ally (the caster included) every interval from the zone's
    // start, the last on its final tick; never the enemy.
    let expected: Vec<(u32, usize)> = (1..=zone.duration_ticks / interval)
        .flat_map(|pulse| [(pulse * interval, 2), (pulse * interval, 0)])
        .collect();
    assert_eq!(pulses, expected);
    assert!(arena.fighters[0].areas.is_empty());
}

#[test]
fn a_zone_outlives_its_fallen_caster() {
    let mut arena = arena(2);
    let spell = "test_ground_font";
    let interval = zone_of(spell).interval_ticks;
    put(&mut arena, 0, inside(500));
    put(&mut arena, 2, inside(0));
    arena.fighters[2].health = 1;
    cast(&mut arena, 0, spell);
    arena.fighters[0].health = 0;
    arena.fighters[0].auras.clear();
    let mut healed = Vec::new();
    for _ in 0..interval {
        healed.extend(heals(&idle(&mut arena), spell));
    }
    assert_eq!(
        healed,
        [(2, Source::Periodic(SpellId::named(spell)))],
        "the fallen caster is not healed, its ally is"
    );
}

#[test]
fn first_in_slots_fill_free_and_fire_once_per_cast_and_at_the_end() {
    use crate::zones::Trigger;
    let mut arena = arena(3);
    let spell = "test_ground_eddy";
    let id = SpellId::named(spell);
    let zone = zone_of(spell);
    let cap = usize::from(area_of(spell).max_targets);
    assert_eq!(cap, 2, "the fixture has two slots");
    let slow = leaf(spell, Trigger::Inside, None);
    let root = leaf(spell, Trigger::FirstEnter, None);
    put(&mut arena, 0, at(0, 0));
    put(&mut arena, 1, inside(3_000));
    put(&mut arena, 3, inside(-3_000));
    put(&mut arena, 5, outside(0));
    cast(&mut arena, 0, spell);
    // The first tick: 1 and 3 take the slots, each slowed and rooted once.
    let events = idle(&mut arena);
    let mut landed = applied(&events, spell);
    landed.sort_unstable();
    let mut expected = vec![(1, slow), (1, root), (3, slow), (3, root)];
    expected.sort_unstable();
    assert_eq!(landed, expected);
    // 5 steps onto the centre: nearer, but the slots are taken.
    put(&mut arena, 5, inside(0));
    assert_eq!(applied(&idle(&mut arena), spell), []);
    assert!(!arena.fighters[0].areas[0].holds(5));
    // 1 leaves: its slot goes to 5; 1's slow lingers (no removal).
    put(&mut arena, 1, outside(1));
    let events = idle(&mut arena);
    assert_eq!(removed(&events, spell), []);
    let mut landed = applied(&events, spell);
    landed.sort_unstable();
    assert_eq!(landed, [(5, slow), (5, root)]);
    assert!(holds(&arena, 1, spell, slow).is_some());
    // 1 comes back with the slots full: nothing. 3 leaves: 1 takes its
    // slot, slowed again but not rooted again (once per cast).
    put(&mut arena, 1, inside(4_000));
    assert_eq!(applied(&idle(&mut arena), spell), []);
    put(&mut arena, 3, outside(2));
    let events = idle(&mut arena);
    assert!(
        applied(&events, spell)
            .iter()
            .all(|&(target, effect)| target == 1 && effect == slow)
    );
    assert!(arena.fighters[0].areas[0].holds(1));
    // At its end, its end rule hits the holders (1 and 5), as the spell's
    // own hits.
    let mut end = Vec::new();
    for _ in 0..zone.duration_ticks {
        let events = idle(&mut arena);
        if !hits(&events, spell).is_empty() {
            end = hits(&events, spell);
            assert!(arena.fighters[0].areas.is_empty());
            break;
        }
    }
    end.sort_unstable_by_key(|(target, _)| *target);
    assert_eq!(end, [(1, Source::Spell(id)), (5, Source::Spell(id))]);
}

#[test]
fn a_new_cast_replaces_the_old_area_and_zone_crowd_control_diminishes_per_unit() {
    use crate::zones::Trigger;
    let mut arena = arena(2);
    let spell = "test_ground_eddy";
    let root = leaf(spell, Trigger::FirstEnter, None);
    let full = zone_of(spell)
        .rules
        .iter()
        .find(|rule| rule.when == Trigger::FirstEnter)
        .unwrap()
        .effects[0]
        .aura_duration()
        .unwrap();
    let rules = crate::data::CombatData::embedded().rules();
    put(&mut arena, 0, at(0, 0));
    put(&mut arena, 1, inside(0));
    put(&mut arena, 3, inside(1_000));
    cast(&mut arena, 0, spell);
    let controls = |events: &[ArenaEvent]| -> Vec<(usize, u32)> {
        events
            .iter()
            .filter_map(|event| match *event {
                ArenaEvent::ControlApplied {
                    target,
                    duration_ticks,
                    ..
                } => Some((target, duration_ticks)),
                _ => None,
            })
            .collect()
    };
    let first = controls(&idle(&mut arena));
    assert_eq!(first, [(1, full), (3, full)]);
    // 3 walks out and its diminishing returns reset; both roots run out
    // (a refresh never shortens a root still running).
    put(&mut arena, 3, outside(0));
    for _ in 0..full {
        idle(&mut arena);
    }
    assert_eq!(holds(&arena, 1, spell, root), None);
    arena.fighters[3].diminishing.clear();
    // A new cast replaces the zone (one per spell per caster): the old
    // holders' non-lingering auras would go, the slow lingers.
    cast(&mut arena, 0, spell);
    assert_eq!(arena.fighters[0].areas.len(), 1);
    assert_eq!(
        arena.fighters[0].areas[0].remaining_ticks,
        zone_of(spell).duration_ticks
    );
    put(&mut arena, 3, inside(1_000));
    let second = controls(&idle(&mut arena));
    // Each unit has its own diminishing returns: 1's second root is
    // diminished, 3's (reset) is full. The new cast's first entry counts
    // again: entries are once per cast.
    let diminished = crate::formulas::cc_duration_ticks(rules, full, 1);
    assert!(diminished < full);
    let mut second = second;
    second.sort_unstable();
    assert_eq!(second, [(1, diminished), (3, full)]);
    assert!(holds(&arena, 1, spell, root).is_some());
}

#[test]
fn a_holder_that_falls_leaves_and_a_hub_leaver_is_forgotten() {
    let mut arena = arena(2);
    let spell = "test_ground_mire";
    put(&mut arena, 0, at(0, 0));
    put(&mut arena, 1, inside(0));
    cast(&mut arena, 0, spell);
    for _ in 0..=area_of(spell).delay_ticks {
        idle(&mut arena);
    }
    assert!(arena.fighters[0].areas[0].holds(1));
    arena.fighters[1].health = 0;
    arena.fighters[1].auras.clear();
    let events = idle(&mut arena);
    // No events for the fallen; its slot is free.
    assert_eq!(removed(&events, spell), []);
    assert!(!arena.fighters[0].areas[0].holds(1));

    // A hub world forgets a leaver in every zone.
    let mut hub = Arena::hub();
    let a = hub.join().unwrap();
    let b = hub.join().unwrap();
    hub.fighters[a].areas.push(GroundArea {
        spell: SpellId::named(spell),
        centre: POINT,
        aim: 0,
        stage: Stage::Zone,
        remaining_ticks: 3,
        holders: 1 << b,
        entered: 1 << b,
        anchor: None,
    });
    hub.leave(b).unwrap();
    assert_eq!(
        (
            hub.fighters[a].areas[0].holders,
            hub.fighters[a].areas[0].entered
        ),
        (0, 0)
    );
}

/// The mire's `Enter` hit and `Leave` slow (enemies only): an enemy is
/// hit each time it takes a slot, again after walking out and back in;
/// it is slowed when it walks out, and when nearer units take its slot
/// (a `Nearest` zone re-picks every tick); a holder that falls does not
/// leave.
#[test]
fn enter_fires_on_each_entry_and_leave_on_losing_the_slot_alive() {
    use crate::area::Side;
    use crate::zones::Trigger;
    let mut arena = arena(3);
    let spell = "test_ground_mire";
    let slow = leaf(spell, Trigger::Inside, Some(Side::Enemies));
    let parting = leaf(spell, Trigger::Leave, None);
    let enter = Source::Spell(SpellId::named(spell));
    assert_eq!(area_of(spell).max_targets, 3);
    put(&mut arena, 0, at(0, 0));
    put(&mut arena, 1, inside(2_000));
    cast(&mut arena, 0, spell);
    for _ in 0..area_of(spell).delay_ticks {
        idle(&mut arena);
    }
    // Its first tick: 1 takes a slot and is hit once.
    let events = idle(&mut arena);
    assert_eq!(hits(&events, spell), [(1, enter)]);
    assert_eq!(applied(&events, spell), [(1, slow)]);
    for _ in 0..3 {
        assert_eq!(hits(&idle(&mut arena), spell), []);
    }
    // Walking out: slowed as it leaves, the inside slow off, no hit.
    put(&mut arena, 1, outside(0));
    let events = idle(&mut arena);
    assert_eq!(hits(&events, spell), []);
    assert_eq!(removed(&events, spell), [(1, slow)]);
    assert_eq!(applied(&events, spell), [(1, parting)]);
    // Back in: hit again.
    put(&mut arena, 1, inside(2_000));
    assert_eq!(hits(&idle(&mut arena), spell), [(1, enter)]);
    // (Its parting slow runs out first, so the next lands afresh.)
    while holds(&arena, 1, spell, parting).is_some() {
        assert_eq!(hits(&idle(&mut arena), spell), []);
    }
    // Three nearer units take every slot: 1 loses its slot where it
    // stands and leaves, as if it walked out; the enemy among them is hit
    // on entering, the allies are not.
    for (actor, offset) in [(2, 0), (3, 500), (4, 1_000)] {
        put(&mut arena, actor, inside(offset));
    }
    let events = idle(&mut arena);
    let area = arena.fighters[0].areas[0];
    assert!(!area.holds(1) && area.holds(2) && area.holds(3) && area.holds(4));
    assert_eq!(hits(&events, spell), [(3, enter)]);
    assert!(removed(&events, spell).contains(&(1, slow)));
    assert!(applied(&events, spell).contains(&(1, parting)));
    // A holder that falls does not leave: no slow, no removal events.
    for actor in [2, 4] {
        put(&mut arena, actor, outside(actor as i32));
    }
    idle(&mut arena);
    assert!(arena.fighters[0].areas[0].holds(3));
    arena.fighters[3].health = 0;
    arena.fighters[3].auras.clear();
    let events = idle(&mut arena);
    assert!(!arena.fighters[0].areas[0].holds(3));
    assert!(!applied(&events, spell).iter().any(|&(unit, _)| unit == 3));
    assert!(!removed(&events, spell).iter().any(|&(unit, _)| unit == 3));
}

/// A holder turning untargetable (ADR 0104) keeps its slot and presence:
/// no rule reaches it while it is (its inside slow runs out, no parting
/// slow), and turning back is no new entry (no second hit).
#[test]
fn an_untargetable_holder_keeps_its_slot_and_no_rule_reaches_it() {
    use crate::area::Side;
    use crate::zones::Trigger;
    let mut arena = arena(1);
    let spell = "test_ground_mire";
    let slow = leaf(spell, Trigger::Inside, Some(Side::Enemies));
    let enter = Source::Spell(SpellId::named(spell));
    put(&mut arena, 0, at(0, 0));
    put(&mut arena, 1, inside(2_000));
    cast(&mut arena, 0, spell);
    for _ in 0..area_of(spell).delay_ticks {
        idle(&mut arena);
    }
    assert_eq!(hits(&idle(&mut arena), spell), [(1, enter)]);
    assert!(holds(&arena, 1, spell, slow).is_some());
    // Untargetable, as by Interstice.
    let interstice = SpellId::named("test_interstice");
    arena.fighters[1].auras.apply(Aura {
        spell: interstice,
        effect: 0,
        caster: 1,
        remaining_ticks: 200,
        amount: 0,
    });
    assert!(arena.fighters[1].auras.immunity().untargetable);
    for _ in 0..40 {
        let events = idle(&mut arena);
        assert!(arena.fighters[0].areas[0].holds(1));
        assert_eq!(hits(&events, spell), []);
        assert_eq!(applied(&events, spell), [], "no rule reaches it");
    }
    assert_eq!(holds(&arena, 1, spell, slow), None);
    // Targetable again: still a holder, so no entry blow; the slow is back.
    arena.fighters[1]
        .auras
        .remove_where(|aura| aura.spell == interstice);
    let events = idle(&mut arena);
    assert!(arena.fighters[0].areas[0].holds(1));
    assert_eq!(hits(&events, spell), []);
    assert_eq!(applied(&events, spell), [(1, slow)]);
}

/// Recasting the mire ends the old zone at once: its holders' inside
/// auras come off, and one queued on the same tick for a unit just
/// entering never lands.
#[test]
fn a_recast_takes_the_old_zones_inside_auras_with_it() {
    use crate::area::Side;
    use crate::zones::Trigger;
    let mut arena = arena(2);
    let spell = "test_ground_mire";
    let slow = leaf(spell, Trigger::Inside, Some(Side::Enemies));
    let ward = leaf(spell, Trigger::Inside, Some(Side::Allies));
    put(&mut arena, 0, at(0, 0));
    put(&mut arena, 1, inside(0));
    put(&mut arena, 2, inside(500));
    cast(&mut arena, 0, spell);
    for _ in 0..=area_of(spell).delay_ticks {
        idle(&mut arena);
    }
    assert!(holds(&arena, 1, spell, slow).is_some());
    assert!(holds(&arena, 2, spell, ward).is_some());
    // 3 steps in on the very tick the mire is cast again.
    put(&mut arena, 3, inside(1_000));
    let events = cast(&mut arena, 0, spell);
    let mut gone = removed(&events, spell);
    gone.sort_unstable();
    assert_eq!(gone, [(1, slow), (2, ward)]);
    assert_eq!(applied(&events, spell), []);
    for actor in 1..=3 {
        assert_eq!(holds(&arena, actor, spell, slow), None, "{actor}");
        assert_eq!(holds(&arena, actor, spell, ward), None, "{actor}");
    }
    // The new mire is a telegraph again: nothing inside it until it acts.
    let area = arena.fighters[0].areas[0];
    assert_eq!((area.stage, area.holders), (Stage::Telegraph, 0));
}

/// A hub respawn resets the fighter and its zones: whoever held one lets
/// go of its inside auras.
#[test]
fn a_hub_respawn_takes_its_zones_inside_auras_off_their_holders() {
    use crate::zones::Trigger;
    let spell = "test_ground_mire";
    let ward = leaf(spell, Trigger::Inside, Some(crate::area::Side::Allies));
    let mut hub = Arena::hub();
    let a = hub.join().unwrap();
    let b = hub.join().unwrap();
    hub.fighters[a].areas.push(GroundArea {
        spell: SpellId::named(spell),
        centre: POINT,
        aim: 0,
        stage: Stage::Zone,
        remaining_ticks: 60,
        holders: 1 << b,
        entered: 1 << b,
        anchor: None,
    });
    hub.fighters[b].auras = crate::auras::Auras::from_list(&[crate::auras::Aura {
        spell: SpellId::named(spell),
        effect: ward,
        caster: a,
        remaining_ticks: 20,
        amount: 0,
    }])
    .unwrap();
    hub.fighters[a].health = 0;
    hub.slots[a].respawn_at = Some(hub.tick());
    let events = hub.step(&[]);
    assert!(hub.fighters[a].areas.is_empty());
    assert!(hub.fighters[a].health > 0);
    assert_eq!(holds(&hub, b, spell, ward), None);
    assert_eq!(removed(&events, spell), [(b, ward)]);
}

#[test]
fn zones_replay_and_restore_exactly() {
    let script = |arena: &mut Arena| -> Vec<(Vec<ArenaEvent>, u64)> {
        let mut log = Vec::new();
        put(arena, 0, at(0, 0));
        put(arena, 1, inside(0));
        put(arena, 2, inside(1_000));
        put(arena, 3, inside(2_000));
        for spell in [
            "test_ground_flare",
            "test_ground_mire",
            "test_ground_font",
            "test_ground_eddy",
        ] {
            arena.fighters[0].gcd_remaining = 0;
            let events = cast(arena, 0, spell);
            log.push((events, arena.state_hash()));
        }
        for tick in 0..60 {
            if tick == 20 {
                put(arena, 1, outside(0));
            }
            let events = idle(arena);
            log.push((events, arena.state_hash()));
        }
        log
    };
    let mut first = arena(2);
    let mut second = arena(2);
    assert_eq!(script(&mut first), script(&mut second));
    assert_eq!(first, second);

    // Mid-zone, a restored arena continues exactly like the original.
    let mut original = arena(2);
    put(&mut original, 0, at(0, 0));
    put(&mut original, 1, inside(0));
    put(&mut original, 2, inside(1_000));
    cast(&mut original, 0, "test_ground_eddy");
    original.fighters[0].gcd_remaining = 0;
    cast(&mut original, 0, "test_ground_flare");
    idle(&mut original);
    assert_eq!(original.fighters[0].areas.len(), 2);
    let mut restored = Arena::restore(
        original.layout().clone(),
        original.tick(),
        original.fighters().to_vec(),
        original.result(),
    )
    .unwrap();
    restored.set_auto_attacks(false);
    assert_eq!(restored.state_hash(), original.state_hash());
    for _ in 0..90 {
        assert_eq!(idle(&mut restored), idle(&mut original));
        assert_eq!(restored, original);
    }
}

#[test]
fn restore_refuses_areas_the_rules_could_not_hold() {
    let mut arena = arena(2);
    put(&mut arena, 0, at(0, 0));
    put(&mut arena, 1, inside(0));
    cast(&mut arena, 0, "test_ground_eddy");
    idle(&mut arena);
    let good = arena.fighters[0].areas[0];
    assert!(good.holders != 0);
    let restore = |mutate: &dyn Fn(&mut Vec<Combatant>)| {
        let mut fighters = arena.fighters().to_vec();
        mutate(&mut fighters);
        Arena::restore(fixture(), arena.tick(), fighters, None)
    };
    assert!(restore(&|_| {}).is_some());
    let flare = GroundArea {
        spell: SpellId::named("test_ground_flare"),
        centre: POINT,
        aim: 0,
        stage: Stage::Telegraph,
        remaining_ticks: 1,
        holders: 0,
        entered: 0,
        anchor: None,
    };
    type Break<'a> = &'a dyn Fn(&mut Vec<Combatant>);
    let bad: [Break; 12] = [
        // A spell outside the holder's kit.
        &|f| f[1].areas.push(flare),
        // No time left, or more than its duration or delay.
        &|f| f[0].areas[0].remaining_ticks = 0,
        &|f| f[0].areas[0].remaining_ticks = zone_of("test_ground_eddy").duration_ticks + 1,
        &|f| {
            f[0].areas.push(GroundArea {
                remaining_ticks: area_of("test_ground_flare").delay_ticks + 1,
                ..flare
            })
        },
        // A zone stage for a spell without a zone, a telegraph without a delay.
        &|f| {
            f[0].areas.push(GroundArea {
                stage: Stage::Zone,
                ..flare
            })
        },
        &|f| f[0].areas[0].stage = Stage::Telegraph,
        // Slots on a telegraph, beyond the roster, beyond the cap.
        &|f| {
            f[0].areas.push(GroundArea {
                holders: 1,
                ..flare
            })
        },
        &|f| f[0].areas[0].entered |= 1 << 4,
        &|f| f[0].areas[0].holders = 0b111,
        // An aim on a circle, a centre out of bounds.
        &|f| f[0].areas[0].aim = 1,
        &|f| f[0].areas[0].centre.x = MAX_GROUND_COORD + 1,
        // Two of one spell.
        &|f| {
            let again = f[0].areas[0];
            f[0].areas.push(again)
        },
    ];
    for (index, mutate) in bad.iter().enumerate() {
        assert!(restore(mutate).is_none(), "case {index}");
    }
    // More than a fighter may hold.
    let too_many = vec![flare; MAX_FIGHTER_AREAS + 1];
    assert!(!crate::zones::valid_areas(&too_many, 4, |_| true));
}
