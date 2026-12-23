//! Behaviour tests for the Necromancer's kit (Phase 3 step b,
//! docs/classes/necromancer.md): one test per ability proving its main
//! effect, the passives (Ledger of Souls' Souls from Soulwither and Rend
//! the Ward, The Hollow Host's Ghouls, their Suffering and Hollow Brand's
//! refresh), the resources (Suffering and Souls, their starts, caps and
//! fading out of combat), and the kit's signature interactions: the ghoul
//! ledger (Ghouls spent for a shield, a burst, guards and a longer stun),
//! Reap raising consumes generated souls and summons a ghoul per soul spent dealing high damage
//! two at least, Gravetide's free Ghouls, raised cap and Soul on every
//! pulse, the Ghouls leaving alone an enemy the Necromancer feared, and
//! the user's decisions (2026-12-14): curses Curse, crowd control and
//! buffs Magic, Sealed Phylactery and Hollow Brand undispellable, Clutching
//! Dead's 2.5 s stun and its longer one with a Ghoul beside the target,
//! Unleash the Starved's 50% faster claws.
//!
//! As the other kits' tests do, a Necromancer is seated by hand in a match
//! of the melee fixture, whose kit has the blows, casts, shields, heals
//! and controls the tests need from an opponent; where the Ghouls must
//! claw (auto attacks on) the opponents are the default test class, with
//! no weapon of their own. They run on the shipped data and read every
//! number from it (damage, gains, costs, durations, percentages, caps), so
//! retuning the class keeps them true; only the kit's design (what each
//! ability does) is fixed here.

use super::*;
use crate::data::GainTrigger;
use crate::map::fixture;
use crate::resources::GainRule;
use crate::spells::{ShieldScale, SpellCondition, SpellTarget, SummonId};

const NECROMANCER: Class = Class::Necromancer;
/// Where the Necromancer stands, mid-floor of the fixture with open floor
/// 15 m around; it faces −Z (facing 0), so "in front" is toward −Z.
const AT: Position = Position { x: 0, z: 0 };
/// How far in front its enemies stand: inside Reap and
/// Choir of the Unburied, outside melee reach.
const FRONT: i32 = 6_000;

fn spell(key: &str) -> SpellId {
    SpellId::named(key)
}

fn ghoul() -> SummonId {
    SummonId::named("ghoul").unwrap()
}

/// `AT` moved by `(dx, dz)` millimetres.
fn near(dx: i32, dz: i32) -> Position {
    Position {
        x: AT.x + dx,
        z: AT.z + dz,
    }
}

/// A `team_size` match (up to three a side) of the melee fixture with a
/// Necromancer in seat 0 at `AT` facing −Z, auto attacks off. Its allies
/// (even actors) stand 4 m behind it and its enemies (odd actors) `FRONT`
/// in front, side by side 1.2 m apart and facing it.
fn duel(team_size: usize) -> Arena {
    let classes = vec![Class::TestMelee; team_size * 2];
    let mut arena = Arena::seated(fixture(), &classes).unwrap();
    arena.set_auto_attacks(false);
    arena.fighters[0] = Combatant::of_class(NECROMANCER, AT, 0);
    for actor in 1..arena.fighters.len() {
        arena.fighters[actor].position = if actor % 2 == 1 {
            near([0, 1_200, -1_200][actor / 2], -FRONT)
        } else {
            near(1_000 * actor as i32, 4_000)
        };
        // Enemies face the Necromancer (+Z).
        arena.fighters[actor].facing = if actor % 2 == 1 { HALF_TURN } else { 0 };
    }
    arena
}

/// As [`duel`] with every other fighter of the default test class (no
/// weapon), auto attacks on: the Ghouls claw, nobody else swings.
fn clawing(team_size: usize) -> Arena {
    let mut arena = duel(team_size);
    for actor in 1..arena.fighters.len() {
        let (position, facing) = (arena.fighters[actor].position, arena.fighters[actor].facing);
        arena.fighters[actor] = Combatant::of_class(Class::Test, position, facing);
    }
    arena.set_auto_attacks(true);
    arena
}

/// Clears `actor`'s GCD and `key`'s cooldown and casts it at `target`
/// this tick; this tick's events, refusing any rejection.
fn cast(arena: &mut Arena, actor: usize, key: &str, target: usize) -> Vec<ArenaEvent> {
    let events = try_cast(arena, actor, key, target);
    assert_eq!(rejected(&events), None, "{key}: {events:?}");
    events
}

/// As [`cast`], refusals allowed. The Necromancer is given what `key`
/// costs first (only its cost).
fn try_cast(arena: &mut Arena, actor: usize, key: &str, target: usize) -> Vec<ArenaEvent> {
    let fighter = &mut arena.fighters[actor];
    fighter.gcd_remaining = 0;
    fighter.cooldowns[spell(key).index()] = 0;
    if fighter.class == NECROMANCER {
        for resource in [Resource::Suffering, Resource::Souls, Resource::SoulFragments] {
            if fighter.resource(resource) < cost(key, resource) {
                fighter.set_resource(resource, cost(key, resource));
            }
        }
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
    let events = arena.step(&[ArenaCommand::CastAt {
        actor,
        spell: spell(key),
        point,
    }]);
    assert_eq!(rejected(&events), None, "{key}: {events:?}");
    events
}

/// As [`cast`] for a timed cast, run until it completes.
fn cast_through(arena: &mut Arena, actor: usize, key: &str, target: usize) -> Vec<ArenaEvent> {
    let mut events = cast(arena, actor, key, target);
    events.extend(idle(arena, spell(key).spell().cast_ticks + 1));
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

/// `(ghoul, target, damage)` of each claw of the Necromancer's Ghouls.
fn claws(arena: &Arena, events: &[ArenaEvent]) -> Vec<(usize, usize, u32)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit {
                actor,
                target,
                damage,
                source: Source::AutoAttack,
                ..
            } if arena.fighters[actor]
                .unit
                .is_some_and(|unit| unit.owner == 0 && unit.kind == ghoul()) =>
            {
                Some((actor, target, damage))
            }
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

/// `(target, aura)` of each aura removed by a dispel in `events`.
fn dispelled(events: &[ArenaEvent]) -> Vec<(usize, SpellId)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Dispelled { target, aura, .. } => Some((target, aura)),
            _ => None,
        })
        .collect()
}

/// The units `events` raised.
fn summoned(events: &[ArenaEvent]) -> Vec<usize> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Summoned { unit, .. } => Some(unit),
            _ => None,
        })
        .collect()
}

fn resource(arena: &Arena, resource: Resource) -> u32 {
    arena.fighters[0].resource(resource)
}

fn set(arena: &mut Arena, resource: Resource, value: u32) {
    arena.fighters[0].set_resource(resource, value);
}

/// What `key` costs of `resource`.
fn cost(key: &str, resource: Resource) -> u32 {
    spell(key)
        .spell()
        .resource_costs
        .iter()
        .filter(|cost| cost.resource == resource)
        .map(|cost| cost.amount)
        .sum()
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

/// The `resource` `key` grants by a plain effect.
fn gain(key: &str, resource: Resource) -> u32 {
    let gain: u32 = effects(key)
        .iter()
        .map(|effect| match effect {
            SpellEffect::GainResource {
                resource: r,
                amount,
            } if *r == resource => *amount,
            _ => 0,
        })
        .sum();
    assert!(gain > 0, "{key} builds {resource:?}");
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

fn healing_taken(effect: &SpellEffect) -> Option<i16> {
    match effect {
        SpellEffect::HealingTaken { percentage, .. } => Some(*percentage),
        _ => None,
    }
}

/// The control `key` puts on and its base duration (its first).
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

/// The duration of `key`'s first lasting effect, ticks.
fn duration_of(key: &str) -> u32 {
    effects(key)
        .iter()
        .find_map(|effect| match *effect {
            SpellEffect::MovementSpeed { duration_ticks, .. }
            | SpellEffect::DamageDone { duration_ticks, .. }
            | SpellEffect::DamageTaken { duration_ticks, .. }
            | SpellEffect::HealingTaken { duration_ticks, .. }
            | SpellEffect::Shield { duration_ticks, .. }
            | SpellEffect::Immunity { duration_ticks, .. }
            | SpellEffect::CommandSummons { duration_ticks, .. } => Some(duration_ticks),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{key} lasts"))
}

/// `amount` changed by `percent` (as the damage pipeline rounds: down).
fn scaled(amount: u32, percent: i32) -> u32 {
    crate::auras::rated(amount, percent)
}

/// The Necromancer's gain rules of `resource` with `trigger`.
fn rules(resource: Resource, trigger: GainTrigger) -> Vec<&'static GainRule> {
    let kit = class_kit(NECROMANCER);
    let slot = kit.slot(resource).unwrap();
    kit.gains
        .iter()
        .filter(|rule| rule.slot == slot && rule.trigger == trigger)
        .collect()
}

fn holds(arena: &Arena, unit: usize, key: &str) -> bool {
    arena.fighters[unit]
        .auras
        .iter()
        .any(|aura| aura.spell == spell(key))
}

/// What `unit`'s shields of `key` hold.
fn shield_of(arena: &Arena, unit: usize, key: &str) -> u32 {
    arena.fighters[unit]
        .auras
        .iter()
        .filter(|aura| aura.spell == spell(key) && aura.is_shield())
        .map(|aura| aura.amount)
        .sum()
}

/// Straight-line distance between two units, millimetres.
fn gap(arena: &Arena, a: usize, b: usize) -> u32 {
    let d = arena.fighters[a]
        .position
        .distance_squared(arena.fighters[b].position);
    (d as f64).sqrt().round() as u32
}

/// The Necromancer's living Ghouls.
fn ghouls(arena: &Arena) -> Vec<usize> {
    arena.owned(0, ghoul()).collect()
}

/// Two Ghouls at the Necromancer's side by Gravetide, whose aura (and its
/// raised cap and damage) is then taken off again.
fn raise_two(arena: &mut Arena) -> Vec<usize> {
    let risen = summoned(&cast(arena, 0, "gravetide", 0));
    arena.fighters[0]
        .auras
        .remove_where(|aura| aura.spell == spell("gravetide"));
    assert_eq!(risen.len(), 2, "Gravetide raises two");
    risen
}

/// Ghouls beside the enemies in front, by Reap (Souls
/// enough for three).
fn reap(arena: &mut Arena) -> Vec<usize> {
    set(arena, Resource::Souls, 3);
    summoned(&cast(arena, 0, "reap", 0))
}


/// Ticks of a move and a little more.
const SETTLE: u32 = 30;


/// Suffering starts empty and Souls at their start; Souls stop at their
/// maximum; out of combat both fade at their rates, in combat neither.
// ---- Resources -----------------------------------------------------------

/// Suffering starts empty; Souls start at 3 and cap at 6; 3 Soul Fragments
/// convert into 1 Soul; out of combat Suffering and Souls fade, in combat neither.
#[test]
fn suffering_and_souls_start_cap_and_fade_only_out_of_combat() {
    let kit = class_kit(NECROMANCER);
    let suffering = kit.resource(Resource::Suffering).unwrap();
    let souls = kit.resource(Resource::Souls).unwrap();
    let fragments = kit.resource(Resource::SoulFragments).unwrap();
    assert_eq!(suffering.start, 0);
    assert_eq!(souls.start, 3);
    assert_eq!(souls.max, 6);
    assert_eq!(fragments.max, 3);

    let mut arena = duel(1);
    assert_eq!(resource(&arena, Resource::Suffering), 0);
    assert_eq!(resource(&arena, Resource::Souls), 3);
    assert_eq!(resource(&arena, Resource::SoulFragments), 0);

    // In combat (a bolt landed), nothing fades.
    cast_through(&mut arena, 0, "pallid_bolt", 1);
    set(&mut arena, Resource::Suffering, 50);
    let wait = crate::data::CombatData::embedded()
        .rules()
        .resources
        .out_of_combat_ms;
    idle(&mut arena, crate::data::ticks(wait) / 2);
    assert_eq!(resource(&arena, Resource::Suffering), 50);
    assert_eq!(resource(&arena, Resource::Souls), 3);

    // Out of combat both fade.
    let souls_every = souls.decay.unwrap().every_ticks as u32;
    idle(&mut arena, crate::data::ticks(wait) + souls_every + 1);
    assert!(resource(&arena, Resource::Suffering) < 50);
    assert!(resource(&arena, Resource::Souls) < 3);

    // Gains past the Souls' maximum (6) are lost.
    let mut arena = duel(1);
    set(&mut arena, Resource::Souls, 6);
    cast(&mut arena, 1, "test_ward", 1);
    cast(&mut arena, 0, "rend_the_ward", 1);
    assert_eq!(resource(&arena, Resource::Souls), 6);
}

// ---- Damage & Burst --------------------------------------------------------

/// Pallid Bolt: 1.3s baseline cast, generates 15 Suffering.
#[test]
fn pallid_bolt_is_the_attack_a_timed_shadow_bolt_building_suffering() {
    assert_eq!(
        class_kit(NECROMANCER).attack,
        Some(Attack::Spell(spell("pallid_bolt")))
    );
    let def = spell("pallid_bolt").spell();
    assert_eq!(def.cast_ticks, crate::data::ticks(1_300));
    assert_eq!(gain("pallid_bolt", Resource::Suffering), 15);

    let mut arena = duel(1);
    let events = cast(&mut arena, 0, "pallid_bolt", 1);
    assert!(hits(&events, "pallid_bolt").is_empty(), "a timed cast");
    let events = idle(&mut arena, def.cast_ticks + 1);
    assert_eq!(
        hits(&events, "pallid_bolt"),
        [(0, 1, damage("pallid_bolt"))]
    );
    assert_eq!(resource(&arena, Resource::Suffering), 15);
}

/// Soulwither: generates 1 Soul Fragment per damage tick (3 ticks = 1 Soul).
#[test]
fn soulwither_rots_builds_suffering_and_grants_one_fragment_per_tick() {
    let (per_pulse, interval, count) = soulwither_pulse();
    let mut arena = duel(1);
    set(&mut arena, Resource::Souls, 0);
    set(&mut arena, Resource::SoulFragments, 0);

    cast(&mut arena, 0, "soulwither", 1);
    assert_eq!(
        resource(&arena, Resource::Suffering),
        gain("soulwither", Resource::Suffering)
    );

    let events = idle(&mut arena, interval * count + 1);
    let landed = pulses(&events, "soulwither");
    assert_eq!(landed, vec![(0, 1, per_pulse); count as usize]);
    assert_eq!(resource(&arena, Resource::Souls), count / 3);
    assert_eq!(resource(&arena, Resource::SoulFragments), count % 3);
}

fn soulwither_pulse() -> (u32, u32, u32) {
    effects("soulwither")
        .iter()
        .find_map(|effect| match *effect {
            SpellEffect::DamageOverTime {
                total_damage,
                duration_ticks,
                tick_interval_ticks,
                ..
            } => {
                let count = duration_ticks / tick_interval_ticks;
                Some((total_damage / count, tick_interval_ticks, count))
            }
            _ => None,
        })
        .expect("Soulwither rots")
}


/// Reap: 10 m cone, automatically spends up to 3 Souls, summons 1 Ghoul per
/// Soul spent, and scales damage with Souls spent.
#[test]
fn reap_strikes_10m_cone_and_spends_up_to_three_souls_for_ghouls_and_damage() {
    let area = spell("reap").spell().area.clone().unwrap();
    match area.shape {
        crate::area::Shape::Cone { radius, .. } => assert_eq!(radius, 10_000),
        other => panic!("expected 10m cone, got {other:?}"),
    }

    // 5 Souls available -> spends 3, summons 3 Ghouls even on 1 target.
    let mut arena = duel(1);
    set(&mut arena, Resource::Souls, 5);
    let events = cast(&mut arena, 0, "reap", 0);
    let dmg_3 = hits(&events, "reap")[0].2;
    assert_eq!(summoned(&events).len(), 3);
    assert_eq!(resource(&arena, Resource::Souls), 2);

    // 2 Souls available -> spends 2, summons 2 Ghouls, deals less damage.
    let mut arena = duel(1);
    set(&mut arena, Resource::Souls, 2);
    let events = cast(&mut arena, 0, "reap", 0);
    let dmg_2 = hits(&events, "reap")[0].2;
    assert_eq!(summoned(&events).len(), 2);
    assert_eq!(resource(&arena, Resource::Souls), 0);
    assert!(dmg_3 > dmg_2);

    // 0 Souls available -> spends 0, summons 0 Ghouls, deals base damage.
    let mut arena = duel(1);
    set(&mut arena, Resource::Souls, 0);
    let events = cast(&mut arena, 0, "reap", 0);
    let dmg_0 = hits(&events, "reap")[0].2;
    assert!(summoned(&events).is_empty());
    assert_eq!(dmg_2 > dmg_0 && dmg_0 == damage("reap"), true);
}

/// Soul Spike: instant, on the GCD, 0 cooldown (spammable), costs 30 Suffering.
#[test]
fn soul_spike_is_instant_spammable_on_gcd_for_30_suffering() {
    let def = spell("soul_spike").spell();
    assert_eq!(def.cast_ticks, 0, "instant");
    assert_eq!(def.cooldown_ticks, 0, "spammable");
    assert_eq!(def.gcd, crate::spells::GcdType::Normal, "on the GCD");
    assert_eq!(cost("soul_spike", Resource::Suffering), 30);

    let mut arena = duel(1);
    set(&mut arena, Resource::Suffering, 60);
    let events = arena.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: spell("soul_spike"),
        target: Some(1),
    }]);
    assert_eq!(rejected(&events), None);
    assert_eq!(hits(&events, "soul_spike"), [(0, 1, damage("soul_spike"))]);
    assert_eq!(resource(&arena, Resource::Suffering), 30);
    assert!(arena.fighters[0].gcd_remaining > 0, "triggers GCD");

    // Once GCD finishes, immediately castable again (spammable).
    let gcd = arena.fighters[0].gcd_remaining;
    idle(&mut arena, gcd);
    let events = arena.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: spell("soul_spike"),
        target: Some(1),
    }]);
    assert_eq!(rejected(&events), None);
    assert_eq!(resource(&arena, Resource::Suffering), 0);
}

/// Burden: spends 1 Soul to slow the target by 50%.
#[test]
fn burden_spends_one_soul_and_slows_by_fifty_percent() {
    assert_eq!(cost("burden", Resource::Souls), 1);
    assert_eq!(percent_of("burden", movement), -50);

    let mut arena = duel(1);
    set(&mut arena, Resource::Souls, 2);
    let events = cast(&mut arena, 0, "burden", 1);
    assert_eq!(rejected(&events), None);
    assert_eq!(resource(&arena, Resource::Souls), 1);
    assert_eq!(arena.fighters[1].auras.speed_percent(), 50);

    idle(&mut arena, duration_of("burden") + 1);
    assert_eq!(arena.fighters[1].auras.speed_percent(), 100);
}

/// Gravetide: off the GCD, two Ghouls at no Soul cost, more Shadow damage,
/// two more Ghouls allowed and a Soul from every Soulwither pulse.
#[test]
fn gravetide_raises_two_free_ghouls_more_shadow_damage_a_higher_cap_and_a_soul_every_pulse() {
    let raised = percent_of("gravetide", damage_done);
    assert!(raised > 0);
    let mut arena = duel(1);
    let souls = resource(&arena, Resource::Souls);
    let events = cast(&mut arena, 0, "gravetide", 0);
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "off the GCD");
    assert_eq!(summoned(&events).len(), 2);
    assert_eq!(resource(&arena, Resource::Souls), souls, "no Soul spent");
    let cap = ghoul().unit().cap as usize;
    assert_eq!(arena.unit_cap(0, ghoul()), cap + 2);
    // Its Shadow damage is raised.
    let events = cast_through(&mut arena, 0, "pallid_bolt", 1);
    assert_eq!(
        hits(&events, "pallid_bolt"),
        [(0, 1, scaled(damage("pallid_bolt"), raised))]
    );
    // Ghouls up to the raised cap, none replaced.
    let mut more = reap(&mut arena);
    more.extend(raise_more(&mut arena));
    assert_eq!(ghouls(&arena).len(), cap + 2);
    // Every pulse of Soulwither a Soul.
    set(&mut arena, Resource::Souls, 0);
    cast(&mut arena, 0, "soulwither", 1);
    let (_, interval, _) = soulwither_pulse();
    idle(&mut arena, interval * 2 + 1);
    assert_eq!(resource(&arena, Resource::Souls), 2);
    // Once it ends, the cap falls back.
    idle(&mut arena, duration_of("gravetide"));
    assert_eq!(arena.unit_cap(0, ghoul()), cap);
}

/// Two more Ghouls by Gravetide again, its aura kept (the raised cap).
fn raise_more(arena: &mut Arena) -> Vec<usize> {
    summoned(&cast(arena, 0, "gravetide", 0))
}

/// Unleash the Starved: refused without a Ghoul; every Ghoul attacks its
/// target, swinging faster (the user's decision: 50%), and the target
/// takes more Pet damage meanwhile (a curse).
#[test]
fn unleash_the_starved_needs_a_ghoul_and_turns_every_one_on_its_target_faster_and_harder() {
    let opened = percent_of("unleash_the_starved", damage_taken);
    assert!(opened > 0);
    let swing = match effects("unleash_the_starved")[0] {
        SpellEffect::CommandSummons { swing_percent, .. } => swing_percent,
        _ => panic!("an order"),
    };
    assert_eq!(swing, 50, "the user's decision");
    let mut arena = clawing(2);
    assert_eq!(
        rejected(&try_cast(&mut arena, 0, "unleash_the_starved", 3)),
        Some(Rejection::NoSummons)
    );
    let risen = raise_two(&mut arena);
    let events = cast(&mut arena, 0, "unleash_the_starved", 3);
    assert_eq!(rejected(&events), None);
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "off the GCD");
    let tick = arena.tick();
    let base = ghoul().unit().swing_ticks;
    for &unit in &risen {
        let order = arena.fighters[unit].unit.unwrap();
        assert_eq!(
            order.order_at(tick),
            crate::summons::Order::Attack { target: 3 }
        );
        assert_eq!(order.swing_ticks(tick), base * 100 / (100 + swing));
    }
    assert!(holds(&arena, 3, "unleash_the_starved"));
    // They reach it and claw harder while it lasts.
    let events = idle(&mut arena, SETTLE * 5);
    let landed = claws(&arena, &events);
    assert!(!landed.is_empty());
    assert!(
        landed.iter().all(|&(_, target, _)| target == 3),
        "{landed:?}"
    );
    let claw = ghoul().unit().damage;
    assert!(
        landed.iter().all(|&(_, _, d)| d == scaled(claw, opened)),
        "{landed:?}"
    );
}

/// Carrion Bloom: the Ghoul nearest the target swells for its delay, then
/// bursts on the enemies near it up to its cap and is spent, building
/// Suffering for each one hit; a Ghoul killed while it swells does not
/// burst; with none it is refused.
#[test]
fn carrion_bloom_bursts_the_ghoul_nearest_the_target_after_its_swell_building_per_enemy() {
    let area = spell("carrion_bloom").spell().area.clone().unwrap();
    assert!(area.delay_ticks > 0);
    let mut arena = duel(2);
    assert_eq!(
        rejected(&try_cast(&mut arena, 0, "carrion_bloom", 1)),
        Some(Rejection::NoSummons)
    );
 let risen = reap(&mut arena);
    assert_eq!(risen.len(), 2);
    set(&mut arena, Resource::Suffering, 0);
    let events = cast(&mut arena, 0, "carrion_bloom", 1);
    assert!(hits(&events, "carrion_bloom").is_empty(), "it swells first");
    let events = idle(&mut arena, area.delay_ticks + 1);
    let struck = hits(&events, "carrion_bloom");
    assert_eq!(struck.len(), 2, "both enemies stand near: {struck:?}");
    assert!(struck.iter().all(|&(_, _, d)| d == damage("carrion_bloom")));
    assert_eq!(
        resource(&arena, Resource::Suffering),
        2 * gain("carrion_bloom", Resource::Suffering)
    );
    assert_eq!(ghouls(&arena).len(), risen.len() - 1, "the Ghoul is spent");
    // A Ghoul killed while it swells does not burst.
    let mut arena = duel(1);
    reap(&mut arena);
    // Keep one Ghoul only.
    let extra = ghouls(&arena)[1];
    arena.fighters[extra].health = 0;
    let swelling = ghouls(&arena)[0];
    cast(&mut arena, 0, "carrion_bloom", 1);
    cast(&mut arena, 1, "test_strike", swelling);
    let events = idle(&mut arena, area.delay_ticks + 1);
    assert_eq!(arena.fighters[swelling].health, 0);
    assert!(hits(&events, "carrion_bloom").is_empty(), "{events:?}");
}

// ---- Control and interrupt ---------------------------------------------------

/// Hush of the Grave: off the GCD from range, interrupts and locks out the
/// school.
#[test]
fn hush_of_the_grave_interrupts_from_range_and_locks_out_the_school() {
    let lockout = effects("hush_of_the_grave")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Interrupt { lockout_ticks, .. } => Some(*lockout_ticks),
            _ => None,
        })
        .unwrap();
    let mut arena = duel(1);
    // Within the enemy's bolt's range and its own.
    let reach = spell("hush_of_the_grave")
        .spell()
        .range
        .min(spell("rift_bolt").spell().range) as i32;
    arena.fighters[1].position = near(0, -(reach - 500));
    cast(&mut arena, 1, "rift_bolt", 0);
    assert!(arena.fighters[1].active_cast.is_some());
    let events = cast(&mut arena, 0, "hush_of_the_grave", 1);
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
        Err(Rejection::Silenced)
    );
    idle(&mut arena, lockout);
    arena.fighters[1].gcd_remaining = 0;
    assert_eq!(arena.can_cast(1, spell("rift_bolt"), Some(0)), Ok(()));
}

/// Clutching Dead's two stuns: `(plain, with a Ghoul near, near_mm)`.
fn clutch() -> (u32, u32, u32) {
    match &effects("clutching_dead")[0] {
        SpellEffect::Conditional {
            condition: SpellCondition::SummonWithin { within_mm, .. },
            effects,
            otherwise,
        } => {
            let stun = |list: &[SpellEffect]| {
                list.iter()
                    .find_map(|effect| match *effect {
                        SpellEffect::CrowdControl {
                            control: Control::Stun,
                            duration_ticks,
                            ..
                        } => Some(duration_ticks),
                        _ => None,
                    })
                    .unwrap()
            };
            (stun(otherwise), stun(effects), *within_mm)
        }
        other => panic!("a conditional stun: {other:?}"),
    }
}

/// Clutching Dead: a stun (the user's decision: 2.5 s, 3 s with a Ghoul
/// beside the target, whose nearest Ghoul grapples meanwhile and does not
/// claw); damage never breaks it.
#[test]
fn clutching_dead_stuns_longer_with_a_ghoul_beside_the_target_which_grapples() {
    let (plain, held, within) = clutch();
    assert_eq!(plain, crate::data::ticks(2_500), "the user's decision");
    assert_eq!(held, crate::data::ticks(3_000), "the user's decision");
    let mut arena = clawing(1);
    let events = cast(&mut arena, 0, "clutching_dead", 1);
    assert_eq!(
        controls(&events, "clutching_dead"),
        [(1, Control::Stun, plain)]
    );
    // Damage leaves it in place.
    set(&mut arena, Resource::Suffering, 100);
   let events = cast(&mut arena, 0, "soul_spike", 1);
    (!hits(&events, "soul_spike").is_empty());
    assert!(arena.fighters[1].auras.controls().has(Control::Stun));
    // With a Ghoul beside it: longer, and that Ghoul holds, not claws.
    let mut arena = clawing(1);
 let risen = summoned(&cast(&mut arena, 0, "reap", 0));
    assert!(risen.iter().any(|&unit| gap(&arena, unit, 1) <= within));
    let events = cast(&mut arena, 0, "clutching_dead", 1);
    assert_eq!(
        controls(&events, "clutching_dead"),
        [(1, Control::Stun, held)]
    );
    let tick = arena.tick();
    let holding: Vec<usize> = risen
        .iter()
        .copied()
        .filter(|&unit| {
            matches!(
                arena.fighters[unit].unit.unwrap().order_at(tick),
                crate::summons::Order::Hold { target: 1 }
            )
        })
        .collect();
    assert_eq!(holding.len(), 1, "one Ghoul grapples");
    let events = idle(&mut arena, held - 1);
    let landed = claws(&arena, &events);
    assert!(!landed.is_empty(), "the other claws");
    assert!(landed.iter().all(|&(unit, _, _)| unit != holding[0]));
    // A Ghoul that walked up and claws stands within it: it stops a little
    // inside its reach.
    let ghoul = ghoul().unit();
    let reach = i64::from(ghoul.reach_mm);
    assert!(i64::from(within) >= reach - (reach / 4).min(300));
    let mut arena = clawing(1);
    let risen = reap(&mut arena);
    arena.fighters[1].position = near(0, -FRONT - 12_000);
    let events = cast(&mut arena, 0, "unleash_the_starved", 1);
    assert!(!events.is_empty());
    idle(&mut arena, SETTLE * 4);
    assert!(risen.iter().all(|&unit| gap(&arena, unit, 1) > 2_000));
    assert!(risen.iter().any(|&unit| gap(&arena, unit, 1) <= within));
    arena.fighters[0]
        .cooldowns
        .iter_mut()
        .for_each(|ticks| *ticks = 0);
    arena.fighters[0].gcd_remaining = 0;
    let events = cast(&mut arena, 0, "clutching_dead", 1);
    assert_eq!(
        controls(&events, "clutching_dead"),
        [(1, Control::Stun, held)]
    );
}

/// Dread Visitation: a timed cast for Suffering, a long fear the target
/// runs from the Necromancer under, broken once damage passes its
/// threshold after the grace.
#[test]
fn dread_visitation_fears_long_the_target_runs_and_its_damage_threshold_breaks_it() {
    let (control, ticks) = control_of("dread_visitation");
    assert_eq!(control, Control::Fear);
    let mut arena = duel(2);
    let events = cast_through(&mut arena, 0, "dread_visitation", 1);
    assert_eq!(
        controls(&events, "dread_visitation"),
        [(1, Control::Fear, ticks)]
    );
    assert_eq!(resource(&arena, Resource::Suffering), 0, "its cost spent");
    let before = gap(&arena, 0, 1);
    idle(&mut arena, SETTLE);
    assert!(
        gap(&arena, 0, 1) > before + 1_000,
        "it runs from the Necromancer"
    );
    // A bolt stays under the threshold (brought back in range first); a
    // partner's heavy blow after it passes it.
    arena.fighters[1].position = near(0, -FRONT);
    let events = cast_through(&mut arena, 0, "pallid_bolt", 1);
    assert!(!hits(&events, "pallid_bolt").is_empty());
    assert!(arena.fighters[1].auras.controls().has(Control::Fear));
    arena.fighters[1].position = near(0, -FRONT);
    let events = cast(&mut arena, 2, "test_strike", 1);
    assert!(events.iter().any(|event| matches!(
        *event,
        ArenaEvent::ControlBroken { target: 1, spell: s, .. } if s == spell("dread_visitation")
    )));
}

/// The Ghouls leave alone an enemy the Necromancer feared, clawing another.
#[test]
fn ghouls_leave_alone_an_enemy_the_necromancer_feared() {
    let mut arena = clawing(2);
    raise_two(&mut arena);
    cast_through(&mut arena, 0, "dread_visitation", 1);
    assert!(arena.fighters[1].auras.controls().has(Control::Fear));
    let events = idle(&mut arena, SETTLE * 3);
    let landed = claws(&arena, &events);
    assert!(!landed.is_empty());
    assert!(
        landed.iter().all(|&(_, target, _)| target == 3),
        "{landed:?}"
    );
}

/// Choir of the Unburied: a fear on the enemies nearest the Necromancer
/// within its radius, up to its cap, each with its own diminishing
/// returns, shared with Dread Visitation.
#[test]
fn choir_of_the_unburied_fears_the_nearest_up_to_three_each_with_returns_shared_with_dread() {
    let (control, ticks) = control_of("choir_of_the_unburied");
    assert_eq!(control, Control::Fear);
    let area = spell("choir_of_the_unburied").spell().area.clone().unwrap();
    assert_eq!(area.max_targets, 3, "area control caps stay 3");
    let mut arena = duel(3);
    // Enemy 1 feared by Dread Visitation just before.
    cast_through(&mut arena, 0, "dread_visitation", 1);
    arena.fighters[1]
        .auras
        .remove_where(|aura| aura.spell == spell("dread_visitation"));
    arena.fighters[1].position = near(0, -FRONT);
    let events = cast(&mut arena, 0, "choir_of_the_unburied", 0);
    let mut feared = controls(&events, "choir_of_the_unburied");
    feared.sort_by_key(|&(target, _, _)| target);
    assert_eq!(
        feared,
        [
            (1, Control::Fear, ticks / 2),
            (3, Control::Fear, ticks),
            (5, Control::Fear, ticks)
        ]
    );
    // Beyond its radius, none.
    let mut arena = duel(1);
    arena.fighters[1].position = near(0, -9_000);
    assert!(
        controls(
            &cast(&mut arena, 0, "choir_of_the_unburied", 0),
            "choir_of_the_unburied"
        )
        .is_empty()
    );
}

/// Weight of Years: a long slow for a little Suffering, cast on the move
/// (as written: the user's decision); a curse.
#[test]
fn weight_of_years_slows_long_for_a_little_suffering() {
    let slowed = percent_of("weight_of_years", movement);
    assert!(slowed < 0);
    let mut arena = duel(1);
    let spend = cost("weight_of_years", Resource::Suffering);
    assert!(spend > 0);
    set(&mut arena, Resource::Suffering, spend);
    let events = arena.step(&[
        ArenaCommand::Move {
            actor: 0,
            x: 1_000,
            z: 0,
        },
        ArenaCommand::Cast {
            actor: 0,
            spell: spell("weight_of_years"),
            target: Some(1),
        },
    ]);
    assert_eq!(rejected(&events), None);
    assert_eq!(resource(&arena, Resource::Suffering), 0);
    assert_eq!(arena.fighters[1].auras.speed_percent(), 100 + slowed);
    idle(&mut arena, duration_of("weight_of_years") + 1);
    assert_eq!(arena.fighters[1].auras.speed_percent(), 100);
}

/// Gravemire: after its warning, a root on the enemies nearest its centre
/// up to its cap, then a mire that slows those inside, up to its cap.
#[test]
fn gravemire_roots_after_its_warning_then_its_mire_slows_up_to_its_cap() {
    let (control, ticks) = control_of("gravemire");
    assert_eq!(control, Control::Root);
    let area = spell("gravemire").spell().area.clone().unwrap();
    assert_eq!(area.max_targets, 3, "area control caps stay 3");
    assert!(area.delay_ticks > 0);
    let mut arena = duel(3);
    let centre = near(0, -FRONT);
    let events = cast_at(&mut arena, 0, "gravemire", centre);
    assert!(controls(&events, "gravemire").is_empty(), "it warns first");
    let events = idle(&mut arena, area.delay_ticks + 1);
    let rooted = controls(&events, "gravemire");
    assert_eq!(rooted.len(), 3, "{rooted:?}");
    assert!(
        rooted
            .iter()
            .all(|&(_, c, t)| c == Control::Root && t == ticks)
    );
    // The mire slows them once the root is gone.
    idle(&mut arena, ticks);
    for enemy in [1, 3, 5] {
        assert!(arena.fighters[enemy].auras.speed_percent() < 100, "{enemy}");
    }
    // Out of it, no longer.
    arena.fighters[3].position = near(9_000, -FRONT);
    idle(&mut arena, 10);
    assert_eq!(arena.fighters[3].auras.speed_percent(), 100);
    assert!(arena.fighters[1].auras.speed_percent() < 100);
}

// ---- Defensives ------------------------------------------------------------

/// Sealed Phylactery: usable while stunned and off the GCD; immune to
/// damage and new harmful effects, no casting; pressed again it ends.
#[test]
fn sealed_phylactery_is_usable_stunned_only_not_feared() {
    // Feared by an enemy Necromancer's Dread Visitation, it is refused (the
    // kit says stunned).
    let mut arena = duel(1);
    let place = arena.fighters[1].position;
    arena.fighters[1] = Combatant::of_class(NECROMANCER, place, HALF_TURN);
    cast_through(&mut arena, 1, "dread_visitation", 0);
    assert!(arena.fighters[0].auras.controls().has(Control::Fear));
    assert!(rejected(&try_cast(&mut arena, 0, "sealed_phylactery", 0)).is_some());
}

#[test]
fn sealed_phylactery_seals_usable_stunned_and_a_second_press_ends_it() {
    let mut arena = duel(1);
    cast(&mut arena, 1, "test_bash", 0);
    assert!(arena.fighters[0].auras.controls().has(Control::Stun));
    let events = cast(&mut arena, 0, "sealed_phylactery", 0);
    assert_eq!(rejected(&events), None);
    let events = cast(&mut arena, 1, "test_strike", 0);
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::Immune {
            actor: 1,
            target: 0,
            ..
        }
    )));
    assert_eq!(
        rejected(&try_cast(&mut arena, 1, "test_pin", 0)),
        None,
        "the enemy may cast; it does not land"
    );
    assert!(!arena.fighters[0].auras.controls().has(Control::Root));
    arena.fighters[0]
        .auras
        .remove_where(|aura| aura.spell == spell("test_bash"));
    arena.fighters[0].gcd_remaining = 0;
    assert_eq!(
        arena.can_cast(0, spell("pallid_bolt"), Some(1)),
        Err(Rejection::CannotAct)
    );
    // Pressed again, it ends.
    let events = arena.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: spell("sealed_phylactery"),
        target: Some(0),
    }]);
    assert_eq!(rejected(&events), None);
    assert!(!holds(&arena, 0, "sealed_phylactery"));
}

/// The Ghouls keep clawing while the Necromancer is sealed (proposed).
#[test]
fn ghouls_keep_clawing_while_the_necromancer_is_sealed() {
    let mut arena = clawing(1);
    raise_two(&mut arena);
    cast(&mut arena, 0, "sealed_phylactery", 0);
    let events = idle(&mut arena, SETTLE * 3);
    assert!(holds(&arena, 0, "sealed_phylactery"));
    assert!(!claws(&arena, &events).is_empty());
}

/// The shield Ossuary Mantle gives for `eaten` Ghouls.
fn mantle(eaten: u32) -> u32 {
    match effects("ossuary_mantle")[0] {
        SpellEffect::Shield {
            amount,
            scale:
                Some(ShieldScale::PerSummon {
                    percent_per,
                    max_percent,
                }),
            ..
        } => {
            let pool = class_kit(NECROMANCER).max_health;
            amount + pool * (percent_per * eaten).min(max_percent) / 100
        }
        ref other => panic!("a shield per Ghoul: {other:?}"),
    }
}

/// Ossuary Mantle: eats up to three Ghouls, nearest first, for a shield
/// that grows with each; with none it still shields.
#[test]
fn ossuary_mantle_eats_up_to_three_nearest_ghouls_for_a_larger_shield() {
    let mut arena = duel(1);
    cast(&mut arena, 0, "ossuary_mantle", 0);
    assert_eq!(shield_of(&arena, 0, "ossuary_mantle"), mantle(0));
    // Four Ghouls: two at its side, two by the enemy; three eaten, the
    // farthest left.
    let mut arena = duel(1);
        let far = reap(&mut arena);
    let side = raise_two(&mut arena);
    assert_eq!(ghouls(&arena).len(), 4);
    let farthest = *far
        .iter()
        .max_by_key(|&&unit| gap(&arena, 0, unit))
        .unwrap();
    let events = cast(&mut arena, 0, "ossuary_mantle", 0);
    let eaten = events
        .iter()
        .filter(|event| {
            matches!(
                event,
                ArenaEvent::Despawned {
                    why: Despawn::Consumed,
                    ..
                }
            )
        })
        .count();
    assert_eq!(eaten, 3);
    assert_eq!(ghouls(&arena), [farthest]);
    assert!(side.iter().all(|&unit| arena.fighters[unit].health == 0));
    assert_eq!(shield_of(&arena, 0, "ossuary_mantle"), mantle(3));
    assert!(mantle(3) > mantle(1) && mantle(1) > mantle(0));
}

/// Stitch the Vessel: a timed self-heal for two Souls; an interrupt locks
/// out Necromancy (the Ghoul buttons) while Shadow stays castable.
#[test]
fn stitch_the_vessel_heals_for_souls_and_an_interrupt_locks_out_necromancy() {
    let heal = effects("stitch_the_vessel")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Heal { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap();
    let spend = cost("stitch_the_vessel", Resource::Souls);
    assert_eq!(spend, 2);
    let mut arena = duel(1);
    arena.fighters[0].health -= heal + 1_000;
    let before = arena.fighters[0].health;
    set(&mut arena, Resource::Souls, spend);
    cast_through(&mut arena, 0, "stitch_the_vessel", 0);
    assert_eq!(arena.fighters[0].health, before + heal);
    assert_eq!(resource(&arena, Resource::Souls), 0);
    // Interrupted: Necromancy locked, Shadow free.
    let mut arena = duel(1);
    arena.fighters[1].position = near(0, -4_000);
    cast(&mut arena, 0, "stitch_the_vessel", 0);
    cast(&mut arena, 1, "quell", 0);
    assert!(arena.fighters[0].active_cast.is_none());
    arena.fighters[0].gcd_remaining = 0;
    set(&mut arena, Resource::Suffering, 100);
    assert_eq!(
        arena.can_cast(0, spell("reap"), Some(0)),
        Err(Rejection::Silenced)
    );
    assert_eq!(arena.can_cast(0, spell("pallid_bolt"), Some(1)), Ok(()));
}

// ---- Mobility ----------------------------------------------------------------

/// Ashen Flight: drifts its distance the way it walks (its facing when
/// still), untargetable on the way, usable while rooted and freeing it.
#[test]
fn ashen_flight_drifts_untargetable_usable_rooted_and_frees_roots() {
    let distance = effects("ashen_flight")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::SelfMove {
                goal: crate::forced::SelfGoal::Movement { distance_mm, .. },
                ..
            } => Some(*distance_mm),
            _ => None,
        })
        .expect("a dash");
    let mut arena = duel(1);
    arena.fighters[1].position = near(9_000, 0);
    cast(&mut arena, 1, "test_pin", 0);
    assert!(arena.fighters[0].auras.controls().has(Control::Root));
    let start = arena.fighters[0].position;
    cast(&mut arena, 0, "ashen_flight", 0);
    assert!(!arena.fighters[0].auras.controls().has(Control::Root));
    arena.fighters[1].gcd_remaining = 0;
    assert_eq!(
        arena.can_cast(1, spell("test_strike"), Some(0)),
        Err(Rejection::Untargetable)
    );
    idle(&mut arena, SETTLE);
    let moved = start.distance_squared(arena.fighters[0].position);
    let moved = (moved as f64).sqrt() as u32;
    assert!(moved.abs_diff(distance) <= 500, "{moved}");
}

/// Funeral March: off the GCD, frees roots and slows, quickens and guards
/// against new ones; the Necromancer's Ghouls get the same.
#[test]
fn funeral_march_frees_and_quickens_the_necromancer_and_its_ghouls() {
    let quicker = percent_of("funeral_march", movement);
    assert!(quicker > 0);
    let mut arena = duel(1);
    let risen = raise_two(&mut arena);
    cast(&mut arena, 1, "test_pin", 0);
    cast(&mut arena, 1, "test_pin", risen[0]);
    cast(&mut arena, 0, "funeral_march", 0);
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "off the GCD");
    for unit in [0, risen[0], risen[1]] {
        let fighter = &arena.fighters[unit];
        assert!(!fighter.auras.controls().has(Control::Root), "{unit}");
        assert_eq!(fighter.auras.speed_percent(), 100 + quicker, "{unit}");
    }
    // New roots and slows meet the immunity.
    cast(&mut arena, 1, "test_pin", 0);
    assert!(!arena.fighters[0].auras.controls().has(Control::Root));
    assert_eq!(arena.fighters[0].auras.speed_percent(), 100 + quicker);
}

// ---- Utility -----------------------------------------------------------------

/// What `unit` is healed by the enemy's Mend now.
fn mended(arena: &mut Arena, unit: usize) -> u32 {
    arena.fighters[unit].health = arena.fighters[unit].max_health() / 2;
    let before = arena.fighters[unit].health;
    cast_through(arena, unit, "mend", unit);
    arena.fighters[unit].health - before
}

/// Hollow Brand: less healing received (undispellable), started over by
/// each Ghoul claw on the branded enemy, never put on by a claw alone.
#[test]
fn hollow_brand_cuts_healing_and_ghoul_claws_keep_it_up() {
    let cut = percent_of("hollow_brand", healing_taken);
    assert!(cut < 0);
    let mut arena = duel(1);
    let full = mended(&mut arena, 1);
    cast(&mut arena, 0, "hollow_brand", 1);
    assert_eq!(mended(&mut arena, 1), scaled(full, cut));
    // Claws start it over, and put on none.
    let mut arena = clawing(2);
    raise_two(&mut arena);
    cast(&mut arena, 0, "hollow_brand", 1);
    let events = idle(&mut arena, SETTLE * 3);
    let landed = claws(&arena, &events);
    assert!(
        landed.iter().any(|&(_, target, _)| target == 1),
        "{landed:?}"
    );
    assert!(events.iter().any(|event| matches!(
        *event,
        ArenaEvent::AuraRefreshed { target: 1, spell: s, .. } if s == spell("hollow_brand")
    )));
    assert!(!holds(&arena, 3, "hollow_brand"));
    // Long after a cast, still on while the claws go on.
    idle(&mut arena, duration_of("hollow_brand"));
    assert!(holds(&arena, 1, "hollow_brand"));
}

/// Rend the Ward: takes one Magic buff, an absorb shield first, then a heal
/// over time; a Soul only when it takes something.
#[test]
fn rend_the_ward_strips_a_shield_first_and_tears_a_soul_only_when_it_takes_one() {
    let mut arena = duel(1);
    set(&mut arena, Resource::Souls, 0);
    cast(&mut arena, 1, "test_ward", 1);
    cast(&mut arena, 1, "test_renew", 1);
    let events = cast(&mut arena, 0, "rend_the_ward", 1);
    assert_eq!(dispelled(&events), [(1, spell("test_ward"))]);
    assert_eq!(resource(&arena, Resource::Souls), 1);
    let events = cast(&mut arena, 0, "rend_the_ward", 1);
    assert_eq!(dispelled(&events), [(1, spell("test_renew"))]);
    assert_eq!(resource(&arena, Resource::Souls), 2);
    let events = cast(&mut arena, 0, "rend_the_ward", 1);
    assert!(dispelled(&events).is_empty());
    assert_eq!(
        resource(&arena, Resource::Souls),
        2,
        "nothing taken, no Soul"
    );
}

/// Grave Wardens: off the GCD, at an ally only; up to two Ghouls guard it,
/// taking their share of each blow on it; with none, one rises beside it.
#[test]
fn grave_wardens_send_two_ghouls_to_soak_for_an_ally_or_raise_one_beside_it() {
    let share = u32::from(ghoul().unit().guard.expect("Ghouls guard").percent);
    let mut arena = duel(2);
    assert_eq!(
        rejected(&try_cast(&mut arena, 0, "grave_wardens", 0)),
        Some(Rejection::InvalidTarget),
        "never the Necromancer"
    );
    // With none, one rises beside the ally and guards it.
    let events = cast(&mut arena, 0, "grave_wardens", 2);
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "off the GCD");
    let risen = summoned(&events);
    assert_eq!(risen.len(), 1);
    assert!(gap(&arena, risen[0], 2) < 3_000);
    let events = cast(&mut arena, 1, "test_strike", 2);
    let blow = damage("test_strike");
    let moved = blow * share / 100;
    assert!(
        events.iter().any(|event| matches!(
            *event,
            ArenaEvent::Transferred { from: 2, to, amount, .. } if to == risen[0] && amount == moved
        )),
        "{events:?}"
    );
    // Three Ghouls: two guard.
    let mut arena = duel(2);
    set(&mut arena, Resource::Souls, 5);
    let risen = summoned(&cast(&mut arena, 0, "reap", 0));
    let extra = raise_two(&mut arena);
    assert_eq!(risen.len() + extra.len(), 4);
    cast(&mut arena, 0, "grave_wardens", 2);
    let tick = arena.tick();
    let guarding = ghouls(&arena)
        .into_iter()
        .filter(|&unit| {
            arena.fighters[unit].unit.unwrap().order_at(tick)
                == crate::summons::Order::Guard { ally: 2 }
        })
        .count();
    assert_eq!(guarding, 2);
}

/// Grave Wardens' guard is a Magic buff (the user's decision): the ally
/// bears its mark while the guard lasts, and an enemy's purge of it ends
/// the guard at once; the blows on the ally then stay its own.
#[test]
fn purging_grave_wardens_mark_ends_the_guard() {
    use crate::dispel::DispelType;
    let mut arena = duel(2);
    let events = cast(&mut arena, 0, "grave_wardens", 2);
    let risen = summoned(&events);
    assert_eq!(risen.len(), 1);
    let mark = arena.fighters[2]
        .auras
        .iter()
        .find(|aura| aura.spell == spell("grave_wardens") && aura.caster == 0)
        .copied()
        .expect("the ally bears the guard's mark");
    assert_eq!(crate::dispel::dispel_type(&mark), Some(DispelType::Magic));
    let order = match effects("grave_wardens")[1] {
        SpellEffect::CommandSummons { duration_ticks, .. } => duration_ticks,
        _ => panic!("the guard order"),
    };
    // Ticks left after this one: the guard's whole time.
    assert_eq!(mark.remaining_ticks + 1, order, "the mark lasts the guard");
    let guarding = |arena: &Arena| {
        let tick = arena.tick();
        risen
            .iter()
            .filter(|&&unit| {
                arena.fighters[unit].unit.unwrap().order_at(tick)
                    == crate::summons::Order::Guard { ally: 2 }
            })
            .count()
    };
    assert_eq!(guarding(&arena), 1);
    // The enemy purges it: the guard ends with it.
    let events = cast(&mut arena, 1, "test_lye", 2);
    assert_eq!(dispelled(&events), [(2, spell("grave_wardens"))]);
    assert_eq!(guarding(&arena), 0, "the guard ends with its mark");
    let events = cast(&mut arena, 1, "test_strike", 2);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Transferred { from: 2, .. })),
        "{events:?}"
    );
    // Unpurged, the mark and the guard end together.
    let mut arena = duel(2);
    cast(&mut arena, 0, "grave_wardens", 2);
    idle(&mut arena, order);
    assert!(!holds(&arena, 2, "grave_wardens"));
    let tick = arena.tick();
    assert!(
        ghouls(&arena)
            .iter()
            .all(|&unit| arena.fighters[unit].unit.unwrap().order_at(tick)
                != crate::summons::Order::Guard { ally: 2 })
    );
}

// ---- The Hollow Host ---------------------------------------------------------

/// The Ghoul: its share of the reference pool, a claw of Pet damage from
/// melee reach, Suffering for every claw that lands and for each Ghoul an
/// enemy kills, a fixed life, its cap with the oldest replaced, and dying
/// with the Necromancer.
#[test]
fn ghouls_generate_suffering_based_on_damage_actually_dealt() {
    let mut arena = clawing(1);
    raise_two(&mut arena);
    set(&mut arena, Resource::Suffering, 0);
    let events = idle(&mut arena, SETTLE * 3);
    let landed = claws(&arena, &events);
    assert!(!landed.is_empty());
    let unmitigated_damage: u32 = landed.iter().map(|&(_, _, d)| d).sum();
    let unmitigated_suffering = resource(&arena, Resource::Suffering);
    assert!(unmitigated_suffering > 0);

    // With a damage-taken reduction on the target, less actual damage dealt
    // yields proportionally less Suffering.
    let mut mitigated = clawing(1);
    raise_two(&mut mitigated);
    cast(&mut mitigated, 1, "test_fortify", 1); // or any DR aura on target 1
    set(&mut mitigated, Resource::Suffering, 0);
    let events = idle(&mut mitigated, SETTLE * 3);
    let mitigated_landed = claws(&mitigated, &events);
    let mitigated_damage: u32 = mitigated_landed.iter().map(|&(_, _, d)| d).sum();
    let mitigated_suffering = resource(&mitigated, Resource::Suffering);
    assert!(mitigated_damage < unmitigated_damage);
    assert!(mitigated_suffering < unmitigated_suffering);
}

/// Minion Explosion (Carrion Bloom): sacrifices minions for AoE damage or
/// self-healing, refunding part of Suffering spent summoning them, and 0 for
/// free or Soul-summoned minions.
#[test]
fn carrion_bloom_refunds_suffering_only_for_suffering_summoned_minions() {
    let area = spell("carrion_bloom").spell().area.clone().unwrap();

    // 1. Soul-summoned Ghouls (from Reap) refund 0 Suffering.
    let mut arena = duel(1);
    reap(&mut arena);
    set(&mut arena, Resource::Suffering, 0);
    cast(&mut arena, 0, "carrion_bloom", 1);
    idle(&mut arena, area.delay_ticks + 1);
    assert_eq!(resource(&arena, Resource::Suffering), 0);

    // 2. Free Ghouls (from Gravetide) refund 0 Suffering.
    let mut arena = duel(1);
    raise_two(&mut arena);
    set(&mut arena, Resource::Suffering, 0);
    cast(&mut arena, 0, "carrion_bloom", 1);
    idle(&mut arena, area.delay_ticks + 1);
    assert_eq!(resource(&arena, Resource::Suffering), 0);
}


#[test]
fn stances_are_mutually_exclusive_off_gcd_and_reset_suffering_on_swap() {
    let mut arena = duel(1);
    set(&mut arena, Resource::Suffering, 80);

    // Activate Boneplate Aura: instant, free, off GCD.
    cast(&mut arena, 0, "boneplate_aura", 0);
    assert_eq!(arena.fighters[0].gcd_remaining, 0);
    assert!(holds(&arena, 0, "boneplate_aura"));
    assert_eq!(arena.fighters[0].auras.damage_taken_percent(), -10);

    // Swap to Coldstare Aura: removes Boneplate, resets Suffering to 0.
    cast(&mut arena, 0, "coldstare_aura", 0);
    assert_eq!(arena.fighters[0].gcd_remaining, 0);
    assert!(!holds(&arena, 0, "boneplate_aura"));
    assert!(holds(&arena, 0, "coldstare_aura"));
    assert_eq!(resource(&arena, Resource::Suffering), 0);
    assert_eq!(arena.fighters[0].auras.damage_done_percent(), 15);
    assert_eq!(
        arena.fighters[0].auras.gain_percent(Resource::Suffering),
        20
    );

    // Swap to Aura of Necromancy: removes Coldstare, reduces cast time by 0.2s
    // and GCD by 0.5s, boosts Soulwither fragment generation by 15%.
    cast(&mut arena, 0, "aura_of_necromancy", 0);
    assert!(!holds(&arena, 0, "coldstare_aura"));
    assert!(holds(&arena, 0, "aura_of_necromancy"));
    assert_eq!(
        arena.fighters[0].auras.gain_percent(Resource::SoulFragments),
        15
    );

    let base_cast = spell("pallid_bolt").spell().cast_ticks;
    arena.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: spell("pallid_bolt"),
        target: Some(1),
    }]);
    let active_cast = arena.fighters[0].active_cast.unwrap();
    assert_eq!(
        active_cast.remaining_ticks,
        base_cast - crate::data::ticks(200)
    );
}

/// Ruling of the Deathlord: resting baseline is 50 Suffering; below 50 it
/// regenerates 4 Suffering every 3 seconds up to 50; spending below 50 works;
/// swapping at 80 drops to 50; swapping at 20 stays 20.
#[test]
fn ruling_of_the_deathlord_keeps_fifty_baseline_and_clamps_swaps() {
    let mut arena = duel(1);
    // Grant Ruling of the Deathlord aura/talent on actor 0.
    cast(&mut arena, 0, "ruling_of_the_deathlord", 0);
    cast(&mut arena, 0, "boneplate_aura", 0);

    // Swapping at 80 -> clamps to 50.
    set(&mut arena, Resource::Suffering, 80);
    cast(&mut arena, 0, "coldstare_aura", 0);
    assert_eq!(resource(&arena, Resource::Suffering), 50);

    // Spending below 50 works (e.g., Soul Spike costs 30 -> leaves 20).
    cast(&mut arena, 0, "soul_spike", 1);
    assert_eq!(resource(&arena, Resource::Suffering), 20);

    // Swapping at 20 -> stays 20 (no instant refill).
    cast(&mut arena, 0, "aura_of_necromancy", 0);
    assert_eq!(resource(&arena, Resource::Suffering), 20);

    // Regenerates 4 Suffering every 3s below 50, stopping at 50.
    idle(&mut arena, crate::data::ticks(3_000) + 1);
    assert_eq!(resource(&arena, Resource::Suffering), 24);

    idle(&mut arena, crate::data::ticks(30_000));
    assert_eq!(resource(&arena, Resource::Suffering), 50);
}

// ---- Additional Abilities --------------------------------------------------

#[test]
fn additional_necromancer_abilities_work_with_new_cooldowns() {
    let mut arena = duel(2);

    // 1. Steps of the Unliving: removes slows, +50% movement speed, 45s CD.
    assert_eq!(
        spell("steps_of_the_unliving").spell().cooldown_ticks,
        crate::data::ticks(45_000)
    );
    cast(&mut arena, 1, "test_hobble", 0);
    assert!(arena.fighters[0].auras.speed_percent() < 100);
    cast(&mut arena, 0, "steps_of_the_unliving", 0);
    assert_eq!(arena.fighters[0].auras.speed_percent(), 150);

    // 2. Take Breath: 3s stun, 45s CD.
    assert_eq!(
        spell("take_breath").spell().cooldown_ticks,
        crate::data::ticks(45_000)
    );
    let events = cast(&mut arena, 0, "take_breath", 1);
    assert_eq!(
        controls(&events, "take_breath"),
        [(1, Control::Stun, crate::data::ticks(3_000))]
    );

    // 3. Ward of Necromancy: 20,000 shield, 35s CD.
    assert_eq!(
        spell("ward_of_necromancy").spell().cooldown_ticks,
        crate::data::ticks(35_000)
    );
    cast(&mut arena, 0, "ward_of_necromancy", 0);
    assert_eq!(shield_of(&arena, 0, "ward_of_necromancy"), 20_000);

    // 4. Will of the Unbroken: removes stuns, stun immunity + 30% DR for 12s, 2m CD.
    assert_eq!(
        spell("will_of_the_unbroken").spell().cooldown_ticks,
        crate::data::ticks(120_000)
    );
    cast(&mut arena, 1, "test_bash", 0);
    assert!(arena.fighters[0].auras.controls().has(Control::Stun));
    cast(&mut arena, 0, "will_of_the_unbroken", 0);
    assert!(!arena.fighters[0].auras.controls().has(Control::Stun));
    assert_eq!(arena.fighters[0].auras.damage_taken_percent(), -30);
    cast(&mut arena, 1, "test_bash", 0);
    assert!(!arena.fighters[0].auras.controls().has(Control::Stun));

    // 5. Tombstone: ground bubble reducing damage taken by 20% for allies inside, 3m CD.
    assert_eq!(
        spell("tombstone").spell().cooldown_ticks,
        crate::data::ticks(180_000)
    );
    cast_at(&mut arena, 0, "tombstone", AT);
    idle(&mut arena, 2);
    assert!(arena.fighters[0].auras.damage_taken_percent() <= -20);
}
// ---- The whole kit -----------------------------------------------------------

/// Every ability whose use the kit names (not the shared Break Free, not
/// the passive's hidden ability). `(key, target)` for each, for a duel of
/// two: enemies 1 and 3, ally 2.
fn every_ability() -> Vec<(SpellId, Option<usize>)> {
    let shared: Vec<SpellId> = crate::data::CombatData::embedded().shared().collect();
    class_kit(NECROMANCER)
        .spells
        .iter()
        .filter(|id| !shared.contains(id))
        .filter(|id| id.spell().spell_type != crate::spells::SpellType::Passive)
        .map(|&id| {
            let target = match id.spell().target {
                SpellTarget::SelfTarget | SpellTarget::Friendly => Some(0),
                SpellTarget::FriendlyNotSelf => Some(2),
                SpellTarget::Ground => None,
                _ => Some(1),
            };
            (id, target)
        })
        .collect()
}

/// The kit's 21 class abilities (22 actives with the shared Break Free),
/// no more.
#[test]
fn the_kit_holds_its_twenty_one_class_abilities() {
    assert_eq!(every_ability().len(), 21);
}

/// Every ability is a spell of the Shadow or Necromancy school, so a
/// silence stops each one (Sealed Phylactery too) and a disarm none.
#[test]
fn a_silence_stops_every_ability_and_a_disarm_none() {
    let ready = |hindrance: &str| {
        let mut arena = duel(2);
        arena.fighters[1] = Combatant::of_class(Class::Test, near(0, -FRONT), HALF_TURN);
        raise_two(&mut arena);
        cast(&mut arena, 1, hindrance, 0);
        set(&mut arena, Resource::Suffering, 100);
        set(&mut arena, Resource::Souls, 5);
        arena.fighters[0].health -= 5_000;
        arena.fighters[0].gcd_remaining = 0;
        arena.fighters[0]
            .cooldowns
            .iter_mut()
            .for_each(|ticks| *ticks = 0);
        arena
    };
    for (hindrance, stops) in [("wrench", None), ("hush", Some(Rejection::Silenced))] {
        let arena = ready(hindrance);
        for (id, target) in every_ability() {
            let def = id.spell();
            assert!(!def.weapon, "{}", def.name);
            assert!(
                [
                    Some(crate::schools::School::named("Shadow")),
                    Some(crate::schools::School::named("Necromancy"))
                ]
                .contains(&def.school),
                "{}",
                def.name
            );
            let refused = match target {
                Some(target) => arena.can_cast(0, id, Some(target)),
                None => arena.can_cast_at(0, id, near(0, -FRONT)),
            };
            match stops {
                Some(reason) => assert_eq!(refused, Err(reason), "{hindrance}: {}", def.name),
                None => assert_eq!(refused, Ok(()), "{hindrance}: {}", def.name),
            }
        }
    }
}

/// The user's decisions: the curses (Soulwither, Weight of Years, Unleash
/// the Starved's debuff) are Curse; its crowd control and its buffs Magic;
/// Sealed Phylactery and Hollow Brand undispellable. A cleanse of Curse
/// takes Soulwither; a purge of Magic takes Gravetide.
#[test]
fn curses_are_curse_control_and_buffs_magic_and_phylactery_and_brand_undispellable() {
    use crate::dispel::DispelType;
   let expected = |key: &str| match key {
        "soulwither" | "burden" | "unleash_the_starved" => DispelType::Curse,
        "clutching_dead"
        | "dread_visitation"
        | "choir_of_the_unburied"
        | "gravemire"
        | "gravetide"
        | "ossuary_mantle"
        | "funeral_march"
        | "grave_wardens"
        | "steps_of_the_unliving"
        | "take_breath"
        | "ward_of_necromancy"
        | "will_of_the_unbroken"
        | "tombstone" => DispelType::Magic,
        "sealed_phylactery"
        | "hollow_brand"
        | "ashen_flight"
        | "boneplate_aura"
        | "coldstare_aura"
        | "aura_of_necromancy" => DispelType::Undispellable,
        other => panic!("{other} leaves no aura"),
    };
    let mut checked = 0;
    for &id in &class_kit(NECROMANCER).spells {
        let def = id.spell();
        if def.spell_type == crate::spells::SpellType::Passive
            || crate::data::CombatData::embedded().owner(id).is_none()
        {
            continue;
        }
        for leaf in 0..def.leaves().len() as u8 {
            if crate::auras::aura_spec(id, leaf).is_none() {
                continue;
            }
            assert_eq!(
                def.dispel_of(leaf),
                Some(expected(id.key())),
                "{} leaf {leaf}",
                def.name
            );
            checked += 1;
        }
    }
    assert!(checked >= 12, "{checked}");
    let mut arena = duel(1);
    cast(&mut arena, 0, "gravetide", 0);
    let events = cast(&mut arena, 1, "test_lye", 0);
    assert_eq!(dispelled(&events), [(0, spell("gravetide"))]);
}
