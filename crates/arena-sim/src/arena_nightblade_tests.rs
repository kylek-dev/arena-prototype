//! Behaviour tests for the Nightblade's kit (Phase 3 step b,
//! docs/classes/nightblade.md): one test per ability proving its main
//! effect, the passives (Paired Blades' swings and Energy, From the Dark's
//! ambush and rear Dread), the two resources, and the kit's signature
//! interactions: the Veil and its ambush (every Veil-breaker deals more,
//! Hollow Rend's wound too; the ambush's Dread only for the builders and
//! Dusk Verdict), Dread built and spent (finishers per point, Hiltfall's
//! steps), Moonless Hour doubling the builders' own Dread only, Hollow Rend
//! putting on the one Gloomscar, Umbral Double copying the direct hits on
//! its target as Shadow, the rear bonus, Shroud the Eyes on one target,
//! Disarm stopping every Blade ability and Silence none, no purgeable
//! buff, and the Veil's in-combat rules (ADR 0112).
//!
//! The class is not playable yet (step c), so, as the Gladiator's tests
//! did, a Nightblade is seated by hand in a match of the melee fixture,
//! whose kit has the blows, cleanses, purges and controls the tests need
//! from an opponent. They run on the shipped data and read every number
//! from it (damage, gains, spends, steps, durations, percentages), so
//! retuning the class keeps them true; only the kit's design (what each
//! ability does) is fixed here.

use super::*;
use crate::data::GainTrigger;
use crate::map::fixture;
use crate::resources::GainRule;
use crate::spells::{Breaks, DamageCategory, SpellCondition, SpellTarget, SummonId};

const NIGHTBLADE: Class = Class::Nightblade;
/// Where the Nightblade stands, mid-floor of the fixture with open floor
/// 15 m around; it faces −Z (facing 0), so "in front" is toward −Z.
const AT: Position = Position { x: 0, z: 0 };

fn spell(key: &str) -> SpellId {
    SpellId::named(key)
}

/// `AT` moved by `(dx, dz)` millimetres.
fn near(dx: i32, dz: i32) -> Position {
    Position {
        x: AT.x + dx,
        z: AT.z + dz,
    }
}

/// A `team_size` match of the melee fixture with a Nightblade in seat 0 at
/// `AT` facing −Z, auto attacks off. Its allies (even actors) stand well
/// behind it and its enemies (odd actors) 1.5 m in front, side by side,
/// within melee reach and facing it (so it is not behind them).
fn duel(team_size: usize) -> Arena {
    let classes = vec![Class::TestMelee; team_size * 2];
    let mut arena = Arena::seated(fixture(), &classes).unwrap();
    arena.set_auto_attacks(false);
    arena.fighters[0] = Combatant::of_class(NIGHTBLADE, AT, 0);
    for actor in 1..arena.fighters.len() {
        arena.fighters[actor].position = if actor % 2 == 1 {
            near([0, 1_200, -1_200][actor / 2], -1_500)
        } else {
            near(1_500 * actor as i32, 12_000)
        };
        // Enemies face the Nightblade (+Z).
        arena.fighters[actor].facing = if actor % 2 == 1 { HALF_TURN } else { 0 };
    }
    arena
}

/// Clears `actor`'s GCD and `key`'s cooldown and casts it at `target`
/// this tick; this tick's events, refusing any rejection.
fn cast(arena: &mut Arena, actor: usize, key: &str, target: usize) -> Vec<ArenaEvent> {
    let events = try_cast(arena, actor, key, target);
    assert_eq!(rejected(&events), None, "{key}: {events:?}");
    events
}

/// As [`cast`], refusals allowed. The Nightblade's Energy is filled first:
/// these tests prove what abilities do, not its pacing.
fn try_cast(arena: &mut Arena, actor: usize, key: &str, target: usize) -> Vec<ArenaEvent> {
    let fighter = &mut arena.fighters[actor];
    fighter.gcd_remaining = 0;
    fighter.cooldowns[spell(key).index()] = 0;
    if fighter.class == NIGHTBLADE {
        let full = crate::spells::max_resource(NIGHTBLADE, Resource::Energy);
        fighter.set_resource(Resource::Energy, full);
    }
    arena.step(&[ArenaCommand::Cast {
        actor,
        spell: spell(key),
        target: Some(target),
    }])
}

/// Casts the ground ability `key` at `point`, as [`cast`].
fn cast_at(arena: &mut Arena, actor: usize, key: &str, point: Position) -> Vec<ArenaEvent> {
    let fighter = &mut arena.fighters[actor];
    fighter.gcd_remaining = 0;
    fighter.cooldowns[spell(key).index()] = 0;
    let full = crate::spells::max_resource(NIGHTBLADE, Resource::Energy);
    fighter.set_resource(Resource::Energy, full);
    let events = arena.step(&[ArenaCommand::CastAt {
        actor,
        spell: spell(key),
        point,
    }]);
    assert_eq!(rejected(&events), None, "{key}: {events:?}");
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

/// Damage `actor` dealt `target` by any source.
fn dealt(events: &[ArenaEvent], actor: usize, target: usize) -> Vec<u32> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit {
                actor: by,
                target: to,
                damage,
                ..
            } if by == actor && to == target => Some(damage),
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

fn summoned(events: &[ArenaEvent]) -> Vec<usize> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Summoned { unit, .. } => Some(unit),
            _ => None,
        })
        .collect()
}

fn dread(arena: &Arena) -> u32 {
    arena.fighters[0].resource(Resource::Dread)
}

fn set_dread(arena: &mut Arena, value: u32) {
    arena.fighters[0].set_resource(Resource::Dread, value);
}

fn energy(arena: &Arena) -> u32 {
    arena.fighters[0].resource(Resource::Energy)
}

fn most_dread() -> u32 {
    crate::spells::max_resource(NIGHTBLADE, Resource::Dread)
}

/// The least Dread finisher `key` spends (all of it).
fn spend_min(key: &str) -> u32 {
    let (resource, min) = spell(key).spell().spend_all.expect("a finisher");
    assert_eq!(resource, Resource::Dread);
    min
}

/// What finisher `key` adds for each point of Dread spent.
fn per_spent(key: &str) -> u32 {
    spell(key)
        .spell()
        .leaf_rules
        .iter()
        .map(|leaf| leaf.per_spent)
        .max()
        .filter(|&per| per > 0)
        .unwrap_or_else(|| panic!("{key} grows per Dread spent"))
}

/// `key`'s effects.
fn effects(key: &str) -> Vec<SpellEffect> {
    spell(key).spell().effects.clone()
}

/// The amount of `key`'s first direct damage effect.
fn damage(key: &str) -> u32 {
    effects(key)
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Damage { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{key} deals damage"))
}

/// The damage of each branch of `key`'s conditional blow: `(then, else)`.
fn branches(key: &str) -> (u32, u32) {
    let first = |list: &[SpellEffect]| {
        list.iter()
            .find_map(|effect| match effect {
                SpellEffect::Damage { amount, .. } => Some(*amount),
                _ => None,
            })
            .unwrap_or(0)
    };
    effects(key)
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Conditional {
                effects, otherwise, ..
            } => Some((first(effects), first(otherwise))),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{key} has a conditional blow"))
}

fn dread_in(list: &[SpellEffect]) -> u32 {
    list.iter()
        .map(|effect| match effect {
            SpellEffect::GainResource {
                resource: Resource::Dread,
                amount,
                ..
            } => *amount,
            _ => 0,
        })
        .sum()
}

/// A builder's own Dread: `(during Moonless Hour, otherwise)`, from its
/// conditional on Moonless Hour's aura.
fn builder_dread(key: &str) -> (u32, u32) {
    effects(key)
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Conditional {
                condition: SpellCondition::CasterHasAura(aura),
                effects,
                otherwise,
            } if *aura == spell("moonless_hour") => Some((dread_in(effects), dread_in(otherwise))),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{key}'s Dread turns on Moonless Hour"))
}

/// The Dread `key` grants by a plain effect (an area hit's, per enemy).
fn plain_dread(key: &str) -> u32 {
    let gain = dread_in(&effects(key));
    assert!(gain > 0, "{key} builds Dread");
    gain
}

/// The percentage of `key`'s first effect of the given kind.
fn percent_of(key: &str, kind: fn(&SpellEffect) -> Option<i16>) -> i32 {
    i32::from(
        effects(key)
            .iter()
            .find_map(kind)
            .unwrap_or_else(|| panic!("{key} has the modifier")),
    )
}

fn damage_taken(effect: &SpellEffect) -> Option<i16> {
    match effect {
        SpellEffect::DamageTaken { percentage, .. } => Some(*percentage),
        _ => None,
    }
}

fn damage_done(effect: &SpellEffect) -> Option<i16> {
    match effect {
        SpellEffect::DamageDone { percentage, .. } => Some(*percentage),
        _ => None,
    }
}

fn movement(effect: &SpellEffect) -> Option<i16> {
    match effect {
        SpellEffect::MovementSpeed { percentage, .. } => Some(*percentage),
        _ => None,
    }
}

/// The control `key` puts on and its base duration.
fn control_of(key: &str) -> (Control, u32) {
    effects(key)
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::CrowdControl {
                control,
                duration_ticks,
                ..
            } => Some((*control, *duration_ticks)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{key} controls"))
}

/// `amount` changed by `percent` (as the damage pipeline rounds: down).
fn scaled(amount: u32, percent: i32) -> u32 {
    crate::auras::rated(amount, percent)
}

/// The Nightblade's gain rules with `trigger`.
fn rules(trigger: GainTrigger) -> Vec<&'static GainRule> {
    class_kit(NIGHTBLADE)
        .gains
        .iter()
        .filter(|rule| rule.trigger == trigger)
        .collect()
}

/// The Nightblade's one gain rule with `trigger`.
fn rule(trigger: GainTrigger) -> &'static GainRule {
    let found = rules(trigger);
    assert_eq!(found.len(), 1, "one {trigger:?} rule");
    found[0]
}

fn holds(arena: &Arena, unit: usize, key: &str) -> bool {
    arena.fighters[unit]
        .auras
        .iter()
        .any(|aura| aura.spell == spell(key))
}

/// Ticks left on `unit`'s aura of `key`.
fn remaining(arena: &Arena, unit: usize, key: &str) -> u32 {
    arena.fighters[unit]
        .auras
        .iter()
        .filter(|aura| aura.spell == spell(key))
        .map(|aura| aura.remaining_ticks)
        .max()
        .unwrap_or(0)
}

fn stealthed(arena: &Arena) -> bool {
    crate::stealth::is_stealthed(&arena.fighters[0].auras)
}

/// Draw the Veil's stealth rules, its duration in combat, and its time
/// out of combat (0: until broken).
fn veil_rules() -> (crate::stealth::Stealth, u32, u32) {
    effects("draw_the_veil")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Stealth {
                duration_ticks,
                combat_ticks,
                rules,
            } => Some((*rules, *combat_ticks, *duration_ticks)),
            _ => None,
        })
        .expect("Draw the Veil is a stealth")
}

/// Draws the Veil (out of combat: no cooldown).
fn veil(arena: &mut Arena) {
    cast(arena, 0, "draw_the_veil", 0);
    assert!(stealthed(arena));
}

/// `unit`'s health in percent of its pool, as a number of health.
fn at_percent(arena: &Arena, unit: usize, percent: u32) -> u32 {
    arena.fighters[unit].max_health() * percent / 100
}

/// Dusk Verdict's threshold: its target must be below this percent.
fn verdict_below() -> u32 {
    spell("dusk_verdict")
        .spell()
        .conditions
        .iter()
        .find_map(|condition| match condition {
            SpellCondition::TargetHealthBelow(percent) => Some(u32::from(*percent)),
            _ => None,
        })
        .expect("Dusk Verdict's threshold")
}

/// The enemy `unit` turned to face away from the Nightblade (−Z), so the
/// Nightblade stands in its rear.
fn turn_away(arena: &mut Arena, unit: usize) {
    arena.fighters[unit].facing = 0;
}

// ---- Paired Blades, Energy and Dread --------------------------------------

/// Paired Blades: the attack input engages the blades with no cast and no
/// GCD; they swing every swing time for their damage, and each swing
/// restores its Energy on top of the regeneration.
#[test]
fn paired_blades_swing_every_second_and_each_swing_restores_energy() {
    assert_eq!(class_kit(NIGHTBLADE).attack, Some(Attack::Weapon));
    let swing = class_kit(NIGHTBLADE).auto_attack.unwrap();
    let per_swing = class_kit(NIGHTBLADE)
        .resource(Resource::Energy)
        .unwrap()
        .on_swing;
    assert!(per_swing > 0);
    let run = |swinging: bool| {
        let mut arena = duel(1);
        // A caster opponent: no swings of its own.
        arena.fighters[1] = Combatant::of_class(Class::Test, near(0, -1_500), HALF_TURN);
        arena.fighters[0].set_resource(Resource::Energy, 0);
        arena.set_auto_attacks(swinging);
        let mut events = if swinging {
            arena.step(&[ArenaCommand::Attack {
                actor: 0,
                target: 1,
            }])
        } else {
            arena.step(&[])
        };
        assert_eq!(rejected(&events), None);
        assert_eq!(arena.fighters[0].gcd_remaining, 0);
        events.extend(idle(&mut arena, swing.swing_ticks * 2));
        let mine: Vec<(usize, u32)> = events
            .iter()
            .filter_map(|event| match *event {
                ArenaEvent::Hit {
                    actor: 0,
                    target,
                    damage,
                    source: Source::AutoAttack,
                    ..
                } => Some((target, damage)),
                _ => None,
            })
            .collect();
        (mine, energy(&arena))
    };
    let (swings, swung) = run(true);
    let (none, still) = run(false);
    assert_eq!(swings, [(1, swing.damage); 3]);
    assert!(none.is_empty());
    assert_eq!(swung - still, 3 * per_swing, "Energy from the swings alone");
}

/// Energy starts full and regenerates; Dread starts empty.
#[test]
fn energy_starts_full_and_regenerates_and_dread_starts_empty() {
    let kit = class_kit(NIGHTBLADE);
    let energy_kit = kit.resource(Resource::Energy).unwrap();
    let regen = energy_kit.regen.expect("Energy regenerates");
    let mut arena = duel(1);
    assert_eq!(energy(&arena), energy_kit.start);
    assert_eq!(dread(&arena), kit.resource(Resource::Dread).unwrap().start);
    arena.fighters[0].set_resource(Resource::Energy, 0);
    idle(&mut arena, regen.every_ticks as u32 * 3);
    assert_eq!(energy(&arena), regen.amount * 3);
}

/// Dread decays only after its wait without damage dealt, by its amount
/// each interval; a blow dealt starts the wait over.
#[test]
fn dread_decays_only_after_its_wait_without_damage_dealt() {
    let kit = class_kit(NIGHTBLADE).resource(Resource::Dread).unwrap();
    let decay = kit.decay.expect("Dread decays");
    assert_eq!(kit.decay_when, crate::data::DecayWhen::NoDamageDealt);
    let mut arena = duel(1);
    cast(&mut arena, 0, "twinfang_cut", 1);
    let start = most_dread() - decay.amount;
    set_dread(&mut arena, start);
    idle(&mut arena, kit.decay_after - 1);
    assert_eq!(dread(&arena), start, "still within the wait");
    // Struck by an enemy: taking damage does not hold it off. The first
    // decay comes within one interval after the wait, then one each
    // interval.
    cast(&mut arena, 1, "test_cleave", 0);
    let every = decay.every_ticks as u32;
    let mut waited = 0;
    while dread(&arena) == start {
        assert!(waited < every, "no decay one interval after the wait");
        arena.step(&[]);
        waited += 1;
    }
    assert_eq!(dread(&arena), start - decay.amount);
    idle(&mut arena, every * 2);
    assert_eq!(dread(&arena), start - decay.amount * 3);
    // A blow dealt: the decay waits again.
    cast(&mut arena, 0, "crescent_toss", 1);
    let after = dread(&arena);
    idle(&mut arena, kit.decay_after - 1);
    assert_eq!(dread(&arena), after);
}

// ---- Damage & Burst ---------------------------------------------------------

/// Twinfang Cut: its cuts and its Dread; it starts the Nightblade's
/// Gloomscar over when the target bears it, and never puts one on.
#[test]
fn twinfang_cut_cuts_builds_dread_and_starts_an_existing_gloomscar_over() {
    let (_, plain) = builder_dread("twinfang_cut");
    let mut arena = duel(1);
    let events = cast(&mut arena, 0, "twinfang_cut", 1);
    assert_eq!(
        hits(&events, "twinfang_cut"),
        [(0, 1, damage("twinfang_cut"))]
    );
    assert_eq!(dread(&arena), plain);
    assert!(!holds(&arena, 1, "gloomscar"), "it never puts one on");
    cast(&mut arena, 0, "gloomscar", 1);
    let full = remaining(&arena, 1, "gloomscar");
    idle(&mut arena, 60);
    assert!(remaining(&arena, 1, "gloomscar") < full);
    cast(&mut arena, 0, "twinfang_cut", 1);
    assert!(
        remaining(&arena, 1, "gloomscar") + 1 >= full,
        "started over"
    );
}

/// Quiet Severance: refused below its least Dread; above it, it spends all
/// of it for its damage per point spent.
#[test]
fn quiet_severance_spends_all_dread_for_its_damage_per_point() {
    let per = per_spent("quiet_severance");
    let min = spend_min("quiet_severance");
    let mut arena = duel(1);
    set_dread(&mut arena, min - 1);
    assert_eq!(
        rejected(&try_cast(&mut arena, 0, "quiet_severance", 1)),
        Some(Rejection::NotEnoughResource)
    );
    assert_eq!(dread(&arena), min - 1);
    for spent in [min, most_dread()] {
        set_dread(&mut arena, spent);
        let events = cast(&mut arena, 0, "quiet_severance", 1);
        assert_eq!(
            hits(&events, "quiet_severance"),
            [(0, 1, per * spent)],
            "at {spent}"
        );
        assert_eq!(dread(&arena), 0);
    }
}

/// Hollow Rend's wound: its duration and its pulse interval.
fn wound_timing() -> (u32, u32) {
    effects("hollow_rend")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::DamageOverTime {
                duration_ticks,
                tick_interval_ticks,
                ..
            } => Some((*duration_ticks, *tick_interval_ticks)),
            _ => None,
        })
        .expect("Hollow Rend wounds")
}

/// Hollow Rend: all Dread spent on a wound pulsing for its damage per
/// point spent over its duration (no direct blow), and Gloomscar put on.
#[test]
fn hollow_rend_wounds_per_dread_spent_and_puts_on_gloomscar() {
    let per = per_spent("hollow_rend");
    let (duration, interval) = wound_timing();
    let mut arena = duel(1);
    set_dread(&mut arena, spend_min("hollow_rend") - 1);
    assert_eq!(
        rejected(&try_cast(&mut arena, 0, "hollow_rend", 1)),
        Some(Rejection::NotEnoughResource)
    );
    let spent = most_dread();
    set_dread(&mut arena, spent);
    let mut events = cast(&mut arena, 0, "hollow_rend", 1);
    assert!(hits(&events, "hollow_rend").is_empty(), "no direct blow");
    assert_eq!(dread(&arena), 0);
    assert!(holds(&arena, 1, "gloomscar"));
    events.extend(idle(&mut arena, duration + 2));
    assert_eq!(
        pulses(&events, "hollow_rend"),
        vec![(0, 1, per * spent); (duration / interval) as usize]
    );
}

/// Moonless Hour, off the GCD: more damage done, Energy regenerating
/// faster, and the builders' own Dread doubled (their conditional), while
/// an area hit's per-enemy Dread stays as it is.
#[test]
fn moonless_hour_raises_damage_energy_and_only_the_builders_own_dread() {
    let raise = percent_of("moonless_hour", damage_done);
    let faster = effects("moonless_hour")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::ResourceRates { rates, .. } if rates.resource == Resource::Energy => {
                Some(i32::from(rates.regen_percent))
            }
            _ => None,
        })
        .expect("Moonless Hour quickens Energy");
    let mut arena = duel(1);
    cast(&mut arena, 0, "moonless_hour", 0);
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "off the GCD");
    let events = cast(&mut arena, 0, "twinfang_cut", 1);
    assert_eq!(
        hits(&events, "twinfang_cut"),
        [(0, 1, scaled(damage("twinfang_cut"), raise))]
    );
    for builder in ["twinfang_cut", "crescent_toss"] {
        let (doubled, plain) = builder_dread(builder);
        assert_eq!(doubled, plain * 2, "{builder}");
        set_dread(&mut arena, 0);
        cast(&mut arena, 0, builder, 1);
        assert_eq!(dread(&arena), doubled, "{builder}");
    }
    set_dread(&mut arena, 0);
    cast(&mut arena, 0, "twilight_reel", 1);
    assert_eq!(dread(&arena), plain_dread("twilight_reel"), "not doubled");
    // Energy: over the same time from empty, faster under it (each
    // regeneration's amount raised, rounded down).
    let rule = class_kit(NIGHTBLADE)
        .resource(Resource::Energy)
        .unwrap()
        .regen
        .unwrap();
    let regen = |moonless: bool| {
        let mut arena = duel(1);
        if moonless {
            cast(&mut arena, 0, "moonless_hour", 0);
        } else {
            arena.step(&[]);
        }
        arena.fighters[0].set_resource(Resource::Energy, 0);
        // Two regenerations: under Moonless Hour four would fill the pool.
        idle(&mut arena, rule.every_ticks as u32 * 2);
        energy(&arena)
    };
    let amount = rule.amount;
    assert!(2 * scaled(amount, faster) < crate::spells::max_resource(NIGHTBLADE, Resource::Energy));
    assert_eq!(regen(false), 2 * amount);
    assert_eq!(regen(true), 2 * scaled(amount, faster));
}

/// Umbral Double's signature: an untargetable shade that repeats each
/// direct hit of the abilities it mirrors on the cast's target at its
/// share, as its own Shadow damage; never Hollow Rend's wound, never an
/// area's splash on another enemy.
#[test]
fn umbral_double_copies_the_direct_hits_on_its_target_as_shadow() {
    let kind = SummonId::named("umbral_shade").unwrap();
    let mirror = kind.unit().mirror.clone().expect("the shade mirrors");
    assert_eq!(mirror.categories, [DamageCategory::Shadow]);
    let mut arena = duel(2);
    let events = cast(&mut arena, 0, "umbral_double", 1);
    let raised = summoned(&events);
    assert_eq!(raised.len(), 1);
    let shade = raised[0];
    assert_eq!(arena.fighters[shade].unit.unwrap().kind, kind);
    // It cannot be targeted.
    assert_eq!(
        rejected(&try_cast(&mut arena, 1, "test_cleave", shade)),
        Some(Rejection::Untargetable)
    );
    let copy = |amount: u32| amount * mirror.percent / 100;
    for key in ["twinfang_cut", "crescent_toss", "quiet_severance"] {
        set_dread(&mut arena, most_dread());
        let events = cast(&mut arena, 0, key, 1);
        let blow = dealt(&events, 0, 1);
        assert_eq!(blow.len(), 1, "{key}");
        // The shade's copy, of the same ability.
        assert_eq!(
            hits(&events, key),
            [(0, 1, blow[0]), (shade, 1, copy(blow[0]))],
            "{key}"
        );
    }
    // Twilight Reel: its main target only.
    let events = cast(&mut arena, 0, "twilight_reel", 1);
    let main = dealt(&events, 0, 1);
    assert_eq!(main.len(), 1);
    assert_eq!(dealt(&events, 0, 3).len(), 1, "the splash lands");
    assert_eq!(dealt(&events, shade, 1), [copy(main[0])]);
    assert!(dealt(&events, shade, 3).is_empty());
    // The copies are Shadow: a target immune to Shadow refuses them while
    // the Physical blow lands.
    cast(&mut arena, 1, "test_shadow_ward", 1);
    let events = cast(&mut arena, 0, "twinfang_cut", 1);
    assert_eq!(dealt(&events, 0, 1).len(), 1);
    assert!(dealt(&events, shade, 1).is_empty());
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::Immune { actor, target: 1, .. } if *actor == shade
    )));
    // Hollow Rend's wound is never repeated (a fresh shade, at a target
    // that takes Shadow).
    let mut arena = duel(1);
    let shade = summoned(&cast(&mut arena, 0, "umbral_double", 1))[0];
    set_dread(&mut arena, most_dread());
    let mut events = cast(&mut arena, 0, "hollow_rend", 1);
    events.extend(idle(&mut arena, 70));
    assert!(!pulses(&events, "hollow_rend").is_empty());
    assert!(dealt(&events, shade, 1).is_empty(), "{events:?}");
}

/// Twilight Reel: needs its target in melee reach; strikes it for the main
/// blow and up to its cap of enemies nearest to it for the splash (a
/// fourth, farther enemy is left out), with Dread for each enemy struck.
#[test]
fn twilight_reel_spins_through_the_enemies_nearest_its_target() {
    let (main, other) = branches("twilight_reel");
    assert!(main > other);
    let cap = spell("twilight_reel")
        .spell()
        .area
        .clone()
        .unwrap()
        .max_targets as u32;
    let mut arena = duel(3);
    // A fourth enemy, farther from the target than the other two, within
    // the area: enemy 1's ghoul.
    let ghoul = summoned(&cast(&mut arena, 1, "test_raise", 1))[0];
    arena.fighters[ghoul].position = near(0, -3_800);
    arena.fighters[ghoul].facing = HALF_TURN;
    // Out of melee reach: refused.
    arena.fighters[1].position = near(0, -6_000);
    assert_eq!(
        rejected(&try_cast(&mut arena, 0, "twilight_reel", 1)),
        Some(Rejection::OutOfRange)
    );
    arena.fighters[1].position = near(0, -1_500);
    let events = cast(&mut arena, 0, "twilight_reel", 1);
    let mut struck = hits(&events, "twilight_reel");
    struck.sort();
    assert_eq!(struck, [(0, 1, main), (0, 3, other), (0, 5, other)]);
    assert_eq!(struck.len() as u32, cap);
    assert!(dealt(&events, 0, ghoul).is_empty());
    assert_eq!(dread(&arena), plain_dread("twilight_reel") * cap);
}

/// Dusk Verdict: refused at or above its threshold; below it, its plain
/// blow from the front and its stronger one from behind; it needs and
/// spends no Dread.
#[test]
fn dusk_verdict_executes_below_its_threshold_harder_from_behind() {
    let (strong, plain) = branches("dusk_verdict");
    assert!(strong > plain);
    let mut arena = duel(1);
    let threshold = at_percent(&arena, 1, verdict_below());
    arena.fighters[1].health = threshold;
    // A condition not met is refused as an invalid target on the wire.
    assert_eq!(
        rejected(&try_cast(&mut arena, 0, "dusk_verdict", 1)),
        Some(Rejection::InvalidTarget)
    );
    arena.fighters[1].health = threshold - 1;
    let events = cast(&mut arena, 0, "dusk_verdict", 1);
    assert_eq!(hits(&events, "dusk_verdict"), [(0, 1, plain)]);
    assert_eq!(dread(&arena), 0);
    let mut arena = duel(1);
    turn_away(&mut arena, 1);
    arena.fighters[1].health = threshold - 1;
    let events = cast(&mut arena, 0, "dusk_verdict", 1);
    assert_eq!(hits(&events, "dusk_verdict"), [(0, 1, strong)]);
}

// ---- Crowd Control & Disruption ---------------------------------------------

/// Severed Word, off the GCD: interrupts a cast and locks its school for
/// its lockout; a spell of another school stays castable.
#[test]
fn severed_word_interrupts_and_locks_out_the_school() {
    let lockout = effects("severed_word")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Interrupt { lockout_ticks, .. } => Some(*lockout_ticks),
            _ => None,
        })
        .unwrap();
    let mut arena = duel(1);
    cast(&mut arena, 1, "rift_bolt", 0);
    assert!(arena.fighters[1].active_cast.is_some());
    let events = cast(&mut arena, 0, "severed_word", 1);
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::CastInterrupted {
            actor: 1,
            reason: InterruptReason::Interrupted,
            ..
        }
    )));
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "off the GCD");
    arena.fighters[1].gcd_remaining = 0;
    assert_eq!(
        arena.can_cast(1, spell("rift_bolt"), Some(0)),
        Err(Rejection::Silenced),
        "its school locked out"
    );
    assert_ne!(
        spell("mend").spell().school,
        spell("rift_bolt").spell().school
    );
    assert_eq!(arena.can_cast(1, spell("mend"), Some(1)), Ok(()));
    idle(&mut arena, lockout);
    arena.fighters[1].gcd_remaining = 0;
    assert_eq!(arena.can_cast(1, spell("rift_bolt"), Some(0)), Ok(()));
}

/// Hiltfall's steps: all Dread spent on a stun of its base time at the
/// least, longer at each step it reaches; damage never breaks it; and stun
/// diminishing returns shorten the next.
#[test]
fn hiltfall_stuns_longer_for_more_dread() {
    let (control, base) = control_of("hiltfall");
    assert_eq!(control, Control::Stun);
    let steps: Vec<(u32, u32)> = spell("hiltfall")
        .spell()
        .leaf(0)
        .steps
        .into_iter()
        .filter(|&(_, add)| add > 0)
        .collect();
    assert!(!steps.is_empty());
    let stun = |spent: u32| {
        let mut arena = duel(1);
        set_dread(&mut arena, spent);
        let events = cast(&mut arena, 0, "hiltfall", 1);
        assert_eq!(dread(&arena), 0);
        let found = controls(&events, "hiltfall");
        assert_eq!(found.len(), 1, "{events:?}");
        assert_eq!(found[0].1, Control::Stun);
        found[0].2
    };
    assert_eq!(stun(spend_min("hiltfall")), base);
    let mut before = base;
    for &(at_least, add) in &steps {
        assert_eq!(stun(at_least - 1), before, "below {at_least}");
        assert_eq!(stun(at_least), base + add, "at {at_least}");
        assert!(base + add > before);
        before = base + add;
    }
    assert_eq!(stun(most_dread()), before);
    // Damage leaves it; diminishing returns shorten the next.
    let mut arena = duel(1);
    set_dread(&mut arena, most_dread());
    cast(&mut arena, 0, "hiltfall", 1);
    cast(&mut arena, 0, "twinfang_cut", 1);
    assert!(holds(&arena, 1, "hiltfall"), "damage does not break it");
    set_dread(&mut arena, most_dread());
    let events = cast(&mut arena, 0, "hiltfall", 1);
    assert!(controls(&events, "hiltfall")[0].2 < before);
}

/// Shroud the Eyes: a timed cast of an incapacitate that any damage
/// breaks; it holds one target at a time, so a second Shroud ends the
/// first.
#[test]
fn shroud_the_eyes_incapacitates_one_target_until_struck() {
    let (control, duration) = control_of("shroud_the_eyes");
    assert_eq!(control, Control::Incapacitate);
    let cast_ticks = spell("shroud_the_eyes").spell().cast_ticks;
    assert!(cast_ticks > 0);
    let mut arena = duel(2);
    cast(&mut arena, 0, "shroud_the_eyes", 1);
    assert!(arena.fighters[0].active_cast.is_some(), "a timed cast");
    let events = idle(&mut arena, cast_ticks);
    assert_eq!(
        controls(&events, "shroud_the_eyes"),
        [(1, Control::Incapacitate, duration)]
    );
    // One target: a Shroud on 3 ends the one on 1.
    cast(&mut arena, 0, "shroud_the_eyes", 3);
    idle(&mut arena, cast_ticks);
    assert!(holds(&arena, 3, "shroud_the_eyes"));
    assert!(!holds(&arena, 1, "shroud_the_eyes"), "one at a time");
    // Any damage breaks it.
    let events = cast(&mut arena, 0, "crescent_toss", 3);
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::ControlBroken {
            target: 3,
            control: Control::Incapacitate,
            ..
        }
    )));
    assert!(!holds(&arena, 3, "shroud_the_eyes"));
}

/// Nightburst: fears the enemies nearest the Nightblade within its radius,
/// up to its cap (a fourth, farther one is left out), each its own fear,
/// with Dread for each enemy caught.
#[test]
fn nightburst_fears_the_nearest_enemies_and_builds_dread_for_each() {
    let (control, duration) = control_of("nightburst");
    assert_eq!(control, Control::Fear);
    let cap = spell("nightburst")
        .spell()
        .area
        .clone()
        .unwrap()
        .max_targets as u32;
    let mut arena = duel(3);
    let ghoul = summoned(&cast(&mut arena, 1, "test_raise", 1))[0];
    arena.fighters[ghoul].position = near(0, -4_000);
    let events = cast(&mut arena, 0, "nightburst", 0);
    let mut feared = controls(&events, "nightburst");
    feared.sort();
    assert_eq!(
        feared,
        [
            (1, Control::Fear, duration),
            (3, Control::Fear, duration),
            (5, Control::Fear, duration)
        ]
    );
    assert_eq!(feared.len() as u32, cap);
    assert!(!holds(&arena, ghoul, "nightburst"));
    assert_eq!(dread(&arena), plain_dread("nightburst") * cap);
}

/// Crescent Toss: a ranged blow and a slow, with its Dread; refused beyond
/// its range.
#[test]
fn crescent_toss_strikes_from_range_slows_and_builds_dread() {
    let slow = percent_of("crescent_toss", movement);
    assert!(slow < 0);
    let range = i32::from(spell("crescent_toss").spell().range);
    let mut arena = duel(1);
    arena.fighters[1].position = near(0, -(range + 1_000));
    assert_eq!(
        rejected(&try_cast(&mut arena, 0, "crescent_toss", 1)),
        Some(Rejection::OutOfRange)
    );
    arena.fighters[1].position = near(0, -(range - 2_000));
    let events = cast(&mut arena, 0, "crescent_toss", 1);
    assert_eq!(
        hits(&events, "crescent_toss"),
        [(0, 1, damage("crescent_toss"))]
    );
    assert_eq!(arena.fighters[1].speed_percent(), 100 + slow);
    assert_eq!(dread(&arena), builder_dread("crescent_toss").1);
}

/// The behaviour rules of `key`'s control.
fn control_rules(key: &str) -> crate::spells::ControlRules {
    effects(key)
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::CrowdControl { rules, .. } => Some(*rules),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{key} controls"))
}

/// Pinned Shadows: a root from range that damage never breaks. A root
/// with the default rules on the same enemy (an ally's Test Pin) breaks
/// under the same blows, struck after its grace and past its threshold.
#[test]
fn pinned_shadows_roots_from_range_and_damage_does_not_break_it() {
    let (control, duration) = control_of("pinned_shadows");
    assert_eq!(control, Control::Root);
    assert_eq!(control_rules("pinned_shadows").breaks, Breaks::Never);
    let Breaks::Threshold {
        percent,
        grace_ticks,
    } = control_rules("test_pin").breaks
    else {
        panic!("the default root breaks past a threshold");
    };
    let mut arena = duel(2);
    arena.fighters[1].position = near(0, -12_000);
    let events = cast(&mut arena, 0, "pinned_shadows", 1);
    assert_eq!(
        controls(&events, "pinned_shadows"),
        [(1, Control::Root, duration)]
    );
    cast(&mut arena, 2, "test_pin", 1);
    assert!(holds(&arena, 1, "test_pin"));
    idle(&mut arena, grace_ticks + 1);
    // Back in reach, blows past the threshold.
    arena.fighters[1].position = near(0, -1_500);
    let threshold = arena.fighters[1].max_health() * u32::from(percent) / 100;
    let mut struck = 0;
    let mut broken = Vec::new();
    while struck <= threshold {
        set_dread(&mut arena, most_dread());
        let events = cast(&mut arena, 0, "quiet_severance", 1);
        struck += dealt(&events, 0, 1).iter().sum::<u32>();
        broken.extend(events.iter().filter_map(|event| match *event {
            ArenaEvent::ControlBroken {
                target: 1,
                spell: s,
                control: Control::Root,
                ..
            } => Some(s),
            _ => None,
        }));
    }
    // Test Pin's root breaks (its slow, another aura, stays).
    assert_eq!(broken, [spell("test_pin")], "the default root breaks");
    assert!(
        holds(&arena, 1, "pinned_shadows"),
        "damage does not break Pinned Shadows"
    );
}

// ---- Defensives & Anti-CC -----------------------------------------------------

/// Become the Dark, off the GCD: no damage and no new harmful effect lands,
/// it moves faster, and a hostile ability ends it.
#[test]
fn become_the_dark_refuses_damage_and_harm_until_a_hostile_ability() {
    let faster = percent_of("become_the_dark", movement);
    let mut arena = duel(1);
    cast(&mut arena, 0, "become_the_dark", 0);
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "off the GCD");
    assert_eq!(arena.fighters[0].speed_percent(), 100 + faster);
    let health = arena.fighters[0].health;
    let events = cast(&mut arena, 1, "test_cleave", 0);
    assert!(dealt(&events, 1, 0).iter().all(|&amount| amount == 0));
    assert_eq!(arena.fighters[0].health, health);
    cast(&mut arena, 1, "test_pin", 0);
    assert!(!holds(&arena, 0, "test_pin"), "no new harmful effect");
    // A hostile ability ends it.
    cast(&mut arena, 0, "twinfang_cut", 1);
    assert!(!holds(&arena, 0, "become_the_dark"));
    let events = cast(&mut arena, 1, "test_cleave", 0);
    assert_eq!(dealt(&events, 1, 0), [damage("test_cleave")]);
}

/// Crossed Blades, off the GCD: damage taken lowered.
#[test]
fn crossed_blades_lowers_damage_taken() {
    let lowered = percent_of("crossed_blades", damage_taken);
    assert!(lowered < 0);
    let mut arena = duel(1);
    cast(&mut arena, 0, "crossed_blades", 0);
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "off the GCD");
    let events = cast(&mut arena, 1, "test_cleave", 0);
    assert_eq!(
        dealt(&events, 1, 0),
        [scaled(damage("test_cleave"), lowered)]
    );
}

/// Feast of Fear: all Dread spent on a heal per point spent.
#[test]
fn feast_of_fear_heals_per_dread_spent() {
    let per = per_spent("feast_of_fear");
    let mut arena = duel(1);
    arena.fighters[0].health = 1_000;
    set_dread(&mut arena, spend_min("feast_of_fear") - 1);
    assert_eq!(
        rejected(&try_cast(&mut arena, 0, "feast_of_fear", 0)),
        Some(Rejection::NotEnoughResource)
    );
    set_dread(&mut arena, most_dread());
    cast(&mut arena, 0, "feast_of_fear", 0);
    assert_eq!(arena.fighters[0].health, 1_000 + per * most_dread());
    assert_eq!(dread(&arena), 0);
}

// ---- Mobility & Positioning ---------------------------------------------------

/// Where a unit at `at` facing `facing` has its back, `offset` away.
fn behind_of(at: Position, facing: u16, offset: i32) -> Position {
    let angle = f64::from(facing) / 65_536.0 * std::f64::consts::TAU;
    // A unit looks along (−sin θ, −cos θ).
    Position {
        x: at.x + (angle.sin() * f64::from(offset)).round() as i32,
        z: at.z + (angle.cos() * f64::from(offset)).round() as i32,
    }
}

fn gap(a: Position, b: Position) -> i64 {
    (a.distance_squared(b) as f64).sqrt().round() as i64
}

/// Shadeslip, off the GCD: to an enemy or an ally within range, landing
/// its offset behind it and facing it, the Veil kept; refused out of
/// range.
#[test]
fn shadeslip_lands_behind_an_enemy_or_an_ally_facing_it() {
    let def = spell("shadeslip").spell();
    let offset = effects("shadeslip")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Teleport { offset_mm, .. } => Some(*offset_mm as i32),
            _ => None,
        })
        .expect("Shadeslip teleports");
    let mut arena = duel(2);
    let far = near(0, -(i32::from(def.range) + 1_000));
    arena.fighters[1].position = far;
    assert_eq!(
        rejected(&try_cast(&mut arena, 0, "shadeslip", 1)),
        Some(Rejection::OutOfRange)
    );
    let enemy = near(0, -(i32::from(def.range) - 5_000));
    arena.fighters[1].position = enemy;
    veil(&mut arena);
    cast(&mut arena, 0, "shadeslip", 1);
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "off the GCD");
    assert!(stealthed(&arena), "it keeps the Veil");
    let landed = arena.fighters[0].position;
    assert!(
        gap(landed, behind_of(enemy, HALF_TURN, offset)) <= 50,
        "{landed:?}"
    );
    assert!(crate::area::behind(enemy, HALF_TURN, landed));
    // Facing it: the enemy stands in front.
    assert!(!crate::area::behind(
        landed,
        arena.fighters[0].facing,
        enemy
    ));
    // To an ally, within range of where it landed.
    let ally = near(3_000, -10_000);
    arena.fighters[2].position = ally;
    cast(&mut arena, 0, "shadeslip", 2);
    let landed = arena.fighters[0].position;
    assert!(gap(landed, behind_of(ally, 0, offset)) <= 50, "{landed:?}");
}

/// Shadeslip puts the caster on the ground (the user's request,
/// 2026-12-15; every teleport does since 2026-12-18): cast mid-jump, even a running one, it lands on the ground behind the
/// target, the jump over (no height, no rise or fall, no momentum), so
/// the Nightblade may jump again on the next tick. It lands where a cast
/// from the ground lands.
#[test]
fn shadeslip_cast_mid_jump_lands_on_the_ground_and_may_jump_again() {
    // From the ground, as before.
    let mut standing = duel(1);
    cast(&mut standing, 0, "shadeslip", 1);
    let from_ground = standing.fighters[0].position;
    assert_eq!(standing.fighters[0].height, 0);
    assert_eq!(standing.fighters[0].vertical_velocity, 0);

    // A running jump, a few ticks up.
    let mut arena = duel(1);
    let events = arena.step(&[
        ArenaCommand::Move {
            actor: 0,
            x: 1_000,
            z: 0,
        },
        ArenaCommand::Jump { actor: 0 },
    ]);
    assert!(events.contains(&ArenaEvent::Jumped { actor: 0 }));
    idle(&mut arena, 3);
    let flying = &arena.fighters[0];
    assert!(
        flying.height > 0 && flying.vertical_velocity > 0,
        "{flying:?}"
    );
    assert_ne!(flying.momentum, Position { x: 0, z: 0 });

    let events = cast(&mut arena, 0, "shadeslip", 1);
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::Displaced {
            actor: 0,
            target: 0,
            kind: Displacement::Teleport,
            ..
        }
    )));
    let landed = &arena.fighters[0];
    assert_eq!(
        landed.position, from_ground,
        "behind the target as from the ground"
    );
    assert_eq!(landed.height, 0, "on the ground");
    assert_eq!(landed.vertical_velocity, 0);
    assert_eq!(landed.momentum, Position { x: 0, z: 0 });
    assert!(!landed.motion().airborne());
    // Nothing carries it on: it stands where it landed.
    idle(&mut arena, 1);
    assert_eq!(arena.fighters[0].position, from_ground);
    assert_eq!(arena.fighters[0].height, 0);
    // And it may jump again at once.
    let events = arena.step(&[ArenaCommand::Jump { actor: 0 }]);
    assert!(
        events.contains(&ArenaEvent::Jumped { actor: 0 }),
        "{events:?}"
    );
    assert!(arena.fighters[0].height > 0);

    // Jump and Shadeslip pressed together from the ground: the jump is
    // kept (the caster is still on the floor when it lands), so the
    // `Jumped` it sends is a real jump.
    let mut both = duel(1);
    let fighter = &mut both.fighters[0];
    fighter.gcd_remaining = 0;
    let full = crate::spells::max_resource(NIGHTBLADE, Resource::Energy);
    fighter.set_resource(Resource::Energy, full);
    let events = both.step(&[
        ArenaCommand::Jump { actor: 0 },
        ArenaCommand::Cast {
            actor: 0,
            spell: spell("shadeslip"),
            target: Some(1),
        },
    ]);
    assert!(events.contains(&ArenaEvent::Jumped { actor: 0 }));
    assert_eq!(both.fighters[0].position, from_ground);
    assert!(
        both.fighters[0].height > 0 && both.fighters[0].vertical_velocity > 0,
        "it rises from its landing: {:?}",
        both.fighters[0]
    );
}

/// The same at a hub's training enemy (ADR 0075), where the user tries
/// it: the dummy stays on its post and the Nightblade lands on the floor
/// behind it, out of its jump.
#[test]
fn shadeslip_mid_jump_at_a_training_enemy_lands_on_the_ground() {
    let mut world = Arena::hub();
    let player = world.join().unwrap();
    let dummy = (0..world.slots().len())
        .find(|&slot| world.slots()[slot].occupant == Occupant::TrainingEnemy)
        .unwrap();
    let post = world.fighters[dummy].position;
    let spot = [(0, 6_000), (0, -6_000), (6_000, 0), (-6_000, 0)]
        .into_iter()
        .map(|(x, z)| Position {
            x: post.x + x,
            z: post.z + z,
        })
        .find(|&spot| world.layout.walkable(spot) && world.layout.line_of_sight(spot, post))
        .expect("open floor near the post");
    world.fighters[player] = Combatant::of_class(NIGHTBLADE, spot, 0);
    let mut inputs = vec![ActorInput::default(); world.fighters.len()];
    inputs[player].jump = true;
    world.advance(&inputs);
    inputs[player].jump = false;
    for _ in 0..3 {
        world.advance(&inputs);
    }
    assert!(world.fighters[player].height > 0);
    let events = try_cast(&mut world, player, "shadeslip", dummy);
    assert_eq!(rejected(&events), None, "{events:?}");
    let landed = &world.fighters[player];
    assert_ne!(landed.position, spot, "it teleported");
    assert_eq!(landed.height, 0);
    assert_eq!(landed.vertical_velocity, 0);
    assert_eq!(world.fighters[dummy].position, post);
}

/// Draw the Veil out of combat: no cooldown, it lasts past its in-combat
/// time, slows its bearer, and hides it from enemies beyond its detection
/// radius (their casts at it refused) while nearer ones see it; entering it
/// drops an enemy's engagement with it.
#[test]
fn draw_the_veil_hides_the_nightblade_beyond_its_detection_radius() {
    let (rules, combat_ticks, _) = veil_rules();
    let mut arena = duel(1);
    // The enemy's weapon engaged with it (no blow yet: out of combat).
    arena.fighters[1].engaged = Some(Engaged {
        actor: 0,
        chosen: true,
    });
    veil(&mut arena);
    assert_eq!(arena.fighters[1].engaged, None, "its aim drops");
    assert_eq!(
        arena.fighters[0].cooldowns[spell("draw_the_veil").index()],
        0
    );
    assert_eq!(
        arena.fighters[0].speed_percent(),
        100 + i32::from(rules.speed_percent)
    );
    idle(&mut arena, combat_ticks + 30);
    assert!(stealthed(&arena), "out of combat it lasts");
    // Within the radius the enemy sees it; beyond, its casts are refused.
    assert!(!crate::stealth::hidden_from(
        &arena.fighters[1],
        &arena.fighters[0]
    ));
    arena.fighters[1].position = near(0, -(rules.detection_mm as i32 + 1_000));
    assert!(crate::stealth::hidden_from(
        &arena.fighters[1],
        &arena.fighters[0]
    ));
    assert_eq!(
        rejected(&try_cast(&mut arena, 1, "pulse", 0)),
        Some(Rejection::Untargetable)
    );
}

/// The Veil's in-combat rules (slice 1.11, ADR 0112): drawn in combat it
/// lasts its in-combat time and costs its combat cooldown, so it cannot be
/// drawn again at once; crowd control given counts as combat; damage taken
/// breaks it only after its grace.
#[test]
fn drawn_in_combat_the_veil_is_short_and_waits_its_combat_cooldown() {
    let (rules, combat_ticks, _) = veil_rules();
    let cooldown = spell("draw_the_veil")
        .spell()
        .combat_cooldown_ticks
        .expect("a combat cooldown");
    // Struck a moment ago: in combat.
    let mut arena = duel(1);
    cast(&mut arena, 1, "test_cleave", 0);
    assert!(arena.fighters[0].tempo.in_combat());
    veil(&mut arena);
    assert!(arena.fighters[0].cooldowns[spell("draw_the_veil").index()] + 1 >= cooldown);
    idle(&mut arena, combat_ticks - 2);
    assert!(stealthed(&arena));
    idle(&mut arena, 3);
    assert!(!stealthed(&arena), "its in-combat time ran out");
    arena.fighters[0].gcd_remaining = 0;
    assert_eq!(
        arena.can_cast(0, spell("draw_the_veil"), Some(0)),
        Err(Rejection::Cooldown)
    );
    // Crowd control given, no damage: in combat too.
    let mut arena = duel(1);
    arena.fighters[1].position = near(0, -12_000);
    cast(&mut arena, 0, "pinned_shadows", 1);
    assert!(arena.fighters[0].tempo.in_combat());
    veil(&mut arena);
    assert!(arena.fighters[0].cooldowns[spell("draw_the_veil").index()] + 1 >= cooldown);
    // Damage taken within the grace leaves it, after it breaks it.
    let mut arena = duel(1);
    veil(&mut arena);
    cast(&mut arena, 1, "test_kick", 0);
    assert!(stealthed(&arena), "within the grace");
    idle(&mut arena, rules.grace_ticks);
    cast(&mut arena, 1, "test_kick", 0);
    assert!(!stealthed(&arena), "after the grace");
}

/// Moonrun, off the GCD: roots and slows off, immune to new ones for a
/// while, faster, and the Veil kept.
#[test]
fn moonrun_breaks_roots_and_slows_ignores_new_ones_and_keeps_the_veil() {
    let faster = percent_of("moonrun", movement);
    let mut arena = duel(1);
    veil(&mut arena);
    // The enemy within the detection radius sees it and pins it (no
    // damage: the Veil holds).
    cast(&mut arena, 1, "test_pin", 0);
    assert!(holds(&arena, 0, "test_pin"));
    cast(&mut arena, 0, "moonrun", 0);
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "off the GCD");
    assert!(stealthed(&arena), "it keeps the Veil");
    assert!(!holds(&arena, 0, "test_pin"), "root and slow gone");
    let (rules, ..) = veil_rules();
    assert_eq!(
        arena.fighters[0].speed_percent(),
        100 + faster + i32::from(rules.speed_percent)
    );
    cast(&mut arena, 1, "test_pin", 0);
    assert!(!holds(&arena, 0, "test_pin"), "immune to new ones");
}

// ---- Buffs, Debuffs & Team Utility ----------------------------------------------

/// The healing `unit` receives from its own Mend.
fn mend(arena: &mut Arena, unit: usize) -> u32 {
    arena.fighters[unit].health = 10_000;
    let mut events = cast(arena, unit, "mend", unit);
    events.extend(idle(arena, spell("mend").spell().cast_ticks + 1));
    events
        .iter()
        .find_map(|event| match *event {
            ArenaEvent::Healed { target, amount, .. } if target == unit => Some(amount),
            _ => None,
        })
        .unwrap()
}

/// Gloomscar: the healing its target receives lowered.
#[test]
fn gloomscar_lowers_the_healing_its_target_receives() {
    let lowered = percent_of("gloomscar", |effect| match effect {
        SpellEffect::HealingTaken { percentage, .. } => Some(*percentage),
        _ => None,
    });
    let mut arena = duel(1);
    let full = mend(&mut arena, 1);
    cast(&mut arena, 0, "gloomscar", 1);
    assert_eq!(mend(&mut arena, 1), scaled(full, lowered));
}

/// Shade Pact: part of each blow on the ally moves to the Nightblade; while
/// it lasts, one Shadeslip to that ally is free of Shadeslip's cooldown:
/// it neither waits for nor starts it.
#[test]
fn shade_pact_takes_part_of_the_allys_damage_and_frees_one_shadeslip() {
    let share = effects("shade_pact")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Link { rules, .. } => rules.redirect.map(|r| u32::from(r.percent)),
            _ => None,
        })
        .expect("Shade Pact moves damage");
    let pulse = SpellId::attack().spell().damage();
    let mut arena = duel(2);
    // The ally within Pulse's range of the enemy.
    arena.fighters[2].position = near(3_000, 0);
    cast(&mut arena, 0, "shade_pact", 2);
    let events = cast(&mut arena, 1, "pulse", 2);
    let moved = pulse * share / 100;
    assert_eq!(dealt(&events, 1, 0), [moved]);
    assert_eq!(dealt(&events, 1, 2), [pulse - moved]);
    // Shadeslip spent on the enemy; one slip to the bound ally is free.
    cast(&mut arena, 0, "shadeslip", 1);
    assert!(arena.fighters[0].cooldowns[spell("shadeslip").index()] > 0);
    let slip = |arena: &mut Arena, target: usize| {
        arena.step(&[ArenaCommand::Cast {
            actor: 0,
            spell: spell("shadeslip"),
            target: Some(target),
        }])
    };
    assert_eq!(rejected(&slip(&mut arena, 2)), None, "free once");
    assert_eq!(rejected(&slip(&mut arena, 2)), Some(Rejection::Cooldown));
}

/// The free Shadeslip is one for the whole pact (ADR 0114): on the tick the
/// pact reads no time left and its mark in the ledger is already gone, a
/// Shadeslip to the ally waits for its cooldown like any other, as it does
/// once the pact is off.
#[test]
fn shade_pacts_last_tick_frees_no_second_shadeslip() {
    let mut arena = duel(2);
    let (pact, slip) = (spell("shade_pact"), spell("shadeslip"));
    cast(&mut arena, 0, "shadeslip", 1);
    cast(&mut arena, 0, "shade_pact", 2);
    let press = |arena: &mut Arena| {
        arena.fighters[0].gcd_remaining = 0;
        arena.step(&[ArenaCommand::Cast {
            actor: 0,
            spell: slip,
            target: Some(2),
        }])
    };
    assert!(arena.is_free_cast(0, slip, Some(2)));
    assert_eq!(rejected(&press(&mut arena)), None, "free once");
    let left = |arena: &Arena| {
        arena.fighters[2]
            .auras
            .iter()
            .filter(|aura| aura.spell == pact && aura.caster == 0)
            .map(|aura| aura.remaining_ticks)
            .max()
    };
    let mut lasts = Vec::new();
    while let Some(remaining) = left(&arena) {
        lasts.push(remaining);
        assert!(!arena.is_free_cast(0, slip, Some(2)), "{remaining} left");
        let events = press(&mut arena);
        assert_eq!(
            rejected(&events),
            Some(Rejection::Cooldown),
            "{remaining} ticks of the pact left"
        );
    }
    assert_eq!(lasts.last(), Some(&0), "the pact's last tick was tried");
    assert_eq!(rejected(&press(&mut arena)), Some(Rejection::Cooldown));
}

/// Pall of Night: a zone at a point whose allies inside, up to its cap and
/// the Nightblade included, take less damage; enemies inside nothing.
#[test]
fn pall_of_night_lowers_the_damage_allies_inside_take() {
    let zone = spell("pall_of_night").spell().area.clone().unwrap();
    let cap = zone.max_targets as usize;
    let lowered = zone
        .zone
        .as_ref()
        .unwrap()
        .rules
        .iter()
        .flat_map(|rule| &rule.effects)
        .find_map(damage_taken)
        .map(i32::from)
        .expect("allies inside take less damage");
    let mut arena = duel(3);
    // Three allies and a fourth, farther from the centre (2's ghoul).
    let ghoul = summoned(&cast(&mut arena, 2, "test_raise", 2))[0];
    arena.fighters[2].position = near(1_500, 1_000);
    arena.fighters[4].position = near(-1_500, 1_000);
    arena.fighters[ghoul].position = near(0, 4_000);
    cast_at(&mut arena, 0, "pall_of_night", AT);
    idle(&mut arena, 2);
    let inside: Vec<usize> = (0..arena.fighters.len())
        .filter(|&unit| holds(&arena, unit, "pall_of_night"))
        .collect();
    assert_eq!(inside, [0, 2, 4]);
    assert_eq!(inside.len(), cap);
    let events = cast(&mut arena, 1, "test_cleave", 0);
    assert_eq!(
        dealt(&events, 1, 0),
        [scaled(damage("test_cleave"), lowered)]
    );
}

// ---- Signature interactions ---------------------------------------------------

/// From the Dark's signature (the user's decision 1): whatever breaks the
/// Veil is the ambush and deals the ambush percent more, a finisher and an
/// area hit too, Hollow Rend's wound in each pulse; its Dread goes only to
/// the abilities its rule names (the builders and Dusk Verdict), never a
/// finisher; once, so the next blow is plain.
#[test]
fn every_veil_breaker_is_an_ambush_and_only_builders_and_dusk_verdict_gain_its_dread() {
    let ambush = class_kit(NIGHTBLADE).ambush_percent as i32;
    assert!(ambush > 0);
    let bonus = rule(GainTrigger::OnAmbush);
    let mut named = bonus.abilities.clone();
    named.sort();
    let mut expected = vec![
        spell("twinfang_cut"),
        spell("crescent_toss"),
        spell("dusk_verdict"),
    ];
    expected.sort();
    assert_eq!(named, expected);
    let veiled = |team_size: usize| {
        let mut arena = duel(team_size);
        veil(&mut arena);
        arena
    };
    // The builders.
    for key in ["twinfang_cut", "crescent_toss"] {
        let mut arena = veiled(1);
        let events = cast(&mut arena, 0, key, 1);
        assert!(!stealthed(&arena), "{key} breaks it");
        assert_eq!(
            hits(&events, key),
            [(0, 1, scaled(damage(key), ambush))],
            "{key}"
        );
        assert_eq!(dread(&arena), builder_dread(key).1 + bonus.amount, "{key}");
        // Once: the next is plain.
        set_dread(&mut arena, 0);
        let events = cast(&mut arena, 0, key, 1);
        assert_eq!(hits(&events, key), [(0, 1, damage(key))]);
        assert_eq!(dread(&arena), builder_dread(key).1);
    }
    // Dusk Verdict: its Veil blow, raised, and the ambush's Dread.
    let mut arena = veiled(1);
    arena.fighters[1].health = at_percent(&arena, 1, verdict_below()) - 1;
    let events = cast(&mut arena, 0, "dusk_verdict", 1);
    let (strong, _) = branches("dusk_verdict");
    assert_eq!(
        hits(&events, "dusk_verdict"),
        [(0, 1, scaled(strong, ambush))]
    );
    assert_eq!(dread(&arena), bonus.amount);
    // Quiet Severance: raised, no Dread.
    let mut arena = veiled(1);
    set_dread(&mut arena, most_dread());
    let events = cast(&mut arena, 0, "quiet_severance", 1);
    assert_eq!(
        hits(&events, "quiet_severance"),
        [(
            0,
            1,
            scaled(per_spent("quiet_severance") * most_dread(), ambush)
        )]
    );
    assert_eq!(dread(&arena), 0, "a finisher gains no ambush Dread");
    // Hollow Rend: every pulse raised, no Dread.
    let mut arena = veiled(1);
    set_dread(&mut arena, most_dread());
    let mut events = cast(&mut arena, 0, "hollow_rend", 1);
    assert!(!stealthed(&arena));
    assert_eq!(dread(&arena), 0);
    let (duration, interval) = wound_timing();
    events.extend(idle(&mut arena, duration + 2));
    let raised = scaled(per_spent("hollow_rend") * most_dread(), ambush);
    assert_eq!(
        pulses(&events, "hollow_rend"),
        vec![(0, 1, raised); (duration / interval) as usize]
    );
    // Twilight Reel: raised, only its per-enemy Dread.
    let mut arena = veiled(1);
    let events = cast(&mut arena, 0, "twilight_reel", 1);
    let (main, _) = branches("twilight_reel");
    assert_eq!(
        hits(&events, "twilight_reel"),
        [(0, 1, scaled(main, ambush))]
    );
    assert_eq!(dread(&arena), plain_dread("twilight_reel"));
    // Hiltfall: a finisher, no Dread.
    let mut arena = veiled(1);
    set_dread(&mut arena, most_dread());
    cast(&mut arena, 0, "hiltfall", 1);
    assert!(!stealthed(&arena));
    assert_eq!(dread(&arena), 0);
}

/// The abilities that keep the Veil (Shroud the Eyes, instant from it;
/// Shadeslip; Moonrun) are no ambush: the Veil stays and the ambush waits
/// for the next ability.
#[test]
fn abilities_that_keep_the_veil_leave_the_ambush_to_the_next() {
    let ambush = class_kit(NIGHTBLADE).ambush_percent as i32;
    let bonus = rule(GainTrigger::OnAmbush).amount;
    let mut arena = duel(2);
    veil(&mut arena);
    let events = cast(&mut arena, 0, "shroud_the_eyes", 3);
    assert!(arena.fighters[0].active_cast.is_none(), "instant from it");
    assert_eq!(
        controls(&events, "shroud_the_eyes")
            .iter()
            .map(|&(target, ..)| target)
            .collect::<Vec<_>>(),
        [3]
    );
    cast(&mut arena, 0, "shadeslip", 1);
    cast(&mut arena, 0, "moonrun", 0);
    assert!(stealthed(&arena));
    assert_eq!(dread(&arena), 0);
    // The Nightblade now stands behind 1: the ambush, and the rear's Dread.
    let rear = rule(GainTrigger::OnSpellFromBehind).amount;
    let events = cast(&mut arena, 0, "twinfang_cut", 1);
    assert_eq!(
        hits(&events, "twinfang_cut"),
        [(0, 1, scaled(damage("twinfang_cut"), ambush))]
    );
    assert_eq!(
        dread(&arena),
        builder_dread("twinfang_cut").1 + bonus + rear
    );
}

/// An ambush during Moonless Hour (the user's decision 2): the builder's
/// own Dread doubled, the ambush's plain; its blow raised by both.
#[test]
fn an_ambush_in_moonless_hour_doubles_only_the_builders_own_dread() {
    let ambush = class_kit(NIGHTBLADE).ambush_percent as i32;
    let raise = percent_of("moonless_hour", damage_done);
    let bonus = rule(GainTrigger::OnAmbush).amount;
    for key in ["twinfang_cut", "crescent_toss"] {
        let mut arena = duel(1);
        veil(&mut arena);
        cast(&mut arena, 0, "moonless_hour", 0);
        assert!(stealthed(&arena), "Moonless Hour keeps it");
        let events = cast(&mut arena, 0, key, 1);
        assert!(!stealthed(&arena));
        // Additive with the other damage-done modifiers (ADR 0112).
        assert_eq!(
            hits(&events, key),
            [(0, 1, scaled(damage(key), ambush + raise))],
            "{key}"
        );
        let (doubled, plain) = builder_dread(key);
        assert!(doubled > plain);
        assert_eq!(dread(&arena), doubled + bonus, "{key}");
    }
}

/// The kit's opener (Gameplay loop): Veil, Shadeslip behind the target,
/// Twinfang Cut's ambush from behind fills Dread with the builder's, the
/// ambush's and the rear's gains, and Hiltfall spends it on the stun its
/// step gives.
#[test]
fn the_opener_ambush_from_behind_sets_up_hiltfall() {
    let opened = builder_dread("twinfang_cut").1
        + rule(GainTrigger::OnAmbush).amount
        + rule(GainTrigger::OnSpellFromBehind).amount;
    let (_, base) = control_of("hiltfall");
    let leaf = spell("hiltfall").spell().leaf(0);
    assert!(leaf.step_ticks(opened) > 0, "the opener reaches a step");
    let mut arena = duel(1);
    arena.fighters[1].position = near(0, -10_000);
    veil(&mut arena);
    cast(&mut arena, 0, "shadeslip", 1);
    cast(&mut arena, 0, "twinfang_cut", 1);
    assert_eq!(dread(&arena), opened);
    let events = cast(&mut arena, 0, "hiltfall", 1);
    assert_eq!(
        controls(&events, "hiltfall"),
        [(1, Control::Stun, base + leaf.step_ticks(opened))]
    );
    assert_eq!(dread(&arena), rule(GainTrigger::OnSpellFromBehind).amount);
}

/// Dread from behind (From the Dark): the abilities its rule names gain its
/// amount from the target's rear, a finisher after its spend (a refund);
/// from the front nothing; an area hit never; and Moonless Hour doubles
/// the builder's own gain, not the rear's (the user's decision 2).
#[test]
fn strikes_from_behind_build_dread_and_finishers_refund_it() {
    let rear = rule(GainTrigger::OnSpellFromBehind);
    for key in [
        "twinfang_cut",
        "crescent_toss",
        "quiet_severance",
        "hollow_rend",
        "hiltfall",
        "dusk_verdict",
    ] {
        assert!(rear.abilities.contains(&spell(key)), "{key}");
        let own = match key {
            "twinfang_cut" | "crescent_toss" => builder_dread(key).1,
            _ => 0,
        };
        for from_behind in [true, false] {
            let mut arena = duel(1);
            if from_behind {
                turn_away(&mut arena, 1);
            }
            if spell(key).spell().spend_all.is_some() {
                set_dread(&mut arena, most_dread());
            }
            if key == "dusk_verdict" {
                arena.fighters[1].health = at_percent(&arena, 1, verdict_below()) - 1;
            }
            cast(&mut arena, 0, key, 1);
            let expected = own + if from_behind { rear.amount } else { 0 };
            assert_eq!(dread(&arena), expected, "{key} from behind {from_behind}");
        }
    }
    // An area hit: none.
    assert!(!rear.abilities.contains(&spell("twilight_reel")));
    let mut arena = duel(1);
    turn_away(&mut arena, 1);
    cast(&mut arena, 0, "twilight_reel", 1);
    assert_eq!(dread(&arena), plain_dread("twilight_reel"));
    // Under Moonless Hour: the builder's own doubled, the rear's not.
    let mut arena = duel(1);
    turn_away(&mut arena, 1);
    cast(&mut arena, 0, "moonless_hour", 0);
    cast(&mut arena, 0, "twinfang_cut", 1);
    assert_eq!(dread(&arena), builder_dread("twinfang_cut").0 + rear.amount);
}

/// Hollow Rend's signature (the user's decision 3): it puts on the very
/// Gloomscar, so with Gloomscar already there it starts that one over and
/// never adds a second; the healing reduction stays Gloomscar's.
#[test]
fn hollow_rend_puts_on_the_one_gloomscar_never_a_second() {
    let lowered = percent_of("gloomscar", |effect| match effect {
        SpellEffect::HealingTaken { percentage, .. } => Some(*percentage),
        _ => None,
    });
    let mut arena = duel(1);
    cast(&mut arena, 0, "gloomscar", 1);
    let full = remaining(&arena, 1, "gloomscar");
    idle(&mut arena, 60);
    set_dread(&mut arena, most_dread());
    cast(&mut arena, 0, "hollow_rend", 1);
    let scars: Vec<_> = arena.fighters[1]
        .auras
        .iter()
        .filter(|aura| aura.spell == spell("gloomscar"))
        .collect();
    assert_eq!(scars.len(), 1, "one Gloomscar");
    assert!(scars[0].remaining_ticks + 1 >= full, "started over");
    assert_eq!(arena.fighters[1].auras.healing_taken_percent(), lowered);
    // The wound is Magic and an ally of the target cleanses it; the
    // Gloomscar, a healing reduction, stays (TEMPLATE.md "Dispels").
    let mut arena = duel(2);
    set_dread(&mut arena, most_dread());
    cast(&mut arena, 0, "hollow_rend", 1);
    arena.fighters[3].position = near(1_200, -1_500);
    cast(&mut arena, 3, "test_rinse", 1);
    assert!(!holds(&arena, 1, "hollow_rend"), "the wound is cleansed");
    assert!(holds(&arena, 1, "gloomscar"), "the scar stays");
}

/// Every ability whose use the kit names. `(key, target)` for each, for a
/// duel of two: enemies 1 and 3, ally 2.
fn every_ability() -> Vec<(SpellId, Option<usize>)> {
    // Its own abilities: the shared Break Free (playable since step c) is
    // neither Blade nor Umbral.
    let shared: Vec<SpellId> = crate::data::CombatData::embedded().shared().collect();
    class_kit(NIGHTBLADE)
        .spells
        .iter()
        .filter(|id| !shared.contains(id))
        .map(|&id| {
            let target = match id.spell().target {
                SpellTarget::SelfTarget => Some(0),
                SpellTarget::FriendlyNotSelf => Some(2),
                SpellTarget::Ground => None,
                _ => Some(1),
            };
            (id, target)
        })
        .collect()
}

/// Whether `actor` may cast `id` at `target` (a ground ability at the
/// Nightblade's feet).
fn may_cast(arena: &Arena, id: SpellId, target: Option<usize>) -> Result<(), Rejection> {
    match target {
        Some(target) => arena.can_cast(0, id, Some(target)),
        None => arena.can_cast_at(0, id, AT),
    }
}

/// The user's decision 7: every Blade ability is a weapon blow, so a
/// disarm stops each of them and no Umbral one, and a silence stops every
/// Umbral ability and no Blade one.
#[test]
fn disarm_stops_every_blade_ability_and_silence_none() {
    let ready = |hindrance: &str| {
        let mut arena = duel(2);
        // A caster opponent with the hindrances, within their range.
        arena.fighters[1] = Combatant::of_class(Class::Test, near(0, -1_500), HALF_TURN);
        cast(&mut arena, 1, hindrance, 0);
        set_dread(&mut arena, most_dread());
        arena.fighters[1].health = at_percent(&arena, 1, verdict_below()) - 1;
        arena.fighters[0].gcd_remaining = 0;
        arena
    };
    let mut blades = 0;
    let mut umbral = 0;
    for (hindrance, stops) in [
        ("wrench", Rejection::Disarmed),
        ("hush", Rejection::Silenced),
    ] {
        let arena = ready(hindrance);
        for (id, target) in every_ability() {
            let def = id.spell();
            let blade = def.school == Some(crate::schools::School::named("Blade"));
            assert_eq!(blade, def.weapon, "{}", def.name);
            let refused = may_cast(&arena, id, target);
            let stopped = match stops {
                Rejection::Disarmed => blade,
                _ => !blade,
            };
            if stopped {
                assert_eq!(refused, Err(stops), "{hindrance}: {}", def.name);
            } else {
                assert_eq!(refused, Ok(()), "{hindrance}: {}", def.name);
            }
            if stops == Rejection::Disarmed {
                if blade {
                    blades += 1;
                } else {
                    umbral += 1;
                }
            }
        }
    }
    assert!(blades > 0 && umbral > 0);
}

/// The auras `key` leaves, by its lasting leaves (zone rules included).
fn lasting(key: &str) -> Vec<(u8, crate::auras::AuraSpec)> {
    (0..spell(key).spell().leaves().len() as u8)
        .filter_map(|leaf| crate::auras::aura_spec(spell(key), leaf).map(|spec| (leaf, spec)))
        .collect()
}

/// The user's decision 6: no Nightblade buff can be purged. In data,
/// every buff any of its abilities leaves is undispellable, as is
/// Gloomscar (a healing reduction). With every buff it puts on itself and
/// its ally standing, an enemy's purges take nothing.
#[test]
fn no_nightblade_buff_can_be_purged() {
    use crate::dispel::DispelType;
    let mut buffs = 0;
    for &id in &class_kit(NIGHTBLADE).spells {
        let key = id.spell().name;
        for leaf in 0..id.spell().leaves().len() as u8 {
            let Some(spec) = crate::auras::aura_spec(id, leaf) else {
                continue;
            };
            if spec.polarity == crate::spells::Polarity::Buff {
                buffs += 1;
                assert_eq!(
                    id.spell().dispel_of(leaf),
                    Some(DispelType::Undispellable),
                    "{key} leaf {leaf}"
                );
            }
        }
    }
    assert!(buffs > 0);
    assert_eq!(
        spell("gloomscar").spell().dispel_of(0),
        Some(DispelType::Undispellable)
    );
    let mut arena = duel(2);
    arena.fighters[2].position = near(3_000, 1_000);
    for key in ["moonless_hour", "crossed_blades", "moonrun"] {
        cast(&mut arena, 0, key, 0);
    }
    cast(&mut arena, 0, "shade_pact", 2);
    cast_at(&mut arena, 0, "pall_of_night", AT);
    idle(&mut arena, 2);
    let held = |arena: &Arena, unit: usize| {
        arena.fighters[unit]
            .auras
            .iter()
            .filter(|aura| aura.caster == 0)
            .count()
    };
    let before = (held(&arena, 0), held(&arena, 2));
    // Itself: each lasting leaf of its self buffs and the zone's; the ally:
    // the pact and the zone's.
    let pall = lasting("pall_of_night").len();
    let own: usize = ["moonless_hour", "crossed_blades", "moonrun"]
        .iter()
        .map(|key| lasting(key).len())
        .sum();
    assert_eq!(before, (own + pall, lasting("shade_pact").len() + pall));
    for _ in 0..3 {
        for (purge, target) in [("test_lye", 0), ("test_pare", 0), ("test_lye", 2)] {
            let events = cast(&mut arena, 1, purge, target);
            assert!(
                !events
                    .iter()
                    .any(|event| matches!(event, ArenaEvent::Dispelled { .. })),
                "{purge}: {events:?}"
            );
        }
    }
    assert_eq!((held(&arena, 0), held(&arena, 2)), before);
}

/// Until it is playable (step c) a match refuses the Nightblade; a kit
/// trial (the headless scenario's seating) takes it.
#[test]
fn a_kit_trial_seats_the_nightblade_before_a_match_may() {
    let classes = [NIGHTBLADE, Class::Test];
    assert_eq!(
        Arena::seated(fixture(), &classes).is_some(),
        class_kit(NIGHTBLADE).playable
    );
    let arena = Arena::trial(fixture(), &classes).expect("a trial seats any kit");
    assert_eq!(arena.fighters[0].class, NIGHTBLADE);
    assert_eq!(
        arena.fighters[0].max_health(),
        class_kit(NIGHTBLADE).max_health
    );
}

/// From the Dark (`AmbushUnparried`, the user's decision 2026-12-14): no
/// parry takes an ambush, though the same blow out of the Veil is
/// parried.
#[test]
fn a_parry_never_takes_an_ambush() {
    let parried = |events: &[ArenaEvent]| {
        events.iter().any(|event| {
            matches!(
                event,
                ArenaEvent::Parried {
                    actor: 0,
                    target: 1,
                    ..
                }
            )
        })
    };
    // The enemy faces the Nightblade, parrying from the front.
    let mut arena = duel(1);
    assert!(arena.fighters[0].class_kit().ambush_unparried);
    cast(&mut arena, 1, "test_guard", 1);
    veil(&mut arena);
    let events = cast(&mut arena, 0, "twinfang_cut", 1);
    assert!(!stealthed(&arena));
    assert!(!parried(&events));
    assert!(!hits(&events, "twinfang_cut").is_empty());
    // Out of the Veil the parry takes it.
    let events = cast(&mut arena, 0, "twinfang_cut", 1);
    assert!(parried(&events));
    assert!(hits(&events, "twinfang_cut").is_empty());
}

/// Every finisher gives back 1 Energy per 4 Dread it spends, rounded down
/// (the user's decision 2026-12-14: 40 → 10, 100 → 25), as it pays its
/// costs; never above full; nothing when it is refused; Moonless Hour and
/// an ambush leave the refund as the Dread spent makes it. Each cast is
/// measured against the same setup stepping without it, so regeneration
/// cancels out.
#[test]
fn finishers_give_back_energy_by_the_dread_they_spend() {
    let refund = spell("quiet_severance")
        .spell()
        .spend_refund
        .expect("finishers refund");
    assert_eq!(refund.resource, Resource::Energy);
    assert_eq!((refund.of(40), refund.of(43), refund.of(100)), (10, 10, 25));
    let full = crate::spells::max_resource(NIGHTBLADE, Resource::Energy);
    let cost = |key: &str| -> u32 {
        spell(key)
            .spell()
            .resource_costs
            .iter()
            .map(|cost| cost.amount)
            .sum()
    };
    // (rejection, Energy) one step after setting `start` Energy and `dread`,
    // casting `key` (at the enemy, or itself for a heal) or not, after
    // `setup` (Moonless Hour or the Veil) if any.
    let after = |key: Option<&str>, dread: u32, start: u32, setup: Option<&str>| {
        let mut arena = duel(1);
        match setup {
            Some("draw_the_veil") => veil(&mut arena),
            Some(other) => {
                cast(&mut arena, 0, other, 0);
            }
            None => {}
        }
        arena.fighters[0].gcd_remaining = 0;
        set_dread(&mut arena, dread);
        arena.fighters[0].set_resource(Resource::Energy, start);
        let commands: Vec<ArenaCommand> = key
            .map(|key| ArenaCommand::Cast {
                actor: 0,
                spell: spell(key),
                target: Some(if key == "feast_of_fear" { 0 } else { 1 }),
            })
            .into_iter()
            .collect();
        let events = arena.step(&commands);
        (rejected(&events), energy(&arena))
    };
    for key in [
        "quiet_severance",
        "hollow_rend",
        "hiltfall",
        "feast_of_fear",
    ] {
        for dread in [40, 100] {
            let (refused, now) = after(Some(key), dread, 50, None);
            let (_, base) = after(None, dread, 50, None);
            assert_eq!(refused, None, "{key}");
            assert_eq!(now, base - cost(key) + refund.of(dread), "{key} at {dread}");
        }
        // Below the minimum it is refused: no cost, no refund.
        let (refused, now) = after(Some(key), 39, 50, None);
        assert!(refused.is_some(), "{key}");
        assert_eq!(now, after(None, 39, 50, None).1, "{key}");
    }
    // Never above full: Feast of Fear costs no Energy.
    assert_eq!(cost("feast_of_fear"), 0);
    assert_eq!(after(Some("feast_of_fear"), 100, full, None).1, full);
    // Moonless Hour and an ambush from the Veil change nothing.
    for setup in ["moonless_hour", "draw_the_veil"] {
        let (refused, now) = after(Some("quiet_severance"), 100, 50, Some(setup));
        let (_, base) = after(None, 100, 50, Some(setup));
        assert_eq!(refused, None, "{setup}");
        assert_eq!(
            now,
            base - cost("quiet_severance") + refund.of(100),
            "{setup}"
        );
    }
}

/// Draw the Veil pressed in its own Veil (ADR 0146): refused as not ready
/// before the toggle's wait, then it leaves the Veil the way a cancel does
/// and waits the toggle's cooldown, in place of its combat cooldown; after
/// that it draws the Veil again.
#[test]
fn pressed_again_the_veil_is_left_after_its_wait_and_waits_its_toggle_cooldown() {
    let veil_spell = spell("draw_the_veil");
    let toggle = veil_spell.spell().toggle.expect("the Veil toggles");
    let combat_cooldown = veil_spell.spell().combat_cooldown_ticks.unwrap();
    assert!(toggle.cooldown_ticks < combat_cooldown);
    let press = |arena: &mut Arena| {
        arena.step(&[ArenaCommand::Cast {
            actor: 0,
            spell: veil_spell,
            target: Some(0),
        }])
    };
    let age = |arena: &Arena| own_stealth_age(&arena.fighters[0], 0, veil_spell).unwrap();
    // Struck a moment ago: in combat, so the Veil costs its combat cooldown.
    let mut arena = duel(1);
    cast(&mut arena, 1, "test_cleave", 0);
    assert!(arena.fighters[0].tempo.in_combat());
    veil(&mut arena);
    assert!(arena.fighters[0].cooldowns[veil_spell.index()] + 1 >= combat_cooldown);
    assert!(arena.fighters[0].toggles_off(0, veil_spell));
    // Half the wait: refused as not ready, still veiled.
    let wait = toggle.after_ticks / 2 - age(&arena);
    idle(&mut arena, wait);
    assert!(age(&arena) < toggle.after_ticks);
    assert_eq!(
        arena.can_cast(0, veil_spell, Some(0)),
        Err(Rejection::Cooldown)
    );
    assert_eq!(rejected(&press(&mut arena)), Some(Rejection::Cooldown));
    assert!(stealthed(&arena));
    // The whole wait: the press leaves the Veil, as a cancel.
    let wait = toggle.after_ticks - age(&arena);
    idle(&mut arena, wait);
    assert_eq!(age(&arena), toggle.after_ticks);
    assert_eq!(arena.can_cast(0, veil_spell, Some(0)), Ok(()));
    let events = press(&mut arena);
    assert_eq!(rejected(&events), None, "{events:?}");
    assert!(!stealthed(&arena));
    assert!(events.iter().any(|event| matches!(
        *event,
        ArenaEvent::AuraRemoved {
            target: 0,
            spell: s,
            reason: AuraRemoval::Cancelled,
            ..
        } if s == veil_spell
    )));
    // Its toggle cooldown, not the combat cooldown.
    let left = arena.fighters[0].cooldowns[veil_spell.index()];
    assert!(left <= toggle.cooldown_ticks && left + 1 >= toggle.cooldown_ticks);
    assert_eq!(rejected(&press(&mut arena)), Some(Rejection::Cooldown));
    // Once it has waited, it draws the Veil again.
    let wait = arena.fighters[0].cooldowns[veil_spell.index()];
    idle(&mut arena, wait);
    arena.fighters[0].gcd_remaining = 0;
    assert_eq!(rejected(&press(&mut arena)), None);
    assert!(stealthed(&arena));
}

/// However else the Veil ends (ADR 0146 amended, the user's word of
/// 2026-12-21): broken by a blow, cancelled with a right-click or run out
/// in combat, the Veil then waits its toggle cooldown, never its combat
/// cooldown.
#[test]
fn a_veil_ended_any_other_way_waits_its_toggle_cooldown() {
    let veil_spell = spell("draw_the_veil");
    let toggle = veil_spell.spell().toggle.expect("the Veil toggles");
    let (rules, combat_ticks, _) = veil_rules();
    let combat_cooldown = veil_spell.spell().combat_cooldown_ticks.unwrap();
    assert!(toggle.cooldown_ticks < combat_cooldown);
    let waits_toggle = |arena: &Arena| {
        let left = arena.fighters[0].cooldowns[veil_spell.index()];
        assert!(
            left <= toggle.cooldown_ticks && left + 1 >= toggle.cooldown_ticks,
            "{left}"
        );
    };
    let in_combat_veil = || {
        let mut arena = duel(1);
        cast(&mut arena, 1, "test_cleave", 0);
        veil(&mut arena);
        assert!(arena.fighters[0].cooldowns[veil_spell.index()] + 1 >= combat_cooldown);
        arena
    };
    // Broken by a blow once its grace is over.
    let mut arena = in_combat_veil();
    idle(&mut arena, rules.grace_ticks + 1);
    cast(&mut arena, 1, "test_kick", 0);
    assert!(!stealthed(&arena), "the blow broke it");
    waits_toggle(&arena);
    // Cancelled with a right-click.
    let mut arena = in_combat_veil();
    let mut slots = vec![ActorInput::default(); arena.fighters.len()];
    slots[0].cancel_aura = Some(veil_spell);
    arena.advance(&slots);
    assert!(!stealthed(&arena), "cancelled");
    waits_toggle(&arena);
    // Run out in combat.
    let mut arena = in_combat_veil();
    let mut ticks = 0;
    while stealthed(&arena) {
        assert!(ticks <= combat_ticks + 1, "it runs out");
        idle(&mut arena, 1);
        ticks += 1;
    }
    waits_toggle(&arena);
    // Out of combat too, where it has no cooldown of its own.
    let mut arena = duel(1);
    veil(&mut arena);
    let mut slots = vec![ActorInput::default(); arena.fighters.len()];
    slots[0].cancel_aura = Some(veil_spell);
    arena.advance(&slots);
    assert!(!stealthed(&arena));
    waits_toggle(&arena);
}
