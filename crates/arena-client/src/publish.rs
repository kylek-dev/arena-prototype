//! The state the page is told every frame, as JSON.
pub(crate) mod spells;
#[cfg(test)]
mod tests;
pub(crate) mod units;

use arena_sim::TICKS_PER_SECOND;
use arena_sim::arena::{Arena, attack_cooldown, attack_damage, attack_range};
use arena_sim::spells::SpellId;
use bevy::prelude::*;

use crate::active_map::ActiveMap;
use crate::fighters::{FighterVisual, MAX_ACTORS, world};
use crate::network::receive::Net;
use crate::orbit::{Orbit, SpectatorCamera};
use crate::practice::Practice;
use crate::publish::spells::{SpellsJson, attack_status};
use crate::publish::units::{
    lockout_school_json, primary_resource, primary_resource_max, resource_kinds_json,
    write_active_cast_json, write_buffered_cast_json, write_cast_target_json, write_dr_json,
    write_fighter_auras_json, write_resources_json, write_summons_json,
};
use crate::targeting::{unit_tag_str, unit_tags};
use crate::{
    cast_ends, character, character_animation, combat_log, hover, map_package, nameplates, network,
    platform, prism, render_counts, startup, stations, stature,
};

/// Whether `actor` is in combat (ADR 0112), as the page may show it (ADR
/// 0202): `null` for a unit hidden from this player in stealth. Its hidden
/// form still carries the combat timer (resources are predicted from it),
/// but no frame says of an unseen enemy whether it is fighting.
fn combat_state_json(practice: &Practice, actor: usize) -> &'static str {
    match practice.arena.fighters().get(actor) {
        Some(fighter) if !practice.hidden(actor) => {
            if fighter.tempo.in_combat() {
                "true"
            } else {
                "false"
            }
        }
        _ => "null",
    }
}

/// The snapshot's tick and frame count, and the player's object up to its
/// `"resources"` key: the local player (actor 0), with `inCombat` from
/// the rules' combat timer (ADR 0112) for the page's rites.
fn write_player_head_json(json: &mut String, arena: &Arena, frames: u32) {
    use std::fmt::Write;
    let player = &arena.fighters()[0];
    let _ = write!(
        json,
        r#","tick":{},"frames":{},"player":{{"class":{},"x":{},"z":{},"health":{},"resource":{},"gcdRemaining":{},"lockoutRemaining":{},"lockoutSchool":{},"inCombat":{},"resources":"#,
        arena.tick(),
        frames,
        player.class.index(),
        player.position.x,
        player.position.z,
        player.health,
        primary_resource(player),
        player.gcd_remaining,
        player.lockouts.longest(),
        lockout_school_json(player),
        player.tempo.in_combat(),
    );
}
#[allow(clippy::too_many_arguments)]
pub(crate) fn publish(
    practice: Res<Practice>,
    startup: Res<startup::State>,
    map: Res<ActiveMap>,
    orbit: Res<Orbit>,
    spec_cam: Res<SpectatorCamera>,
    net: Option<Res<Net>>,
    (character, statures): (Res<character::CharacterModel>, Res<stature::Statures>),
    cameras: Query<(&Camera, &GlobalTransform)>,
    visuals: Query<(&FighterVisual, &GlobalTransform)>,
    bodies: Query<&character_animation::Controller>,
    mut cached_blockers: Local<Option<Vec<prism::Prism>>>,
    mut json: Local<String>,
    mut spells: Local<SpellsJson>,
    counts: EngineCounts,
    sensed: Option<Res<stations::Sensed>>,
) {
    use std::fmt::Write;
    let spectating = net
        .as_ref()
        .and_then(|net| net.session.as_ref())
        .is_some_and(network::Session::is_spectator);
    let fighters = practice.arena.fighters();
    // A hub world (ADR 0057): tags by team, vacant slots left out.
    let in_world = !practice.arena.slots().is_empty();
    let tags = unit_tags(&practice.arena);
    let player = &fighters[0];
    let target = &fighters[1];
    let selected_target = &fighters[practice.selected.unwrap_or(1)];
    let distance =
        (player.position.distance_squared(selected_target.position) as f64).sqrt() / 1000.0;
    let rate = page_tick_rate(net.as_ref().and_then(|net| net.session.as_ref()));
    let cooldown = player
        .cooldown_remaining(SpellId::attack())
        .max(player.gcd_remaining) as f64
        / rate;
    let attack_status = attack_status(&practice.arena, practice.selected.unwrap_or(1));
    let camera_view = cameras.single().ok();
    let screen = camera_view
        .and_then(|(camera, transform)| {
            camera
                .world_to_viewport(transform, world(target.position) + Vec3::Y)
                .ok()
        })
        .unwrap_or(Vec2::splat(-1.0));
    let mut visual_positions = [None::<Vec3>; MAX_ACTORS];
    for (unit, transform) in &visuals {
        if unit.0 < fighters.len() && unit.0 < visual_positions.len() && practice.shows(unit.0) {
            visual_positions[unit.0] = Some(transform.translation());
        }
    }
    if map.is_changed() {
        *cached_blockers = None;
    }
    let hovered = platform::read_hover()
        .and_then(|cursor| {
            camera_view
                .and_then(|(camera, transform)| camera.viewport_to_world(transform, cursor).ok())
        })
        .and_then(|ray| {
            let open: Vec<prism::Prism> = Vec::new();
            let blockers: &[prism::Prism] = if in_world {
                &open
            } else {
                cached_blockers.get_or_insert_with(|| hover::pillar_blockers(&map.0))
            };
            hover::pick(
                ray,
                visual_positions
                    .iter()
                    .enumerate()
                    .filter_map(|(id, pos)| pos.map(|p| (id, p, statures.factor(id)))),
                blockers,
            )
        });

    json.clear();
    let _ = write!(
        json,
        r#"{{"startup":{},"spectating":{},"hub":{},"spectatorFollow":"#,
        startup.json(),
        spectating,
        in_world,
    );
    match spec_cam
        .follow
        .filter(|&a| spectating && a < fighters.len())
    {
        Some(actor) => {
            let _ = write!(json, "{actor}");
        }
        None => json.push_str("null"),
    }
    // A world has no team size; the page lays its frames out as for 3v3.
    let _ = write!(
        json,
        r#","teamSize":{},"selectedActor":"#,
        // Players only: summons follow them (ADR 0110).
        if in_world {
            3
        } else {
            arena_sim::arena::seats_of(fighters) / 2
        },
    );
    match practice.selected {
        Some(actor) => {
            let _ = write!(json, "{actor}");
        }
        None => json.push_str("null"),
    }
    write_aiming_json(&mut json, &practice);
    json.push_str(r#","roster":["#);
    let mut first_unit = true;
    for (actor, fighter) in fighters.iter().enumerate() {
        // Players only: summons have their own list (ADR 0111).
        if tags[actor].is_empty() || fighter.unit.is_some() {
            continue;
        }
        if !first_unit {
            json.push(',');
        }
        first_unit = false;
        let _ = write!(
            json,
            r#"{{"actor":{},"tag":"{}","class":{},"x":{},"z":{},"health":{},"resource":{},"gcdRemaining":{},"lockoutRemaining":{},"lockoutSchool":{},"resources":"#,
            actor,
            tags[actor],
            // The page sizes and checks each unit by its own class (ADR 0095).
            fighter.class.index(),
            // Ground position (mm), for the page's tab targeting cone.
            fighter.position.x,
            fighter.position.z,
            fighter.health,
            primary_resource(fighter),
            fighter.gcd_remaining,
            fighter.lockouts.longest(),
            lockout_school_json(fighter),
        );
        write_resources_json(&mut json, fighter);
        json.push_str(r#","cast":"#);
        write_active_cast_json(&mut json, fighter.active_cast);
        write_cast_target_json(&mut json, fighter.active_cast);
        json.push_str(r#","dr":"#);
        write_dr_json(&mut json, &fighter.diminishing, rate);
        json.push_str(r#","auras":"#);
        write_fighter_auras_json(&mut json, fighter, actor, &tags);
        let _ = write!(
            json,
            r#","inCombat":{}"#,
            combat_state_json(&practice, actor)
        );
        // Network matches say whether each player is attached.
        if let Some(connected) = practice
            .connected
            .as_ref()
            .and_then(|connected| connected.get(actor))
        {
            let _ = write!(json, r#","connected":{connected}"#);
        }
        // A hub world's healing dummy (ADR 0075 amended): friendly, named
        // apart from the players.
        if practice
            .arena
            .slots()
            .get(actor)
            .is_some_and(|slot| slot.occupant == arena_sim::arena::Occupant::HealingDummy)
        {
            json.push_str(r#","healingDummy":true"#);
        }
        // A hub world's tank dummy (the user's request of 2026-12-21): a
        // training enemy that hits back, named apart from the others.
        if practice
            .arena
            .slots()
            .get(actor)
            .is_some_and(|slot| slot.occupant == arena_sim::arena::Occupant::TankDummy)
        {
            json.push_str(r#","tankDummy":true"#);
        }
        // The Proving Ground's own names (ADR 0194).
        if let Some(name) = practice.zone.as_ref().and_then(|zone| zone.name(actor)) {
            let _ = write!(json, r#","label":"{name}""#);
        }
        if practice.zone.as_ref().is_some_and(|zone| zone.quiet(actor)) {
            json.push_str(r#","quiet":true"#);
        }
        // Stealth (ADR 0112): a unit hidden from this player (no plate, no
        // place: its frame shows it unseen), and a stealthed one it sees.
        if practice.hidden(actor) {
            json.push_str(r#","hidden":true"#);
        } else if arena_sim::stealth::is_stealthed(&fighter.auras) {
            json.push_str(r#","stealthed":true"#);
        }
        json.push('}');
    }
    json.push(']');
    // A hub world's pets too (ADR 0110 amended, 2026-12-15).
    write_summons_json(&mut json, &practice.arena, &tags);
    write_player_head_json(&mut json, &practice.arena, practice.frames);
    write_resources_json(&mut json, player);
    json.push_str(r#","cast":"#);
    write_active_cast_json(&mut json, player.active_cast);
    json.push_str(r#","auras":"#);
    write_fighter_auras_json(&mut json, player, 0, &tags);
    json.push_str(r#","buffered":"#);
    write_buffered_cast_json(&mut json, player.buffered_cast);
    let _ = write!(
        json,
        r#","yaw":{}}},"target":{{"class":{},"x":{},"z":{},"health":{},"resource":{},"gcdRemaining":{},"lockoutRemaining":{},"lockoutSchool":{},"resources":"#,
        practice.facing,
        target.class.index(),
        target.position.x,
        target.position.z,
        target.health,
        primary_resource(target),
        target.gcd_remaining,
        target.lockouts.longest(),
        lockout_school_json(target),
    );
    write_resources_json(&mut json, target);
    json.push_str(r#","cast":"#);
    write_active_cast_json(&mut json, target.active_cast);
    json.push_str(r#","auras":"#);
    write_fighter_auras_json(&mut json, target, 1, &tags);
    let _ = write!(
        json,
        r#","screenX":{},"screenY":{}}},"selected":{},"selectedPlayer":{},"hoveredUnit":"#,
        screen.x,
        screen.y,
        practice.selected.is_some(),
        practice.selected == Some(0),
    );
    match hovered {
        Some(actor) if !tags[actor].is_empty() => {
            let _ = write!(json, r#""{}""#, tags[actor]);
        }
        _ => json.push_str("null"),
    }
    if let Some(sensed) = sensed.filter(|_| in_world) {
        let _ = write!(
            json,
            r#","station":{}"#,
            sensed.json(hovered.is_some_and(|unit| unit != 0), camera_view)
        );
    }
    let _ = write!(
        json,
        r#","facingAway":{},"distance":{:.2},"range":{},"cooldown":{:.3},"attackStatus":"{}","feedback":"{}","won":{},"roundResult":{},"scoreboard":"#,
        practice.arena.swing_faces_away(0),
        distance,
        attack_range() / 1000,
        cooldown,
        attack_status,
        practice.feedback,
        practice.arena.result().is_some(),
        round_result_json(practice.arena.result()),
    );
    write_scoreboard_json(&mut json, practice.scoreboard.as_deref());
    // Where the player stands and how it is drawn (ADR 0141): rule height
    // and the surface under it (mm), the drawn feet (m), the clip.
    let _ = write!(
        json,
        r#","feet":{{"height":{},"velocity":{},"ground":{},"predicted":{},"drawnY":{},"clip":"{:?}"}}"#,
        player.height,
        player.vertical_velocity,
        practice.arena.ground_under(0),
        net.as_ref()
            .and_then(|net| net.session.as_ref())
            .and_then(network::Session::predicted)
            .map_or(-1, |own| own.height),
        visual_positions[0].map_or(-1.0, |at| at.y),
        bodies
            .iter()
            .find(|body| body.actor() == 0)
            .and_then(character_animation::Controller::clip),
    );
    let _ = write!(
        json,
        r#","maxRoundTicks":{},"preparationTicks":{},"tickRate":{},"camera":{{"yaw":{},"pitch":{},"distance":{}}},"character":{{"status":"{}","meshes":{},"animated":true}},"maxHealth":{},"maxResource":{},"resourceKinds":{},"pulse":{{"damage":{},"range":{},"cooldown":{}}},"spells":{{"#,
        practice.arena.max_round_ticks(),
        practice.arena.preparation_ticks(),
        rate,
        orbit.yaw,
        orbit.pitch,
        orbit.distance,
        character.status(),
        character.meshes,
        // The page's bars are sized for the player's own class (ADR 0095).
        player.max_health(),
        primary_resource_max(player.class),
        resource_kinds_json(player.class),
        attack_damage(),
        attack_range() / 1000,
        attack_cooldown() as f64 / TICKS_PER_SECOND as f64,
    );
    spells.write(&mut json, &practice.arena, practice.selected, rate);
    json.push_str(r#"},"nameplates":["#);
    // In player mode actor 0 is the local player and excluded; spectators see all fighters.
    if let Some((camera, view)) = camera_view {
        let mut first = true;
        let skip = usize::from(!spectating);
        for (actor, pos) in visual_positions.iter().enumerate().skip(skip) {
            let Some(pos) = *pos else {
                continue;
            };
            // No plate for a unit the page has no tag for (a summon).
            if tags[actor].is_empty() {
                continue;
            }
            let Some(point) = nameplates::anchor(camera, view, pos, statures.factor(actor)) else {
                continue;
            };
            let metre = nameplates::metre(camera, view, pos, statures.factor(actor)).unwrap_or(0.0);
            if !first {
                json.push(',');
            }
            first = false;
            let _ = write!(
                json,
                r#"{{"tag":"{}","x":{},"y":{},"metre":{}}}"#,
                tags[actor], point.x, point.y, metre
            );
        }
    }
    // Where the player's own name would stand over its head (ADR 0151,
    // "Show my own name"): the plate anchor of actor 0, which has no plate.
    json.push_str(r#"],"ownPlate":"#);
    match camera_view
        .filter(|_| !spectating)
        .zip(visual_positions[0])
        .and_then(|((camera, view), pos)| {
            let point = nameplates::anchor(camera, view, pos, statures.factor(0))?;
            let metre = nameplates::metre(camera, view, pos, statures.factor(0)).unwrap_or(0.0);
            Some((point, metre))
        }) {
        Some((point, metre)) => {
            let _ = write!(
                json,
                r#"{{"x":{},"y":{},"metre":{}}}"#,
                point.x, point.y, metre
            );
        }
        None => json.push_str("null"),
    }
    json.push_str(r#","combatText":["#);
    if let Some((camera, view)) = camera_view {
        let mut first = true;
        for entry in &practice.combat_text.entries {
            let Some(pos) = visual_positions.get(entry.target).copied().flatten() else {
                continue;
            };
            if tags.get(entry.target).is_none_or(String::is_empty) {
                continue;
            }
            let Some(point) = nameplates::anchor(
                camera,
                view,
                pos + Vec3::Y * (0.25 + entry.age * 0.7),
                statures.factor(entry.target),
            ) else {
                continue;
            };
            if !first {
                json.push(',');
            }
            first = false;
            // The spell by its data id (the page's generated tables name
            // it), or null for a source without one.
            let spell = entry.source.spell().map_or_else(
                || "null".to_owned(),
                |spell| format!(r#""{}""#, spell.key()),
            );
            let _ = write!(
                json,
                r#"{{"id":{},"source":"Player","target":"{}","delta":{},"absorbed":{},"avoided":{},"spell":{},"periodic":{},"critical":{},"x":{},"y":{},"progress":{}}}"#,
                entry.id,
                tags.get(entry.target).map_or("", String::as_str),
                entry.delta,
                entry.absorbed,
                entry.avoided.map_or_else(
                    || "null".to_owned(),
                    |avoided| format!(r#""{}""#, avoided.as_str())
                ),
                spell,
                entry.source.is_periodic(),
                entry.critical,
                point.x,
                point.y,
                entry.age / 1.2
            );
        }
    }
    json.push_str(r#"],"castEnds":["#);
    write_cast_ends_json(&mut json, &practice.cast_ends, &tags);
    json.push_str(r#"],"combatLog":["#);
    combat_log::write_json(&mut json, &practice.combat_log);
    // What the engine holds, for the debug overlay: a count that keeps
    // growing over a session shows what is piling up.
    let _ = write!(
        json,
        r#"],"counts":{{"entities":{},"meshes":{},"materials":{},"images":{}"#,
        counts.entities.count_spawned(),
        counts.meshes.len(),
        counts.materials.len(),
        counts.images.len(),
    );
    if let Some(draws) = &counts.draws {
        let _ = write!(json, r#","draws":{}"#, draws.json());
    }
    if let Some(resident) = &counts.resident {
        let _ = write!(json, r#","resident":{}"#, resident.json());
    }
    if let Some(sharpening) = &counts.sharpening {
        let _ = write!(json, r#","sharpening":{}"#, sharpening.json());
    }
    json.push('}');
    if practice.zone.is_some() {
        json.push_str(r#","proving":true"#);
    }
    json.push('}');
    platform::publish(&json);
}

/// The engine's entity and asset counts, published for the debug overlay.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct EngineCounts<'w> {
    pub(crate) entities: &'w bevy::ecs::entity::Entities,
    pub(crate) meshes: Res<'w, Assets<Mesh>>,
    pub(crate) materials: Res<'w, Assets<StandardMaterial>>,
    pub(crate) images: Res<'w, Assets<Image>>,
    /// Last frame's meshes and draw calls per render pass.
    pub(crate) draws: Option<Res<'w, render_counts::DrawCounts>>,
    /// Textures and meshes on the graphics card, by owner.
    pub(crate) resident: Option<Res<'w, map_package::Resident>>,
    /// Large textures still at half their size.
    pub(crate) sharpening: Option<Res<'w, crate::sharpen::Sharpening>>,
}

/// The recent cast endings of units the page shows (a vacant world slot
/// has no tag), oldest first: `{"id","actor","spell","outcome"}`.
pub(crate) fn write_cast_ends_json(json: &mut String, ends: &cast_ends::CastEnds, tags: &[String]) {
    use std::fmt::Write;
    let mut first = true;
    for entry in &ends.entries {
        if tags.get(entry.actor).is_none_or(String::is_empty) {
            continue;
        }
        if !first {
            json.push(',');
        }
        first = false;
        let _ = write!(
            json,
            r#"{{"id":{},"actor":{},"spell":"{}","outcome":"{}"}}"#,
            entry.id,
            entry.actor,
            entry.spell.key(),
            entry.outcome.as_str(),
        );
    }
}

pub(crate) fn round_result_json(result: Option<arena_sim::arena::RoundResult>) -> &'static str {
    match result {
        None => "null",
        Some(arena_sim::arena::RoundResult::Won { team: 0 }) => "\"won\"",
        Some(arena_sim::arena::RoundResult::Won { .. }) => "\"lost\"",
        Some(arena_sim::arena::RoundResult::Draw) => "\"draw\"",
        Some(arena_sim::arena::RoundResult::TimeLimitDraw) => "\"time_limit_draw\"",
    }
}

fn write_scoreboard_json(json: &mut String, scoreboard: Option<&[arena_protocol::FighterScore]>) {
    use std::fmt::Write;
    let Some(scores) = scoreboard else {
        json.push_str("null");
        return;
    };
    json.push('[');
    for (actor, score) in scores.iter().enumerate() {
        if actor > 0 {
            json.push(',');
        }
        let _ = write!(
            json,
            r#"{{"actor":{},"tag":"{}","damageDone":{},"damageTaken":{},"healingDone":{},"healingReceived":{},"killingBlows":{}}}"#,
            actor,
            unit_tag_str(actor),
            score.damage_done,
            score.damage_taken,
            score.healing_done,
            score.healing_received,
            score.killing_blows,
        );
    }
    json.push(']');
}

/// Server ticks per second on this client's clock, to a tenth, for every
/// timer the page shows (cooldowns, auras, casts, the round clock): the
/// measured rate in a network session, otherwise the rules rate. A server
/// whose clock runs slow hands out fewer ticks a second (a WSL virtual
/// machine was measured 10% slow on 2026-12-05); converting at the nominal
/// rate then made the page count down faster than the server, and each
/// cooldown hung at 0.1 s until the server caught up. Tenths keep the
/// page's immediate deliveries (which fire on a rate change) rare.
pub(crate) fn page_tick_rate(session: Option<&network::Session>) -> f64 {
    session.map_or(TICKS_PER_SECOND as f64, |session| {
        (session.tick_rate() * 10.0).round() / 10.0
    })
}

/// `rate` converts the live timers (remaining and full cooldowns) to real
/// seconds; a spell's own cast time stays in rules seconds, as its tooltip
/// describes the spell.
/// The ground spell being aimed for the page (ADR 0101), so Escape ends
/// aiming before it opens anything: `,"aiming":{"spell":"key","placeable":
/// true}` (`placeable` null with the cursor off the floor), or null.
pub(crate) fn write_aiming_json(json: &mut String, practice: &Practice) {
    use std::fmt::Write;
    json.push_str(r#","aiming":"#);
    match practice.aim.spell() {
        Some(spell) => {
            let placeable = practice
                .aim_point
                .map_or("null", |(_, ok)| if ok { "true" } else { "false" });
            let _ = write!(
                json,
                r#"{{"spell":"{}","placeable":{placeable}}}"#,
                spell.key()
            );
        }
        None => json.push_str("null"),
    }
}
