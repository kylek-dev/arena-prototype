//! A match's frames each frame: exchanged with the page's socket and shown
//! in the round on screen.

#[cfg(test)]
mod tests;

use arena_sim::TICKS_PER_SECOND;
use arena_sim::arena::Arena;
use bevy::prelude::*;

use crate::active_map::ActiveMap;
use crate::orbit::{Orbit, SpectatorCamera};
use crate::practice::events::{show_heal, show_hit};
use crate::practice::feedback::{interrupt_feedback, rejection_feedback};
use crate::practice::{Practice, restart};
use crate::{audio, cast_ends, combat_text, network, platform, spell_vfx};

/// The network match in progress, if the browser runtime has one.
#[derive(Resource, Default)]
pub(crate) struct Net {
    pub(crate) session: Option<network::Session>,
    /// Seconds since start, read once per frame for the fixed tick.
    pub(crate) now: f64,
    last_status: Option<(f64, network::Phase)>,
    last_appearances_version: u64,
    /// The handles last published to the page.
    last_handles: Vec<Option<arena_protocol::Handle>>,
    /// The tags last published to the page.
    last_tags: Vec<arena_protocol::Tags>,
    /// The cosmetics last published to the page (ADR 0151).
    last_cosmetics: Vec<arena_protocol::Cosmetics>,
}

/// Exchanges frames with the browser's socket and shows the server's state.
/// Without a match from the runtime this does nothing, and leaving one
/// returns to a fresh local practice round.
pub(crate) fn network_receive(
    mut net: ResMut<Net>,
    mut practice: ResMut<Practice>,
    mut orbit: ResMut<Orbit>,
    mut spec_cam: ResMut<SpectatorCamera>,
    mut map: ResMut<ActiveMap>,
    time: Res<Time<Real>>,
    mut fixed: ResMut<Time<Fixed>>,
) {
    let now = time.elapsed_secs_f64();
    net.now = now;
    // In a match inputs follow the server's ticks as measured on this
    // clock, paced to keep this player's queue on the server near one input;
    // otherwise it is the plain rules tick.
    let (pace, rate) = net
        .session
        .as_ref()
        .map_or((1.0, TICKS_PER_SECOND as f64), |session| {
            (session.pace(), session.tick_rate())
        });
    let timestep = std::time::Duration::from_secs_f64(pace / rate);
    if fixed.timestep() != timestep {
        fixed.set_timestep(timestep);
    }
    let Some(feed) = platform::read_network() else {
        if net.session.take().is_some() {
            net.last_status = None;
            net.last_appearances_version = 0;
            net.last_handles.clear();
            net.last_tags.clear();
            net.last_cosmetics.clear();
            *spec_cam = SpectatorCamera::default();
            platform::network_appearances("null");
            platform::network_handles("null");
            platform::network_tags("null");
            platform::network_cosmetics("null");
            // A Proving Ground the server's world never replaced stays.
            if practice.zone.is_none() {
                // Practice is on the queue's map, not one a match left behind.
                let home = ActiveMap::default();
                if map.id() != home.id() {
                    *map = home;
                }
                restart(&mut practice, &mut orbit, &map.0, 1);
                practice.feedback = "Left the match · practice round";
            }
        }
        return;
    };
    if net.session.is_none() {
        practice.feedback = "Connecting to the match…";
    }
    // A match plays on the server's map, which its `Welcome` names by the
    // file's hash; one this build does not have ends the session below.
    if let Some(named) = network::welcomed_map(&feed).and_then(arena_map::built_in_by_hash)
        && (map.id() != named.hash || map.0 != named.map)
    {
        *map = ActiveMap::built_in(named);
    }
    let Net {
        session,
        last_status,
        last_appearances_version,
        last_handles,
        last_tags,
        last_cosmetics,
        ..
    } = &mut *net;
    let session = session.get_or_insert_default();
    let rejections = session.receive(&feed, now, &map.0.layout);
    // The Proving Ground closes in the frame the match or the hub world
    // stands, so the arena is not drawn between them.
    if practice.zone.is_some() && session.stands() {
        restart(&mut practice, &mut orbit, &map.0, 1);
    }
    let appearances_version = session.appearances_version();
    // A new connection knows none yet, and they follow at once: until then
    // everyone keeps what they wore. "null" would say practice, and its
    // partners' bodies would load.
    if appearances_version != *last_appearances_version && session.peopled() {
        platform::network_appearances(&session.appearances_json());
        *last_appearances_version = appearances_version;
    }
    if session.handles() != last_handles.as_slice() {
        *last_handles = session.handles().to_vec();
        platform::network_handles(&network::handles_json(last_handles));
    }
    if session.tags() != last_tags.as_slice() {
        *last_tags = session.tags().to_vec();
        platform::network_tags(&network::tags_json(last_tags));
    }
    if session.cosmetics() != last_cosmetics.as_slice() {
        *last_cosmetics = session.cosmetics().to_vec();
        platform::network_cosmetics(&network::cosmetics_json(last_cosmetics));
    }
    // A new match starts facing where the server placed this player: out of
    // its starting room. The camera starts behind it.
    if let Some(heading) = session.take_initial_heading() {
        practice.facing = heading;
        orbit.yaw = heading;
    }
    // A teleport behind its target turned the player to face it (ADR
    // 0106): the heading it sends from now on keeps the turn.
    if let Some(heading) = session.take_turn() {
        practice.facing = heading;
        orbit.yaw = heading;
    }
    if let Some(frame) = session.ping(now) {
        platform::send_network(&frame);
    }
    if session.map_differs() == Some(true) && session.is_hub() {
        practice.feedback = "This build's map differs from the server's";
    }
    for reason in rejections {
        // A second jump press in flight or cancelling while idle is harmless.
        if !matches!(
            reason,
            arena_sim::arena::Rejection::Airborne | arena_sim::arena::Rejection::NotCasting
        ) {
            practice.feedback = rejection_feedback(reason);
        }
    }
    if let Some(mut view) = session.view(time.delta_secs_f64(), now) {
        // The HUD's range and sight checks use where the player sees itself,
        // while combat authority (health, resources, casts, cooldowns) stays
        // strictly server-owned.
        if let Some(predicted) = session.predicted() {
            view.fighters[0].position = predicted.position;
            view.fighters[0].height = predicted.height;
            view.fighters[0].vertical_velocity = predicted.vertical_velocity;
            view.fighters[0].momentum = predicted.momentum;
            view.fighters[0].facing = predicted.facing;
        }
        // The free casts this player spent (ADR 0114): the wire carries no
        // ledger, so the rebuilt fighter takes the session's record, and
        // the action bar shows a spent one cooling down as the server has.
        if !session.is_spectator() && !view.fighters.is_empty() {
            // Only units still on the roster (a summon there may be gone).
            let len = view.fighters.len();
            let own = &mut view.fighters[0];
            own.ledger.entries = session
                .spent_free_casts(view.tick)
                .into_iter()
                .filter(|entry| entry.other < len)
                .collect();
        }
        if let Some((slots, next_id)) = view.world.clone() {
            // A hub world (ADR 0057): its own rules and plaza.
            if practice.arena.tick() != view.tick
                || practice.arena.slots() != slots.as_slice()
                || practice.arena.fighters() != view.fighters.as_slice()
            {
                // The session keeps only rosters the rules accept; keep the
                // last world if one ever is not.
                if let Some(world) =
                    Arena::restore_hub(view.tick, slots, view.fighters.clone(), next_id)
                {
                    // A target whose slot someone else now holds is not
                    // kept: the newcomer was never picked.
                    let held = |arena: &Arena, actor: usize| arena.slots().get(actor).map(|s| s.id);
                    if practice
                        .selected
                        .is_some_and(|actor| held(&practice.arena, actor) != held(&world, actor))
                    {
                        practice.selected = None;
                    }
                    // Effects and clips of another world, or of a slot's
                    // former holder, are not this one's (ADR 0127).
                    if world.tick() < practice.arena.tick()
                        || practice.arena.rules() != world.rules()
                    {
                        practice.vfx = spell_vfx::Effects::default();
                    } else {
                        let slots = world.slots().len().max(practice.arena.slots().len());
                        for actor in 0..slots {
                            if held(&practice.arena, actor) != held(&world, actor) {
                                practice.vfx.forget(actor);
                            }
                        }
                    }
                    practice.arena = world;
                }
            }
        } else if practice.arena.tick() != view.tick
            || practice.arena.rules() != arena_sim::arena::Rules::Match
            || practice.arena.max_round_ticks() != session.round_ticks()
            || practice.arena.preparation_ticks() != session.preparation_ticks()
            || practice.arena.fighters() != view.fighters.as_slice()
            || practice.arena.result() != view.result
        {
            // A new match: the last world's effects and clips are not its.
            if view.tick < practice.arena.tick()
                || practice.arena.rules() != arena_sim::arena::Rules::Match
            {
                practice.vfx = spell_vfx::Effects::default();
            }
            practice.arena =
                Arena::restore(map.0.layout.clone(), view.tick, view.fighters, view.result)
                    .and_then(|arena| arena.with_round_limit(session.round_ticks()))
                    .and_then(|arena| arena.with_preparation(session.preparation_ticks()))
                    .expect("the session only keeps complete rosters and valid round limits");
        }
        // Nothing opened or ended between an old connection and this one.
        practice.vfx.edges.settle(session.settling());
        // A target that slips into hiding (ADR 0112) is dropped too.
        practice.hidden = view.hidden.clone();
        if practice
            .selected
            .is_some_and(|actor| !practice.can_pick(actor))
        {
            practice.selected = None;
        }
        let count = view.positions.len();
        if session.is_spectator() {
            practice.selected = None;
            practice.facings.resize(count, 0.0);
            practice.facings.copy_from_slice(&view.facings);
        } else {
            if practice.selected.is_some_and(|actor| actor >= count) {
                practice.selected = None;
            }
            practice.facings.resize(count, 0.0);
            // The player's own heading stays local for responsive turning.
            practice.facings[1..].copy_from_slice(&view.facings[1..]);
        }
        practice.previous = view.positions.clone();
        practice.remote = Some(view.positions);
        practice.connected = Some(view.connected);
        practice.scoreboard = view.scoreboard;
        for (tick, logged) in view.logged {
            practice.combat_log.record(tick, logged);
        }
        for shown in view.shown {
            match shown {
                network::Shown::Hit {
                    actor,
                    target,
                    damage,
                    source,
                    critical,
                } => show_hit(&mut practice, actor, target, damage, source, critical),
                network::Shown::Absorbed {
                    actor,
                    target,
                    amount,
                    source,
                } => {
                    practice.combat_text.absorb(actor, target, amount, source);
                    audio::toll(&mut practice, actor, target, source);
                }
                // A summon's rising and eating draw their looks (ADR 0127).
                network::Shown::Summoned { unit } => spell_vfx::on_summoned(&mut practice, unit),
                network::Shown::Opened { actor, spell } => {
                    spell_vfx::on_opened(&mut practice, actor, spell);
                }
                network::Shown::Despawned { actor, why } => {
                    spell_vfx::on_despawned(&mut practice, actor, why);
                }
                network::Shown::Avoided {
                    actor,
                    target,
                    source,
                    parried,
                } => {
                    practice.combat_text.avoid(
                        actor,
                        target,
                        source,
                        if parried {
                            combat_text::Avoided::Parry
                        } else {
                            combat_text::Avoided::Immune
                        },
                    );
                    if parried {
                        spell_vfx::on_parried(&mut practice, actor, target, source);
                    }
                }
                network::Shown::Healed {
                    actor,
                    target,
                    amount,
                    source,
                    critical,
                } => show_heal(&mut practice, actor, target, amount, source, critical),
                network::Shown::CastCompleted {
                    actor,
                    spell,
                    target,
                } => {
                    practice
                        .cast_ends
                        .record(actor, spell, cast_ends::Outcome::Completed);
                    spell_vfx::on_completed(&mut practice, actor, target, spell);
                }
                network::Shown::CastInterrupted {
                    actor,
                    spell,
                    reason,
                    by,
                } => {
                    practice.cast_ends.record(
                        actor,
                        spell,
                        cast_ends::Outcome::interrupted(reason),
                    );
                    if actor == 0 {
                        practice.feedback = interrupt_feedback(reason);
                    }
                    if let Some(by) = by {
                        spell_vfx::on_interrupt(&mut practice, by, actor);
                    }
                }
                network::Shown::Applied {
                    actor,
                    target,
                    spell,
                    effect,
                    refreshed: false,
                } => spell_vfx::on_applied(&mut practice, actor, target, spell, effect),
                network::Shown::Applied {
                    actor,
                    target,
                    spell,
                    effect,
                    refreshed: true,
                } => spell_vfx::on_refreshed(&mut practice, actor, target, spell, effect),
                network::Shown::Spread {
                    actor,
                    from,
                    to,
                    spell,
                } => spell_vfx::on_spread(&mut practice, actor, (from, to), spell),
                network::Shown::Dispelled {
                    actor,
                    target,
                    spell,
                    aura_caster,
                    aura,
                } => match aura_caster {
                    Some(aura_caster) => spell_vfx::on_dispelled(
                        &mut practice,
                        (actor, target),
                        spell,
                        (aura_caster, aura),
                    ),
                    None => spell_vfx::on_applied(&mut practice, actor, target, spell, None),
                },
                network::Shown::Broken {
                    target,
                    spell,
                    effect,
                } => spell_vfx::on_broken(&mut practice, target, spell, effect),
                network::Shown::Consumed {
                    actor,
                    target,
                    spell,
                } => {
                    spell_vfx::on_swapped(&mut practice, actor, target, spell);
                    audio::swapped(&mut practice, actor, target, spell);
                }
                network::Shown::Transferred { from, to, link } => {
                    spell_vfx::on_transferred(&mut practice, (from, to), link);
                }
                network::Shown::Finished { outcome } => {
                    practice.feedback = match outcome {
                        network::Outcome::Won => "Victory · the match closes shortly",
                        network::Outcome::Lost => "Defeat · the match closes shortly",
                        network::Outcome::Draw => "Draw · the match closes shortly",
                        network::Outcome::TimeLimitDraw => {
                            "Time's up · draw · the match closes shortly"
                        }
                    };
                }
                // The veil drops every enemy's target on its bearer, near
                // or far (ADR 0112).
                network::Shown::Veiled { target } => {
                    if practice.selected == Some(target)
                        && arena_sim::arena::enemies(practice.arena.slots(), 0, target)
                    {
                        practice.selected = None;
                    }
                }
                network::Shown::Displaced {
                    actor,
                    target,
                    spell,
                    teleport,
                    from,
                    to,
                } => spell_vfx::on_displaced(
                    &mut practice,
                    actor,
                    target,
                    spell,
                    teleport,
                    (from, to),
                ),
                network::Shown::CastStarted { actor, spell, .. } => {
                    practice.cast_ends.start(actor, spell);
                }
                network::Shown::Jumped { .. } => {}
            }
        }
    }
    // Tell the runtime about phase changes at once, and stats 4 times a second.
    let phase = session.phase;
    if last_status.is_none_or(|(at, previous)| previous != phase || now - at >= 0.25) {
        let status = session.status_json();
        platform::network_status(&status);
        *last_status = Some((now, phase));
    }
}
