//! A unit cancels its own buffs (ADR 0146): a right-click on a buff ends
//! it, whoever cast it; a debuff, another unit's aura, a link, a passive's
//! aura and a `no_cancel` buff stay; cancelling a stealth leaves it. The
//! melee fixture's spells are the subjects.

use super::*;
use crate::map::fixture;

/// A `team_size` match of the melee fixture, everyone a little apart on
/// open floor (even actors one team, odd the other), auto attacks off.
fn fixture_match(team_size: usize) -> Arena {
    let classes = vec![Class::TestMelee; team_size * 2];
    let mut arena = Arena::seated(fixture(), &classes).unwrap();
    arena.set_auto_attacks(false);
    for (actor, fighter) in arena.fighters.iter_mut().enumerate() {
        fighter.position = Position {
            x: 45_000,
            z: -30_000 + actor as i32 * 1_200,
        };
    }
    arena
}

fn spell(key: &str) -> SpellId {
    SpellId::named(key)
}

/// Casts `key` from `actor` at `target` this tick, its GCD and cooldown
/// cleared, refusing any rejection.
fn cast(arena: &mut Arena, actor: usize, key: &str, target: usize) {
    let fighter = &mut arena.fighters[actor];
    fighter.gcd_remaining = 0;
    fighter.cooldowns[spell(key).index()] = 0;
    let events = arena.step(&[ArenaCommand::Cast {
        actor,
        spell: spell(key),
        target: Some(target),
    }]);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Rejected { .. })),
        "{key}: {events:?}"
    );
}

/// `actor` cancels its own auras of `key` this tick.
fn cancel(arena: &mut Arena, actor: usize, key: &str) -> Vec<ArenaEvent> {
    arena.step(&[ArenaCommand::CancelAura {
        actor,
        spell: spell(key),
    }])
}

fn bears(arena: &Arena, unit: usize, key: &str) -> bool {
    arena.fighters[unit]
        .auras
        .iter()
        .any(|aura| aura.spell == spell(key))
}

/// `(caster, bearer, reason)` of each removal of `key`'s auras.
fn removed(events: &[ArenaEvent], key: &str) -> Vec<(usize, usize, AuraRemoval)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::AuraRemoved {
                actor,
                target,
                spell: of,
                reason,
                ..
            } if of == spell(key) => Some((actor, target, reason)),
            _ => None,
        })
        .collect()
}

fn rejections(events: &[ArenaEvent]) -> Vec<Rejection> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Rejected { reason, .. } => Some(reason),
            _ => None,
        })
        .collect()
}

/// Whether every aura `key` leaves may be cancelled by its bearer.
fn cancellable(key: &str) -> bool {
    let spell = spell(key);
    let effects: Vec<u8> = (0..crate::auras::MAX_SPELL_EFFECTS as u8)
        .filter(|&effect| crate::auras::aura_spec(spell, effect).is_some())
        .collect();
    assert!(!effects.is_empty(), "{key} leaves an aura");
    effects
        .iter()
        .all(|&effect| crate::auras::cancellable(spell, effect))
}

/// A friend's buff on the unit ends when it cancels it, with an
/// `AuraRemoved` (`Cancelled`) naming its caster; the same buff on the
/// friend, and an enemy's debuff on the unit, stay.
#[test]
fn a_unit_cancels_a_friends_buff_on_itself_and_nothing_else() {
    let mut arena = fixture_match(2);
    // 2 (a teammate) renews 0, 0 renews 2, and 1 (an enemy) poisons 0.
    cast(&mut arena, 2, "test_renew", 0);
    cast(&mut arena, 0, "test_renew", 2);
    cast(&mut arena, 1, "test_venom", 0);
    assert!(bears(&arena, 0, "test_renew") && bears(&arena, 2, "test_renew"));
    assert!(bears(&arena, 0, "test_venom"));

    let events = cancel(&mut arena, 0, "test_renew");
    assert_eq!(
        removed(&events, "test_renew"),
        vec![(2, 0, AuraRemoval::Cancelled)]
    );
    assert!(!bears(&arena, 0, "test_renew"));
    assert!(bears(&arena, 2, "test_renew"), "another unit's buff stays");

    // A debuff stays, with no refusal.
    let events = cancel(&mut arena, 0, "test_venom");
    assert_eq!(removed(&events, "test_venom"), vec![]);
    assert_eq!(rejections(&events), vec![]);
    assert!(bears(&arena, 0, "test_venom"));
}

/// Links, a passive's auras, `no_cancel` buffs and debuffs are never
/// cancellable; buffs, shields and stealth are.
#[test]
fn only_plain_buffs_are_cancellable() {
    assert!(cancellable("test_renew"));
    assert!(cancellable("test_ward"));
    assert!(cancellable("test_veil"));
    assert!(!cancellable("test_venom"), "a debuff");
    assert!(!cancellable("test_kinbond"), "a link");
    assert!(!cancellable("test_brimming"), "a passive's auras");
    assert!(spell("test_hide").spell().no_cancel);
    assert!(!cancellable("test_hide"), "`no_cancel`");

    // A `no_cancel` buff stays when cancelled.
    let mut arena = fixture_match(1);
    cast(&mut arena, 0, "test_hide", 0);
    let events = cancel(&mut arena, 0, "test_hide");
    assert_eq!(removed(&events, "test_hide"), vec![]);
    assert!(bears(&arena, 0, "test_hide"));
    // A link between two allies stays on both.
    let mut arena = fixture_match(2);
    cast(&mut arena, 0, "test_kinbond", 2);
    assert!(bears(&arena, 0, "test_kinbond") || bears(&arena, 2, "test_kinbond"));
    let before = arena.fighters[2].auras.iter().count();
    let events = cancel(&mut arena, 2, "test_kinbond");
    assert_eq!(removed(&events, "test_kinbond"), vec![]);
    assert_eq!(arena.fighters[2].auras.iter().count(), before);
}

/// Cancelling a stealth leaves it (ADR 0112's hidden state goes with the
/// aura): the unit is no longer stealthed.
#[test]
fn cancelling_a_stealth_leaves_it() {
    let mut arena = fixture_match(1);
    cast(&mut arena, 0, "test_veil", 0);
    assert!(crate::stealth::is_stealthed(&arena.fighters[0].auras));
    let events = cancel(&mut arena, 0, "test_veil");
    assert_eq!(
        removed(&events, "test_veil"),
        vec![(0, 0, AuraRemoval::Cancelled)]
    );
    assert!(!crate::stealth::is_stealthed(&arena.fighters[0].auras));
}

/// A cancel goes beside a cast on the same tick; two in one tick are a
/// duplicate; the fallen cancel nothing.
#[test]
fn a_cancel_is_its_own_command() {
    let mut arena = fixture_match(1);
    cast(&mut arena, 0, "test_ward", 0);
    arena.fighters[0].gcd_remaining = 0;
    let events = arena.step(&[
        ArenaCommand::CancelAura {
            actor: 0,
            spell: spell("test_ward"),
        },
        ArenaCommand::Cast {
            actor: 0,
            spell: spell("test_renew"),
            target: Some(0),
        },
        ArenaCommand::CancelAura {
            actor: 0,
            spell: spell("test_renew"),
        },
    ]);
    assert_eq!(rejections(&events), vec![Rejection::Duplicate]);
    assert!(!bears(&arena, 0, "test_ward"));
    assert!(bears(&arena, 0, "test_renew"), "the cast went through");

    arena.fighters[0].health = 0;
    let events = cancel(&mut arena, 0, "test_renew");
    assert_eq!(rejections(&events), vec![Rejection::InvalidActor]);
}
