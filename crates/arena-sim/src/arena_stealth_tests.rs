//! Stealth in matches (ADR 0112, matrix rows M47 and M48): the detection
//! radius, each rule that breaks it and the grace, the combat duration and
//! cooldown, the slow, abilities that keep it, are instant in it or need it,
//! the ambush (once), casts from behind, dropped engagements and failed
//! casts on entering it, areas that still reach it, weapons that wait in
//! it, summons that ignore it, and determinism. The melee fixture's stealth
//! spells are the subjects; amounts come from the data, so retuning keeps
//! the tests true.

use super::*;
use crate::map::fixture;
use crate::spells::SummonId;

/// A `team_size` match of the melee fixture, everyone a little apart on
/// open floor (even actors one team, odd the other), facing +z.
fn fixture_match(team_size: usize, swings: bool) -> Arena {
    let classes = vec![Class::TestMelee; team_size * 2];
    let mut arena = Arena::seated(fixture(), &classes).unwrap();
    arena.set_auto_attacks(swings);
    for (actor, fighter) in arena.fighters.iter_mut().enumerate() {
        fighter.position = Position {
            x: 45_000,
            z: -30_000 + actor as i32 * 1_200,
        };
        fighter.facing = HALF_TURN;
    }
    arena
}

/// Faces +z (0 faces −z).
const HALF_TURN: u16 = 32_768;

fn try_cast(arena: &mut Arena, actor: usize, spell: &str, target: usize) -> Vec<ArenaEvent> {
    let spell = SpellId::named(spell);
    turn_to(arena, actor, target);
    let fighter = &mut arena.fighters[actor];
    fighter.gcd_remaining = 0;
    fighter.cooldowns[spell.index()] = 0;
    arena.step(&[ArenaCommand::Cast {
        actor,
        spell,
        target: Some(target),
    }])
}

fn cast(arena: &mut Arena, actor: usize, spell: &str, target: usize) -> Vec<ArenaEvent> {
    let events = try_cast(arena, actor, spell, target);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Rejected { .. })),
        "{events:?}"
    );
    events
}

fn idle(arena: &mut Arena, ticks: u32) -> Vec<ArenaEvent> {
    (0..ticks).flat_map(|_| arena.step(&[])).collect()
}

fn rejection(events: &[ArenaEvent]) -> Option<Rejection> {
    events.iter().find_map(|event| match *event {
        ArenaEvent::Rejected { reason, .. } => Some(reason),
        _ => None,
    })
}

fn veil() -> SpellId {
    SpellId::named("test_veil")
}

/// The fixture's stealth rules and its two durations, in ticks.
fn rules() -> (crate::stealth::Stealth, u32) {
    match veil()
        .spell()
        .effects
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Stealth {
                combat_ticks,
                rules,
                ..
            } => Some((*rules, *combat_ticks)),
            _ => None,
        }) {
        Some(found) => found,
        None => panic!("Test Veil is a stealth"),
    }
}

fn stealthed(arena: &Arena, unit: usize) -> bool {
    crate::stealth::is_stealthed(&arena.fighters[unit].auras)
}

/// `unit`'s stealth removals, with their reasons.
fn broken(events: &[ArenaEvent]) -> Vec<(usize, AuraRemoval)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::AuraRemoved {
                target,
                spell,
                reason,
                ..
            } if spell == veil() => Some((target, reason)),
            _ => None,
        })
        .collect()
}

/// Damage `actor` dealt `target` by `spell`.
fn dealt(events: &[ArenaEvent], actor: usize, target: usize, spell: &str) -> u32 {
    let spell = SpellId::named(spell);
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit {
                actor: by,
                target: to,
                damage,
                source: Source::Spell(from),
                ..
            } if by == actor && to == target && from == spell => Some(damage),
            _ => None,
        })
        .sum()
}

fn momentum(arena: &Arena, actor: usize) -> u32 {
    let slot = class_kit(Class::TestMelee)
        .slot(crate::classes::Resource::Momentum)
        .unwrap();
    arena.fighters[actor].resources.as_slice()[slot]
}

/// Moves `unit` `mm` along x from where it stands.
fn shift(arena: &mut Arena, unit: usize, mm: i32) {
    arena.fighters[unit].position.x += mm;
}

#[test]
fn enemies_beyond_the_detection_radius_cannot_target_a_stealthed_unit() {
    let (rules, _) = rules();
    let mut arena = fixture_match(1, false);
    cast(&mut arena, 0, "test_veil", 0);
    assert!(stealthed(&arena, 0));
    // 1 stands 1.2 m away: within the radius it sees and targets 0.
    assert!(!crate::stealth::hidden_from(
        &arena.fighters[1],
        &arena.fighters[0]
    ));
    let events = cast(&mut arena, 1, "test_kick", 0);
    assert!(rejection(&events).is_none());
    // Beyond it, its casts are refused.
    let away = rules.detection_mm as i32 + 1;
    arena.fighters[1].position = Position {
        x: arena.fighters[0].position.x + away,
        z: arena.fighters[0].position.z,
    };
    assert!(crate::stealth::hidden_from(
        &arena.fighters[1],
        &arena.fighters[0]
    ));
    let events = try_cast(&mut arena, 1, "test_venom", 0);
    assert_eq!(rejection(&events), Some(Rejection::Untargetable));
    // Its teammates and itself see it always.
    let mut team = fixture_match(2, false);
    cast(&mut team, 0, "test_veil", 0);
    team.fighters[2].position.z += 6_000;
    let events = try_cast(&mut team, 2, "test_ward", 0);
    assert!(rejection(&events).is_none(), "{events:?}");
}

#[test]
fn a_hostile_ability_breaks_stealth_unless_it_keeps_it() {
    let mut arena = fixture_match(1, false);
    cast(&mut arena, 0, "test_veil", 0);
    // Test Shroud keeps stealth and is instant from it.
    let events = cast(&mut arena, 0, "test_shroud", 1);
    assert!(stealthed(&arena, 0));
    assert!(broken(&events).is_empty());
    assert!(
        arena.fighters[0].active_cast.is_none(),
        "instant in stealth"
    );
    assert!(events.iter().any(|event| matches!(
        *event,
        ArenaEvent::AuraApplied { target: 1, spell, .. } if spell == SpellId::named("test_shroud")
    )));
    // Out of stealth it is a cast.
    let mut plain = fixture_match(1, false);
    cast(&mut plain, 0, "test_shroud", 1);
    assert!(plain.fighters[0].active_cast.is_some());
    // A timed hostile cast breaks it as it starts.
    let mut timed = fixture_match(1, false);
    cast(&mut timed, 0, "test_veil", 0);
    let events = cast(&mut timed, 0, "rift_bolt", 1);
    assert_eq!(broken(&events), vec![(0, AuraRemoval::Broken)]);
    assert!(!stealthed(&timed, 0));
    // A friendly ability does not.
    let mut kind = fixture_match(1, false);
    cast(&mut kind, 0, "test_veil", 0);
    let events = cast(&mut kind, 0, "test_ward", 0);
    assert!(broken(&events).is_empty());
    assert!(stealthed(&kind, 0));
}

#[test]
fn damage_dealt_breaks_stealth_but_damage_over_time_does_not() {
    // A delayed area lands after the bearer stealths: damage dealt.
    let mut arena = fixture_match(1, false);
    let point = arena.fighters[1].position;
    let events = arena.step(&[ArenaCommand::CastAt {
        actor: 0,
        spell: SpellId::named("test_ground_flare"),
        point,
    }]);
    assert!(rejection(&events).is_none(), "{events:?}");
    cast(&mut arena, 0, "test_veil", 0);
    assert!(stealthed(&arena, 0));
    let events = idle(&mut arena, 45);
    assert!(dealt(&events, 0, 1, "test_ground_flare") > 0);
    assert_eq!(broken(&events), vec![(0, AuraRemoval::Broken)]);
    // A damage over time ticking on keeps it.
    let mut dot = fixture_match(1, false);
    cast(&mut dot, 0, "test_venom", 1);
    cast(&mut dot, 0, "test_veil", 0);
    let events = idle(&mut dot, 90);
    assert!(events.iter().any(|event| matches!(
        *event,
        ArenaEvent::Hit {
            actor: 0,
            source: Source::Periodic(_),
            ..
        }
    )));
    assert!(broken(&events).is_empty());
    assert!(stealthed(&dot, 0));
}

#[test]
fn damage_taken_breaks_stealth_only_after_its_grace() {
    let (rules, _) = rules();
    assert!(rules.grace_ticks > 2);
    let mut arena = fixture_match(1, false);
    cast(&mut arena, 0, "test_veil", 0);
    // Struck within the grace: it holds.
    let events = cast(&mut arena, 1, "test_kick", 0);
    assert!(
        events
            .iter()
            .any(|event| matches!(*event, ArenaEvent::Hit { target: 0, .. })),
        "{events:?}"
    );
    assert!(broken(&events).is_empty());
    assert!(stealthed(&arena, 0));
    // Struck after it: it breaks.
    idle(&mut arena, rules.grace_ticks);
    let events = cast(&mut arena, 1, "test_kick", 0);
    assert_eq!(broken(&events), vec![(0, AuraRemoval::Broken)]);
    assert!(!stealthed(&arena, 0));
}

#[test]
fn stealth_drawn_in_combat_lasts_its_combat_time_and_costs_its_combat_cooldown() {
    let (_, combat_ticks) = rules();
    // Out of combat: until broken, no cooldown.
    let mut calm = fixture_match(1, false);
    assert!(!calm.fighters[0].tempo.in_combat());
    cast(&mut calm, 0, "test_veil", 0);
    assert_eq!(calm.fighters[0].cooldowns[veil().index()], 0);
    idle(&mut calm, combat_ticks + 30);
    assert!(stealthed(&calm, 0));
    // In combat (struck a moment ago): its combat time, then it expires;
    // and its combat cooldown.
    let mut arena = fixture_match(1, false);
    cast(&mut arena, 1, "test_kick", 0);
    assert!(arena.fighters[0].tempo.in_combat());
    cast(&mut arena, 0, "test_veil", 0);
    let cooldown = veil().spell().combat_cooldown_ticks.unwrap();
    assert!(arena.fighters[0].cooldowns[veil().index()] + 1 >= cooldown);
    idle(&mut arena, combat_ticks - 2);
    assert!(stealthed(&arena, 0));
    let events = idle(&mut arena, 3);
    assert_eq!(broken(&events), vec![(0, AuraRemoval::Expired)]);
}

#[test]
fn crowd_control_given_or_taken_counts_as_combat() {
    // 1 incapacitates 0, no damage dealt: both are in combat, so neither
    // draws the veil for free.
    let mut arena = fixture_match(1, false);
    cast(&mut arena, 1, "test_shroud", 0);
    let events = idle(&mut arena, SpellId::named("test_shroud").spell().cast_ticks);
    assert!(
        events.iter().any(|event| matches!(
            *event,
            ArenaEvent::ControlApplied {
                actor: 1,
                target: 0,
                ..
            }
        )),
        "{events:?}"
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Hit { .. }))
    );
    assert!(arena.fighters[0].tempo.in_combat());
    assert!(arena.fighters[1].tempo.in_combat());
    cast(&mut arena, 1, "test_veil", 1);
    let cooldown = veil().spell().combat_cooldown_ticks.unwrap();
    assert!(arena.fighters[1].cooldowns[veil().index()] + 1 >= cooldown);
}

#[test]
fn its_own_damage_over_time_on_itself_does_not_break_stealth() {
    use crate::classes::Resource;
    let (rules, _) = rules();
    let mut arena = fixture_match(1, false);
    cast(&mut arena, 0, "test_veil", 0);
    idle(&mut arena, rules.grace_ticks + 1);
    // Blood held at its threshold keeps Brimming's self-damage pulsing.
    let threshold = class_kit(Class::TestMelee).thresholds[0];
    let mut pulses = 0;
    for _ in 0..90 {
        arena.fighters[0].set_resource(Resource::Blood, threshold.at_least + 10);
        let events = arena.step(&[]);
        pulses += events
            .iter()
            .filter(|event| {
                matches!(
                    event,
                    ArenaEvent::Hit {
                        actor: 0,
                        target: 0,
                        source: Source::Periodic(_),
                        ..
                    }
                )
            })
            .count();
        assert_eq!(broken(&events), vec![], "{events:?}");
    }
    assert!(pulses >= 2, "{pulses}");
    assert!(stealthed(&arena, 0));
}

#[test]
fn stealth_slows_its_bearer() {
    let (rules, _) = rules();
    let mut arena = fixture_match(1, false);
    cast(&mut arena, 0, "test_veil", 0);
    assert_eq!(
        arena.fighters[0].auras.speed_percent(),
        100 + i32::from(rules.speed_percent)
    );
}

#[test]
fn an_ability_that_needs_stealth_is_refused_without_it() {
    let mut arena = fixture_match(1, false);
    let events = try_cast(&mut arena, 0, "test_ambush", 1);
    assert_eq!(rejection(&events), Some(Rejection::InvalidTarget));
    cast(&mut arena, 0, "test_veil", 0);
    let events = cast(&mut arena, 0, "test_ambush", 1);
    assert!(dealt(&events, 0, 1, "test_ambush") > 0);
}

#[test]
fn the_first_ability_from_stealth_is_an_ambush_once() {
    let ambush = class_kit(Class::TestMelee).ambush_percent;
    assert!(ambush > 0);
    // Test Dusk from the front, unstealthed: its plain amount.
    let mut plain = fixture_match(1, false);
    plain.fighters[1].facing = 0;
    let front = dealt(&cast(&mut plain, 0, "test_dusk", 1), 0, 1, "test_dusk");
    // From behind: its bonus amount.
    let mut back = fixture_match(1, false);
    back.fighters[1].facing = HALF_TURN;
    let behind = dealt(&cast(&mut back, 0, "test_dusk", 1), 0, 1, "test_dusk");
    assert!(behind > front, "{behind} > {front}");
    // From stealth, facing the bearer: the bonus amount, and the ambush's.
    let mut arena = fixture_match(1, false);
    arena.fighters[1].facing = 0;
    cast(&mut arena, 0, "test_veil", 0);
    let before = momentum(&arena, 0);
    let events = cast(&mut arena, 0, "test_dusk", 1);
    let hit = dealt(&events, 0, 1, "test_dusk");
    assert_eq!(hit, behind * (100 + ambush) / 100);
    assert_eq!(broken(&events), vec![(0, AuraRemoval::Broken)]);
    let gain = momentum(&arena, 0) - before;
    assert_eq!(gain, 40, "the fixture's ambush gain");
    // Once: the next blow is plain.
    let events = cast(&mut arena, 0, "test_dusk", 1);
    assert_eq!(dealt(&events, 0, 1, "test_dusk"), front);
    // An ability that keeps stealth is no ambush.
    let mut kept = fixture_match(1, false);
    cast(&mut kept, 0, "test_veil", 0);
    let before = momentum(&kept, 0);
    cast(&mut kept, 0, "test_shroud", 1);
    assert_eq!(momentum(&kept, 0), before);
}

/// An ambush's damage over time is raised too (the user's decision 1 for
/// the Nightblade: every Veil-breaking ability deals the ambush bonus more,
/// Hollow Rend's wound included): Test Wound from the Veil holds its pulse
/// raised by the caster's ambush percent, and pulses at it.
#[test]
fn an_ambush_raises_its_damage_over_time() {
    let ambush = class_kit(Class::TestMelee).ambush_percent;
    let wound = SpellId::named("test_wound");
    let plain_pulse = match crate::auras::aura_spec(wound, 0).unwrap().effect {
        crate::auras::AuraEffect::DamageOverTime { per_pulse, .. } => per_pulse,
        _ => panic!("a damage over time"),
    };
    let pulses = |arena: &mut Arena| -> Vec<u32> {
        idle(arena, 60)
            .into_iter()
            .filter_map(|event| match event {
                ArenaEvent::Hit {
                    actor: 0,
                    target: 1,
                    damage,
                    source: Source::Periodic(of),
                    ..
                } if of == wound => Some(damage),
                _ => None,
            })
            .collect()
    };
    // Plain: the data's pulse, holding no amount of its own.
    let mut plain = fixture_match(1, false);
    cast(&mut plain, 0, "test_wound", 1);
    let held = |arena: &Arena| {
        arena.fighters[1]
            .auras
            .iter()
            .find(|aura| aura.spell == wound && aura.caster == 0)
            .copied()
            .expect("the wound")
    };
    assert_eq!(held(&plain).amount, 0);
    let plain_hits = pulses(&mut plain);
    assert!(!plain_hits.is_empty());
    assert!(plain_hits.iter().all(|&hit| hit == plain_pulse));
    // From the Veil: an ambush, the pulse raised.
    let mut arena = fixture_match(1, false);
    cast(&mut arena, 0, "test_veil", 0);
    let events = cast(&mut arena, 0, "test_wound", 1);
    assert_eq!(broken(&events), vec![(0, AuraRemoval::Broken)]);
    let raised = plain_pulse * (100 + ambush) / 100;
    assert_eq!(held(&arena).amount, raised);
    let hits = pulses(&mut arena);
    assert!(!hits.is_empty());
    assert!(hits.iter().all(|&hit| hit == raised), "{hits:?}");
    // The state stays valid with it.
    assert!(arena.fighters[1].auras.is_valid(arena.fighters.len()));
}

#[test]
fn a_cast_from_behind_its_target_meets_the_condition_and_the_gain() {
    // 0 stands at 1's back when 1 faces +z (away from it).
    let mut arena = fixture_match(1, false);
    arena.fighters[1].facing = HALF_TURN;
    let before = momentum(&arena, 0);
    cast(&mut arena, 0, "test_dusk", 1);
    assert_eq!(momentum(&arena, 0) - before, 10);
    // From its front, nothing.
    let mut front = fixture_match(1, false);
    front.fighters[1].facing = 0;
    let before = momentum(&front, 0);
    cast(&mut front, 0, "test_dusk", 1);
    assert_eq!(momentum(&front, 0), before);
    // An ability the rule does not list, nothing.
    let mut other = fixture_match(1, false);
    other.fighters[1].facing = HALF_TURN;
    let before = momentum(&other, 0);
    cast(&mut other, 0, "test_kick", 1);
    assert_eq!(momentum(&other, 0), before);
}

#[test]
fn entering_stealth_drops_enemy_engagements_and_fails_their_casts() {
    let (rules, _) = rules();
    // 0 and 2 against 1 and 3; 1 stands within the detection radius of 0.
    let mut arena = fixture_match(2, true);
    assert!(
        arena.fighters[1]
            .position
            .distance_squared(arena.fighters[0].position)
            .unsigned_abs()
            < u64::from(rules.detection_mm).pow(2)
    );
    arena.step(&[ArenaCommand::Attack {
        actor: 1,
        target: 0,
    }]);
    assert_eq!(arena.fighters[1].engaged.map(|e| e.actor), Some(0));
    // 1 starts a cast at 0 from within the radius; 3, beyond it, starts
    // one the same tick 0 draws the veil.
    cast(&mut arena, 1, "rift_bolt", 0);
    shift(&mut arena, 3, rules.detection_mm as i32 + 2_000);
    let bolt = SpellId::named("rift_bolt");
    for actor in [0, 3] {
        arena.fighters[actor].gcd_remaining = 0;
    }
    let events = arena.step(&[
        ArenaCommand::Cast {
            actor: 3,
            spell: bolt,
            target: Some(0),
        },
        ArenaCommand::Cast {
            actor: 0,
            spell: veil(),
            target: Some(0),
        },
    ]);
    assert_eq!(rejection(&events), None, "{events:?}");
    assert!(stealthed(&arena, 0));
    assert!(arena.fighters[3].active_cast.is_some());
    assert_eq!(arena.fighters[1].engaged, None);
    // No blows from here on, to keep the veil up.
    arena.set_auto_attacks(false);
    // Both fail as they would complete, the near one too.
    let events = idle(&mut arena, bolt.spell().cast_ticks);
    for actor in [1, 3] {
        assert!(
            events.iter().any(|event| matches!(
                *event,
                ArenaEvent::CastInterrupted {
                    actor: by,
                    reason: InterruptReason::Untargetable,
                    ..
                } if by == actor
            )),
            "{actor}: {events:?}"
        );
        assert!(arena.fighters[actor].active_cast.is_none());
    }
    assert_eq!(dealt(&events, 1, 0, "rift_bolt"), 0);
    // A cast begun after the veil landed, from within the radius, lands.
    cast(&mut arena, 1, "rift_bolt", 0);
    let events = idle(&mut arena, bolt.spell().cast_ticks);
    assert!(dealt(&events, 1, 0, "rift_bolt") > 0, "{events:?}");
}

#[test]
fn areas_still_reach_a_hidden_unit() {
    let (rules, _) = rules();
    let mut arena = fixture_match(1, false);
    cast(&mut arena, 0, "test_veil", 0);
    shift(&mut arena, 1, rules.detection_mm as i32 + 2_000);
    assert!(crate::stealth::hidden_from(
        &arena.fighters[1],
        &arena.fighters[0]
    ));
    let events = cast(&mut arena, 1, "test_nova", 1);
    assert!(
        events.iter().any(|event| matches!(
            *event,
            ArenaEvent::AuraApplied { target: 0, spell, .. } if spell == SpellId::named("test_nova")
        )),
        "{events:?}"
    );
}

#[test]
fn a_unit_that_falls_in_stealth_marks_its_cleared_auras_concealed_from_far_enemies() {
    // The enemies beyond the radius never saw its auras (ADR 0123): each
    // cleared aura names them, so the server keeps it from them alone; its
    // teammate (2), itself and the near enemy see the list.
    let (rules, _) = rules();
    let mut arena = fixture_match(2, false);
    cast(&mut arena, 0, "test_veil", 0);
    // The enemy blasts the stealthed unit's visible teammate beside it.
    shift(&mut arena, 1, rules.detection_mm as i32 + 2_000);
    shift(&mut arena, 3, rules.detection_mm as i32 + 2_000);
    assert!(stealthed(&arena, 0));
    assert!(crate::stealth::hidden_from(
        &arena.fighters[1],
        &arena.fighters[0]
    ));
    let held = arena.fighters[0].auras.iter().count();
    assert!(held > 0);
    arena.fighters[0].health = 1;
    let events = cast(&mut arena, 1, "test_burst", 2);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Died { actor: 0, .. })),
        "{events:?}"
    );
    let marks: Vec<u64> = events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::AuraCleared {
                target: 0,
                concealed_from,
                ..
            } => Some(concealed_from),
            _ => None,
        })
        .collect();
    assert_eq!(marks, vec![0b1010; held], "{events:?}");

    // An enemy within the radius saw them: they are not kept from it.
    let mut arena = fixture_match(2, false);
    cast(&mut arena, 0, "test_veil", 0);
    assert!(!crate::stealth::hidden_from(
        &arena.fighters[1],
        &arena.fighters[0]
    ));
    let far = if crate::stealth::hidden_from(&arena.fighters[3], &arena.fighters[0]) {
        0b1000
    } else {
        0
    };
    arena.fighters[0].health = 1;
    let events = cast(&mut arena, 1, "test_burst", 2);
    let marks: Vec<u64> = events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::AuraCleared {
                target: 0,
                concealed_from,
                ..
            } => Some(concealed_from),
            _ => None,
        })
        .collect();
    assert_eq!(marks, vec![far; held], "{events:?}");
}

#[test]
fn a_stealthed_weapon_waits() {
    let mut arena = fixture_match(1, true);
    arena.step(&[ArenaCommand::Attack {
        actor: 0,
        target: 1,
    }]);
    cast(&mut arena, 0, "test_veil", 0);
    // Every tick it begins stealthed, its weapon does not swing (the
    // enemy's swings break it once its grace is over).
    let mut hidden = 0;
    for _ in 0..90 {
        let was = stealthed(&arena, 0);
        let events = arena.step(&[]);
        if was {
            hidden += 1;
            assert!(!events.iter().any(|event| matches!(
                *event,
                ArenaEvent::Hit {
                    actor: 0,
                    source: Source::AutoAttack,
                    ..
                }
            )));
        }
    }
    assert!(hidden >= 30, "{hidden}");
}

#[test]
fn summons_drop_and_ignore_an_enemy_hidden_from_them() {
    let (rules, _) = rules();
    let mut arena = fixture_match(2, true);
    // 1 raises a ghoul and casts at 0: its focus.
    let events = cast(&mut arena, 1, "test_raise", 1);
    let unit = events
        .iter()
        .find_map(|event| match *event {
            ArenaEvent::Summoned { unit, .. } => Some(unit),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        arena.fighters[unit].unit.unwrap().kind,
        SummonId::named("test_ghoul").unwrap()
    );
    cast(&mut arena, 1, "test_venom", 0);
    assert_eq!(arena.fighters[unit].unit.unwrap().focus, Some(0));
    // 0 runs far from the ghoul and stealths.
    shift(&mut arena, 0, 20_000 + rules.detection_mm as i32);
    cast(&mut arena, 0, "test_veil", 0);
    assert_eq!(arena.fighters[unit].unit.unwrap().focus, None);
    let events = idle(&mut arena, 60);
    assert!(!events.iter().any(|event| matches!(
        *event,
        ArenaEvent::Hit { actor, target: 0, source: Source::AutoAttack, .. } if actor == unit
    )));
    assert_ne!(arena.fighters[unit].unit.unwrap().focus, Some(0));
}

#[test]
fn stealth_is_deterministic_and_hashed() {
    let run = || {
        let mut arena = fixture_match(1, true);
        cast(&mut arena, 0, "test_veil", 0);
        idle(&mut arena, 10);
        cast(&mut arena, 0, "test_dusk", 1);
        idle(&mut arena, 30);
        arena
    };
    let (a, b) = (run(), run());
    assert_eq!(a, b);
    assert_eq!(a.state_hash(), b.state_hash());
    let mut c = fixture_match(1, true);
    let plain = c.state_hash();
    cast(&mut c, 0, "test_veil", 0);
    assert_ne!(c.state_hash(), plain);
}
