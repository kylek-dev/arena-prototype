//! What the player is told of a refused or stopped action.

use arena_sim::arena::Source;
use arena_sim::spells::SpellId;
use bevy::prelude::*;

/// Feedback when a defeated player tries to act while the round goes on.
const DEFEATED_FEEDBACK: &str = "You are defeated";

/// Feedback when a melee blow needs its enemy in front (ADR 0167).
pub(crate) const FACING_FEEDBACK: &str = "You are facing the wrong way";

/// Feedback when the server refuses a ground cast's point (ADR 0101).
pub(crate) const INVALID_POINT_FEEDBACK: &str = "Can't target that location";

/// Feedback when a ground cast is confirmed with the cursor off the floor.
pub(crate) const NO_POINT_FEEDBACK: &str = "Aim at the ground";

/// The player's feedback line for a hit or heal from `source`, named from
/// the combat data (`Rift Bolt hit`, `Mend healed`), made once per spell.
pub(crate) fn source_feedback(source: Source, heal: bool) -> &'static str {
    static LINES: std::sync::OnceLock<Vec<[String; 2]>> = std::sync::OnceLock::new();
    let lines = LINES.get_or_init(|| {
        SpellId::all()
            .iter()
            .map(|spell| {
                let name = &spell.spell().name;
                [format!("{name} hit"), format!("{name} healed")]
            })
            .collect()
    });
    match source.spell() {
        Some(spell) => lines[spell.index()][usize::from(heal)].as_str(),
        None if heal => "Healed",
        None => "Hit",
    }
}

pub(crate) fn interrupt_feedback(reason: arena_sim::arena::InterruptReason) -> &'static str {
    match reason {
        arena_sim::arena::InterruptReason::Interrupted => "Cast interrupted",
        arena_sim::arena::InterruptReason::Moved => "Cast cancelled by movement",
        arena_sim::arena::InterruptReason::OutOfRange => "Out of range",
        arena_sim::arena::InterruptReason::LineOfSight => "Line of sight blocked",
        arena_sim::arena::InterruptReason::NotFacing => FACING_FEEDBACK,
        _ => "Cast cancelled",
    }
}

pub(crate) fn rejection_feedback(reason: arena_sim::arena::Rejection) -> &'static str {
    match reason {
        arena_sim::arena::Rejection::OutOfRange => "Out of range",
        arena_sim::arena::Rejection::Cooldown => "On cooldown",
        arena_sim::arena::Rejection::GlobalCooldown => "Global cooldown",
        arena_sim::arena::Rejection::AlreadyCasting => "Already casting",
        arena_sim::arena::Rejection::NotEnoughResource => "Not enough resource",
        arena_sim::arena::Rejection::Moving => "Stand still to cast",
        arena_sim::arena::Rejection::Silenced => "Locked out",
        arena_sim::arena::Rejection::Stunned => "You can't act while crowd controlled",
        arena_sim::arena::Rejection::Disarmed => "You are disarmed",
        arena_sim::arena::Rejection::NotInKit => "Your class does not have that spell",
        arena_sim::arena::Rejection::LineOfSight => "Line of sight blocked",
        arena_sim::arena::Rejection::NotFacing => FACING_FEEDBACK,
        // A ground cast's point off the open floor (ADR 0101).
        arena_sim::arena::Rejection::InvalidPoint => INVALID_POINT_FEEDBACK,
        // An immunity (ADR 0104): the target's, or the player's own.
        arena_sim::arena::Rejection::Untargetable => "That target can't be targeted now",
        arena_sim::arena::Rejection::CannotAct => "You can't act now",
        // A charge or leap while rooted (ADR 0106).
        arena_sim::arena::Rejection::Rooted => "Rooted",
        // A charge or a leap needs a run-up (ADR 0106).
        arena_sim::arena::Rejection::TooClose => "Too close",
        // Too few of the caster's summons (ADR 0110).
        arena_sim::arena::Rejection::NoSummons => "No summons",
        // A companion down or out of control (ADR 0111).
        arena_sim::arena::Rejection::NoCompanion => "Your companion can't do that now",
        arena_sim::arena::Rejection::NoBond => "You have no bond",
        // None of the caster's ground anchors in reach (ADR 0117).
        arena_sim::arena::Rejection::NoAnchor => "Nothing of yours in reach for that",
        // Before the round only friendly spells (ADR 0119).
        arena_sim::arena::Rejection::Preparation => "Only friendly spells until the gates open",
        // A weapon's attack where auto attacks are off (ADR 0125).
        arena_sim::arena::Rejection::NoSwings => "Weapons don't swing here",
        arena_sim::arena::Rejection::MatchOver => "Round complete",
        // The player's own fighter is down; in a team match the round goes on.
        arena_sim::arena::Rejection::InvalidActor => DEFEATED_FEEDBACK,
        _ => "Not possible now",
    }
}
