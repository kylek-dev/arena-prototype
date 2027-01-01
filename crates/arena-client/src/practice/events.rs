//! A practice tick's events as combat text, bolts, effects and log lines.

use arena_sim::arena::{ArenaEvent, AuraRemoval, Source};
use bevy::prelude::*;

use crate::practice::Practice;
use crate::practice::feedback::{interrupt_feedback, rejection_feedback, source_feedback};
use crate::{audio, cast_ends, combat_text, network, spell_vfx};

/// Turns one practice tick's events into combat text, bolts and feedback.
pub(crate) fn apply_practice_events(practice: &mut Practice, events: Vec<ArenaEvent>) {
    // The events happened on the tick before the one the arena is at now.
    let tick = practice.arena.tick().saturating_sub(1);
    for event in events {
        practice
            .combat_log
            .record_event(tick, event, practice.arena.fighters());
        match event {
            ArenaEvent::Hit {
                actor,
                target,
                damage,
                source,
                critical,
            } => show_hit(practice, actor, target, damage, source, critical),
            ArenaEvent::Absorbed {
                actor,
                target,
                amount,
                source,
                ..
            } => {
                practice.combat_text.absorb(actor, target, amount, source);
                audio::toll(practice, actor, target, source);
            }
            ArenaEvent::Immune {
                actor,
                target,
                source,
            } => practice
                .combat_text
                .avoid(actor, target, source, combat_text::Avoided::Immune),
            ArenaEvent::Parried {
                actor,
                target,
                source,
            } => {
                practice
                    .combat_text
                    .avoid(actor, target, source, combat_text::Avoided::Parry);
                spell_vfx::on_parried(practice, actor, target, source);
            }
            ArenaEvent::Healed {
                actor,
                target,
                amount,
                source,
                critical,
            } => show_heal(practice, actor, target, amount, source, critical),
            ArenaEvent::CastStarted { actor, spell, .. } => {
                practice.cast_ends.start(actor, spell);
            }
            ArenaEvent::CastCompleted {
                actor,
                spell,
                target,
            } => {
                practice
                    .cast_ends
                    .record(actor, spell, cast_ends::Outcome::Completed);
                if actor == 0 {
                    let count = practice.landed.map_or(0, |(_, count)| count);
                    practice.landed = Some((spell, count + 1));
                }
                spell_vfx::on_completed(practice, actor, target, spell);
            }
            // A summon's rising and eating draw their looks (ADR 0127).
            ArenaEvent::Summoned { unit, .. } => spell_vfx::on_summoned(practice, unit),
            ArenaEvent::Anchor {
                actor,
                change: arena_sim::arena::AnchorChange::Opened(spell),
                ..
            } => spell_vfx::on_opened(practice, actor, spell),
            ArenaEvent::Despawned { actor, why } => spell_vfx::on_despawned(practice, actor, why),
            // An aura started over draws as one laid, unless a claw did it
            // (ADR 0127).
            ArenaEvent::AuraRefreshed {
                actor,
                target,
                spell,
                effect,
                ..
            } => spell_vfx::on_refreshed(practice, actor, target, spell, Some(effect)),
            // An aura or control landing draws its spell (ADR 0122).
            ArenaEvent::AuraApplied {
                actor,
                target,
                spell,
                effect,
                ..
            } => spell_vfx::on_applied(practice, actor, target, spell, Some(effect)),
            ArenaEvent::ControlApplied {
                actor,
                target,
                spell,
                ..
            } => spell_vfx::on_applied(practice, actor, target, spell, None),
            // A purge lays nothing: what it took off its enemy draws it; so
            // does what a cleanse moved onto its caster (Shoulder the Wound).
            ArenaEvent::Dispelled {
                actor,
                target,
                spell,
                aura_caster,
                aura,
            } => spell_vfx::on_dispelled(practice, (actor, target), spell, (aura_caster, aura)),
            ArenaEvent::AuraRemoved {
                target,
                spell,
                effect,
                reason: AuraRemoval::Broken,
                ..
            } => spell_vfx::on_broken(practice, target, spell, effect),
            // A stance cast off is the other one taken (ADR 0231).
            ArenaEvent::AuraRemoved {
                actor,
                target,
                spell,
                reason: AuraRemoval::Consumed,
                ..
            } => {
                spell_vfx::on_swapped(practice, actor, target, spell);
                audio::swapped(practice, actor, target, spell);
            }
            // A strain's jump draws its thread (ADR 0127: Catching Fever).
            ArenaEvent::Spread {
                actor,
                from,
                to,
                spell,
            } => spell_vfx::on_spread(practice, actor, (from, to), spell),
            // A link moving health pulses along it (ADR 0113, 0127:
            // Kinbond, Communion of Blood, Exchanged Hearts).
            ArenaEvent::Transferred { from, to, link, .. } => {
                spell_vfx::on_transferred(practice, (from, to), link);
            }
            ArenaEvent::Displaced {
                actor,
                target,
                spell,
                kind,
                from,
                to,
            } => {
                let teleport = kind == arena_sim::arena::Displacement::Teleport;
                // A teleport behind the target faces it (ADR 0106): the
                // player's heading takes the turn, or the next tick's
                // input would turn it straight back.
                if teleport && target == 0 && spell.teleport_faces_target() {
                    let heading = network::yaw(practice.arena.fighters()[0].facing);
                    practice.facing = heading;
                    practice.turned = Some(heading);
                }
                spell_vfx::on_displaced(practice, Some(actor), target, spell, teleport, (from, to));
            }
            ArenaEvent::CastInterrupted {
                actor,
                spell,
                reason,
                by,
            } => {
                practice
                    .cast_ends
                    .record(actor, spell, cast_ends::Outcome::interrupted(reason));
                if actor == 0 {
                    practice.feedback = interrupt_feedback(reason);
                }
                if let Some(by) = by {
                    spell_vfx::on_interrupt(practice, by, actor);
                }
            }
            ArenaEvent::Finished(arena_sim::arena::RoundResult::TimeLimitDraw) => {
                practice.feedback = "Time's up · draw · reset to play again";
            }
            ArenaEvent::Finished(_) => {
                practice.feedback = "Round complete";
            }
            // A second jump press in flight or cancelling while idle is harmless.
            ArenaEvent::Rejected {
                reason:
                    arena_sim::arena::Rejection::Airborne | arena_sim::arena::Rejection::NotCasting,
                ..
            } => (),
            ArenaEvent::Rejected { actor: 0, reason } => {
                practice.feedback = if reason == arena_sim::arena::Rejection::MatchOver
                    && practice.arena.result() == Some(arena_sim::arena::RoundResult::TimeLimitDraw)
                {
                    "Time's up · draw · reset to play again"
                } else {
                    rejection_feedback(reason)
                };
            }
            _ => (),
        }
    }
    // Each fighter's health as the next tick begins, for its deaths.
    practice
        .combat_log
        .end_tick(tick, practice.arena.fighters());
}

/// A hit as the player sees it (ADR 0096): a floating number naming its
/// spell, the player's own feedback line, and the spell's visual (its
/// `vfx_id` look, ADR 0122).
pub(crate) fn show_hit(
    practice: &mut Practice,
    actor: usize,
    target: usize,
    damage: u32,
    source: Source,
    critical: bool,
) {
    practice
        .combat_text
        .hit(actor, target, damage, source, critical);
    if actor == 0 {
        practice.feedback = source_feedback(source, false);
    }
    if !matches!(source, Source::Periodic(_)) {
        spell_vfx::on_struck(practice, actor, target, source);
    }
    audio::toll(practice, actor, target, source);
    spell_vfx::on_blow(practice, actor, target, source);
}

/// A heal as the player sees it: a floating number naming its spell, the
/// player's own feedback line, and the spell's visual (ADR 0122).
pub(crate) fn show_heal(
    practice: &mut Practice,
    actor: usize,
    target: usize,
    amount: u32,
    source: Source,
    critical: bool,
) {
    practice
        .combat_text
        .record(actor, target, i64::from(amount), source, critical);
    if actor == 0 {
        practice.feedback = source_feedback(source, true);
    }
    spell_vfx::on_blow(practice, actor, target, source);
}
