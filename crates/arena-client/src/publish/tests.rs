use arena_sim::TICKS_PER_SECOND;
use arena_sim::arena::{Arena, ArenaCommand};
use arena_sim::spells::SpellId;
use bevy::prelude::*;

use crate::network;
use crate::practice::Practice;
use crate::publish::spells::write_spells_json;
use crate::publish::{
    combat_state_json, page_tick_rate, write_player_head_json, write_scoreboard_json,
};
use crate::test_rounds::{PULSE, cast_once, rites_practice};

#[test]
fn page_timers_follow_the_measured_server_rate() {
    assert_eq!(page_tick_rate(None), TICKS_PER_SECOND as f64);
    let session = network::Session::default();
    assert_eq!(page_tick_rate(Some(&session)), session.tick_rate());
    // A server handing out 27 ticks a real second: a 12 s cooldown
    // (360 ticks) takes 13.333 real seconds, and the page is told so.
    let mut arena = Arena::practice(arena_map::colosseum().layout, 1).unwrap();
    arena.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: SpellId::named("quicken"),
        target: Some(0),
    }]);
    let ticks = arena.fighters()[0].cooldown_remaining(SpellId::named("quicken"));
    assert!(ticks > 0, "Quicken went on cooldown");
    let mut json = String::new();
    write_spells_json(&mut json, &arena, Some(1), 27.0);
    let quicken = format!(
        r#""quicken":{{"cooldown":{:.3},"maxCooldown":{:.3},"#,
        ticks as f64 / 27.0,
        SpellId::named("quicken").definition().cooldown_ticks as f64 / 27.0,
    );
    assert!(json.contains(&quicken), "{json}");
}

#[test]
fn scoreboard_json_serializes_null_and_local_actor_entries() {
    use arena_protocol::FighterScore;

    let mut none_json = String::new();
    write_scoreboard_json(&mut none_json, None);
    assert_eq!(none_json, "null");

    let scores = [
        FighterScore {
            damage_done: 140,
            damage_taken: 50,
            healing_done: 30,
            healing_received: 30,
            killing_blows: 1,
        },
        FighterScore {
            damage_done: 50,
            damage_taken: 140,
            healing_done: 0,
            healing_received: 0,
            killing_blows: 0,
        },
    ];
    let mut json = String::new();
    write_scoreboard_json(&mut json, Some(&scores));
    assert_eq!(
        json,
        r#"[{"actor":0,"tag":"Player","damageDone":140,"damageTaken":50,"healingDone":30,"healingReceived":30,"killingBlows":1},{"actor":1,"tag":"Opponent1","damageDone":50,"damageTaken":140,"healingDone":0,"healingReceived":0,"killingBlows":0}]"#
    );
}

#[test]
fn the_snapshot_says_whether_the_player_is_in_combat() {
    let head = |practice: &Practice| {
        let mut json = String::new();
        write_player_head_json(&mut json, &practice.arena, practice.frames);
        json
    };
    let practice = rites_practice();
    assert!(head(&practice).contains(r#""inCombat":false,"#));
    let app = cast_once(practice, PULSE, Some(3));
    let practice = app.world().resource::<Practice>();
    assert!(practice.arena.fighters()[3].health < practice.arena.fighters()[3].max_health());
    assert!(head(practice).contains(r#""inCombat":true,"#));
}

#[test]
fn every_unit_says_whether_it_is_in_combat_unless_it_is_hidden() {
    let states = |practice: &Practice| {
        (0..4)
            .map(|actor| combat_state_json(practice, actor))
            .collect::<Vec<_>>()
    };
    assert_eq!(states(&rites_practice()), ["false"; 4]);
    // The player strikes the far enemy (actor 3): both fight, their
    // teammates do not.
    let mut app = cast_once(rites_practice(), PULSE, Some(3));
    let mut practice = app.world_mut().resource_mut::<Practice>();
    assert_eq!(states(&practice), ["true", "false", "false", "true"]);
    // Hidden in stealth (ADR 0112), it says nothing, fighting or not.
    practice.hidden = vec![false, true, false, true];
    assert!(practice.arena.fighters()[3].tempo.in_combat());
    assert_eq!(states(&practice), ["true", "null", "false", "null"]);
    // Nor does an actor there is not.
    assert_eq!(combat_state_json(&practice, 99), "null");
}
