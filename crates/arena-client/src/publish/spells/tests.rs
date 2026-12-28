use arena_sim::TICKS_PER_SECOND;
use arena_sim::arena::{ARENA_HASTE_PERCENTAGE, Arena, ArenaCommand, Combatant, Position};
use arena_sim::classes::Class;
use arena_sim::spells::{SpellId, calculate_gcd_ticks};
use arena_sim::stats::StatPoints;
use bevy::prelude::*;

use crate::practice::Practice;
use crate::publish::spells::{SpellsJson, effective_cooldown, spell_power, write_spells_json};
use crate::publish::units::lockout_school_json;
use crate::test_rounds::PULSE;

/// A lockout of a school greys that school's spells with its timer
/// (ADR 0107); other schools' spells show none.
#[test]
fn a_school_lockout_is_published_on_that_schools_spells() {
    let mut arena = Arena::practice(arena_map::colosseum().layout, 1).unwrap();
    let mut fighters = arena.fighters().to_vec();
    let bolt = SpellId::named("rift_bolt").spell().school.unwrap();
    fighters[0].lockouts.lock(bolt, 60);
    arena = Arena::restore(arena_map::colosseum().layout, 0, fighters, None).unwrap();
    let mut json = String::new();
    write_spells_json(&mut json, &arena, Some(1), TICKS_PER_SECOND as f64);
    let max =
        |key: &str| SpellId::named(key).spell().cooldown_ticks as f64 / TICKS_PER_SECOND as f64;
    let bolt_json = format!(
        r#""rift_bolt":{{"cooldown":0.000,"maxCooldown":{:.3},"lockout":2.000,"#,
        max("rift_bolt")
    );
    assert!(json.contains(&bolt_json), "{json}");
    let mend = format!(
        r#""mend":{{"cooldown":0.000,"maxCooldown":{:.3},"lockout":0.000,"#,
        max("mend")
    );
    assert!(json.contains(&mend), "{json}");
    // Unit frames name the longest lock's school.
    assert_eq!(lockout_school_json(&arena.fighters()[0]), r#""Alchemy""#);
    assert_eq!(lockout_school_json(&arena.fighters()[1]), "null");
}

/// A proc ready to spend (the user's request of 2026-12-21): Arterial
/// Surge's beat marks Vein Hook `proc` (its slot glows) until a cast
/// spends it; no other spell is marked.
#[test]
fn a_ready_proc_marks_its_spell() {
    let classes = [arena_sim::classes::Class::Bloodbinder, Class::Test];
    let mut arena = Arena::seated(arena_map::colosseum().layout, &classes).unwrap();
    let hook = SpellId::named("vein_hook");
    let marked = |arena: &Arena| {
        let mut json = String::new();
        write_spells_json(&mut json, arena, Some(1), TICKS_PER_SECOND as f64);
        let parsed: serde_json::Value = serde_json::from_str(&format!("{{{json}}}")).unwrap();
        parsed
            .as_object()
            .unwrap()
            .iter()
            .filter(|(_, spell)| spell.get("proc") == Some(&serde_json::Value::Bool(true)))
            .map(|(key, _)| key.clone())
            .collect::<Vec<_>>()
    };
    assert!(marked(&arena).is_empty());
    // Within one beat (10 s and a tick) the clock readies it.
    for _ in 0..=10 * TICKS_PER_SECOND + 1 {
        arena.step(&[]);
    }
    assert_eq!(marked(&arena), [hook.key().to_owned()]);
}

/// A charge spent with another held (the user's request of
/// 2026-12-21): the spell is still ready (no cooldown) and publishes
/// the time to the next charge against one charge's cooldown.
#[test]
fn a_charge_coming_back_publishes_its_recharge() {
    let classes = [arena_sim::classes::Class::Bloodbinder, Class::Test];
    let mut arena = Arena::seated(arena_map::colosseum().layout, &classes).unwrap();
    let skin = SpellId::named("coagulant_skin");
    let entry = |arena: &Arena| {
        let mut json = String::new();
        write_spells_json(&mut json, arena, Some(1), TICKS_PER_SECOND as f64);
        let parsed: serde_json::Value = serde_json::from_str(&format!("{{{json}}}")).unwrap();
        parsed[skin.key()].clone()
    };
    assert!(entry(&arena).get("recharge").is_none(), "all charges held");
    arena.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: skin,
        target: Some(0),
    }]);
    arena.step(&[]);
    let spent = entry(&arena);
    assert_eq!(spent["charges"], 1);
    assert_eq!(spent["cooldown"], 0.0, "{spent}");
    let per = f64::from(skin.spell().cooldown_ticks) / TICKS_PER_SECOND as f64;
    let recharge = spent["recharge"].as_f64().unwrap();
    assert!(recharge > 0.0 && recharge < per, "{spent}");
    assert!((spent["maxRecharge"].as_f64().unwrap() - per).abs() < 1e-3);
}

#[test]
fn only_the_players_kit_is_published() {
    let arena = Arena::practice(arena_map::colosseum().layout, 1).unwrap();
    let mut json = String::new();
    write_spells_json(&mut json, &arena, Some(1), TICKS_PER_SECOND as f64);
    let kit = arena.fighters()[0].kit();
    assert!(!kit.is_empty());
    assert!(
        kit.len() < SpellId::all().len(),
        "the test needs spells outside the kit"
    );
    for &spell in SpellId::all() {
        let published = json.contains(&format!(r#""{}":{{"#, spell.key()));
        assert_eq!(published, kit.contains(&spell), "{}: {json}", spell.key());
    }
    // One object per kit spell, nothing else.
    let parsed: serde_json::Value = serde_json::from_str(&format!("{{{json}}}")).unwrap();
    assert_eq!(parsed.as_object().unwrap().len(), kit.len());
    // Blight's power is its damage over time, from the data.
    let blight = SpellId::named("blight").spell();
    assert!(
        json.contains(&format!(
            r#""blight":{{"cooldown":0.000,"maxCooldown":0.000,"lockout":0.000,"status":"Out of range","cost":{},"range":12,"castTime":0.00,"power":{}}}"#,
            blight.cost(arena_sim::classes::Resource::Mana),
            spell_power(blight)
        )),
        "Blight: {json}"
    );
}

/// The spells are worked out again only when what they depend on
/// changes: the sim's state, the target or the tick rate.
#[test]
fn published_spells_follow_the_state_they_depend_on() {
    let layout = arena_map::colosseum().layout;
    let arena = Arena::practice(layout.clone(), 1).unwrap();
    let rate = TICKS_PER_SECOND as f64;
    let fresh = |arena: &Arena, selected: Option<usize>, rate: f64| {
        let mut json = String::new();
        write_spells_json(&mut json, arena, selected, rate);
        json
    };
    let mut cache = SpellsJson::default();
    let mut out = String::new();
    cache.write(&mut out, &arena, Some(1), rate);
    assert_eq!(out, fresh(&arena, Some(1), rate));
    // Unchanged state: the same text again.
    out.clear();
    cache.write(&mut out, &arena, Some(1), rate);
    assert_eq!(out, fresh(&arena, Some(1), rate));
    // A new target, a new tick rate and a changed fighter each show.
    out.clear();
    cache.write(&mut out, &arena, None, rate);
    assert_eq!(out, fresh(&arena, None, rate));
    assert_ne!(
        out,
        fresh(&arena, Some(1), rate),
        "no target reads differently"
    );
    out.clear();
    cache.write(&mut out, &arena, None, rate * 2.0);
    assert_eq!(out, fresh(&arena, None, rate * 2.0));
    let mut fighters = arena.fighters().to_vec();
    let bolt = SpellId::named("rift_bolt").spell().school.unwrap();
    fighters[0].lockouts.lock(bolt, 60);
    let locked = Arena::restore(layout, 0, fighters, None).unwrap();
    out.clear();
    cache.write(&mut out, &locked, None, rate);
    assert_eq!(out, fresh(&locked, None, rate));
    assert_ne!(out, fresh(&arena, None, rate), "the lockout shows");
}

#[test]
fn gcd_sweep_uses_the_gcd_duration_for_every_spell() {
    let gcd = calculate_gcd_ticks(ARENA_HASTE_PERCENTAGE, 100);
    let mut player = Combatant::new(Position { x: 0, z: 0 }, 0);
    player.gcd_remaining = gcd - 5;
    // Each GCD spell reports the same remaining/full pair, so their sweeps match.
    for (spell, own) in [
        (
            SpellId::named(PULSE),
            SpellId::named(PULSE).spell().cooldown_ticks,
        ),
        (
            SpellId::named("rift_bolt"),
            SpellId::named("rift_bolt").spell().cooldown_ticks,
        ),
        (
            SpellId::named("mend"),
            SpellId::named("mend").spell().cooldown_ticks,
        ),
    ] {
        assert_eq!(
            effective_cooldown(&player, spell, own, true, false),
            (gcd - 5, gcd)
        );
    }
    // Off-GCD spells ignore it.
    assert_eq!(
        effective_cooldown(
            &player,
            SpellId::named("quell"),
            SpellId::named("quell").spell().cooldown_ticks,
            false,
            false
        ),
        (0, SpellId::named("quell").spell().cooldown_ticks)
    );
    // A personal cooldown longer than the GCD keeps its own full length.
    player.cooldowns[SpellId::named("mend").index()] =
        SpellId::named("mend").spell().cooldown_ticks - 1;
    assert_eq!(
        effective_cooldown(
            &player,
            SpellId::named("mend"),
            SpellId::named("mend").spell().cooldown_ticks,
            true,
            false
        ),
        (
            SpellId::named("mend").spell().cooldown_ticks - 1,
            SpellId::named("mend").spell().cooldown_ticks
        )
    );
}

/// The GCD sweep and the cast time the page shows are the player's own
/// with its stat points (ADR 0168).
#[test]
fn the_page_shows_the_gcd_and_cast_time_of_the_players_stat_points() {
    let spell = SpellId::named("rift_bolt");
    let shown = |stats: StatPoints| {
        let mut practice = Practice::new(&arena_map::colosseum(), 1);
        practice.set_player_stats(stats);
        let mut json = String::from("{");
        write_spells_json(&mut json, &practice.arena, Some(1), 30.0);
        json.push('}');
        let page: serde_json::Value = serde_json::from_str(&json).unwrap();
        let cast = page[spell.key()]["castTime"].as_f64().unwrap();
        let mut player = practice.arena.fighters()[0].clone();
        player.gcd_remaining = 1;
        let (_, gcd) = effective_cooldown(&player, spell, 0, true, false);
        (cast, gcd)
    };
    let base = f64::from(spell.spell().cast_ticks);
    let (cast, gcd) = shown(StatPoints::NONE);
    assert!((cast - base / 30.0).abs() < 0.006, "{cast}");
    assert_eq!(gcd, calculate_gcd_ticks(ARENA_HASTE_PERCENTAGE, 100));

    let points = arena_sim::data::CombatData::embedded().rules().stats.points as u8;
    let fast = StatPoints {
        cast_speed: points,
        ..StatPoints::NONE
    };
    let rules = arena_sim::data::CombatData::embedded().rules();
    let speed = f64::from(1000 + fast.cast_speed_permille(rules)) / 1000.0;
    let (hasted, hasted_gcd) = shown(fast);
    let expected = (base / speed).ceil() / 30.0;
    assert!((hasted - expected).abs() < 0.006, "{hasted} for {expected}");
    assert!(hasted < cast && hasted_gcd < gcd);
}
