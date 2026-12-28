//! The preparation phase before a round (ADR 0119, the user's decision
//! 2026-12-12, matrix row M65): its length from the data and the round
//! clock waiting for it; closed gates holding every unit in its start room
//! through walking, jumping and teleports, and opening with the round;
//! only friendly spells (Kinbond on an ally, area and ground heals, a
//! two-sided spell at a friend, a self-only spell's own slow) while
//! anything that would harm a unit is refused (a heal with a harmful
//! rider, an area or zone reaching enemies, a two-sided spell at an enemy,
//! the caster's own damage over time, attacks), in the rules and the
//! read-only check alike; no swings; the resets as the round starts with
//! auras, bonds and summons kept; restore and hashing mid-phase; a hub
//! world never preparing. The melee fixture's spells are the subjects;
//! the phase's length is fixed here (the data's is read and checked in
//! `data_tests`), so retuning the data keeps these true.

use super::*;
use crate::map::fixture;

/// The phase these tests play: 15 s.
const PREPARATION: u64 = 15 * crate::TICKS_PER_SECOND;

/// A 2v2 of the melee fixture with a preparation phase, everyone on their
/// spawns.
fn prepared() -> Arena {
    Arena::seated(fixture(), &[Class::TestMelee; 4])
        .unwrap()
        .with_preparation(PREPARATION)
        .unwrap()
}

fn spell(key: &str) -> SpellId {
    SpellId::named(key)
}

/// `actor` casts `key` at `target` now, its GCD and the spell's cooldown
/// cleared first.
fn cast(arena: &mut Arena, actor: usize, key: &str, target: Option<usize>) -> Vec<ArenaEvent> {
    arena.fighters[actor].gcd_remaining = 0;
    arena.fighters[actor].cooldowns[spell(key).index()] = 0;
    arena.step(&[ArenaCommand::Cast {
        actor,
        spell: spell(key),
        target,
    }])
}

fn refused(events: &[ArenaEvent], actor: usize) -> Option<Rejection> {
    events.iter().find_map(|event| match *event {
        ArenaEvent::Rejected { actor: who, reason } if who == actor => Some(reason),
        _ => None,
    })
}

/// Steps with no commands until the round starts.
fn until_the_round(arena: &mut Arena) {
    while arena.preparing() {
        arena.step(&[]);
    }
}

#[test]
fn the_phase_lasts_its_ticks_and_the_round_clock_waits_for_it() {
    let length = PREPARATION;
    assert!(length > 0, "the data asks for a phase");
    let mut arena = prepared().with_round_limit(5).unwrap();
    assert_eq!(arena.preparation_ticks(), length);
    for tick in 0..length {
        assert!(arena.preparing(), "tick {tick}");
        assert_eq!(arena.preparation_left(), length - tick);
        assert_eq!(arena.remaining_ticks(), 5, "the round clock waits");
        arena.step(&[]);
        assert_eq!(arena.result(), None);
    }
    assert!(!arena.preparing());
    assert_eq!(arena.preparation_left(), 0);
    assert_eq!(arena.remaining_ticks(), 5);
    for left in (1..5).rev() {
        arena.step(&[]);
        assert_eq!(arena.remaining_ticks(), left);
        assert_eq!(arena.result(), None);
    }
    let events = arena.step(&[]);
    assert_eq!(arena.tick(), length + 5);
    assert_eq!(arena.result(), Some(RoundResult::TimeLimitDraw));
    assert!(events.contains(&ArenaEvent::Finished(RoundResult::TimeLimitDraw)));
    // Bounds: at most a minute, and a match only.
    assert!(prepared().with_preparation(MAX_PREPARATION_TICKS).is_some());
    assert!(
        prepared()
            .with_preparation(MAX_PREPARATION_TICKS + 1)
            .is_none()
    );
    // Without one (every arena unless set) the round runs at once.
    let plain = Arena::seated(fixture(), &[Class::TestMelee; 2]).unwrap();
    assert_eq!(plain.preparation_ticks(), 0);
    assert!(!plain.preparing());
}

#[test]
fn a_hub_world_never_prepares() {
    let mut hub = Arena::hub();
    assert!(!hub.set_preparation(10));
    assert!(hub.set_preparation(0));
    assert!(!hub.preparing());
    assert_eq!(hub.preparation_left(), 0);
    assert!(Arena::hub().with_preparation(1).is_none());
}

#[test]
fn closed_gates_hold_every_unit_in_its_start_room_until_the_round() {
    let mut arena = prepared();
    let layout = arena.layout().clone();
    let rooms: Vec<_> = (0..4)
        .map(|actor| {
            layout
                .room_holding(arena.fighters[actor].position)
                .expect("every fighter starts in a room")
                .clone()
        })
        .collect();
    // Team 0's rooms lie toward +Z, team 1's toward -Z: walking toward
    // the floor (and jumping on the way) meets the closed gate.
    let toward_floor = |actor: usize| {
        if actor.is_multiple_of(2) {
            -1_000
        } else {
            1_000
        }
    };
    for tick in 0..60 {
        let mut commands: Vec<ArenaCommand> = (0..4)
            .map(|actor| ArenaCommand::Move {
                actor,
                x: 0,
                z: toward_floor(actor),
            })
            .collect();
        if tick % 20 == 0 {
            commands.push(ArenaCommand::Jump { actor: 0 });
        }
        arena.step(&commands);
        for (actor, room) in rooms.iter().enumerate() {
            let at = arena.fighters[actor].position;
            assert!(layout.gated_region(room).contains(at), "{actor} at {at:?}");
        }
    }
    // Pressed against the gate: a body's radius inside the opening.
    let gate = layout.gated_region(&rooms[0]);
    assert_eq!(arena.fighters[0].position.z, gate.min.z);
    // A ground spell may not aim out on the floor (no zone or anchor
    // beyond the gate), friendly or not.
    let out_on_the_floor = Position {
        x: arena.fighters[1].position.x,
        z: layout.gated_region(&rooms[1]).max.z + 6_000,
    };
    assert_eq!(layout.room_holding(out_on_the_floor), None);
    arena.fighters[1].gcd_remaining = 0;
    let events = arena.step(&[ArenaCommand::CastAt {
        actor: 1,
        spell: spell("test_blink"),
        point: out_on_the_floor,
    }]);
    assert_eq!(refused(&events, 1), Some(Rejection::Preparation));
    assert_eq!(
        arena.can_cast_at(1, spell("test_blink"), out_on_the_floor),
        Err(Rejection::Preparation)
    );
    // A teleport behind an ally at the gate (a friendly Shadestep) would
    // land beyond it: it ends at the gate.
    let gate_1 = layout.gated_region(&rooms[1]);
    arena.fighters[1].position = Position {
        x: arena.fighters[1].position.x,
        z: gate_1.min.z + 1_000,
    };
    arena.fighters[3].facing = 0;
    arena.position_history.clear();
    arena.position_history.push(&arena.fighters);
    let events = cast(&mut arena, 1, "test_shadestep", Some(3));
    assert_eq!(refused(&events, 1), None, "{events:?}");
    let landed = arena.fighters[1].position;
    assert!(gate_1.contains(landed), "{landed:?}");
    assert_eq!(landed.z, gate_1.max.z, "held at the gate");
    // Its `Displaced` tells where it was held, not where it aimed.
    let told: Vec<Position> = events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Displaced { target: 1, to, .. } => Some(to),
            _ => None,
        })
        .collect();
    assert_eq!(told, vec![landed], "{events:?}");
    // The gates open with the round: the same walk reaches the floor.
    until_the_round(&mut arena);
    for _ in 0..60 {
        arena.step(&[ArenaCommand::Move {
            actor: 0,
            x: 0,
            z: -1_000,
        }]);
    }
    assert!(!gate.contains(arena.fighters[0].position));
    assert_eq!(layout.room_holding(arena.fighters[0].position), None);
}

#[test]
fn only_friendly_spells_may_be_cast_before_the_round() {
    let mut arena = prepared();
    // A bond on an ally (Kinbond, the reason for the phase) lands.
    let events = cast(&mut arena, 0, "test_kinbond", Some(2));
    assert_eq!(refused(&events, 0), None, "{events:?}");
    assert!(
        arena.fighters[2]
            .auras
            .iter()
            .any(|aura| aura.spell == spell("test_kinbond") && aura.caster == 0)
    );
    // An area heal around the caster, and a ground heal at a point in the
    // room, are friendly.
    assert_eq!(
        refused(&cast(&mut arena, 2, "test_mend_ring", None), 2),
        None
    );
    let at = arena.fighters[0].position;
    arena.fighters[0].gcd_remaining = 0;
    let events = arena.step(&[ArenaCommand::CastAt {
        actor: 0,
        spell: spell("test_ground_mend"),
        point: at,
    }]);
    assert_eq!(refused(&events, 0), None, "{events:?}");
    // A self-only spell's own slow is no harm to anyone else.
    assert_eq!(
        refused(&cast(&mut arena, 2, "test_interstice", None), 2),
        None
    );
    // A two-sided spell is friendly at a friend, not at an enemy.
    assert_eq!(
        refused(&cast(&mut arena, 1, "test_shadestep", Some(0)), 1),
        Some(Rejection::Preparation)
    );
    assert_eq!(
        refused(&cast(&mut arena, 1, "test_shadestep", Some(3)), 1),
        None
    );
    // Anything that would harm a unit is refused: an area reaching
    // enemies, an area reaching both sides, the caster's own damage over
    // time, an enemy spell, an attack.
    for (key, target) in [
        ("test_cone", None),
        ("test_brimming", Some(1)),
        ("test_kick", Some(0)),
    ] {
        assert_eq!(
            refused(&cast(&mut arena, 1, key, target), 1),
            Some(Rejection::Preparation),
            "{key}"
        );
        assert_eq!(
            arena.can_cast(1, spell(key), target),
            Err(Rejection::Preparation),
            "{key}"
        );
    }
    arena.fighters[1].gcd_remaining = 0;
    let events = arena.step(&[ArenaCommand::CastAt {
        actor: 1,
        spell: spell("test_ground_mire"),
        point: arena.fighters[1].position,
    }]);
    assert_eq!(refused(&events, 1), Some(Rejection::Preparation));
    assert_eq!(
        arena.can_cast_at(1, spell("test_ground_mire"), arena.fighters[1].position),
        Err(Rejection::Preparation)
    );
    let events = arena.step(&[ArenaCommand::Attack {
        actor: 3,
        target: 0,
    }]);
    assert!(matches!(
        refused(&events, 3),
        Some(Rejection::Preparation | Rejection::NotInKit)
    ));
    // The read-only check agrees for a friendly spell, and nobody was hit.
    arena.fighters[3].gcd_remaining = 0;
    assert_eq!(arena.can_cast(3, spell("test_kinbond"), Some(1)), Ok(()));
    assert!(
        arena
            .fighters
            .iter()
            .all(|fighter| fighter.health == fighter.max_health())
    );
    // Once the round runs, the same harmful spell is no longer refused for
    // the phase.
    until_the_round(&mut arena);
    assert_ne!(
        refused(&cast(&mut arena, 1, "test_kick", Some(0)), 1),
        Some(Rejection::Preparation)
    );
}

#[test]
fn friendly_spells_are_judged_by_every_effect_they_resolve() {
    use crate::spells::{SpellCondition, SpellEffect};
    // The plain heal on an ally is friendly; give it a harmful rider (a
    // blow, or damage over time in a conditional's branch) and it is not.
    let heal = spell("test_succor").spell().clone();
    assert!(heal.friendly_only());
    let blow = SpellEffect::Damage {
        amount: 1,
        categories: Vec::new(),
        scale: None,
    };
    let mut rider = heal.clone();
    rider.effects.push(blow.clone());
    assert!(!rider.friendly_only());
    let mut branch = heal.clone();
    branch.effects.push(SpellEffect::Conditional {
        condition: SpellCondition::TargetIsStunned,
        effects: Vec::new(),
        otherwise: vec![blow],
    });
    assert!(!branch.friendly_only());
    // Kinbond, the area and ground heals, a summon and stealth are
    // friendly; enemy, both-sided, zone and spreading spells are not.
    for key in [
        "test_kinbond",
        "test_mend_ring",
        "test_ground_mend",
        "test_call_hound",
        "test_veil",
        "test_interstice",
        "test_shadestep",
    ] {
        assert!(spell(key).spell().friendly_only(), "{key}");
    }
    for key in [
        "test_cone",
        "test_ground_mire",
        "test_ground_snare",
        "test_brimming",
        "test_kick",
        "test_hands",
        "test_flask",
    ] {
        assert!(!spell(key).spell().friendly_only(), "{key}");
    }
}

#[test]
fn nobody_swings_before_the_round() {
    let mut arena = prepared();
    // Two enemies side by side out on the floor: no gate holds them, but
    // the phase holds their weapons.
    for (actor, x) in [(0, 0), (1, 1_000)] {
        arena.fighters[actor].position = Position { x, z: 0 };
        arena.fighters[actor].engaged = crate::auto_attacks::on(1 - actor);
    }
    arena.position_history.clear();
    arena.position_history.push(&arena.fighters);
    for _ in 0..PREPARATION {
        let events = arena.step(&[]);
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, ArenaEvent::Hit { .. })),
            "{events:?}"
        );
    }
    assert!(!arena.preparing());
    let mut swung = false;
    for _ in 0..(3 * crate::TICKS_PER_SECOND) {
        swung |= arena
            .step(&[])
            .iter()
            .any(|event| matches!(event, ArenaEvent::Hit { .. }));
    }
    assert!(swung, "the weapons swing once the round runs");
}

#[test]
fn the_round_starts_with_cooldowns_resources_and_health_reset_and_auras_kept() {
    let mut arena = prepared();
    let length = PREPARATION;
    // Late in the phase: a bond and a summon, then cooldowns, resources,
    // health and the GCD as a phase may leave them.
    while arena.tick() + 40 < length {
        arena.step(&[]);
    }
    assert_eq!(
        refused(&cast(&mut arena, 0, "test_kinbond", Some(2)), 0),
        None
    );
    assert_eq!(
        refused(&cast(&mut arena, 2, "test_call_hound", None), 2),
        None
    );
    assert_eq!(
        refused(&cast(&mut arena, 2, "test_mend_ring", None), 2),
        None
    );
    let hounds = arena.fighters.len();
    assert!(hounds > 4, "the hound rose");
    let ring = spell("test_mend_ring").index();
    assert!(arena.fighters[2].cooldowns[ring] > 0);
    for fighter in &mut arena.fighters[..4] {
        fighter.resources.as_mut_slice()[0] = 10;
        fighter.health = fighter.max_health() / 2;
        fighter.gcd_remaining = 20;
    }
    let bond = |arena: &Arena| {
        arena.fighters[2]
            .auras
            .iter()
            .find(|aura| aura.spell == spell("test_kinbond"))
            .map(|aura| aura.remaining_ticks)
    };
    let before = bond(&arena).expect("the bond holds");
    let ticks_left = length - arena.tick();
    until_the_round(&mut arena);
    for (actor, fighter) in arena.fighters[..4].iter().enumerate() {
        assert!(fighter.cooldowns.iter().all(|&cd| cd == 0), "{actor}");
        assert_eq!(fighter.gcd_remaining, 0, "{actor}");
        assert_eq!(
            fighter.resources,
            Resources::start(fighter.class),
            "{actor}"
        );
        assert_eq!(fighter.tempo, Tempo::start(fighter.class), "{actor}");
        assert_eq!(fighter.health, fighter.max_health(), "{actor}");
    }
    // The bond's time ran on through the phase, and the hound stayed.
    assert_eq!(bond(&arena), Some(before - ticks_left as u32));
    assert_eq!(arena.fighters.len(), hounds);
    assert!(
        arena.fighters[4..]
            .iter()
            .any(|unit| unit.unit.is_some() && unit.health > 0)
    );
}

#[test]
fn a_restore_mid_phase_plays_on_as_the_original_and_hashes_alike() {
    let mut original = prepared();
    for _ in 0..(PREPARATION - 3) {
        original.step(&[ArenaCommand::Move {
            actor: 0,
            x: 0,
            z: -1_000,
        }]);
    }
    cast(&mut original, 0, "test_kinbond", Some(2));
    let mut restored = Arena::restore(
        original.layout().clone(),
        original.tick(),
        original.fighters().to_vec(),
        original.result(),
    )
    .unwrap()
    .with_preparation(original.preparation_ticks())
    .unwrap();
    assert_eq!(restored.state_hash(), original.state_hash());
    assert!(restored.preparing());
    for _ in 0..6 {
        let commands = [
            ArenaCommand::Move {
                actor: 0,
                x: 0,
                z: -1_000,
            },
            ArenaCommand::Move {
                actor: 1,
                x: 0,
                z: 1_000,
            },
        ];
        assert_eq!(original.step(&commands), restored.step(&commands));
        assert_eq!(restored.state_hash(), original.state_hash());
        assert_eq!(restored.fighters(), original.fighters());
    }
    assert!(!restored.preparing());
    // The phase's length is the match's, never the state's: a restore
    // without it plays the gates open (and its fighters hash alike).
    let open = Arena::restore(
        original.layout().clone(),
        0,
        prepared().fighters().to_vec(),
        None,
    )
    .unwrap();
    assert_eq!(open.state_hash(), prepared().state_hash());
    assert_ne!(open, prepared());
}

/// The hound `owner` raises with Test Call Hound now.
fn raise_hound(arena: &mut Arena, owner: usize) -> usize {
    assert_eq!(
        refused(&cast(arena, owner, "test_call_hound", None), owner),
        None
    );
    arena
        .fighters
        .iter()
        .rposition(|unit| unit.unit.is_some_and(|unit| unit.owner == owner) && unit.health > 0)
        .expect("the hound rose")
}

#[test]
fn a_summon_is_held_behind_the_gate_and_bites_no_one() {
    let mut arena = prepared();
    let layout = arena.layout().clone();
    let hound = raise_hound(&mut arena, 0);
    let room = layout
        .room_holding(arena.fighters[hound].position)
        .expect("the hound rises in its owner's room")
        .clone();
    let gate = layout.gated_region(&room);
    // Sent at an enemy out on the floor beyond the gate (within its
    // leash), it runs into the gate.
    arena.fighters[1].position = Position {
        x: arena.fighters[hound].position.x,
        z: gate.min.z - 8_000,
    };
    assert_eq!(layout.room_holding(arena.fighters[1].position), None);
    let state = arena.fighters[hound].unit.as_mut().unwrap();
    state.order = crate::summons::Order::Attack { target: 1 };
    state.order_until = crate::summons::UNTIL_REPLACED;
    for _ in 0..120 {
        let events = arena.step(&[]);
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, ArenaEvent::Hit { .. })),
            "{events:?}"
        );
        let at = arena.fighters[hound].position;
        assert!(gate.contains(at), "{at:?}");
    }
    assert_eq!(arena.fighters[hound].position.z, gate.min.z, "at the gate");
}

#[test]
fn stealth_drawn_in_the_phase_lasts_into_the_round() {
    let mut arena = prepared();
    assert_eq!(refused(&cast(&mut arena, 0, "test_veil", Some(0)), 0), None);
    assert!(crate::stealth::stealth(&arena.fighters[0].auras).is_some());
    until_the_round(&mut arena);
    arena.step(&[]);
    assert!(crate::stealth::stealth(&arena.fighters[0].auras).is_some());
}

#[test]
fn lockouts_diminishing_returns_swings_and_charges_reset_with_the_round() {
    let mut arena = prepared();
    while arena.tick() + 2 < PREPARATION {
        arena.step(&[]);
    }
    let quickdraw = spell("test_quickdraw");
    let def = quickdraw.spell();
    assert_eq!(def.charges, 2);
    let rules = crate::data::CombatData::embedded().rules();
    for fighter in &mut arena.fighters[..4] {
        let school = spell("pulse").spell().school.unwrap();
        fighter.lockouts.lock(school, 600);
        fighter
            .diminishing
            .apply(crate::diminishing::DrKind::Stun, 60, rules);
        fighter.swing_remaining = 50;
        fighter.cooldowns[quickdraw.index()] = 2 * def.cooldown_ticks;
        assert_eq!(fighter.charges(quickdraw), 0);
    }
    until_the_round(&mut arena);
    for (actor, fighter) in arena.fighters[..4].iter().enumerate() {
        assert!(fighter.lockouts.is_empty(), "{actor}");
        assert!(fighter.diminishing.is_empty(), "{actor}");
        assert_eq!(fighter.swing_remaining, 0, "{actor}");
        assert_eq!(fighter.charges(quickdraw), 2, "{actor}");
    }
}

#[test]
fn a_cast_under_way_as_the_gates_open_completes_in_the_round() {
    let mut arena = prepared();
    while arena.tick() + 10 < PREPARATION {
        arena.step(&[]);
    }
    let point = arena.fighters[2].position;
    arena.fighters[2].gcd_remaining = 0;
    let events = arena.step(&[ArenaCommand::CastAt {
        actor: 2,
        spell: spell("test_ground_mend"),
        point,
    }]);
    assert_eq!(refused(&events, 2), None, "{events:?}");
    until_the_round(&mut arena);
    assert!(arena.fighters[2].active_cast.is_some(), "it carries over");
    let mut completed = false;
    for _ in 0..(2 * crate::TICKS_PER_SECOND) {
        completed |= arena.step(&[]).iter().any(|event| {
            matches!(
                event,
                ArenaEvent::CastCompleted { actor: 2, spell: done, .. }
                    if *done == spell("test_ground_mend")
            )
        });
    }
    assert!(completed);
}

#[test]
fn an_expiring_procs_teleport_to_the_companion_is_held_at_the_gate() {
    let mut arena = prepared();
    let layout = arena.layout().clone();
    let room = layout
        .room_holding(arena.fighters[0].position)
        .unwrap()
        .clone();
    let gate = layout.gated_region(&room);
    let hound = raise_hound(&mut arena, 0);
    // The hound stands out on the floor beyond the gate, within the
    // proc's reach (no gate holds it there).
    let floor = Position {
        x: arena.fighters[0].position.x,
        z: gate.min.z - 8_000,
    };
    assert_eq!(layout.room_holding(floor), None);
    assert_eq!(
        refused(&cast(&mut arena, 0, "test_rally", Some(0)), 0),
        None
    );
    let mut told = Vec::new();
    let mut expired = false;
    for _ in 0..(12 * crate::TICKS_PER_SECOND) {
        arena.fighters[hound].position = floor;
        let events = arena.step(&[]);
        told.extend(events.iter().filter_map(|event| match *event {
            ArenaEvent::Displaced { target: 0, to, .. } => Some(to),
            _ => None,
        }));
        expired |= events.iter().any(|event| {
            matches!(
                event,
                ArenaEvent::AuraRemoved {
                    target: 0,
                    spell: gone,
                    reason: AuraRemoval::Expired,
                    ..
                } if *gone == spell("test_rally")
            )
        });
        let at = arena.fighters[0].position;
        assert!(gate.contains(at), "{at:?}");
        if expired {
            break;
        }
    }
    assert!(expired && arena.preparing());
    assert_eq!(told, vec![arena.fighters[0].position], "the teleport, held");
}

#[test]
fn only_long_buffs_carry_into_the_round() {
    let mut arena = prepared();
    while arena.tick() + 40 < PREPARATION {
        arena.step(&[]);
    }
    // A bond and stealth (untimed), a shield, a heal over time and a
    // short buff, all cast late in the phase.
    for (actor, key, target) in [
        (0, "test_kinbond", Some(2)),
        (0, "test_ward", Some(2)),
        (0, "test_renew", Some(2)),
        (0, "test_rally", Some(0)),
        (2, "test_veil", Some(2)),
    ] {
        assert_eq!(
            refused(&cast(&mut arena, actor, key, target), actor),
            None,
            "{key}"
        );
    }
    let bears = |arena: &Arena, target: usize, key: &str| {
        arena.fighters[target]
            .auras
            .iter()
            .any(|aura| aura.spell == spell(key))
    };
    for (target, key) in [
        (2, "test_kinbond"),
        (2, "test_ward"),
        (2, "test_renew"),
        (0, "test_rally"),
        (2, "test_veil"),
    ] {
        assert!(bears(&arena, target, key), "{key} landed");
    }
    let mut ended = Vec::new();
    while arena.preparing() {
        for event in arena.step(&[]) {
            if let ArenaEvent::AuraRemoved {
                target,
                spell: gone,
                reason: AuraRemoval::Expired,
                ..
            } = event
            {
                ended.push((target, gone));
            }
        }
    }
    // Shields, heals over time and short buffs end as the gates open
    // (`Expired`); bonds and stealth carry on.
    for (target, key) in [(2, "test_ward"), (2, "test_renew"), (0, "test_rally")] {
        assert!(!bears(&arena, target, key), "{key} ended");
        assert!(ended.contains(&(target, spell(key))), "{key}: {ended:?}");
    }
    assert!(bears(&arena, 2, "test_kinbond"));
    assert!(crate::stealth::stealth(&arena.fighters[2].auras).is_some());
    // The resets happen as ever.
    for fighter in &arena.fighters[..4] {
        assert!(fighter.cooldowns.iter().all(|&cd| cd == 0));
    }
}

#[test]
fn a_timed_buff_carries_once_it_lasts_the_datas_minimum() {
    // Test Rally's buff lasts 10 s: it carries with a minimum of 10 s,
    // not with one a tick longer. A shield or a heal over time never does.
    let aura = |key: &str| Aura {
        spell: spell(key),
        effect: 0,
        caster: 0,
        remaining_ticks: 1,
        amount: 0,
    };
    let ten = 10 * crate::TICKS_PER_SECOND as u32;
    assert!(carries_into_the_round(&aura("test_rally"), ten));
    assert!(!carries_into_the_round(&aura("test_rally"), ten + 1));
    assert!(!carries_into_the_round(&aura("test_ward"), 0));
    assert!(!carries_into_the_round(&aura("test_renew"), 0));
    // Untimed auras carry under any minimum the data may set.
    let longest = crate::data::ticks(crate::data::MAX_CARRY_MIN_MS);
    assert!(carries_into_the_round(&aura("test_kinbond"), longest));
    assert!(carries_into_the_round(&aura("test_veil"), longest));
}
