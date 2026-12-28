//! Spell schools and per-school lockouts in matches (ADR 0107): an
//! interrupt locks the stopped spell's school for the interrupter's
//! lockout, other schools and schoolless abilities stay castable, two
//! schools lock independently, a schoolless cast locks nothing, abilities
//! usable while stunned or silenced, and restores and hashes. The melee
//! fixture's spells are the subjects; amounts and schools come from the
//! data, so retuning keeps the tests true.

use super::*;
use crate::map::fixture;
use crate::schools::{Lockouts, School};

/// A 1v1 of the melee fixture, auto attacks off, a few metres apart.
fn fixture_duel() -> Arena {
    let mut arena = Arena::seated(fixture(), &[Class::TestMelee; 2]).unwrap();
    arena.set_auto_attacks(false);
    for (actor, fighter) in arena.fighters.iter_mut().enumerate() {
        fighter.position = Position {
            x: 45_000,
            z: -30_000 + actor as i32 * 1_200,
        };
    }
    arena
}

/// `actor` casts `spell` at `target` now, its GCD and cooldown cleared.
fn try_cast(arena: &mut Arena, actor: usize, spell: &str, target: usize) -> Vec<ArenaEvent> {
    let spell = SpellId::named(spell);
    let fighter = &mut arena.fighters[actor];
    fighter.gcd_remaining = 0;
    fighter.cooldowns[spell.index()] = 0;
    arena.step(&[ArenaCommand::Cast {
        actor,
        spell,
        target: Some(target),
    }])
}

/// As [`try_cast`], refusing any rejection.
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

fn school(spell: &str) -> School {
    SpellId::named(spell).spell().school.unwrap()
}

fn lockout(spell: &str) -> u32 {
    SpellId::named(spell).spell().interrupt_lockout_ticks()
}

/// Whether `actor` may cast `spell` at `target` now, its GCD and cooldown
/// aside.
fn can(arena: &mut Arena, actor: usize, spell: &str, target: usize) -> Result<(), Rejection> {
    let spell = SpellId::named(spell);
    arena.fighters[actor].gcd_remaining = 0;
    arena.fighters[actor].cooldowns[spell.index()] = 0;
    arena.can_cast(actor, spell, Some(target))
}

/// The fixture's schools differ where the tests need them to.
#[test]
fn the_fixture_spells_sit_in_the_schools_the_tests_need() {
    assert_ne!(school("rift_bolt"), school("mend"));
    assert_eq!(school("rift_bolt"), school("pulse"));
    assert_ne!(school("test_command"), school("mend"));
    assert_eq!(SpellId::named("test_ground_mend").spell().school, None);
    assert_eq!(SpellId::named("break_free").spell().school, None);
    assert!(SpellId::named("test_ground_mend").spell().cast_ticks > 0);
    assert_ne!(lockout("quell"), lockout("test_kick"));
    assert!(lockout("quell") > 0 && lockout("test_kick") > 0);
    // The kick's school is a physical one (ADR 0105): never dispellable.
    assert!(school("test_kick").physical());
}

/// An interrupt locks only the stopped spell's school, for the
/// interrupter's lockout: that school's spells are refused, the fighter's
/// other schools and its schoolless abilities are not.
#[test]
fn an_interrupt_locks_only_the_stopped_spells_school() {
    let mut arena = fixture_duel();
    cast(&mut arena, 0, "rift_bolt", 1);
    let events = cast(&mut arena, 1, "quell", 0);
    assert!(events.contains(&ArenaEvent::CastInterrupted {
        actor: 0,
        spell: SpellId::named("rift_bolt"),
        reason: InterruptReason::Interrupted,
        by: Some(Interrupter {
            actor: 1,
            spell: SpellId::named("quell"),
            lockout_ticks: lockout("quell"),
        }),
    }));
    let locks: Vec<_> = arena.fighters[0].lockouts.active().collect();
    assert_eq!(locks, [(school("rift_bolt"), lockout("quell") - 1)]);
    // The locked school: refused (as a lockout always was).
    assert_eq!(can(&mut arena, 0, "pulse", 1), Err(Rejection::Silenced));
    assert_eq!(can(&mut arena, 0, "rift_bolt", 1), Err(Rejection::Silenced));
    // Another school, and schoolless abilities: castable.
    assert_eq!(can(&mut arena, 0, "mend", 0), Ok(()));
    assert_eq!(can(&mut arena, 0, "test_command", 0), Ok(()));
    assert_eq!(can(&mut arena, 0, "break_free", 0), Ok(()));
    let at = arena.fighters[0].position;
    assert_eq!(
        arena.can_cast_at(0, SpellId::named("test_ground_mend"), at),
        Ok(())
    );
    // The interrupter is not locked.
    assert!(arena.fighters[1].lockouts.is_empty());
    // It runs out on time.
    for _ in 1..lockout("quell") {
        arena.step(&[]);
    }
    assert!(arena.fighters[0].lockouts.is_empty());
    assert_eq!(can(&mut arena, 0, "pulse", 1), Ok(()));
}

/// The lock lasts the interrupting ability's lockout, not a fixed one.
#[test]
fn the_lockout_length_comes_from_the_interrupter() {
    let mut arena = fixture_duel();
    cast(&mut arena, 0, "rift_bolt", 1);
    let events = cast(&mut arena, 1, "test_kick", 0);
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::CastInterrupted { by: Some(by), .. }
            if by.lockout_ticks == lockout("test_kick")
    )));
    assert_eq!(
        arena.fighters[0].lockouts.remaining(school("rift_bolt")),
        lockout("test_kick") - 1
    );
}

/// Two schools locked by two interrupts each run their own lock: the
/// first to end frees its school while the other stays locked.
#[test]
fn two_schools_lock_independently() {
    let mut arena = fixture_duel();
    cast(&mut arena, 0, "rift_bolt", 1);
    cast(&mut arena, 1, "quell", 0);
    cast(&mut arena, 0, "mend", 0);
    cast(&mut arena, 1, "test_kick", 0);
    let bolt = school("rift_bolt");
    let mend = school("mend");
    // Quell's lock has counted down three ticks (its own, the mend's and
    // the kick's), the kick's one.
    assert_eq!(
        arena.fighters[0].lockouts.remaining(bolt),
        lockout("quell") - 3
    );
    assert_eq!(
        arena.fighters[0].lockouts.remaining(mend),
        lockout("test_kick") - 1
    );
    assert_eq!(can(&mut arena, 0, "pulse", 1), Err(Rejection::Silenced));
    assert_eq!(can(&mut arena, 0, "mend", 0), Err(Rejection::Silenced));
    assert_eq!(can(&mut arena, 0, "test_command", 0), Ok(()));
    // Quell's lock ends first (it is the shorter, and it began first).
    while arena.fighters[0].lockouts.remaining(bolt) > 0 {
        arena.step(&[]);
    }
    assert!(arena.fighters[0].lockouts.remaining(mend) > 0);
    assert_eq!(can(&mut arena, 0, "pulse", 1), Ok(()));
    assert_eq!(can(&mut arena, 0, "mend", 0), Err(Rejection::Silenced));
}

/// A new lock on a school already locked keeps the longer time.
#[test]
fn a_second_lock_on_a_school_keeps_the_longer_time() {
    let mut arena = fixture_duel();
    cast(&mut arena, 0, "rift_bolt", 1);
    cast(&mut arena, 1, "test_kick", 0);
    let bolt = school("rift_bolt");
    // A shorter lock on the same school (a cast usable while locked would
    // be needed to be interrupted again; the rule is the same `lock`).
    let before = arena.fighters[0].lockouts.remaining(bolt);
    arena.fighters[0].lockouts.lock(bolt, lockout("quell"));
    assert_eq!(arena.fighters[0].lockouts.remaining(bolt), before);
}

/// A cast with no school is stopped by an interrupt but locks nothing.
#[test]
fn a_schoolless_cast_is_stopped_and_locks_nothing() {
    let mut arena = fixture_duel();
    let mend = SpellId::named("test_ground_mend");
    let events = arena.step(&[ArenaCommand::CastAt {
        actor: 0,
        spell: mend,
        point: arena.fighters[0].position,
    }]);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Rejected { .. })),
        "{events:?}"
    );
    let events = cast(&mut arena, 1, "quell", 0);
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::CastInterrupted {
            actor: 0,
            reason: InterruptReason::Interrupted,
            by: Some(_),
            ..
        }
    )));
    assert!(arena.fighters[0].active_cast.is_none());
    assert!(arena.fighters[0].lockouts.is_empty());
}

/// Usable while stunned (Sealed Phylactery's `test_seal`): a stun stops
/// the fighter's other spells but not it.
#[test]
fn an_ability_usable_while_stunned_goes_through_a_stun() {
    let mut arena = fixture_duel();
    cast(&mut arena, 1, "test_bash", 0);
    assert!(arena.fighters[0].auras.controls().lost_control());
    assert_eq!(can(&mut arena, 0, "pulse", 1), Err(Rejection::Stunned));
    assert_eq!(
        can(&mut arena, 0, "test_command", 0),
        Err(Rejection::Stunned)
    );
    assert_eq!(can(&mut arena, 0, "test_seal", 0), Ok(()));
}

/// Usable while silenced (a hound command, `test_command`): a silence
/// stops every other spell but not it; a lockout of another school does
/// not stop it, a lockout of its own school does.
#[test]
fn a_command_goes_through_a_silence_and_other_schools_lockouts() {
    let mut arena = fixture_duel();
    // Silenced (the test class's Hush, laid on directly).
    arena.fighters[0].auras.apply(Aura {
        spell: SpellId::named("hush"),
        effect: 0,
        caster: 1,
        remaining_ticks: 60,
        amount: 0,
    });
    assert!(arena.fighters[0].auras.controls().has(Control::Silence));
    assert_eq!(can(&mut arena, 0, "pulse", 1), Err(Rejection::Silenced));
    assert_eq!(can(&mut arena, 0, "test_command", 0), Ok(()));
    cast(&mut arena, 0, "test_command", 0);
    // A Nature lockout (another school) leaves it; a Beast one does not.
    let mut arena = fixture_duel();
    arena.fighters[0].lockouts.lock(school("mend"), 30);
    assert_eq!(can(&mut arena, 0, "test_command", 0), Ok(()));
    arena.fighters[0].lockouts.lock(school("test_command"), 30);
    assert_eq!(
        can(&mut arena, 0, "test_command", 0),
        Err(Rejection::Silenced)
    );
}

/// Lockouts are rule state: a restore keeps them and plays on the same,
/// the state hash covers each school's timer, and a lock on a school the
/// fighter's kit lacks is refused.
#[test]
fn restores_and_hashes_cover_lockouts() {
    let mut arena = fixture_duel();
    cast(&mut arena, 0, "rift_bolt", 1);
    cast(&mut arena, 1, "quell", 0);
    cast(&mut arena, 0, "mend", 0);
    cast(&mut arena, 1, "test_kick", 0);
    let fighters = arena.fighters.clone();
    let mut restored = Arena::restore(fixture(), arena.tick(), fighters.clone(), None)
        .unwrap()
        .with_seed(arena.seed());
    restored.set_auto_attacks(false);
    assert_eq!(restored.state_hash(), arena.state_hash());
    for _ in 0..lockout("test_kick") {
        let events = arena.step(&[]);
        assert_eq!(restored.step(&[]), events);
        assert_eq!(restored.state_hash(), arena.state_hash());
    }
    assert!(arena.fighters[0].lockouts.is_empty());
    // The hash tells one school's lock from another's.
    let mut a = fixture_duel();
    let mut b = a.clone();
    a.fighters[0].lockouts.lock(school("rift_bolt"), 30);
    b.fighters[0].lockouts.lock(school("mend"), 30);
    assert_ne!(a.state_hash(), b.state_hash());
    // A school no timed spell of the fixture's kit belongs to (an
    // instant's, here the command's, cannot be interrupted), or a lock
    // longer than any the data allows.
    assert!(!lockable(arena.fighters[0].kit(), school("test_command")));
    let mut bad = fighters.clone();
    bad[0].lockouts = Lockouts::EMPTY;
    bad[0].lockouts.lock(school("test_command"), 30);
    assert!(Arena::restore(fixture(), arena.tick(), bad, None).is_none());
    let mut bad = fighters;
    bad[0].lockouts = Lockouts::EMPTY;
    bad[0].lockouts.lock(
        school("mend"),
        crate::data::ticks(crate::data::MAX_TIME_MS) + 1,
    );
    assert!(Arena::restore(fixture(), arena.tick(), bad, None).is_none());
}
