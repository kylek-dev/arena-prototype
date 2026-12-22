//! Dispels in matches (ADR 0105): ally cleanses by dispel type, by damage
//! category and of roots and slows, newest first and up to their count,
//! never loss of control or a silence, nor an effect whose ability says
//! `None`; a trigger per aura taken; the debuff transfer at half time with
//! its original caster kept; enemy purges by priority, and all shields
//! plus one buff; a shield break of every shield whatever its type (not a
//! dispel); refusals by immunity; events; and restores and hashes. The melee fixture's dispel spells are the subjects; amounts
//! and times come from the data, so retuning keeps the tests true.

use super::*;
use crate::dispel::DispelType;
use crate::map::fixture;
use crate::spells::Polarity;

/// A `team_size` match of the melee fixture, auto attacks off, everyone a
/// few metres apart on open floor. Teams are actor parity: 0, 2, 4 against
/// 1, 3, 5.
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

fn command(actor: usize, spell: &str, target: usize) -> ArenaCommand {
    ArenaCommand::Cast {
        actor,
        spell: SpellId::named(spell),
        target: Some(target),
    }
}

/// Clears the GCD and cooldown of every caster in `casts` and casts them
/// together this tick; this tick's events, refusing any rejection.
fn cast_all(arena: &mut Arena, casts: &[(usize, &str, usize)]) -> Vec<ArenaEvent> {
    for &(actor, spell, _) in casts {
        let fighter = &mut arena.fighters[actor];
        fighter.gcd_remaining = 0;
        fighter.cooldowns[SpellId::named(spell).index()] = 0;
    }
    let commands: Vec<_> = casts
        .iter()
        .map(|&(actor, spell, target)| command(actor, spell, target))
        .collect();
    let events = arena.step(&commands);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Rejected { .. })),
        "{events:?}"
    );
    events
}

fn cast(arena: &mut Arena, actor: usize, spell: &str, target: usize) -> Vec<ArenaEvent> {
    cast_all(arena, &[(actor, spell, target)])
}

fn idle(arena: &mut Arena, ticks: u32) -> Vec<ArenaEvent> {
    (0..ticks).flat_map(|_| arena.step(&[])).collect()
}

/// The spells of `unit`'s auras, in the order they landed.
fn held(arena: &Arena, unit: usize) -> Vec<SpellId> {
    arena.fighters[unit]
        .auras
        .iter()
        .map(|aura| aura.spell)
        .collect()
}

fn holds(arena: &Arena, unit: usize, spell: &str) -> bool {
    held(arena, unit).contains(&SpellId::named(spell))
}

/// `(actor, target, spell, removed aura)` of each `Dispelled`.
fn dispelled(events: &[ArenaEvent]) -> Vec<(usize, usize, SpellId, SpellId)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Dispelled {
                actor,
                target,
                spell,
                aura,
                ..
            } => Some((actor, target, spell, aura)),
            _ => None,
        })
        .collect()
}

fn ids(names: &[&str]) -> Vec<SpellId> {
    names.iter().map(|name| SpellId::named(name)).collect()
}

/// The amount of `spell`'s first `Heal` among its leaves.
fn heal_of(spell: &str) -> u32 {
    SpellId::named(spell)
        .spell()
        .leaves()
        .into_iter()
        .find_map(|effect| match effect {
            SpellEffect::Heal { amount, .. } => Some(*amount),
            _ => None,
        })
        .expect("a heal")
}

/// The amount of `spell`'s first `GainResource` among its leaves.
fn gain_of(spell: &str) -> u32 {
    SpellId::named(spell)
        .spell()
        .leaves()
        .into_iter()
        .find_map(|effect| match effect {
            SpellEffect::GainResource { amount, .. } => Some(*amount),
            _ => None,
        })
        .expect("a gain")
}

fn energy(arena: &Arena, unit: usize) -> u32 {
    arena.fighters[unit].resource(crate::classes::Resource::Energy)
}

#[test]
fn every_fixture_debuff_names_a_dispel_type() {
    for &spell in SpellId::all() {
        if spell
            .spell()
            .leaves()
            .iter()
            .any(|effect| effect.polarity() == Some(Polarity::Debuff))
        {
            assert!(spell.spell().dispel.is_some(), "{spell:?}");
        }
    }
    assert_eq!(
        SpellId::named("test_venom").spell().dispel,
        Some(DispelType::Poison)
    );
    assert_eq!(
        SpellId::named("test_bash").spell().dispel,
        Some(DispelType::Undispellable)
    );
}

#[test]
fn a_cleanse_takes_its_count_of_its_type_newest_first_and_fires_per_removal() {
    let mut arena = fixture_match(2);
    // Unit 0 is hurt, then carries a healing reduction (sear, never
    // dispelled), two Magic debuffs (brand and hex), a Poison one and a
    // physical stun.
    cast(&mut arena, 1, "pulse", 0);
    for spell in [
        "test_sear",
        "test_brand",
        "test_hex",
        "test_venom",
        "test_bash",
    ] {
        cast(&mut arena, 1, spell, 0);
    }
    assert!(holds(&arena, 0, "test_bash"));
    let energy_before = energy(&arena, 2);
    let healing_taken = arena.fighters[0].auras.healing_taken_percent();
    let events = cast(&mut arena, 2, "test_rinse", 0);
    // Two, the newest first: the hex, then the brand.
    let rinse = SpellId::named("test_rinse");
    assert_eq!(
        dispelled(&events),
        [
            (2, 0, rinse, SpellId::named("test_hex")),
            (2, 0, rinse, SpellId::named("test_brand"))
        ]
    );
    assert!(holds(&arena, 0, "test_sear"), "a healing reduction stays");
    assert!(holds(&arena, 0, "test_venom"), "Poison is not its type");
    assert!(holds(&arena, 0, "test_bash"), "never a stun");
    // Each one taken heals the friend and gives the caster Energy. The
    // heal reads the state before this tick (its sear still cuts it).
    let heal = crate::auras::modified_amount(heal_of("test_rinse"), 0, healing_taken);
    let healed: Vec<u32> = events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Healed {
                actor: 2,
                target: 0,
                amount,
                source,
                ..
            } if source == Source::Spell(rinse) => Some(amount),
            _ => None,
        })
        .collect();
    assert_eq!(healed, [heal, heal]);
    assert_eq!(energy(&arena, 2), energy_before + 2 * gain_of("test_rinse"));
    // A cleanse with nothing to take fires nothing.
    let mut clean = fixture_match(2);
    let before = energy(&clean, 2);
    let events = cast(&mut clean, 2, "test_rinse", 0);
    assert!(dispelled(&events).is_empty());
    assert_eq!(energy(&clean, 2), before);
}

#[test]
fn crowd_control_follows_its_dispel_type_and_physical_control_stays() {
    let mut arena = fixture_match(2);
    // Unit 2 stands out of the nova's reach, within its spells' range.
    arena.fighters[2].position.z = -10_000;
    // A Magic stun (the nova), a physical stun (`None`, the bash) and a
    // `None` debuff (the challenge).
    cast(&mut arena, 1, "test_nova", 1);
    assert!(holds(&arena, 0, "test_nova") && !holds(&arena, 2, "test_nova"));
    cast(&mut arena, 3, "test_bash", 0);
    cast(&mut arena, 3, "test_challenge", 0);
    // A cleanse that leaves crowd control takes none of them.
    let events = cast(&mut arena, 2, "test_shoulder", 0);
    assert!(dispelled(&events).is_empty(), "{events:?}");
    // A Magic cleanse takes the Magic stun, never the physical one.
    let events = cast(&mut arena, 2, "test_rinse", 0);
    assert_eq!(
        dispelled(&events),
        [(
            2,
            0,
            SpellId::named("test_rinse"),
            SpellId::named("test_nova")
        )]
    );
    assert!(!holds(&arena, 0, "test_nova"));
    assert!(holds(&arena, 0, "test_bash") && holds(&arena, 0, "test_challenge"));
}

/// A bleed goes only to a cleanse naming Bleed; a healing reduction to no
/// cleanse, only to a transfer that names it (Shoulder the Wound, decided
/// 2026-12-12).
#[test]
fn a_bleed_goes_only_to_a_cleanse_naming_it_and_healing_reduction_only_to_a_transfer() {
    let shoulder = SpellId::named("test_shoulder");
    let both_reductions = [
        (2, 0, shoulder, SpellId::named("test_sear")),
        (2, 0, shoulder, SpellId::named("test_gash")),
    ];
    // The transfer draws two of the three from the match's seed (keyed by
    // spell index, so the data's order changes which seed): the first seed
    // whose draw takes both healing reductions, leaving the bleed.
    let mut arena = (0..64)
        .find_map(|seed| {
            let mut arena = fixture_match(2).with_seed(seed);
            // A bleed with its healing reduction, and a healing reduction
            // alone.
            cast(&mut arena, 1, "test_gash", 0);
            cast(&mut arena, 1, "test_sear", 0);
            // Neither a Magic cleanse nor a category cleanse takes the
            // bleed.
            for cleanse in ["test_rinse", "test_salts"] {
                let events = cast(&mut arena, 2, cleanse, 0);
                assert!(dispelled(&events).is_empty(), "{cleanse}: {events:?}");
            }
            let events = cast(&mut arena, 2, "test_shoulder", 0);
            let bleed_left = arena.fighters[0]
                .auras
                .iter()
                .map(|aura| (aura.spell, aura.effect))
                .eq([(SpellId::named("test_gash"), 0)]);
            (dispelled(&events) == both_reductions && bleed_left).then_some(arena)
        })
        .expect("a seed draws both healing reductions");
    let left = |arena: &Arena, unit: usize| -> Vec<(SpellId, u8)> {
        arena.fighters[unit]
            .auras
            .iter()
            .map(|aura| (aura.spell, aura.effect))
            .collect()
    };
    assert_eq!(left(&arena, 0), [(SpellId::named("test_gash"), 0)]);
    assert_eq!(
        left(&arena, 2),
        [
            (SpellId::named("test_sear"), 0),
            (SpellId::named("test_gash"), 1)
        ]
    );
    // Again: it names Bleed, so the bleed goes too.
    let events = cast(&mut arena, 2, "test_shoulder", 0);
    assert_eq!(
        dispelled(&events),
        [(2, 0, shoulder, SpellId::named("test_gash"))]
    );
    assert!(left(&arena, 0).is_empty());
    // The healing reductions it carries are no plain cleanse's to take.
    for cleanse in ["test_rinse", "test_salts"] {
        let events = cast(&mut arena, 0, cleanse, 2);
        assert!(dispelled(&events).is_empty(), "{cleanse}: {events:?}");
    }
}

#[test]
fn a_category_cleanse_takes_all_its_damage_over_time_and_one_root_or_slow() {
    let mut arena = fixture_match(2);
    // Poison, Bleed and Magic damage over time, a root and a slow.
    for spell in ["test_venom", "test_gash", "test_hex", "test_pin"] {
        cast(&mut arena, 1, spell, 0);
    }
    let events = cast(&mut arena, 2, "test_salts", 0);
    let salts = SpellId::named("test_salts");
    let pin = SpellId::named("test_pin");
    assert_eq!(
        dispelled(&events),
        [
            (2, 0, salts, SpellId::named("test_venom")),
            (2, 0, salts, pin)
        ],
        "the Poison damage over time, then one of root and slow"
    );
    // One of the root and the slow went, drawn from the match's seeded
    // rolls (the user's decision, 2026-12-12); the other stays.
    let pin_effects: Vec<u8> = arena.fighters[0]
        .auras
        .iter()
        .filter(|aura| aura.spell == pin)
        .map(|aura| aura.effect)
        .collect();
    assert_eq!(pin_effects.len(), 1);
    assert!(holds(&arena, 0, "test_gash") && holds(&arena, 0, "test_hex"));
    // Again: the other goes.
    let events = cast(&mut arena, 2, "test_salts", 0);
    assert_eq!(dispelled(&events), [(2, 0, salts, pin)]);
    assert!(!holds(&arena, 0, "test_pin"));
}

#[test]
fn a_cleanse_takes_a_debuff_landing_in_the_same_tick() {
    let mut arena = fixture_match(2);
    let events = cast_all(&mut arena, &[(1, "test_brand", 0), (2, "test_rinse", 0)]);
    assert_eq!(
        dispelled(&events),
        [(
            2,
            0,
            SpellId::named("test_rinse"),
            SpellId::named("test_brand")
        )]
    );
    assert!(!holds(&arena, 0, "test_brand"));
}

#[test]
fn a_transfer_moves_two_non_control_effects_to_the_caster_at_half_time() {
    let mut arena = fixture_match(2);
    // A Magic root and slow (pin), a bleed with a healing cut (gash), a
    // Magic damage over time (hex).
    for spell in ["test_pin", "test_gash", "test_hex"] {
        cast(&mut arena, 1, spell, 0);
    }
    let before: Vec<Aura> = arena.fighters[0].auras.iter().copied().collect();
    let events = cast(&mut arena, 2, "test_shoulder", 0);
    let draw = SpellId::named("test_shoulder");
    // Two of the four it may take: the slow, the bleed, the bleed's
    // healing cut (never dispelled, but this transfer names healing
    // reduction) and the hex, drawn at random from the match's seeded
    // rolls (the user's decision, 2026-12-12). The root is control.
    let same = |a: &Aura, b: &Aura| a.spell == b.spell && a.effect == b.effect;
    let moved: Vec<Aura> = before
        .iter()
        .filter(|aura| !arena.fighters[0].auras.iter().any(|held| same(held, aura)))
        .copied()
        .collect();
    assert_eq!(moved.len(), 2);
    assert_eq!(dispelled(&events).len(), 2);
    let takeable = [
        ("test_pin", 1),
        ("test_gash", 0),
        ("test_gash", 1),
        ("test_hex", 0),
    ];
    assert!(moved.iter().all(|aura| {
        takeable
            .iter()
            .any(|&(spell, effect)| aura.spell == SpellId::named(spell) && aura.effect == effect)
    }));
    let percent = match draw.spell().effects[0] {
        SpellEffect::Cleanse { rule, .. } => rule.transfer_percent.unwrap(),
        _ => panic!("a cleanse"),
    };
    for &aura in &moved {
        // It moved with part of the time it had as the tick began, and has
        // run down a tick since.
        let carried = crate::dispel::transferred_ticks(aura.remaining_ticks, percent);
        let landed = arena.fighters[2]
            .auras
            .iter()
            .find(|held| held.spell == aura.spell && held.effect == aura.effect)
            .copied()
            .expect("moved to the caster");
        assert_eq!(landed.caster, 1, "its caster stays its caster");
        assert_eq!(landed.remaining_ticks, carried - 1);
        assert!(events.iter().any(|event| matches!(
            *event,
            ArenaEvent::AuraApplied { actor: 1, target: 2, spell, effect, duration_ticks }
                if spell == aura.spell && effect == aura.effect && duration_ticks == carried
        )));
        assert!(events.iter().any(|event| matches!(
            *event,
            ArenaEvent::AuraRemoved { actor: 1, target: 0, spell, effect, reason: AuraRemoval::Dispelled }
                if spell == aura.spell && effect == aura.effect
        )));
    }
    // The root (control) and the two not drawn stay.
    assert_eq!(arena.fighters[0].auras.len(), before.len() - 2);
    assert!(
        arena.fighters[0]
            .auras
            .iter()
            .any(|aura| aura.spell == SpellId::named("test_pin") && aura.effect == 0)
    );
    // A moved hex pulses on the caster as its original caster's.
    let hex = SpellId::named("test_hex");
    let bearer = if moved.iter().any(|aura| aura.spell == hex) {
        2
    } else {
        0
    };
    let pulses: Vec<_> = idle(&mut arena, 60)
        .into_iter()
        .filter(|event| {
            matches!(*event, ArenaEvent::Hit { actor: 1, target, source, .. }
                if target == bearer && source == Source::Periodic(hex))
        })
        .collect();
    assert!(!pulses.is_empty());
}

/// A removal that cannot take every match draws from the match's seed and
/// tick (the user's decision, 2026-12-12): the same seed always takes the
/// same auras, on every client and in replays; other seeds take others.
#[test]
fn a_limited_cleanse_draws_from_the_match_seed() {
    let taken = |seed: u64| {
        let mut arena = fixture_match(2).with_seed(seed);
        for spell in ["test_pin", "test_gash", "test_hex"] {
            cast(&mut arena, 1, spell, 0);
        }
        let events = cast(&mut arena, 2, "test_shoulder", 0);
        let removed: Vec<(SpellId, u8)> = events
            .iter()
            .filter_map(|event| match *event {
                ArenaEvent::AuraRemoved {
                    target: 0,
                    spell,
                    effect,
                    reason: AuraRemoval::Dispelled,
                    ..
                } => Some((spell, effect)),
                _ => None,
            })
            .collect();
        assert_eq!(removed.len(), 2);
        (removed, arena.state_hash())
    };
    assert_eq!(taken(0), taken(0));
    assert_eq!(taken(7), taken(7));
    let picks: std::collections::BTreeSet<_> = (0..16).map(|seed| taken(seed).0).collect();
    assert!(picks.len() > 1, "{picks:?}");
}

#[test]
fn a_transfer_never_moves_control_and_refuses_what_the_caster_is_immune_to() {
    let mut arena = fixture_match(2);
    // The caster turns immune to crowd control, roots and slows; the friend
    // is pinned (root and slow).
    cast(&mut arena, 2, "test_unchain", 2);
    cast(&mut arena, 1, "test_pin", 0);
    let events = cast(&mut arena, 2, "test_shoulder", 0);
    assert!(
        dispelled(&events).is_empty(),
        "the root is control and the caster refuses the slow: {events:?}"
    );
    assert_eq!(held(&arena, 0), ids(&["test_pin", "test_pin"]));
    // A caster struck down in the same tick takes nothing.
    let mut arena = fixture_match(2);
    cast(&mut arena, 1, "test_hex", 0);
    arena.fighters[2].health = 1;
    let events = cast_all(&mut arena, &[(3, "pulse", 2), (2, "test_shoulder", 0)]);
    assert_eq!(arena.fighters[2].health, 0);
    assert!(dispelled(&events).is_empty(), "{events:?}");
    assert!(holds(&arena, 0, "test_hex"));
}

#[test]
fn a_purge_takes_shields_then_heals_over_time_then_other_buffs() {
    let mut arena = fixture_match(2);
    // Unit 1 (an enemy of 0) holds a buff, a heal over time and a shield,
    // in that order.
    cast(&mut arena, 1, "test_bled_thin", 1);
    cast(&mut arena, 3, "test_renew", 1);
    cast(&mut arena, 3, "test_ward", 1);
    let lye = SpellId::named("test_lye");
    let mut taken = Vec::new();
    for _ in 0..3 {
        let events = cast(&mut arena, 0, "test_lye", 1);
        let list = dispelled(&events);
        assert_eq!(list.len(), 1, "one buff a cast");
        assert_eq!((list[0].0, list[0].1, list[0].2), (0, 1, lye));
        taken.push(list[0].3);
    }
    assert_eq!(taken, ids(&["test_ward", "test_renew", "test_bled_thin"]));
    // Nothing left: nothing taken.
    assert!(dispelled(&cast(&mut arena, 0, "test_lye", 1)).is_empty());
}

/// A purge of one takes a shield first, older or not; among the other
/// buffs it cannot take in full it draws from the match's seed (the user's
/// rule, 2026-12-12): each seed always the same, and over seeds each buff.
#[test]
fn a_purge_of_one_takes_a_shield_first_then_a_buff_drawn_from_the_seed() {
    let pare = SpellId::named("test_pare");
    let buffs = ids(&["test_renew", "test_bled_thin"]);
    let picks = |seed: u64| -> Vec<SpellId> {
        let mut arena = fixture_match(2).with_seed(seed);
        cast(&mut arena, 1, "test_ward", 1);
        cast(&mut arena, 3, "test_renew", 1);
        cast(&mut arena, 1, "test_bled_thin", 1);
        // Debuffs on the enemy are never purged.
        cast(&mut arena, 0, "test_brand", 1);
        let mut taken = Vec::new();
        for _ in 0..3 {
            let list = dispelled(&cast(&mut arena, 0, "test_pare", 1));
            assert_eq!(list.len(), 1, "one buff a cast");
            assert_eq!((list[0].0, list[0].1, list[0].2), (0, 1, pare));
            taken.push(list[0].3);
        }
        assert!(dispelled(&cast(&mut arena, 0, "test_pare", 1)).is_empty());
        assert!(holds(&arena, 1, "test_brand"));
        taken
    };
    let mut drawn = std::collections::BTreeSet::new();
    for seed in 0..16 {
        let taken = picks(seed);
        assert_eq!(taken, picks(seed), "seed {seed}");
        assert_eq!(
            taken[0],
            SpellId::named("test_ward"),
            "the shield, though older"
        );
        let mut rest = taken[1..].to_vec();
        rest.sort_by_key(|spell| spell.index());
        let mut both = buffs.clone();
        both.sort_by_key(|spell| spell.index());
        assert_eq!(rest, both, "then each buff, one a cast");
        drawn.insert(taken[1]);
    }
    assert_eq!(drawn.len(), 2, "over seeds either buff goes first");
}

/// Two purges in priority: every Magic shield (all of them, newest first),
/// then one other buff drawn from the match's seed; the clot ward's removal
/// trigger fires.
#[test]
fn two_purges_take_every_magic_shield_then_one_other_buff_drawn_from_the_seed() {
    let gb = SpellId::named("test_guardbreak");
    let buffs = ids(&["test_renew", "test_bled_thin"]);
    let mut drawn = std::collections::BTreeSet::new();
    for seed in 0..16 {
        let mut arena = fixture_match(2).with_seed(seed);
        cast(&mut arena, 3, "test_renew", 1);
        cast(&mut arena, 1, "test_ward", 1);
        cast(&mut arena, 1, "test_bled_thin", 1);
        cast(&mut arena, 3, "test_clot_ward", 1);
        cast(&mut arena, 3, "test_tithe_ward", 1);
        let list = dispelled(&cast(&mut arena, 0, "test_guardbreak", 1));
        assert_eq!(list.len(), 4, "seed {seed}: {list:?}");
        assert_eq!(
            list[..3],
            [
                (0, 1, gb, SpellId::named("test_tithe_ward")),
                (0, 1, gb, SpellId::named("test_clot_ward")),
                (0, 1, gb, SpellId::named("test_ward")),
            ]
        );
        let buff = list[3].3;
        assert!(
            list[3].2 == gb && buffs.contains(&buff),
            "seed {seed}: {list:?}"
        );
        // The other buff stays; the clot ward's removal trigger fired.
        let other = buffs.iter().find(|&&spell| spell != buff).unwrap();
        assert!(held(&arena, 1).contains(other), "seed {seed}");
        assert!(
            holds(&arena, 1, "test_clot_ward"),
            "its trigger's quickening"
        );
        drawn.insert(buff);
    }
    assert_eq!(drawn.len(), 2, "over seeds either buff goes");
}

/// `(target, aura)` of each shield break (`AuraRemoved` as `Broken`).
fn broken(events: &[ArenaEvent]) -> Vec<(usize, SpellId)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::AuraRemoved {
                target,
                spell,
                reason: AuraRemoval::Broken,
                ..
            } => Some((target, spell)),
            _ => None,
        })
        .collect()
}

fn shields_on(arena: &Arena, unit: usize) -> usize {
    arena.fighters[unit]
        .auras
        .iter()
        .filter(|aura| aura.is_shield())
        .count()
}

/// Guardbreaker's rule (the user's decision 2026-12-13): a shield break
/// takes every absorb shield, a `None` one too, as broken and not
/// dispelled (a shield's removal trigger fires); its purge then takes one
/// Magic buff drawn from the seed. A purge never takes the `None` shield.
#[test]
fn a_shield_break_takes_every_shield_whatever_its_type_then_a_purge_draws_one_buff() {
    let shatter = SpellId::named("test_shatter");
    let buffs = ids(&["test_renew", "test_bled_thin"]);
    let mut drawn = std::collections::BTreeSet::new();
    for seed in 0..16 {
        let mut arena = fixture_match(2).with_seed(seed);
        cast(&mut arena, 3, "test_renew", 1);
        cast(&mut arena, 3, "test_iron_ward", 1);
        cast(&mut arena, 1, "test_bled_thin", 1);
        cast(&mut arena, 3, "test_clot_ward", 1);
        cast(&mut arena, 1, "test_ward", 1);
        assert_eq!(shields_on(&arena, 1), 3);
        let events = cast(&mut arena, 0, "test_shatter", 1);
        let mut shields = broken(&events);
        shields.sort_by_key(|&(_, spell)| spell.index());
        let mut every = ids(&["test_iron_ward", "test_clot_ward", "test_ward"])
            .into_iter()
            .map(|spell| (1, spell))
            .collect::<Vec<_>>();
        every.sort_by_key(|&(_, spell)| spell.index());
        assert_eq!(shields, every, "seed {seed}: every shield, broken");
        assert_eq!(shields_on(&arena, 1), 0, "seed {seed}");
        // Not a dispel: the only `Dispelled` is the purge's one buff.
        let list = dispelled(&events);
        assert_eq!(list.len(), 1, "seed {seed}: {list:?}");
        let (actor, target, spell, buff) = list[0];
        assert!(
            (actor, target, spell) == (0, 1, shatter) && buffs.contains(&buff),
            "seed {seed}: {list:?}"
        );
        let other = buffs.iter().find(|&&spell| spell != buff).unwrap();
        assert!(held(&arena, 1).contains(other), "seed {seed}");
        assert!(
            holds(&arena, 1, "test_clot_ward"),
            "the clot ward's removal trigger fired: its quickening"
        );
        drawn.insert(buff);
    }
    assert_eq!(drawn.len(), 2, "over seeds either buff goes");
    // A purge's shield tier never takes the `None` shield.
    let mut arena = fixture_match(2);
    cast(&mut arena, 3, "test_iron_ward", 1);
    let events = cast(&mut arena, 0, "test_guardbreak", 1);
    assert!(dispelled(&events).is_empty() && broken(&events).is_empty());
    assert!(holds(&arena, 1, "test_iron_ward"));
}

#[test]
fn harmful_immunity_refuses_a_shield_break() {
    let mut arena = fixture_match(2);
    cast(&mut arena, 1, "test_vanish", 1);
    cast(&mut arena, 3, "test_iron_ward", 1);
    cast(&mut arena, 1, "test_ward", 1);
    let events = cast(&mut arena, 0, "test_shatter", 1);
    let refused = events
        .iter()
        .filter(|event| {
            matches!(
                **event,
                ArenaEvent::Immune { actor: 0, target: 1, source }
                    if source == Source::Spell(SpellId::named("test_shatter"))
            )
        })
        .count();
    // Its break, its purge and its blow.
    assert_eq!(refused, 3, "{events:?}");
    assert!(broken(&events).is_empty() && dispelled(&events).is_empty());
    assert_eq!(shields_on(&arena, 1), 2);
}

#[test]
fn harmful_immunity_refuses_a_purge_and_a_cleanse_reaches_an_untargetable_friend() {
    let mut arena = fixture_match(2);
    cast(&mut arena, 3, "test_renew", 1);
    cast(&mut arena, 1, "test_vanish", 1);
    let events = cast(&mut arena, 0, "test_lye", 1);
    assert!(dispelled(&events).is_empty());
    assert!(events.iter().any(|event| matches!(
        *event,
        ArenaEvent::Immune { actor: 0, target: 1, source }
            if source == Source::Spell(SpellId::named("test_lye"))
    )));
    assert!(holds(&arena, 1, "test_renew") && holds(&arena, 1, "test_vanish"));
    // An untargetable friend is still a friend's target: its poison goes.
    let mut arena = fixture_match(2);
    cast(&mut arena, 1, "test_venom", 0);
    cast(&mut arena, 0, "test_interstice", 0);
    let events = cast(&mut arena, 2, "test_salts", 0);
    assert_eq!(
        dispelled(&events),
        [(
            2,
            0,
            SpellId::named("test_salts"),
            SpellId::named("test_venom")
        )]
    );
    // Its own slow is `None`: no cleanse takes it.
    assert!(holds(&arena, 0, "test_interstice"));
    let events = cast(&mut arena, 2, "test_shoulder", 0);
    assert!(dispelled(&events).is_empty(), "{events:?}");
}

#[test]
fn every_removal_sends_its_aura_removed_before_its_dispelled() {
    let mut arena = fixture_match(2);
    cast(&mut arena, 1, "test_brand", 0);
    cast(&mut arena, 1, "test_hex", 0);
    let events = cast(&mut arena, 2, "test_rinse", 0);
    let pairs: Vec<_> = events
        .windows(2)
        .filter_map(|pair| match (pair[0], pair[1]) {
            (
                ArenaEvent::AuraRemoved {
                    actor,
                    target,
                    spell,
                    reason: AuraRemoval::Dispelled,
                    ..
                },
                ArenaEvent::Dispelled {
                    target: on,
                    aura,
                    aura_caster,
                    ..
                },
            ) if spell == aura && actor == aura_caster && target == on => Some(aura),
            _ => None,
        })
        .collect();
    assert_eq!(pairs, ids(&["test_hex", "test_brand"]));
}

#[test]
fn dispels_never_depend_on_command_order_and_restore_exactly() {
    let setup = |arena: &mut Arena| {
        cast(arena, 1, "test_hex", 0);
        cast(arena, 1, "test_gash", 0);
        cast(arena, 3, "test_renew", 1);
        cast(arena, 3, "test_ward", 1);
    };
    let casts = [
        (2, "test_shoulder", 0),
        (0, "test_guardbreak", 1),
        (3, "test_brand", 2),
    ];
    let mut forward = fixture_match(2);
    setup(&mut forward);
    let mut backward = forward.clone();
    let a = cast_all(&mut forward, &casts);
    let mut reversed = casts;
    reversed.reverse();
    let b = cast_all(&mut backward, &reversed);
    assert_eq!(forward.state_hash(), backward.state_hash());
    let sort = |events: Vec<ArenaEvent>| {
        let mut list = dispelled(&events);
        list.sort();
        list
    };
    assert_eq!(sort(a), sort(b));
    // A restore of the state after a transfer runs on exactly alike.
    let restored = Arena::restore(fixture(), forward.tick(), forward.fighters().to_vec(), None)
        .expect("a valid state");
    assert_eq!(restored.state_hash(), forward.state_hash());
    let mut restored = restored;
    restored.set_auto_attacks(false);
    for _ in 0..90 {
        assert_eq!(forward.step(&[]), restored.step(&[]));
    }
    assert_eq!(restored.state_hash(), forward.state_hash());
}
