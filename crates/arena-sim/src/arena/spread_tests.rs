//! Spreading and consuming damage over time in matches (ADR 0116, matrix
//! rows M60 and M61): a strain jumps on its pulse to the nearest enemy in
//! reach and sight (ties to the lower actor), copying its time left up to
//! its caps; the host cap; a modifier's faster pulse and longer reach;
//! immune, untargetable and hidden units passed by; Strain gains on each
//! jump; a consume's burst from the pulses left at its multiplier, rounded
//! down; a cleanse or a consume of one host leaving the others; and
//! determinism, hashing and restore mid-strain. The melee fixture's slice
//! 1.13c spells are the subjects; amounts and times come from the data.

use super::*;
use crate::map::fixture;
use crate::spells::{Spread, class_kit};

/// A 3v3 of the melee fixture (even actors one team, odd the other), auto
/// attacks off, everyone parked 10 m apart along the north of the floor,
/// out of each other's reach; unit 0 south of the middle.
fn fixture_match() -> Arena {
    let mut arena = Arena::seated(fixture(), &[Class::TestMelee; 6]).unwrap();
    arena.set_auto_attacks(false);
    for (actor, fighter) in arena.fighters.iter_mut().enumerate() {
        fighter.position = Position {
            x: -45_000 + actor as i32 * 10_000,
            z: 30_000,
        };
    }
    put(&mut arena, 0, 0, -12_000);
    arena
}

/// Unit 1 raises a Test Ghoul: an enemy summon of unit 0's (ADR 0110).
fn raise_pet(arena: &mut Arena) -> usize {
    let events = cast(arena, 1, "test_raise", 1);
    events
        .iter()
        .find_map(|event| match *event {
            ArenaEvent::Summoned { unit, .. } => Some(unit),
            _ => None,
        })
        .expect("a ghoul rose")
}

/// Steps to the next pulse, puts `places` back first (a summon walks), and
/// returns its jumps.
fn pulse(arena: &mut Arena, every: u32, places: &[(usize, i32, i32)]) -> Vec<(usize, usize)> {
    to_pulse(arena, every);
    for &(actor, x, z) in places {
        put(arena, actor, x, z);
    }
    jumps(&arena.step(&[]))
}

fn put(arena: &mut Arena, actor: usize, x: i32, z: i32) {
    arena.fighters[actor].position = Position { x, z };
    arena.position_history.clear();
    arena.position_history.push(&arena.fighters);
}

fn spell(key: &str) -> SpellId {
    SpellId::named(key)
}

fn fever() -> SpellId {
    spell("test_fever")
}

fn rule() -> Spread {
    fever().spell().spread.expect("Test Fever spreads")
}

/// Casts now with the GCD and the cooldown cleared; it must not be refused.
fn cast(arena: &mut Arena, actor: usize, key: &str, target: usize) -> Vec<ArenaEvent> {
    arena.fighters[actor].gcd_remaining = 0;
    arena.fighters[actor].cooldowns[spell(key).index()] = 0;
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
    events
}

fn idle(arena: &mut Arena, ticks: u64) -> Vec<ArenaEvent> {
    (0..ticks).flat_map(|_| arena.step(&[])).collect()
}

/// Steps until the next tick is a multiple of `every` (so the step after
/// it is a pulse), returning the events on the way.
fn to_pulse(arena: &mut Arena, every: u32) -> Vec<ArenaEvent> {
    let mut events = Vec::new();
    while !arena.tick().is_multiple_of(u64::from(every)) {
        events.extend(arena.step(&[]));
    }
    events
}

/// Every jump: `(from, to)`.
fn jumps(events: &[ArenaEvent]) -> Vec<(usize, usize)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Spread {
                actor, from, to, ..
            } => {
                assert_eq!(actor, 0, "only unit 0 spreads here");
                Some((from, to))
            }
            _ => None,
        })
        .collect()
}

/// Whether `actor` bears unit 0's Test Fever.
fn infected(arena: &Arena, actor: usize) -> bool {
    arena.fighters[actor]
        .auras
        .iter()
        .any(|aura| aura.spell == fever() && aura.caster == 0)
}

/// `actor`'s auras of unit 0's Test Fever: `(effect, ticks left)`.
fn strain(arena: &Arena, actor: usize) -> Vec<(u8, u32)> {
    arena.fighters[actor]
        .auras
        .iter()
        .filter(|aura| aura.spell == fever() && aura.caster == 0)
        .map(|aura| (aura.effect, aura.remaining_ticks))
        .collect()
}

fn hits(events: &[ArenaEvent], target: usize) -> Vec<(u32, Source)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit {
                target: to,
                damage,
                source,
                ..
            } if to == target => Some((damage, source)),
            _ => None,
        })
        .collect()
}

fn energy(arena: &Arena) -> u32 {
    let kit = class_kit(Class::TestMelee);
    let slot = kit.slot(Resource::Energy).unwrap();
    arena.fighters[0].resources.as_slice()[slot]
}

/// Infected unit 1 at the middle of the floor with Test Fever from unit 0
/// on tick 1 (not a pulse), others placed by `place`.
fn infect(place: &[(usize, i32, i32)]) -> Arena {
    let mut arena = fixture_match();
    put(&mut arena, 1, 0, 0);
    for &(actor, x, z) in place {
        put(&mut arena, actor, x, z);
    }
    idle(&mut arena, 1);
    cast(&mut arena, 0, "test_fever", 1);
    arena
}

#[test]
fn a_strain_jumps_on_its_pulse_to_the_nearest_with_its_time_left_capped() {
    let every = rule().every_ticks;
    let reach = rule().radius_mm as i32;
    // 3 at the edge of the reach, 5 nearer.
    let mut arena = infect(&[(3, reach, 0), (5, 0, reach - 1_000)]);
    let before = to_pulse(&mut arena, every);
    assert_eq!(jumps(&before), [], "nothing jumps before the pulse");
    let left = strain(&arena, 1);
    let start = energy(&arena);
    let events = arena.step(&[]);
    assert_eq!(jumps(&events), [(1, 5)], "the nearest takes it");
    // The copy keeps the carrier's time left, within the rule's cap and
    // the healing reduction's own; the carrier keeps its own.
    let caps: Vec<u32> = left
        .iter()
        .map(|&(effect, ticks)| {
            let own = match fever().spell().leaves()[usize::from(effect)] {
                SpellEffect::HealingTaken {
                    spread_max_ticks, ..
                } => *spread_max_ticks,
                _ => None,
            };
            [Some(ticks), rule().copy_max_ticks, own]
                .into_iter()
                .flatten()
                .min()
                .unwrap()
        })
        .collect();
    let landed: Vec<(u8, u32)> = events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::AuraApplied {
                target: 5,
                effect,
                duration_ticks,
                ..
            } => Some((effect, duration_ticks)),
            _ => None,
        })
        .collect();
    let expected: Vec<(u8, u32)> = left.iter().map(|&(e, _)| e).zip(caps).collect();
    assert_eq!(landed, expected);
    assert!(
        expected[0].1 < left[0].1 && expected[1].1 < expected[0].1,
        "both caps bite: {expected:?} of {left:?}"
    );
    assert!(infected(&arena, 1), "a copy, not a move");
    // Each jump grants its caster its Strain gain (ADR 0108's rule).
    let gain = class_kit(Class::TestMelee)
        .gains
        .iter()
        .find(|rule| rule.trigger == crate::data::GainTrigger::OnStrainJump)
        .unwrap()
        .amount;
    assert_eq!(energy(&arena), start + gain);
    // Next pulse: 1, the first carrier, reaches 3 at its edge.
    to_pulse(&mut arena, every);
    let events = arena.step(&[]);
    assert_eq!(jumps(&events), [(1, 3)]);
    assert_eq!(energy(&arena), start + 2 * gain);
}

#[test]
fn ties_go_to_the_lower_actor_and_walls_and_reach_stop_a_jump() {
    let every = rule().every_ticks;
    // 3 and 5 at the same distance on either side: 3 takes it.
    let mut arena = infect(&[(3, 3_000, 0), (5, -3_000, 0)]);
    to_pulse(&mut arena, every);
    assert_eq!(jumps(&arena.step(&[])), [(1, 3)]);
    // Across the west tip of the fixture's pillar at (21, 15) m (a
    // hexagon): 3, nearer but out of sight, is passed by for 5 in the open.
    let mut arena = fixture_match();
    put(&mut arena, 0, 5_000, -5_000);
    put(&mut arena, 1, 17_500, 12_600);
    put(&mut arena, 3, 17_500, 17_400);
    put(&mut arena, 5, 12_600, 12_600);
    idle(&mut arena, 1);
    cast(&mut arena, 0, "test_fever", 1);
    to_pulse(&mut arena, every);
    assert_eq!(jumps(&arena.step(&[])), [(1, 5)]);
    // Out of reach of everyone: no jump at all.
    let far = rule().radius_mm as i32 + 1;
    let mut arena = infect(&[(3, far, 0), (5, 0, far)]);
    to_pulse(&mut arena, every);
    assert_eq!(jumps(&arena.step(&[])), []);
}

#[test]
fn jumps_land_on_enemy_summons_and_stop_at_the_host_cap() {
    let every = rule().every_ticks;
    assert_eq!(rule().max_hosts, 3, "the fixture's cap");
    // An enemy summon nearest: it catches the strain.
    let mut arena = infect(&[]);
    let pet = raise_pet(&mut arena);
    assert_eq!(pulse(&mut arena, every, &[(pet, 1_000, 0)]), [(1, pet)]);
    // Four enemies within reach of each other, the summon farthest.
    let mut arena = infect(&[]);
    let pet = raise_pet(&mut arena);
    let places = [(3, 1_500, 0), (5, 3_000, 0), (pet, 4_500, 0)];
    assert_eq!(pulse(&mut arena, every, &places), [(1, 3)]);
    // 1 passes it to 5, then 3 holds it back: three hosts.
    assert_eq!(pulse(&mut arena, every, &places), [(1, 5)]);
    assert!(!infected(&arena, pet));
    // 3's copy has run out by the next pulse: the cap counts living hosts,
    // so 1 passes it back to 3, and never to the summon.
    to_pulse(&mut arena, every);
    assert!(!infected(&arena, 3));
    assert_eq!(pulse(&mut arena, every, &places), [(1, 3)]);
    assert!(!infected(&arena, pet));
    // Cast on three, nothing jumps to the fourth.
    let places = [(3, 1_500, 0), (5, 3_000, 0)];
    let mut arena = infect(&places);
    let pet = raise_pet(&mut arena);
    cast(&mut arena, 0, "test_fever", 3);
    cast(&mut arena, 0, "test_fever", 5);
    let places = [(3, 1_500, 0), (5, 3_000, 0), (pet, 1_000, 0)];
    assert_eq!(pulse(&mut arena, every, &places), []);
}

#[test]
fn a_modifier_quickens_the_pulse_and_widens_the_reach() {
    let base = rule();
    let modify = match &spell("test_toll").spell().effects[0] {
        SpellEffect::ModifyAbilities { modify, .. } => modify.clone(),
        other => panic!("{other:?}"),
    };
    let (every, reach) = (
        modify.spread_every_ticks.unwrap(),
        modify.spread_radius_mm.unwrap(),
    );
    assert!(every < base.every_ticks && reach > base.radius_mm);
    assert!(
        !(u64::from(every)).is_multiple_of(u64::from(base.every_ticks)),
        "the quick pulse falls between the slow ones"
    );
    // 3 beyond the base reach, within the modified one.
    let between = (base.radius_mm + reach) as i32 / 2;
    let mut arena = infect(&[(3, between, 0)]);
    to_pulse(&mut arena, base.every_ticks);
    assert_eq!(jumps(&arena.step(&[])), [], "out of the base reach");
    cast(&mut arena, 0, "test_toll", 0);
    to_pulse(&mut arena, every);
    assert!(!arena.tick().is_multiple_of(u64::from(base.every_ticks)));
    assert_eq!(jumps(&arena.step(&[])), [(1, 3)]);
    // The cap stands under the modifier.
    let held = crate::procs::spread(&arena.fighters[0].auras, fever()).unwrap();
    assert_eq!(
        (held.every_ticks, held.radius_mm, held.max_hosts),
        (every, reach, base.max_hosts)
    );
}

#[test]
fn immune_untargetable_and_hidden_units_are_passed_by() {
    let every = rule().every_ticks;
    // 3 nearest, then 5, both in reach.
    let setup = || infect(&[(3, 1_000, 0), (5, 2_000, 0)]);
    // Immune to harmful effects: 5 takes it.
    let mut arena = setup();
    cast(&mut arena, 3, "test_vanish", 3);
    to_pulse(&mut arena, every);
    assert_eq!(jumps(&arena.step(&[])), [(1, 5)]);
    // Untargetable: 5 takes it.
    let mut arena = setup();
    cast(&mut arena, 3, "test_interstice", 3);
    to_pulse(&mut arena, every);
    assert_eq!(jumps(&arena.step(&[])), [(1, 5)]);
    // Stealthed beyond the detection of all of unit 0's team: 5 takes it.
    let mut arena = setup();
    cast(&mut arena, 3, "test_veil", 3);
    assert!(crate::stealth::is_stealthed(&arena.fighters[3].auras));
    to_pulse(&mut arena, every);
    assert_eq!(jumps(&arena.step(&[])), [(1, 5)]);
    // Seen by an ally of the caster standing by, it catches it.
    let mut arena = setup();
    cast(&mut arena, 3, "test_veil", 3);
    put(&mut arena, 2, 1_000, 1_000);
    to_pulse(&mut arena, every);
    assert_eq!(jumps(&arena.step(&[])), [(1, 3)]);
    // A hidden carrier passes nothing on: veiled just before the pulse,
    // in its grace, so the fever's pulses do not break it.
    let mut arena = setup();
    while arena.tick() % u64::from(every) != u64::from(every) - 1 {
        arena.step(&[]);
    }
    cast(&mut arena, 1, "test_veil", 1);
    assert!(crate::stealth::is_stealthed(&arena.fighters[1].auras));
    assert!(infected(&arena, 1));
    assert_eq!(jumps(&arena.step(&[])), []);
}

#[test]
fn a_consume_deals_the_pulses_left_at_its_multiplier() {
    let (percent, direct) = match spell("test_rupture").spell().leaves()[..] {
        [
            &SpellEffect::Damage { amount, .. },
            &SpellEffect::ConsumeAura { spell: of, percent },
        ] => {
            assert_eq!(of, fever());
            (percent, amount)
        }
        ref other => panic!("{other:?}"),
    };
    let dot = arena_dot();
    let mut arena = infect(&[]);
    // A pulse of the fever this tick: the consume takes the ones after it.
    let (interval, per_pulse) = dot;
    while !arena.fighters[1]
        .auras
        .iter()
        .any(|aura| aura.spell == fever() && aura.remaining_ticks.is_multiple_of(interval))
    {
        idle(&mut arena, 1);
    }
    let left = arena.fighters[1]
        .auras
        .iter()
        .find(|aura| aura.spell == fever() && aura.remaining_damage() > 0)
        .unwrap()
        .remaining_ticks;
    let pulses_after = (left - 1) / interval + 1;
    let events = cast(&mut arena, 0, "test_rupture", 1);
    let burst = pulses_after * per_pulse * percent / 100;
    assert_eq!(
        hits(&events, 1),
        [
            (direct, Source::Spell(spell("test_rupture"))),
            (burst, Source::Spell(spell("test_rupture"))),
            (per_pulse, Source::Periodic(fever())),
        ]
    );
    // Every aura of the strain is gone, as consumed, and pulses no more.
    let consumed = events
        .iter()
        .filter(|event| {
            matches!(event, ArenaEvent::AuraRemoved { target: 1, spell, reason: AuraRemoval::Consumed, .. } if *spell == fever())
        })
        .count();
    assert_eq!(consumed, fever().spell().leaves().len());
    assert!(!infected(&arena, 1));
    let later = idle(&mut arena, u64::from(interval) * 2);
    assert_eq!(hits(&later, 1), []);
    // Without the strain, the blow alone.
    let events = cast(&mut arena, 0, "test_rupture", 1);
    assert_eq!(
        hits(&events, 1),
        [(direct, Source::Spell(spell("test_rupture")))]
    );
    assert!(!events.iter().any(|event| matches!(
        event,
        ArenaEvent::AuraRemoved {
            reason: AuraRemoval::Consumed,
            ..
        }
    )));
}

/// Test Fever's pulse interval (ticks) and amount.
fn arena_dot() -> (u32, u32) {
    let spec = crate::auras::aura_spec(fever(), 0).unwrap();
    match spec.effect {
        crate::auras::AuraEffect::DamageOverTime {
            interval,
            per_pulse,
        } => (interval, per_pulse),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_consume_rounds_down_and_reads_a_finishers_own_pulse() {
    let (interval, _) = arena_dot();
    let mut arena = infect(&[]);
    idle(&mut arena, u64::from(interval) + 1);
    // A pulse amount of 7 (a finisher's, ADR 0108), so 150% has a half.
    let mut list: Vec<Aura> = arena.fighters[1].auras.iter().copied().collect();
    for aura in &mut list {
        if aura.spell == fever() && aura.effect == 0 {
            aura.amount = 7;
        }
    }
    arena.fighters[1].auras = crate::auras::Auras::from_list(&list).unwrap();
    let held = list.iter().find(|aura| aura.effect == 0).unwrap();
    assert_ne!(held.remaining_ticks % interval, 0, "no pulse this tick");
    assert_eq!(held.remaining_damage(), 7 * held.remaining_pulses());
    let percent = match *spell("test_rupture").spell().leaves()[1] {
        SpellEffect::ConsumeAura { percent, .. } => percent,
        ref other => panic!("{other:?}"),
    };
    let exact = held.remaining_pulses() * 7 * percent;
    assert_ne!(exact % 100, 0, "a fraction to round");
    let events = cast(&mut arena, 0, "test_rupture", 1);
    assert_eq!(hits(&events, 1).last().unwrap().0, exact / 100);
}

#[test]
fn pulses_left_count_down_to_the_last_tick() {
    let (interval, per_pulse) = arena_dot();
    let aura = |remaining_ticks| Aura {
        spell: fever(),
        effect: 0,
        caster: 0,
        remaining_ticks,
        amount: 0,
    };
    assert_eq!(aura(0).remaining_pulses(), 0, "its last tick is this one");
    assert_eq!(aura(1).remaining_pulses(), 1);
    assert_eq!(aura(interval).remaining_pulses(), 1, "this tick's is past");
    assert_eq!(aura(interval + 1).remaining_pulses(), 2);
    assert_eq!(aura(interval + 1).remaining_damage(), 2 * per_pulse);
    // Not damage over time: nothing.
    assert_eq!(
        Aura {
            effect: 1,
            ..aura(interval)
        }
        .remaining_damage(),
        0
    );
}

#[test]
fn a_cleanse_or_consume_of_one_host_leaves_the_others() {
    let every = rule().every_ticks;
    let setup = || {
        let mut arena = infect(&[(3, 2_000, 0)]);
        to_pulse(&mut arena, every);
        assert_eq!(jumps(&arena.step(&[])), [(1, 3)]);
        arena
    };
    // A cleanse of poisons on 1 (by its ally 3's Test Salts) takes 1's
    // damage over time only; 3 keeps its copy.
    let mut arena = setup();
    let on_3 = strain(&arena, 3);
    cast(&mut arena, 3, "test_salts", 1);
    assert!(
        !strain(&arena, 1).iter().any(|&(effect, _)| effect == 0),
        "1's poison is gone"
    );
    assert_eq!(strain(&arena, 3).len(), on_3.len());
    // A consume of 1's strain leaves 3's.
    let mut arena = setup();
    cast(&mut arena, 0, "test_rupture", 1);
    assert!(!infected(&arena, 1));
    assert_eq!(strain(&arena, 3).len(), on_3.len());
}

#[test]
fn spreading_is_deterministic_hashed_and_restored_mid_strain() {
    let every = rule().every_ticks;
    let script = || {
        let mut arena = infect(&[(3, 2_000, 0), (5, 4_000, 0)]);
        to_pulse(&mut arena, every);
        arena.step(&[]);
        idle(&mut arena, 5);
        arena
    };
    let mut first = script();
    let second = script();
    assert_eq!(first.state_hash(), second.state_hash());
    // A copy is an aura like any other: it is hashed.
    let mut other = first.clone();
    let list: Vec<Aura> = other.fighters[3]
        .auras
        .iter()
        .map(|aura| Aura {
            remaining_ticks: aura.remaining_ticks - 1,
            ..*aura
        })
        .collect();
    other.fighters[3].auras = crate::auras::Auras::from_list(&list).unwrap();
    assert_ne!(first.state_hash(), other.state_hash());
    // Restored mid-strain, it spreads on exactly as the original.
    let mut restored = Arena::restore(fixture(), first.tick, first.fighters.clone(), None).unwrap();
    restored.set_auto_attacks(false);
    restored.position_history.push(&restored.fighters);
    let span = u64::from(every) * 2;
    let original = idle(&mut first, span);
    let again = idle(&mut restored, span);
    assert!(!jumps(&original).is_empty());
    assert_eq!(original, again);
    assert_eq!(first.state_hash(), restored.state_hash());
}

/// Gives `actor` an aura of `spell`'s `effect` from `caster`.
fn give(arena: &mut Arena, actor: usize, (spell, effect, caster): (SpellId, u8, usize)) {
    let mut list: Vec<Aura> = arena.fighters[actor].auras.iter().copied().collect();
    list.push(Aura {
        spell,
        effect,
        caster,
        remaining_ticks: 150,
        amount: 0,
    });
    arena.fighters[actor].auras = crate::auras::Auras::from_list(&list).unwrap();
}

/// What unit 0's strain on unit 1 has left at Test Rupture's multiplier.
fn burst_due(arena: &Arena) -> u32 {
    let percent = match *spell("test_rupture").spell().leaves()[1] {
        SpellEffect::ConsumeAura { percent, .. } => percent,
        ref other => panic!("{other:?}"),
    };
    let left: u32 = arena.fighters[1]
        .auras
        .iter()
        .filter(|aura| aura.spell == fever() && aura.caster == 0)
        .map(Aura::remaining_damage)
        .sum();
    left * percent / 100
}

#[test]
fn the_burst_takes_current_modifiers_and_shields() {
    let rupture = Source::Spell(spell("test_rupture"));
    let direct = match spell("test_rupture").spell().effects[0] {
        SpellEffect::Damage { amount, .. } => amount,
        ref other => panic!("{other:?}"),
    };
    // A damage-done buff on the caster when it consumes scales the burst
    // as it scales the direct blow.
    let fervor = spell("fervor");
    let percent = match fervor.spell().effects[0] {
        SpellEffect::DamageDone { percentage, .. } => percentage,
        ref other => panic!("{other:?}"),
    };
    let mut arena = infect(&[]);
    idle(&mut arena, 1);
    give(&mut arena, 0, (fervor, 0, 0));
    let due = burst_due(&arena);
    let scale = |amount: u32| (i64::from(amount) * (100 + i64::from(percent)) / 100) as u32;
    let events = cast(&mut arena, 0, "test_rupture", 1);
    let blows: Vec<u32> = hits(&events, 1)
        .into_iter()
        .filter(|&(_, source)| source == rupture)
        .map(|(damage, _)| damage)
        .collect();
    assert_eq!(blows, [scale(direct), scale(due)]);
    // A shield on the target takes the burst as it takes the blow.
    let mut arena = infect(&[(3, 0, 10_000)]);
    idle(&mut arena, 1);
    cast(&mut arena, 3, "test_ward", 1);
    let due = burst_due(&arena);
    let events = cast(&mut arena, 0, "test_rupture", 1);
    let absorbed: u32 = events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Absorbed {
                target: 1,
                amount,
                source,
                ..
            } if source == rupture => Some(amount),
            _ => None,
        })
        .sum();
    let dealt: u32 = hits(&events, 1)
        .into_iter()
        .filter(|&(_, source)| source == rupture)
        .map(|(damage, _)| damage)
        .sum();
    assert!(absorbed > 0);
    assert_eq!(absorbed + dealt, direct + due);
}

#[test]
fn a_consume_leaves_another_casters_strain_and_an_immune_targets() {
    // Unit 2's own Test Fever on 1 is neither counted nor taken.
    let mut arena = infect(&[(2, 5_000, -10_000)]);
    cast(&mut arena, 2, "test_fever", 1);
    idle(&mut arena, 1);
    let due = burst_due(&arena);
    let theirs = |arena: &Arena| {
        arena.fighters[1]
            .auras
            .iter()
            .filter(|aura| aura.spell == fever() && aura.caster == 2)
            .count()
    };
    let before = theirs(&arena);
    assert_eq!(before, fever().spell().leaves().len());
    let events = cast(&mut arena, 0, "test_rupture", 1);
    let rupture = Source::Spell(spell("test_rupture"));
    let burst = hits(&events, 1)
        .into_iter()
        .filter(|&(_, source)| source == rupture)
        .nth(1)
        .map(|(damage, _)| damage);
    assert_eq!(burst, Some(due));
    assert!(!infected(&arena, 1));
    assert_eq!(theirs(&arena), before);
    // Immune to the strain's damage, the target keeps it: no burst, no
    // removal.
    let mut arena = infect(&[]);
    idle(&mut arena, 1);
    give(&mut arena, 1, (spell("test_antidote"), 1, 1));
    let events = cast(&mut arena, 0, "test_rupture", 1);
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::Immune { target: 1, source, .. } if *source == rupture
    )));
    assert_eq!(
        hits(&events, 1)
            .iter()
            .filter(|&&(_, s)| s == rupture)
            .count(),
        0
    );
    assert!(!events.iter().any(|event| matches!(
        event,
        ArenaEvent::AuraRemoved {
            reason: AuraRemoval::Consumed,
            ..
        }
    )));
    assert_eq!(strain(&arena, 1).len(), fever().spell().leaves().len());
}

/// Unit 1 at the middle, 3 and 5 apart from it and each other (out of the
/// strain's reach), all within unit 0's range, and unit 1's Test Ghoul:
/// four enemies. Unit 0 casts Test Fever at 1, 3 and 5 in turn, so the
/// cap is full and 5 is its last direct target. Well before a pulse.
fn at_the_cap() -> (Arena, usize) {
    let mut arena = infect(&[(3, 8_000, 10_000), (5, -8_000, 10_000)]);
    let pet = raise_pet(&mut arena);
    cast(&mut arena, 0, "test_fever", 3);
    cast(&mut arena, 0, "test_fever", 5);
    assert!(arena.tick() < u64::from(rule().every_ticks));
    assert!([1, 3, 5].iter().all(|&unit| infected(&arena, unit)));
    (arena, pet)
}

/// Every strain aura `events` took off a unit as `Replaced`: its unit.
fn replaced(events: &[ArenaEvent]) -> Vec<usize> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::AuraRemoved {
                target,
                spell,
                reason: AuraRemoval::Replaced,
                ..
            } if spell == fever() => Some(target),
            _ => None,
        })
        .collect()
}

#[test]
fn a_cast_at_the_cap_moves_the_strain_off_the_last_direct_target() {
    assert_eq!(rule().max_hosts, 3, "the fixture's cap");
    let (mut arena, pet) = at_the_cap();
    let events = cast(&mut arena, 0, "test_fever", pet);
    assert_eq!(replaced(&events), vec![5; fever().spell().leaves().len()]);
    assert!(!infected(&arena, 5));
    assert!([1, 3, pet].iter().all(|&unit| infected(&arena, unit)));
    // The new target is the last direct one now: the next cast at the
    // cap moves it off the summon.
    let events = cast(&mut arena, 0, "test_fever", 5);
    assert_eq!(replaced(&events), vec![pet; fever().spell().leaves().len()]);
    assert!(infected(&arena, 5) && !infected(&arena, pet));
}

#[test]
fn a_recast_on_a_host_at_the_cap_only_refreshes() {
    let (mut arena, _) = at_the_cap();
    idle(&mut arena, 10);
    let events = cast(&mut arena, 0, "test_fever", 3);
    assert_eq!(replaced(&events), []);
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::AuraRefreshed { target: 3, spell, .. } if *spell == fever()
    )));
    assert!([1, 3, 5].iter().all(|&unit| infected(&arena, unit)));
}

#[test]
fn without_the_last_direct_target_the_copy_with_least_time_left_goes() {
    let (mut arena, pet) = at_the_cap();
    // 5, the last direct target, is cured; the cap is full again with
    // copies on 1 and the summon, the summon's and 3's with less time
    // left than 1's, tied: 3, the lower actor, loses it.
    let strip = |arena: &mut Arena, unit: usize, left: Option<u32>| {
        let list: Vec<Aura> = arena.fighters[unit]
            .auras
            .iter()
            .filter(|aura| aura.spell != fever())
            .copied()
            .chain(left.map(|remaining_ticks| Aura {
                spell: fever(),
                effect: 0,
                caster: 0,
                remaining_ticks,
                amount: 0,
            }))
            .collect();
        arena.fighters[unit].auras = crate::auras::Auras::from_list(&list).unwrap();
    };
    strip(&mut arena, 5, None);
    strip(&mut arena, 3, Some(40));
    strip(&mut arena, pet, Some(40));
    strip(&mut arena, 1, Some(100));
    let events = cast(&mut arena, 0, "test_fever", 5);
    assert_eq!(replaced(&events), [3]);
    assert!([1, 5, pet].iter().all(|&unit| infected(&arena, unit)));
    assert!(!infected(&arena, 3));
}

#[test]
fn the_last_direct_target_is_hashed_and_restored() {
    let (arena, pet) = at_the_cap();
    // It is remembered in the caster's ledger, which the state hash takes.
    let mut forgot = arena.clone();
    forgot.fighters[0]
        .ledger
        .entries
        .retain(|entry| entry.mark != crate::procs::Mark::LastDirect);
    assert_ne!(arena.state_hash(), forgot.state_hash());
    // Restored, the next cast at the cap moves it off the same unit.
    let mut restored = Arena::restore(fixture(), arena.tick, arena.fighters.clone(), None).unwrap();
    restored.set_auto_attacks(false);
    restored.position_history.push(&restored.fighters);
    let mut original = arena;
    let first = cast(&mut original, 0, "test_fever", pet);
    let again = cast(&mut restored, 0, "test_fever", pet);
    assert_eq!(first, again);
    assert_eq!(replaced(&again), vec![5; fever().spell().leaves().len()]);
    assert_eq!(original.state_hash(), restored.state_hash());
}
