//! Resource systems in matches (ADR 0108): gains from events and from
//! abilities, decay that waits (no gain, out of combat), spend-all
//! finishers, health costs, threshold auras, gain and regeneration
//! modifiers, the beat, and the school rules decided 2026-12-12 (Martial
//! ignores silences, Weapon is never locked, per-effect schools). The melee
//! fixture's resource spells are the subjects; amounts come from the data,
//! so retuning keeps the tests true.

use super::*;
use crate::map::fixture;

/// A match of the melee fixture, `team_size` a side, auto attacks off,
/// standing in a line a little apart (even actors one team, odd the other).
fn fixture_match(team_size: usize) -> Arena {
    let classes = vec![Class::TestMelee; team_size * 2];
    let mut arena = Arena::seated(fixture(), &classes).unwrap();
    arena.set_auto_attacks(false);
    // Exact health in every test (ADR 0191 has its own).
    arena.health_permille = 0;
    for (actor, fighter) in arena.fighters.iter_mut().enumerate() {
        fighter.position = Position {
            x: 45_000,
            z: -30_000 + actor as i32 * 1_200,
        };
    }
    arena
}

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

fn rejected(events: &[ArenaEvent]) -> Option<Rejection> {
    events.iter().find_map(|event| match *event {
        ArenaEvent::Rejected { reason, .. } => Some(reason),
        _ => None,
    })
}

fn idle(arena: &mut Arena, ticks: u32) -> Vec<ArenaEvent> {
    (0..ticks).flat_map(|_| arena.step(&[])).collect()
}

fn slot(resource: Resource) -> usize {
    class_kit(Class::TestMelee).slot(resource).unwrap()
}

fn held(arena: &Arena, actor: usize, resource: Resource) -> u32 {
    arena.fighters[actor].resources.as_slice()[slot(resource)]
}

fn set(arena: &mut Arena, actor: usize, resource: Resource, value: u32) {
    arena.fighters[actor].resources.as_mut_slice()[slot(resource)] = value;
}

fn kit(resource: Resource) -> &'static crate::spells::ResourceKit {
    &class_kit(Class::TestMelee).resources[slot(resource)]
}

fn spell(key: &str) -> SpellId {
    SpellId::named(key)
}

fn holds(arena: &Arena, actor: usize, key: &str) -> bool {
    arena.fighters[actor]
        .auras
        .iter()
        .any(|aura| aura.spell == spell(key))
}

/// The amount of the fixture's single `Damage`/`Heal` per point, or a
/// resource gain, from the data.
fn per_spent(key: &str, leaf: usize) -> u32 {
    spell(key).spell().leaf(leaf).per_spent
}

fn gain_of(key: &str) -> u32 {
    spell(key)
        .spell()
        .leaves()
        .into_iter()
        .find_map(|effect| match *effect {
            SpellEffect::GainResource { amount, .. } => Some(amount),
            _ => None,
        })
        .unwrap()
}

fn hits(events: &[ArenaEvent]) -> Vec<(usize, usize, u32, Source)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit {
                actor,
                target,
                damage,
                source,
                ..
            } => Some((actor, target, damage, source)),
            _ => None,
        })
        .collect()
}

/// The gain rule of `resource` with `trigger`, from the data.
fn rule(resource: Resource, trigger: crate::data::GainTrigger) -> crate::resources::GainRule {
    class_kit(Class::TestMelee)
        .gains
        .iter()
        .find(|rule| rule.slot == slot(resource) && rule.trigger == trigger)
        .unwrap()
        .clone()
}

/// An ability's gain goes to its caster, not its target, and a
/// `ResourceRates` aura scales it (Feast doubles, Sink stops it).
#[test]
fn an_abilitys_gain_is_its_casters_scaled_by_rate_auras() {
    let mut arena = fixture_match(2);
    let gain = gain_of("test_offering");
    // (Each beat cleared first: these spells alternate schools.)
    let offer = |arena: &mut Arena| {
        arena.fighters[0].tempo.beat = None;
        cast(arena, 0, "test_offering", 2);
        arena.fighters[0].health = arena.fighters[0].max_health();
        idle(arena, spell("test_offering").spell().cast_ticks);
    };
    offer(&mut arena);
    assert_eq!(held(&arena, 0, Resource::Momentum), gain);
    assert_eq!(held(&arena, 2, Resource::Momentum), 0, "not its target's");
    // Feast spends it and doubles the next gains.
    set(&mut arena, 0, Resource::Momentum, 20);
    arena.fighters[0].tempo.beat = None;
    cast(&mut arena, 0, "test_feast", 0);
    assert_eq!(held(&arena, 0, Resource::Momentum), 0);
    offer(&mut arena);
    let doubled = crate::auras::rated(gain, crate::auras::clamp_rate(100));
    assert_eq!(doubled, gain * 2);
    assert_eq!(held(&arena, 0, Resource::Momentum), doubled);
    // Sink's -100% with Feast's +100% sums to 0: the base gain.
    cast(&mut arena, 0, "test_sink", 0);
    offer(&mut arena);
    assert_eq!(held(&arena, 0, Resource::Momentum), doubled + gain);
    // Alone, Sink stops gains.
    let mut arena = fixture_match(2);
    cast(&mut arena, 0, "test_sink", 0);
    offer(&mut arena);
    assert_eq!(held(&arena, 0, Resource::Momentum), 0);
}

/// Area hits and landed control grant by their rules: per enemy hit, capped
/// per cast; per unit controlled.
#[test]
fn hits_and_landed_control_grant_by_their_rules() {
    use crate::data::GainTrigger as T;
    let mut arena = fixture_match(3);
    // Three enemies around the target.
    arena.fighters[5].position = Position {
        x: 46_000,
        z: arena.fighters[1].position.z,
    };
    let on_hit = rule(Resource::Momentum, T::OnHit);
    let events = cast(&mut arena, 0, "test_burst", 1);
    let enemies = hits(&events)
        .iter()
        .filter(|&&(actor, _, _, _)| actor == 0)
        .count() as u32;
    assert!(enemies >= 2, "{events:?}");
    let expected = (on_hit.amount * enemies).min(on_hit.max_per_cast.unwrap());
    assert!(expected < on_hit.amount * enemies, "the cap applies");
    assert_eq!(held(&arena, 0, Resource::Momentum), expected);
    // Control landed: per unit stunned.
    let mut arena = fixture_match(1);
    let events = cast(&mut arena, 0, "test_nova", 0);
    let landed = events
        .iter()
        .filter(|event| matches!(event, ArenaEvent::ControlApplied { actor: 0, .. }))
        .count() as u32;
    assert_eq!(landed, 1);
    assert_eq!(
        held(&arena, 0, Resource::Momentum),
        rule(Resource::Momentum, T::OnControlLanded).amount
    );
}

/// A health cost is paid as the cast completes, straight from health
/// (a shield does not take it), never lethal, and becomes Blood through
/// the health-lost rule.
#[test]
fn a_health_cost_is_paid_on_completion_never_lethal_and_absorb_proof() {
    let mut arena = fixture_match(2);
    let cost = spell("test_offering").spell().health_cost;
    let max = arena.fighters[0].max_health();
    assert!(cost > 0);
    // A shield on the caster: the cost goes past it.
    cast(&mut arena, 0, "test_ward", 0);
    let absorb = arena.fighters[0].auras.absorb_total();
    assert!(absorb > 0);
    cast(&mut arena, 0, "test_offering", 2);
    assert_eq!(arena.fighters[0].health, max, "nothing paid at the start");
    let cast_ticks = spell("test_offering").spell().cast_ticks;
    idle(&mut arena, cast_ticks);
    assert_eq!(arena.fighters[0].health, max - cost);
    assert_eq!(arena.fighters[0].auras.absorb_total(), absorb);
    // 1 Blood for each 1% of health lost.
    assert_eq!(held(&arena, 0, Resource::Blood), cost * 100 / max);
    // Never lethal: refused when it would kill.
    arena.fighters[0].health = cost;
    let events = try_cast(&mut arena, 0, "test_offering", 2);
    assert_eq!(rejected(&events), Some(Rejection::NotEnoughResource));
    // And rechecked at completion: health dropping meanwhile stops it.
    arena.fighters[0].health = max;
    cast(&mut arena, 0, "test_offering", 2);
    arena.fighters[0].health = cost;
    let events = idle(&mut arena, cast_ticks);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, ArenaEvent::CastInterrupted { actor: 0, .. })),
        "{events:?}"
    );
    assert_eq!(arena.fighters[0].health, cost);
}

/// A finisher spends all of its resource, at least its minimum, and its
/// damage, bleed, stun and heal grow by each point spent.
#[test]
fn finishers_spend_everything_and_scale_per_point() {
    let mut arena = fixture_match(1);
    let (_, min) = spell("test_sever").spell().spend_all.unwrap();
    set(&mut arena, 0, Resource::Momentum, min - 1);
    let events = try_cast(&mut arena, 0, "test_sever", 1);
    assert_eq!(rejected(&events), Some(Rejection::NotEnoughResource));
    let spent = 60;
    set(&mut arena, 0, Resource::Momentum, spent);
    let events = cast(&mut arena, 0, "test_sever", 1);
    assert_eq!(held(&arena, 0, Resource::Momentum), 0);
    // (Stunned, the target is not the subject of the rest.)
    assert_eq!(
        hits(&events),
        [(
            0,
            1,
            per_spent("test_sever", 0) * spent,
            Source::Spell(spell("test_sever"))
        )]
    );
    // The bleed holds its per-pulse damage, and pulses that much.
    let bleed = arena.fighters[1]
        .auras
        .iter()
        .find(|aura| aura.spell == spell("test_sever"))
        .copied()
        .unwrap();
    assert_eq!(bleed.amount, per_spent("test_sever", 1) * spent);
    let events = idle(&mut arena, 60);
    let pulses: Vec<_> = hits(&events)
        .into_iter()
        .filter(|&(_, _, _, source)| source == Source::Periodic(spell("test_sever")))
        .collect();
    assert!(!pulses.is_empty());
    assert!(
        pulses
            .iter()
            .all(|&(_, _, damage, _)| damage == bleed.amount)
    );
    // A stun longer by the highest step reached (Hiltfall's shape): each
    // step's threshold and the point below it.
    let sever = spell("test_sever").spell();
    let base = sever.leaves()[2].aura_duration().unwrap();
    let stun = sever.leaf(2);
    assert!(stun.has_steps());
    let mut amounts = vec![min];
    for &(at_least, _) in stun.steps.iter().filter(|&&(_, add)| add > 0) {
        amounts.extend([at_least - 1, at_least]);
    }
    let mut lengths = Vec::new();
    for spent in amounts {
        let mut arena = fixture_match(1);
        set(&mut arena, 0, Resource::Momentum, spent);
        let events = cast(&mut arena, 0, "test_sever", 1);
        let expected = base + stun.step_ticks(spent);
        assert!(events.iter().any(|event| matches!(
            *event,
            ArenaEvent::ControlApplied { actor: 0, target: 1, duration_ticks, .. } if duration_ticks == expected
        )), "{spent}: {events:?}");
        lengths.push(expected);
    }
    // Below the first step only the base; each step longer than the last.
    assert_eq!(lengths[0], base);
    assert_eq!(lengths[1], base);
    assert!(lengths.windows(2).all(|pair| pair[0] <= pair[1]));
    assert!(lengths[2] > base && lengths.last() > Some(&lengths[2]));
    assert!(
        crate::auras::aura_spec(spell("test_sever"), 2)
            .unwrap()
            .longest_ticks
            >= *lengths.last().unwrap()
    );
    // A heal of so much a point.
    let mut arena = fixture_match(1);
    arena.fighters[0].health = 10_000;
    set(&mut arena, 0, Resource::Momentum, 30);
    cast(&mut arena, 0, "test_feast", 0);
    assert_eq!(
        arena.fighters[0].health,
        10_000 + per_spent("test_feast", 0) * 30
    );
}

/// Blood waits 8 s without a gain before decaying; Momentum waits until 6 s
/// out of combat, and damage dealt or taken starts the wait over.
#[test]
fn decay_waits_for_no_gain_and_for_out_of_combat() {
    let mut arena = fixture_match(2);
    let blood = kit(Resource::Blood);
    let momentum = kit(Resource::Momentum);
    assert_eq!(blood.decay_when, crate::data::DecayWhen::NoGain);
    assert_eq!(momentum.decay_when, crate::data::DecayWhen::OutOfCombat);
    // A round starts inside every wait.
    assert_eq!(
        arena.fighters[0].tempo.holds[slot(Resource::Blood)],
        blood.decay_after
    );
    // Blood: the offering's gain starts the wait over.
    cast(&mut arena, 0, "test_offering", 2);
    idle(&mut arena, spell("test_offering").spell().cast_ticks);
    let gained = held(&arena, 0, Resource::Blood);
    assert!(gained > 0);
    assert_eq!(
        arena.fighters[0].tempo.holds[slot(Resource::Blood)],
        blood.decay_after - 1
    );
    idle(&mut arena, blood.decay_after - 1);
    assert_eq!(
        held(&arena, 0, Resource::Blood),
        gained,
        "no decay while it waits"
    );
    let every = blood.decay.unwrap().every_ticks;
    idle(&mut arena, every as u32);
    assert_eq!(
        held(&arena, 0, Resource::Blood),
        gained - blood.decay.unwrap().amount
    );
    // Momentum: no decay while in combat.
    let mut arena = fixture_match(1);
    set(&mut arena, 0, Resource::Momentum, 50);
    idle(&mut arena, momentum.decay_after - 30);
    cast(&mut arena, 1, "pulse", 0);
    idle(&mut arena, momentum.decay_after - 1);
    assert_eq!(
        held(&arena, 0, Resource::Momentum),
        50,
        "damage taken holds it"
    );
    idle(&mut arena, 31);
    assert!(held(&arena, 0, Resource::Momentum) < 50);
    // Dealing damage holds it too.
    let mut arena = fixture_match(1);
    set(&mut arena, 0, Resource::Momentum, 50);
    idle(&mut arena, momentum.decay_after - 30);
    cast(&mut arena, 0, "pulse", 1);
    idle(&mut arena, momentum.decay_after - 1);
    assert_eq!(held(&arena, 0, Resource::Momentum), 50);
    // A paused decay waits too.
    let mut arena = fixture_match(1);
    set(&mut arena, 0, Resource::Momentum, 50);
    arena.fighters[0].tempo.holds = [0; crate::spells::MAX_RESOURCES];
    cast(&mut arena, 0, "test_sink", 0);
    idle(&mut arena, 90);
    assert_eq!(held(&arena, 0, Resource::Momentum), 50);
}

/// Sink halves Mana regeneration.
#[test]
fn a_regen_modifier_scales_regeneration() {
    let mut arena = fixture_match(1);
    let mana = kit(Resource::Mana);
    let regen = mana.regen.unwrap();
    set(&mut arena, 0, Resource::Mana, 0);
    set(&mut arena, 1, Resource::Mana, 0);
    cast(&mut arena, 0, "test_sink", 0);
    set(&mut arena, 0, Resource::Mana, 0);
    set(&mut arena, 1, Resource::Mana, 0);
    let ticks = regen.every_ticks as u32 * 20;
    idle(&mut arena, ticks);
    let full = held(&arena, 1, Resource::Mana);
    assert_eq!(full, regen.amount * 20);
    assert_eq!(
        held(&arena, 0, Resource::Mana),
        20 * crate::auras::rated(regen.amount, -50)
    );
}

/// Blood at its threshold puts the passive's auras on, which stay while it
/// holds (a damage bonus and a pulse that never kills) and come off below.
#[test]
fn a_threshold_holds_its_auras_and_its_pulse_never_kills() {
    let mut arena = fixture_match(1);
    let threshold = class_kit(Class::TestMelee).thresholds[0];
    set(&mut arena, 0, Resource::Blood, threshold.at_least - 1);
    idle(&mut arena, 2);
    assert!(!holds(&arena, 0, "test_brimming"));
    set(&mut arena, 0, Resource::Blood, threshold.at_least + 10);
    let events = idle(&mut arena, 1);
    assert!(events.iter().any(|event| matches!(
        *event,
        ArenaEvent::AuraApplied { target: 0, spell, .. } if spell == threshold.spell
    )));
    assert_eq!(
        arena.fighters[0]
            .auras
            .iter()
            .filter(|aura| aura.spell == threshold.spell)
            .count(),
        spell("test_brimming").spell().leaves().len()
    );
    // It outlasts its own duration while held, pulsing, never below 1.
    arena.fighters[0].health = 2;
    // Blood kept from decaying meanwhile (its wait starts over).
    arena.fighters[0].tempo.holds = Tempo::start(Class::TestMelee).holds;
    let events = idle(&mut arena, 120);
    assert!(holds(&arena, 0, "test_brimming"));
    assert_eq!(arena.fighters[0].health, 1);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::AuraRemoved { target: 0, .. })),
        "{events:?}"
    );
    // Below the threshold it comes off.
    set(&mut arena, 0, Resource::Blood, 0);
    let events = idle(&mut arena, 1);
    assert!(!holds(&arena, 0, "test_brimming"));
    assert!(events.iter().any(|event| matches!(
        *event,
        ArenaEvent::AuraRemoved { target: 0, spell, reason: AuraRemoval::Expired, .. } if spell == threshold.spell
    )));
}

/// A spell of another school completed within the window is on the beat;
/// off-GCD spells neither trigger nor reset it; it runs out; an interrupt
/// breaks it. Test Cone is Martial, Pulse Alchemy.
#[test]
fn the_beat_rewards_alternating_schools_within_its_window() {
    use crate::data::GainTrigger as T;
    let mut arena = fixture_match(1);
    let beat = rule(Resource::Momentum, T::OnBeat);
    let martial = spell("test_cone").spell().school;
    assert_ne!(martial, spell("pulse").spell().school);
    cast(&mut arena, 0, "test_cone", 0);
    assert_eq!(
        arena.fighters[0].tempo.beat.map(|beat| beat.school),
        martial
    );
    // Off the GCD: no beat, no reset.
    cast(&mut arena, 0, "test_kick", 1);
    assert_eq!(
        arena.fighters[0].tempo.beat.map(|beat| beat.school),
        martial
    );
    assert_eq!(held(&arena, 0, Resource::Momentum), 0);
    cast(&mut arena, 0, "pulse", 1);
    assert_eq!(held(&arena, 0, Resource::Momentum), beat.amount);
    // The same school again: no beat.
    cast(&mut arena, 0, "pulse", 1);
    assert_eq!(held(&arena, 0, Resource::Momentum), beat.amount);
    // Exactly `window` ticks later is still in time.
    idle(&mut arena, beat.window - 1);
    cast(&mut arena, 0, "test_cone", 0);
    assert_eq!(held(&arena, 0, Resource::Momentum), 2 * beat.amount);
    // A tick later is too late: the beat ran out.
    idle(&mut arena, beat.window);
    assert_eq!(arena.fighters[0].tempo.beat, None);
    cast(&mut arena, 0, "pulse", 1);
    assert_eq!(held(&arena, 0, Resource::Momentum), 2 * beat.amount);
    // An interrupt breaks it.
    cast(&mut arena, 0, "rift_bolt", 1);
    assert!(arena.fighters[0].tempo.beat.is_some());
    cast(&mut arena, 1, "quell", 0);
    assert_eq!(arena.fighters[0].tempo.beat, None);
}

/// Martial abilities ignore silences (decided 2026-12-12); other schools
/// do not.
#[test]
fn a_silence_never_stops_martial_abilities() {
    let mut arena = fixture_match(1);
    assert!(spell("test_cone").spell().school.unwrap().silence_exempt());
    assert!(!spell("pulse").spell().school.unwrap().silence_exempt());
    // The test class's silence, on the fixture (not in its kit).
    arena.fighters[0].auras.apply(Aura {
        spell: spell("hush"),
        effect: 0,
        caster: 1,
        remaining_ticks: 60,
        amount: 0,
    });
    let events = try_cast(&mut arena, 0, "pulse", 1);
    assert_eq!(rejected(&events), Some(Rejection::Silenced));
    cast(&mut arena, 0, "test_cone", 0);
    cast(&mut arena, 0, "test_kick", 1);
}

/// An interrupt of a Weapon cast stops it but locks nothing (decided
/// 2026-12-12); Crucible's two effects each keep their own school: the
/// Physical blow is parried, the Radiant hit is not.
#[test]
fn weapon_casts_are_never_locked_and_effects_keep_their_own_school() {
    let mut arena = fixture_match(1);
    let crucible = spell("test_crucible").spell();
    assert!(!crucible.school.unwrap().lockable());
    assert!(crucible.leaf(0).weapon && !crucible.leaf(1).weapon);
    assert_ne!(crucible.leaf(1).school, crucible.school);
    cast(&mut arena, 0, "test_crucible", 1);
    let events = cast(&mut arena, 1, "quell", 0);
    assert!(events.iter().any(|event| matches!(
        *event,
        ArenaEvent::CastInterrupted {
            actor: 0,
            reason: InterruptReason::Interrupted,
            ..
        }
    )));
    assert!(arena.fighters[0].lockouts.is_empty());
    // At once castable again.
    cast(&mut arena, 0, "test_crucible", 1);
    // Parried: the blow; landed: the Radiant hit.
    let mut arena = fixture_match(1);
    arena.fighters[1].facing = 0;
    cast(&mut arena, 1, "test_guard", 1);
    cast(&mut arena, 0, "test_crucible", 1);
    let events = idle(&mut arena, crucible.cast_ticks);
    let parried = events
        .iter()
        .filter(|event| matches!(event, ArenaEvent::Parried { actor: 0, .. }))
        .count();
    assert_eq!(parried, 1, "{events:?}");
    let landed: Vec<_> = hits(&events)
        .into_iter()
        .filter(|&(actor, _, _, source)| {
            actor == 0 && source == Source::Spell(spell("test_crucible"))
        })
        .collect();
    assert_eq!(landed.len(), 1, "{events:?}");
    // A weapon blow is judged by its weapon effect: the parried blow is
    // none, though its Radiant hit landed; unparried, it is one.
    let taken = class_kit(Class::TestMelee)
        .gains
        .iter()
        .find(|rule| rule.trigger == crate::data::GainTrigger::OnWeaponBlowTaken)
        .expect("the fixture gains from weapon blows taken");
    assert_eq!(taken.slot, slot(Resource::Momentum));
    assert_eq!(held(&arena, 1, Resource::Momentum), 0);
    let mut arena = fixture_match(1);
    cast(&mut arena, 0, "test_crucible", 1);
    idle(&mut arena, crucible.cast_ticks);
    assert_eq!(held(&arena, 1, Resource::Momentum), taken.amount);
}

/// The Gladiator's rule: an enemy's swing that strikes grants Momentum; a
/// parried one does not.
#[test]
fn enemy_swings_that_strike_grant_by_their_rule() {
    let rule = class_kit(Class::TestMelee)
        .gains
        .iter()
        .find(|rule| rule.trigger == crate::data::GainTrigger::OnSwingTaken)
        .expect("the fixture gains from swings taken");
    assert_eq!(rule.slot, slot(Resource::Momentum));
    let swings = |events: &[ArenaEvent], by: usize| {
        events
            .iter()
            .filter(|event| {
                matches!(event, ArenaEvent::Hit { actor, source: Source::AutoAttack, .. } if *actor == by)
            })
            .count() as u32
    };
    let mut arena = fixture_match(1);
    arena.set_auto_attacks(true);
    for actor in [0, 1] {
        arena.fighters[actor].engaged = crate::auto_attacks::on(1 - actor);
        turn_to(&mut arena, actor, 1 - actor);
    }
    let events = idle(&mut arena, 40);
    let (by_0, by_1) = (swings(&events, 0), swings(&events, 1));
    assert!(by_0 > 0 && by_1 > 0, "{events:?}");
    assert_eq!(held(&arena, 0, Resource::Momentum), by_1 * rule.amount);
    assert_eq!(held(&arena, 1, Resource::Momentum), by_0 * rule.amount);
    // Parried swings strike nothing.
    let mut arena = fixture_match(1);
    arena.fighters[1].facing = 0;
    cast(&mut arena, 1, "test_guard", 1);
    arena.set_auto_attacks(true);
    arena.fighters[0].engaged = crate::auto_attacks::on(1);
    turn_to(&mut arena, 0, 1);
    let events = idle(&mut arena, 10);
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::Parried {
            actor: 0,
            target: 1,
            source: Source::AutoAttack
        }
    )));
    assert_eq!(swings(&events, 0), 0);
    assert_eq!(held(&arena, 1, Resource::Momentum), 0);
}

/// Soulwither under Gravetide's shape: a rule for every second pulse
/// without an aura (`unless_aura`) and one for every pulse with it
/// (`while_aura`).
#[test]
fn pulse_gains_split_by_the_fighters_own_aura() {
    let venom = spell("test_venom");
    let command = spell("test_command");
    let gains = &class_kit(Class::TestMelee).gains;
    let every_second = gains
        .iter()
        .find(|rule| rule.unless_aura == Some(command))
        .unwrap();
    let every = gains
        .iter()
        .find(|rule| rule.while_aura == Some(command))
        .unwrap();
    assert_eq!(every_second.slot, slot(Resource::Blood));
    let (pulses, interval) = match crate::auras::aura_spec(venom, 0).unwrap() {
        crate::auras::AuraSpec {
            duration_ticks,
            effect: crate::auras::AuraEffect::DamageOverTime { interval, .. },
            ..
        } => (duration_ticks / interval, interval),
        _ => unreachable!(),
    };
    assert!(pulses >= 4);
    let run = |commanded: bool| {
        let mut arena = fixture_match(1);
        if commanded {
            cast(&mut arena, 0, "test_command", 0);
        }
        cast(&mut arena, 0, "test_venom", 1);
        let mut events = Vec::new();
        for _ in 0..=pulses {
            // Kept up for every pulse.
            if commanded {
                events.extend(cast(&mut arena, 0, "test_command", 0));
            }
            events.extend(idle(&mut arena, interval - 1));
        }
        let ticks = events
            .iter()
            .filter(|event| {
                matches!(event, ArenaEvent::Hit { source: Source::Periodic(of), .. } if *of == venom)
            })
            .count() as u32;
        assert_eq!(ticks, pulses);
        held(&arena, 0, Resource::Blood)
    };
    let every_pulse = every_second.every_pulse.unwrap();
    assert_eq!(run(false), pulses / every_pulse * every_second.amount);
    assert_eq!(run(true), pulses * every.amount);
}

/// The tempo is authoritative state: restores refuse holds and beats the
/// rules could not hold, and a replay of the same commands ends in the
/// same state.
#[test]
fn tempo_restores_validly_and_replays_exactly() {
    let arena = fixture_match(1);
    let mut bad = arena.fighters.clone();
    bad[0].tempo.holds[slot(Resource::Mana)] = 5;
    assert!(
        Arena::restore(fixture(), 0, bad, None).is_none(),
        "Mana never waits"
    );
    let mut bad = arena.fighters.clone();
    bad[0].tempo.holds[slot(Resource::Blood)] = kit(Resource::Blood).decay_after + 1;
    assert!(Arena::restore(fixture(), 0, bad, None).is_none());
    let mut bad = arena.fighters.clone();
    bad[0].tempo.beat = Some(crate::resources::Beat {
        school: spell("test_cone").spell().school.unwrap(),
        ticks_left: class_kit(Class::TestMelee).beat_window + 1,
    });
    assert!(Arena::restore(fixture(), 0, bad, None).is_none());
    let mut good = arena.fighters.clone();
    good[0].tempo.beat = Some(crate::resources::Beat {
        school: spell("test_cone").spell().school.unwrap(),
        ticks_left: 3,
    });
    assert!(Arena::restore(fixture(), 0, good, None).is_some());
    // A replay.
    let run = || {
        let mut arena = fixture_match(2);
        set(&mut arena, 0, Resource::Momentum, 70);
        cast(&mut arena, 0, "test_cone", 0);
        cast(&mut arena, 0, "pulse", 1);
        cast(&mut arena, 0, "test_sever", 1);
        cast(&mut arena, 0, "test_offering", 2);
        idle(&mut arena, 200);
        arena.state_hash()
    };
    assert_eq!(run(), run());
}
