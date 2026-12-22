//! Immunity, removal, Break Free and parry in matches (ADR 0104): damage,
//! category and harmful immunity and their events, refused crowd control
//! that counts no diminishing returns, untargetable units (casts, areas and
//! engagements), units that cannot act or move, paused damage over time,
//! early ends by a recast or a hostile action, removal of crowd control,
//! slows and damage over time, Break Free, the frontal parry, and restores
//! and hashes. The melee fixture's immunity spells are the subjects;
//! amounts come from the data, so retuning keeps the tests true.

use super::*;
use crate::diminishing::DrKind;
use crate::map::fixture;

/// A `team_size` match of the melee fixture, auto attacks off, everyone a
/// few metres apart on open floor. Teams are actor parity: 0, 2, 4 against
/// 1, 3, 5. Each fighter faces the next (toward +z is facing half a turn).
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

/// `actor` casts `spell` at `target` now, its GCD and cooldown cleared;
/// this tick's events (rejections included).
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

fn idle(arena: &mut Arena, ticks: u32) -> Vec<ArenaEvent> {
    (0..ticks).flat_map(|_| arena.step(&[])).collect()
}

fn hits(events: &[ArenaEvent]) -> Vec<(usize, usize, u32)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit {
                actor,
                target,
                damage,
                ..
            } => Some((actor, target, damage)),
            _ => None,
        })
        .collect()
}

fn immune(events: &[ArenaEvent]) -> Vec<(usize, usize, Source)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Immune {
                actor,
                target,
                source,
            } => Some((actor, target, source)),
            _ => None,
        })
        .collect()
}

fn parried(events: &[ArenaEvent]) -> Vec<(usize, usize, Source)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Parried {
                actor,
                target,
                source,
            } => Some((actor, target, source)),
            _ => None,
        })
        .collect()
}

fn removed(events: &[ArenaEvent], spell: &str) -> Vec<(usize, AuraRemoval)> {
    let spell = SpellId::named(spell);
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::AuraRemoved {
                target,
                spell: of,
                reason,
                ..
            } if of == spell => Some((target, reason)),
            _ => None,
        })
        .collect()
}

fn rejection(events: &[ArenaEvent]) -> Option<Rejection> {
    events.iter().find_map(|event| match *event {
        ArenaEvent::Rejected { reason, .. } => Some(reason),
        _ => None,
    })
}

fn holds(arena: &Arena, unit: usize, spell: &str) -> bool {
    let spell = SpellId::named(spell);
    arena.fighters[unit]
        .auras
        .iter()
        .any(|aura| aura.spell == spell)
}

fn spell(name: &str) -> Source {
    Source::Spell(SpellId::named(name))
}

#[test]
fn damage_immunity_takes_every_blow_with_an_immune_event_and_no_shield_drain() {
    let mut arena = fixture_match(1);
    cast(&mut arena, 1, "test_ward", 1);
    cast(&mut arena, 1, "test_vanish", 1);
    let health = arena.fighters[1].health;
    let shield = arena.fighters[1]
        .auras
        .iter()
        .map(|aura| aura.amount)
        .sum::<u32>();
    let events = cast(&mut arena, 0, "pulse", 1);
    assert!(hits(&events).is_empty(), "{events:?}");
    assert_eq!(immune(&events), [(0, 1, spell("pulse"))]);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Absorbed { .. }))
    );
    assert_eq!(arena.fighters[1].health, health);
    assert_eq!(
        arena.fighters[1]
            .auras
            .iter()
            .map(|aura| aura.amount)
            .sum::<u32>(),
        shield
    );
}

#[test]
fn harmful_immunity_refuses_debuffs_and_crowd_control_without_diminishing_returns() {
    let mut arena = fixture_match(1);
    cast(&mut arena, 1, "test_vanish", 1);
    // Crowd control: resisted as immune, no aura, no DR counted.
    let events = cast(&mut arena, 0, "test_bash", 1);
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::ControlResisted {
            target: 1,
            reason: Resisted::Immune,
            control: Control::Stun,
            ..
        }
    )));
    assert!(!holds(&arena, 1, "test_bash"));
    assert_eq!(
        arena.fighters[1]
            .diminishing
            .entry(DrKind::Stun)
            .applications,
        0
    );
    // Another debuff: an `Immune` naming the spell, no aura.
    let events = cast(&mut arena, 0, "test_sear", 1);
    assert_eq!(immune(&events), [(0, 1, spell("test_sear"))]);
    assert!(!holds(&arena, 1, "test_sear"));
    // A shield strip is refused too.
    cast(&mut arena, 1, "test_ward", 1);
    let events = cast(&mut arena, 0, "test_guardbreak", 1);
    // Each of its two purges and its blow (ADR 0105).
    assert_eq!(
        immune(&events),
        [
            (0, 1, spell("test_guardbreak")),
            (0, 1, spell("test_guardbreak")),
            (0, 1, spell("test_guardbreak"))
        ]
    );
    assert!(holds(&arena, 1, "test_ward"));
    // The bearer's own buffs still land.
    cast(&mut arena, 1, "test_hide", 1);
    assert!(holds(&arena, 1, "test_hide"));
}

#[test]
fn a_hostile_action_ends_the_immunity_that_ends_on_one_and_stops_swings() {
    let mut arena = fixture_match(1);
    arena.set_auto_attacks(true);
    cast(&mut arena, 0, "test_vanish", 0);
    // No swings meanwhile, though an enemy is in reach.
    let events = idle(&mut arena, 40);
    assert!(
        !hits(&events).iter().any(|&(actor, _, _)| actor == 0),
        "{events:?}"
    );
    // A friendly spell keeps it.
    cast(&mut arena, 0, "test_hide", 0);
    assert!(holds(&arena, 0, "test_vanish"));
    // A hostile one ends it, its quickening too.
    let events = cast(&mut arena, 0, "pulse", 1);
    assert_eq!(
        removed(&events, "test_vanish"),
        [(0, AuraRemoval::Cancelled), (0, AuraRemoval::Cancelled)]
    );
    assert!(!holds(&arena, 0, "test_vanish"));
    // The blow itself lands.
    assert!(
        hits(&events)
            .iter()
            .any(|&(actor, target, _)| (actor, target) == (0, 1))
    );
}

#[test]
fn a_seal_holds_its_bearer_still_refuses_casts_and_a_recast_ends_it() {
    let mut arena = fixture_match(1);
    // Usable while stunned.
    cast(&mut arena, 1, "test_bash", 0);
    assert!(arena.fighters[0].auras.controls().lost_control());
    cast(&mut arena, 0, "test_seal", 0);
    assert!(holds(&arena, 0, "test_seal"));
    arena.fighters[0]
        .auras
        .remove_where(|aura| aura.spell == SpellId::named("test_bash"));
    // Cannot cast, walk or jump.
    assert_eq!(
        rejection(&try_cast(&mut arena, 0, "pulse", 1)),
        Some(Rejection::CannotAct)
    );
    let before = arena.fighters[0].position;
    arena.step(&[ArenaCommand::Move {
        actor: 0,
        x: 1_000,
        z: 0,
    }]);
    assert_eq!(arena.fighters[0].position, before);
    assert_eq!(
        rejection(&arena.step(&[ArenaCommand::Jump { actor: 0 }])),
        Some(Rejection::CannotAct)
    );
    // A recast ends it at once: no cooldown or GCD charged.
    let gcd = arena.fighters[0].gcd_remaining;
    let events = try_cast(&mut arena, 0, "test_seal", 0);
    assert_eq!(rejection(&events), None);
    assert_eq!(removed(&events, "test_seal"), [(0, AuraRemoval::Cancelled)]);
    assert!(!holds(&arena, 0, "test_seal"));
    assert_eq!(arena.fighters[0].gcd_remaining, gcd.saturating_sub(1));
    // Free again.
    cast(&mut arena, 0, "pulse", 1);
}

#[test]
fn an_untargetable_unit_refuses_enemy_casts_drops_engagements_and_areas_pass_it() {
    let mut arena = fixture_match(2);
    arena.set_auto_attacks(true);
    // Actor 0 engages actor 1 with a cast.
    cast(&mut arena, 0, "pulse", 1);
    assert_eq!(arena.fighters[0].engaged.map(|e| e.actor), Some(1));
    cast(&mut arena, 1, "test_interstice", 1);
    assert_eq!(
        rejection(&try_cast(&mut arena, 0, "pulse", 1)),
        Some(Rejection::Untargetable)
    );
    // Its allies still target it.
    cast(&mut arena, 3, "mend", 1);
    idle(&mut arena, 1);
    assert_ne!(arena.fighters[0].engaged.map(|e| e.actor), Some(1));
    // An area of crowd control passes it by and takes the other enemy.
    let events = cast(&mut arena, 0, "test_nova", 0);
    let stunned: Vec<_> = events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::ControlApplied { target, .. } => Some(target),
            _ => None,
        })
        .collect();
    assert_eq!(stunned, [3]);
    // No swings land on it.
    let events = idle(&mut arena, 40);
    assert!(
        !hits(&events).iter().any(|&(_, target, _)| target == 1),
        "{events:?}"
    );
}

#[test]
fn an_area_picks_an_immune_unit_which_takes_nothing() {
    let mut arena = fixture_match(2);
    cast(&mut arena, 1, "test_seal", 1);
    let events = cast(&mut arena, 0, "test_burst", 1);
    // Both enemies are picked; the sealed one takes nothing.
    assert_eq!(immune(&events), [(0, 1, spell("test_burst"))]);
    assert_eq!(
        hits(&events)
            .iter()
            .map(|&(_, target, _)| target)
            .collect::<Vec<_>>(),
        [3]
    );
}

#[test]
fn a_paused_damage_over_time_neither_pulses_nor_runs_down() {
    let mut arena = fixture_match(1);
    cast(&mut arena, 0, "test_venom", 1);
    idle(&mut arena, 5);
    cast(&mut arena, 1, "test_interstice", 1);
    let venom = SpellId::named("test_venom");
    let left = |arena: &Arena| {
        arena.fighters[1]
            .auras
            .iter()
            .find(|aura| aura.spell == venom)
            .map(|aura| aura.remaining_ticks)
    };
    let frozen = left(&arena);
    let events = idle(&mut arena, 60);
    assert!(
        !hits(&events).iter().any(|&(_, target, _)| target == 1),
        "{events:?}"
    );
    assert!(immune(&events).is_empty());
    assert_eq!(left(&arena), frozen);
    // Ended, the pulses go on.
    try_cast(&mut arena, 1, "test_interstice", 1);
    let events = idle(&mut arena, 30);
    assert!(hits(&events).iter().any(|&(_, target, _)| target == 1));
    assert!(left(&arena) < frozen);
}

#[test]
fn category_immunity_takes_only_its_category_and_removal_takes_damage_over_time() {
    let mut arena = fixture_match(1);
    cast(&mut arena, 0, "test_venom", 1);
    assert!(holds(&arena, 1, "test_venom"));
    let events = cast(&mut arena, 1, "test_antidote", 1);
    assert_eq!(
        removed(&events, "test_venom"),
        [(1, AuraRemoval::Dispelled)]
    );
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::Dispelled {
            actor: 1,
            target: 1,
            ..
        }
    )));
    assert!(!holds(&arena, 1, "test_venom"));
    // A new Poison damage over time lands but deals nothing.
    cast(&mut arena, 0, "test_venom", 1);
    assert!(holds(&arena, 1, "test_venom"));
    let events = idle(&mut arena, 40);
    assert!(!hits(&events).iter().any(|&(_, target, _)| target == 1));
    assert!(immune(&events).iter().all(|&(_, target, source)| {
        target == 1 && source == Source::Periodic(SpellId::named("test_venom"))
    }));
    assert!(!immune(&events).is_empty());
    // A Shadow blow lands.
    let events = cast(&mut arena, 0, "pulse", 1);
    assert_eq!(hits(&events).len(), 1);
    // Mithridate's removal takes every damage over time, bleeds included
    // (its kit text; decided 2026-12-12, ADR 0105); the bleed's healing
    // reduction is not damage over time and stays.
    let mut arena = fixture_match(1);
    cast(&mut arena, 0, "test_venom", 1);
    cast(&mut arena, 0, "test_gash", 1);
    let events = cast(&mut arena, 1, "test_antidote", 1);
    assert_eq!(
        removed(&events, "test_venom"),
        [(1, AuraRemoval::Dispelled)]
    );
    assert_eq!(removed(&events, "test_gash"), [(1, AuraRemoval::Dispelled)]);
    let gash = SpellId::named("test_gash");
    assert!(arena.fighters[1].auras.iter().all(|aura| aura.spell != gash
        || !matches!(
            aura.spec().map(|spec| spec.effect),
            Some(AuraEffect::DamageOverTime { .. })
        )));
}

#[test]
fn a_category_removal_takes_only_that_categorys_damage_over_time() {
    // The optional `category` of `RemovePeriodicDamage` (no fixture uses
    // it since Mithridate takes all): Poison takes the venom, not the
    // Blood bleed; no category takes both.
    let mut arena = fixture_match(1);
    cast(&mut arena, 0, "test_venom", 1);
    cast(&mut arena, 0, "test_gash", 1);
    let periodic: Vec<Aura> = arena.fighters[1]
        .auras
        .iter()
        .filter(|aura| {
            matches!(
                aura.spec().map(|spec| spec.effect),
                Some(AuraEffect::DamageOverTime { .. })
            )
        })
        .copied()
        .collect();
    assert_eq!(periodic.len(), 2);
    let poison = Removal::Periodic(Some(crate::spells::DamageCategory::Poison));
    let taken: Vec<SpellId> = periodic
        .iter()
        .filter(|aura| poison.takes(aura))
        .map(|aura| aura.spell)
        .collect();
    assert_eq!(taken, [SpellId::named("test_venom")]);
    assert!(
        periodic
            .iter()
            .all(|aura| Removal::Periodic(None).takes(aura))
    );
}

#[test]
fn unchaining_removes_roots_and_slows_then_refuses_them() {
    let mut arena = fixture_match(1);
    cast(&mut arena, 0, "test_pin", 1);
    assert!(arena.fighters[1].auras.controls().has(Control::Root));
    let events = cast(&mut arena, 1, "test_unchain", 1);
    assert_eq!(
        removed(&events, "test_pin"),
        [(1, AuraRemoval::Dispelled), (1, AuraRemoval::Dispelled)]
    );
    assert!(!holds(&arena, 1, "test_pin"));
    let events = cast(&mut arena, 0, "test_pin", 1);
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::ControlResisted {
            reason: Resisted::Immune,
            control: Control::Root,
            ..
        }
    )));
    assert_eq!(immune(&events), [(0, 1, spell("test_pin"))]);
    assert!(!holds(&arena, 1, "test_pin"));
    // Other crowd control still lands.
    cast(&mut arena, 0, "test_bash", 1);
    assert!(holds(&arena, 1, "test_bash"));
}

#[test]
fn break_free_ends_stuns_incapacitates_and_fears_but_not_roots() {
    let mut arena = fixture_match(1);
    let break_free = SpellId::named("break_free");
    assert!(arena.fighters[0].knows(break_free));
    cast(&mut arena, 1, "test_bash", 0);
    cast(&mut arena, 1, "test_pin", 0);
    // Usable while stunned, off the global cooldown.
    arena.fighters[0].gcd_remaining = 5;
    arena.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: break_free,
        target: Some(0),
    }]);
    assert!(!arena.fighters[0].auras.controls().lost_control());
    assert!(arena.fighters[0].auras.controls().has(Control::Root));
    assert!(holds(&arena, 0, "test_pin"));
    assert_eq!(arena.fighters[0].gcd_remaining, 4);
    assert_eq!(
        arena.fighters[0].cooldowns[break_free.index()],
        break_free.spell().cooldown_ticks - 1
    );
    // A same-tick incapacitate goes too.
    arena.fighters[0].cooldowns[break_free.index()] = 0;
    arena.step(&[
        ArenaCommand::Cast {
            actor: 1,
            spell: SpellId::named("test_melee_sap"),
            target: Some(0),
        },
        ArenaCommand::Cast {
            actor: 0,
            spell: break_free,
            target: Some(0),
        },
    ]);
    assert!(!arena.fighters[0].auras.controls().lost_control());
}

#[test]
fn a_parry_takes_weapon_blows_from_the_front_only() {
    let mut arena = fixture_match(1);
    arena.set_auto_attacks(true);
    // Actor 1 (north of 0) faces 0 (toward -z: facing 0).
    arena.fighters[1].facing = 0;
    cast(&mut arena, 1, "test_guard", 1);
    let events = cast(&mut arena, 0, "test_cleave", 1);
    // The cast turned the auto attack on: its swing is parried with it.
    assert_eq!(
        parried(&events),
        [(0, 1, spell("test_cleave")), (0, 1, Source::AutoAttack)]
    );
    assert!(
        !hits(&events)
            .iter()
            .any(|&(actor, target, _)| (actor, target) == (0, 1))
    );
    // So is every later one from the front.
    let events = idle(&mut arena, 40);
    assert!(
        parried(&events)
            .iter()
            .any(|&(_, _, source)| source == Source::AutoAttack)
    );
    assert!(
        !hits(&events)
            .iter()
            .any(|&(actor, target, _)| (actor, target) == (0, 1))
    );
    // A spell that is no weapon blow lands, reduced.
    let events = cast(&mut arena, 0, "pulse", 1);
    assert_eq!(hits(&events).len(), 1);
    assert!(parried(&events).is_empty());
    // From behind the weapon lands.
    arena.fighters[1].facing = 1 << 15;
    let events = cast(&mut arena, 0, "test_cleave", 1);
    assert!(parried(&events).is_empty());
    assert!(
        hits(&events)
            .iter()
            .any(|&(actor, target, _)| (actor, target) == (0, 1))
    );
}

/// A stun and an immunity landing in the same tick: every check reads the
/// state before the tick's casts, so the stun lands (the immunity was not
/// there yet) and so does the immunity, whatever the command order.
#[test]
fn immunity_never_depends_on_command_order() {
    let run = |reverse: bool| {
        let mut arena = fixture_match(1);
        let mut commands = vec![
            ArenaCommand::Cast {
                actor: 0,
                spell: SpellId::named("test_bash"),
                target: Some(1),
            },
            ArenaCommand::Cast {
                actor: 1,
                spell: SpellId::named("test_vanish"),
                target: Some(1),
            },
        ];
        if reverse {
            commands.reverse();
        }
        let events = arena.step(&commands);
        assert!(holds(&arena, 1, "test_bash"), "{events:?}");
        assert!(holds(&arena, 1, "test_vanish"), "{events:?}");
        assert!(arena.fighters[1].auras.controls().has(Control::Stun));
        assert!(!events.iter().any(|event| matches!(
            event,
            ArenaEvent::ControlResisted { .. } | ArenaEvent::Immune { .. }
        )));
        // From the next tick on the immunity holds: a second stun is refused.
        arena.fighters[1]
            .auras
            .remove_where(|aura| aura.spell == SpellId::named("test_bash"));
        let events = cast(&mut arena, 0, "test_bash", 1);
        assert!(events.iter().any(|event| matches!(
            event,
            ArenaEvent::ControlResisted {
                reason: Resisted::Immune,
                ..
            }
        )));
        (arena.state_hash(), events.len())
    };
    assert_eq!(run(false), run(true));
}

/// Harmful immunity (ADR 0104) refuses an enemy's interrupt (the cast goes
/// on, no lockout) and ignores its refresh of an aura already there.
#[test]
fn harmful_immunity_refuses_interrupts_and_ignores_enemy_refreshes() {
    let mut arena = fixture_match(1);
    // A debuff already on the bearer before the immunity.
    cast(&mut arena, 0, "test_sear", 1);
    idle(&mut arena, 30);
    cast(&mut arena, 1, "test_vanish", 1);
    let sear = SpellId::named("test_sear");
    let left = |arena: &Arena| {
        arena.fighters[1]
            .auras
            .iter()
            .find(|aura| aura.spell == sear)
            .map(|aura| aura.remaining_ticks)
            .unwrap()
    };
    let before = left(&arena);
    let events = cast(&mut arena, 0, "test_reopen", 1);
    assert_eq!(left(&arena), before - 1, "refreshed: {events:?}");
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::AuraRefreshed { .. }))
    );
    assert!(hits(&events).is_empty());
    // A timed cast of the bearer's own goes on through an interrupt.
    cast(&mut arena, 1, "mend", 1);
    assert!(arena.fighters[1].active_cast.is_some());
    let events = cast(&mut arena, 0, "quell", 1);
    assert_eq!(immune(&events), [(0, 1, spell("quell"))]);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::CastInterrupted { .. }))
    );
    assert!(arena.fighters[1].active_cast.is_some());
    assert!(arena.fighters[1].lockouts.is_empty());
}

/// A zone's `Inside` aura and its `Enter` blow are refused by the
/// bearer's immunity; the unit still holds its place in the zone.
#[test]
fn a_zones_inside_aura_and_entry_blow_are_refused_by_immunity() {
    let mut arena = fixture_match(1);
    cast(&mut arena, 1, "test_vanish", 1);
    let mire = SpellId::named("test_ground_mire");
    let events = arena.step(&[ArenaCommand::CastAt {
        actor: 0,
        spell: mire,
        point: arena.fighters[1].position,
    }]);
    assert!(rejection(&events).is_none(), "{events:?}");
    let delay = mire.spell().area.as_ref().unwrap().delay_ticks;
    let events = idle(&mut arena, delay + 2);
    assert!(arena.fighters[0].areas[0].holds(1));
    assert_eq!(immune(&events), [(0, 1, spell("test_ground_mire"))]);
    assert!(hits(&events).is_empty());
    assert!(!holds(&arena, 1, "test_ground_mire"));
    // The caster, its ally, holds the zone's ally aura as usual.
    assert!(holds(&arena, 0, "test_ground_mire"));
}

/// Break Free has no school (ADR 0104, ADR 0107): a silence or an
/// interrupt's lockout on top of a stun never keeps it from being pressed,
/// while an ability usable only while stunned is still shut out by a
/// silence (and, with a school, only by its own school's lockout).
#[test]
fn break_free_is_usable_while_silenced_and_locked_out() {
    let mut arena = fixture_match(1);
    // Locked out: 1 interrupts 0's cast, then stuns it.
    cast(&mut arena, 0, "rift_bolt", 1);
    cast(&mut arena, 1, "quell", 0);
    assert!(arena.fighters[0].is_locked_out());
    cast(&mut arena, 1, "test_bash", 0);
    assert!(arena.fighters[0].auras.controls().lost_control());
    // Rift Bolt's school is locked; the seal's (another) is not.
    assert_eq!(
        arena.can_cast(0, SpellId::named("pulse"), Some(1)),
        Err(Rejection::Stunned)
    );
    assert_eq!(
        arena.can_cast(0, SpellId::named("test_seal"), Some(0)),
        Ok(())
    );
    cast(&mut arena, 0, "break_free", 0);
    assert!(!arena.fighters[0].auras.controls().lost_control());
    assert!(arena.fighters[0].is_locked_out());
    // Silenced (by the test class's Hush) and stunned.
    arena.fighters[0].lockouts = crate::schools::Lockouts::EMPTY;
    let hush = SpellId::named("hush");
    arena.fighters[0].auras.apply(Aura {
        spell: hush,
        effect: 0,
        caster: 1,
        remaining_ticks: 60,
        amount: 0,
    });
    cast(&mut arena, 1, "test_bash", 0);
    let controls = arena.fighters[0].auras.controls();
    assert!(controls.lost_control() && controls.has(Control::Silence));
    assert_eq!(
        rejection(&try_cast(&mut arena, 0, "test_seal", 0)),
        Some(Rejection::Silenced)
    );
    cast(&mut arena, 0, "break_free", 0);
    let controls = arena.fighters[0].auras.controls();
    assert!(!controls.lost_control());
    // Break Free never removes the silence itself.
    assert!(controls.has(Control::Silence));
}

#[test]
fn restores_and_hashes_cover_immunities() {
    let mut arena = fixture_match(1);
    cast(&mut arena, 0, "test_venom", 1);
    cast(&mut arena, 1, "test_interstice", 1);
    cast(&mut arena, 0, "test_guard", 0);
    let fighters = arena.fighters.clone();
    let mut restored = Arena::restore(fixture(), arena.tick(), fighters, None)
        .unwrap()
        .with_seed(arena.seed());
    restored.set_auto_attacks(false);
    assert_eq!(restored.state_hash(), arena.state_hash());
    for _ in 0..90 {
        let events = arena.step(&[]);
        assert_eq!(restored.step(&[]), events);
        assert_eq!(restored.state_hash(), arena.state_hash());
    }
}

#[test]
fn a_timed_cast_at_a_unit_turning_untargetable_ends() {
    let mut arena = fixture_match(1);
    cast(&mut arena, 0, "rift_bolt", 1);
    assert!(arena.fighters[0].active_cast.is_some());
    cast(&mut arena, 1, "test_interstice", 1);
    let events = idle(&mut arena, 60);
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::CastInterrupted {
            actor: 0,
            reason: InterruptReason::Untargetable,
            ..
        }
    )));
    assert!(hits(&events).is_empty());
}
