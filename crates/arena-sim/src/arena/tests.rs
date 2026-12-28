use crate::map::{Pillar, fixture};
use crate::spells::max_resource;
/// Floor half-extents of the synthetic fixture layout.
const ARENA_X: i32 = 54_000;

fn default_arena() -> Arena {
    Arena::practice(fixture(), 1).unwrap()
}

fn pillars() -> Vec<Pillar> {
    fixture().pillars
}

fn line_of_sight(a: Position, b: Position) -> bool {
    fixture().line_of_sight(a, b)
}

fn rejected(actor: usize, reason: Rejection) -> ArenaEvent {
    ArenaEvent::Rejected { actor, reason }
}

/// What the attack input's instant cast says as it goes off.
fn attacked(actor: usize, target: usize) -> ArenaEvent {
    ArenaEvent::CastCompleted {
        actor,
        spell: SpellId::attack(),
        target: Some(target),
    }
}
use super::*;

mod casting;
mod lag_comp;
mod movement;
mod replay;
mod rounds;

fn forward() -> ArenaCommand {
    ArenaCommand::Move {
        actor: 0,
        x: 0,
        z: -1000,
    }
}
const ATTACK: ArenaCommand = ArenaCommand::Attack {
    actor: 0,
    target: 1,
};
const JUMP: ArenaCommand = ArenaCommand::Jump { actor: 0 };

/// Places every fighter on the open floor, `spacing` mm apart along X,
/// all within range and sight of each other.
fn close_quarters(team_size: usize, spacing: i32) -> Arena {
    let mut arena = Arena::practice(fixture(), team_size).unwrap();
    // Exact health below (ADR 0191).
    arena.health_permille = 0;
    for (index, fighter) in arena.fighters.iter_mut().enumerate() {
        fighter.position = Position {
            x: index as i32 * spacing,
            z: 0,
        };
    }
    arena
}
