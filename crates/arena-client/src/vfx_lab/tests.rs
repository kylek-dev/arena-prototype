use arena_sim::arena::ArenaEvent;
use arena_sim::arena::{ActorInput, CastAction};

use super::*;

#[test]
fn a_class_or_a_look_names_what_the_lab_loops() {
    let class = Lab::resolve("riftcaller").unwrap();
    assert_eq!(class.entries.len(), 23);
    assert!(class.entries.iter().all(|e| e.class == Class::Riftcaller));
    // A timed cast loops longer than an instant one.
    let period = |look: &str| {
        class
            .entries
            .iter()
            .find(|e| e.look == look)
            .unwrap()
            .period
    };
    assert!(period("sundering-lance") > period("unthread") + 1.5);
    // A look with an ending loops until it has been seen, from what its
    // rules last; every other look films as long as it always did.
    for entry in &class.entries {
        let lasts = match entry.look.as_str() {
            "interstice" => 4.0,
            "bent-haven" => 6.0,
            "warp-mantle" => 8.0,
            _ => AFTER - AFTER_END,
        };
        let look = &entry.look;
        assert_eq!(entry.after, AFTER.max(lasts + AFTER_END), "{look}");
    }
    let one = Lab::resolve("misplace").unwrap();
    assert_eq!(one.entries.len(), 1);
    assert!(Lab::resolve("no-such-look").is_none());
}

#[test]
fn every_loop_seats_its_round_as_placed() {
    let map = arena_map::colosseum();
    for entry in Lab::resolve("riftcaller").unwrap().entries {
        let mut practice = Practice::seated(&map, vec![Class::PLAYER_DEFAULT; 2]);
        let mut orbit = Orbit::default();
        seat(&mut practice, &mut orbit, &map, &entry, Staging::default());
        let fighters = practice.arena.fighters();
        assert_eq!(fighters.len(), 4, "{}", entry.look);
        assert_eq!(fighters[0].class, Class::Riftcaller);
        let gap = fighters[0].position.z - fighters[1].position.z;
        if entry.look == "repulse-seam" {
            assert!(gap < 6_000, "{gap}");
        } else {
            assert_eq!(gap, 9_000);
        }
        // An interrupt finds a cast to cut, lasting past its own.
        let casting = fighters[1].active_cast.map(|cast| cast.remaining_ticks);
        assert_eq!(
            casting.is_some(),
            entry.look == "unthread",
            "{}",
            entry.look
        );
        assert!(casting.is_none_or(|left| u64::from(left) > arena_sim::TICKS_PER_SECOND));
        // Brimming lights only in its own loop.
        let flux = fighters[0].resources.as_slice()[0];
        assert_eq!(
            flux >= 80,
            entry.look == "brimming",
            "{} {flux}",
            entry.look
        );
        // A Tear only for the spells that use one (and Sundering Lance
        // does not): its glow would sit beside their impact.
        let uses = entry.spell.definition().anchor.is_some();
        assert_eq!(
            fighters[0].anchors.len(),
            usize::from(uses),
            "{}",
            entry.look
        );
        match entry.look.as_str() {
            "seam-collapse" | "misplace" => assert!(uses),
            "sundering-lance" | "rift-bolt" => assert!(!uses),
            _ => {}
        }
        assert!(fighters[1].health < fighters[1].max_health() / 3);
        // A wound for the heal to close, and a buff for the purge.
        let wounded = fighters[0].health < fighters[0].max_health();
        assert_eq!(wounded, entry.look == "reknit", "{}", entry.look);
        let buffed = fighters[1].auras.iter().count() > 0;
        assert_eq!(buffed, entry.look == "pare-away", "{}", entry.look);
        assert_eq!(
            (orbit.distance, orbit.pitch),
            (Orbit::default().distance, Orbit::default().pitch)
        );
        // A far enemy is looked up at.
        let far = Staging {
            apart_mm: 20_000,
            ..default()
        };
        seat(&mut practice, &mut orbit, &map, &entry, far);
        assert_eq!(
            orbit.pitch < Orbit::default().pitch,
            far.apart_for(entry.spell) > 13_000,
            "{}",
            entry.look
        );
    }
}

/// What the rules answer to each of a class's spells as the lab casts it.
fn refused(class: &str) -> Vec<String> {
    let map = arena_map::colosseum();
    let lab = Lab::resolve(class).unwrap();
    let mut found = Vec::new();
    for entry in &lab.entries {
        let staging = Staging::default();
        let mut practice = Practice::seated(&map, vec![Class::PLAYER_DEFAULT; 2]);
        let mut orbit = Orbit::default();
        seat(&mut practice, &mut orbit, &map, entry, staging);
        cast(&mut practice, entry, staging);
        let action = match (practice.cast_at.take(), practice.cast.take()) {
            (Some((spell, point, turn)), _) => CastAction::CastAt { spell, point, turn },
            (None, Some(spell)) => CastAction::Cast {
                spell,
                target: practice.selected,
            },
            (None, None) => continue,
        };
        let events = practice.arena.advance(&[ActorInput {
            action: Some(action),
            ..default()
        }]);
        for event in events {
            if let ArenaEvent::Rejected { reason, .. } = event {
                found.push(format!("{}: {reason:?}", entry.look));
            }
        }
    }
    found
}

#[test]
fn the_lab_stands_a_caster_where_each_of_its_spells_is_allowed() {
    for class in [
        "riftcaller",
        "nightblade",
        "bloodbinder",
        "gladiator",
        "sunwarden",
        "necromancer",
        "tidesinger",
    ] {
        assert_eq!(refused(class), Vec::<String>::new(), "{class}");
    }
}

#[test]
fn a_unit_summoned_in_a_loop_has_a_heading_to_be_drawn_with() {
    let map = arena_map::colosseum();
    let lab = Lab::resolve("umbral-double").unwrap();
    let mut practice = Practice::seated(&map, vec![Class::PLAYER_DEFAULT; 2]);
    let mut orbit = Orbit::default();
    seat(
        &mut practice,
        &mut orbit,
        &map,
        lab.current(),
        Staging::default(),
    );
    let seated = practice.arena.fighters().len();
    practice.arena.advance(&[ActorInput {
        action: Some(CastAction::Cast {
            spell: lab.current().spell,
            target: Some(1),
        }),
        ..default()
    }]);
    assert!(practice.arena.fighters().len() > seated, "no shade rose");
    let rules = practice.arena.fighters()[seated].facing;
    let drawn = crate::drawn_facing(&practice, seated);
    assert_eq!(crate::binary_angle(drawn), rules);
}

#[test]
fn a_loop_that_raised_a_mirror_follows_with_a_blow_it_repeats() {
    let map = arena_map::colosseum();
    let raised = |look: &str| {
        let lab = Lab::resolve(look).unwrap();
        let entry = lab.current().clone();
        let mut practice = Practice::seated(&map, vec![Class::PLAYER_DEFAULT; 2]);
        let mut orbit = Orbit::default();
        seat(&mut practice, &mut orbit, &map, &entry, Staging::default());
        assert_eq!(
            mirrored(&practice, &entry),
            None,
            "{look}: nothing rose yet"
        );
        practice.arena.advance(&[ActorInput {
            action: Some(CastAction::Cast {
                spell: entry.spell,
                target: Some(1),
            }),
            ..default()
        }]);
        (practice, entry)
    };
    let (practice, entry) = raised("umbral-double");
    let blow = mirrored(&practice, &entry).expect("a blow in reach");
    let shade = practice.arena.fighters().last().unwrap().unit.unwrap();
    let mirror = shade.kind.unit().mirror.as_ref().unwrap();
    assert!(mirror.spells.contains(&blow));
    // A look that raises nothing is followed by nothing.
    let (practice, entry) = raised("draw-the-veil");
    assert_eq!(mirrored(&practice, &entry), None);
}

#[test]
fn a_foes_area_lies_where_the_players_own_would_and_is_hostile() {
    let map = arena_map::colosseum();
    let lab = Lab::resolve("ashfall-breach").unwrap();
    let mut rings = [false, true].map(|foe| {
        let staging = Staging { foe, ..default() };
        let mut practice = Practice::seated(&map, vec![Class::PLAYER_DEFAULT; 2]);
        let mut orbit = Orbit::default();
        seat(&mut practice, &mut orbit, &map, lab.current(), staging);
        let (caster, struck) = staging.cast_by();
        assert_eq!(practice.arena.fighters()[caster].class, Class::Riftcaller);
        cast(&mut practice, lab.current(), staging);
        if let Some((spell, point, turn)) = practice.cast_at.take() {
            practice.arena.advance(&[ActorInput {
                action: Some(CastAction::CastAt { spell, point, turn }),
                ..default()
            }]);
        }
        let before = practice.arena.fighters()[struck].health;
        for _ in 0..2 * arena_sim::TICKS_PER_SECOND {
            practice.arena.advance(&[]);
        }
        assert!(practice.arena.fighters()[struck].health < before);
        let decals = crate::ground_areas::decals(&practice.arena);
        assert_eq!(decals.len(), 1);
        (decals[0], orbit.yaw)
    });
    assert!(!rings[0].0.hostile && rings[1].0.hostile);
    rings[0].0.hostile = true;
    assert_eq!(rings[0], rings[1]);
}
