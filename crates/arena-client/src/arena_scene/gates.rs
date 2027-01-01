//! The leaves of a starting room's gate that the map file says swings into the
//! room (`venue`), closed while the teams prepare ([ADR 0119]). The rules hold
//! the bodies; on a map without such a gate nothing shows it. How far a leaf
//! is closed is worked out from the round's tick alone, so it is right at once
//! for whoever joins late or comes back.
//!
//! [ADR 0119]: ../../../../docs/decisions/0119-preparation-phase.md
use arena_sim::arena::Arena;
use bevy::prelude::*;

use crate::Practice;

/// How long a leaf takes to swing open (ticks): a heavy gate, and yet out of
/// the way of whoever runs from behind it.
const SWINGS: f32 = 27.0;

/// A leaf, hinged at its own upright.
#[derive(Component)]
pub(crate) struct Gate {
    /// As it stands closed.
    full: Transform,
    /// How far it turns to open (radians).
    angle: f32,
    /// How far it is closed as drawn, 0 to 1.
    drawn: f32,
}

impl Gate {
    /// A leaf hinged where `full` stands, which turns by `angle` to open;
    /// open until a round says otherwise.
    pub(crate) fn swinging(full: Transform, angle: f32) -> (Self, Transform) {
        let gate = Self {
            full,
            angle,
            drawn: 0.0,
        };
        let open = gate.at(0.0);
        (gate, open)
    }

    /// Where it is, `closed` of the way shut.
    fn at(&self, closed: f32) -> Transform {
        let open = (1.0 - closed).clamp(0.0, 1.0);
        // Slow to start and to stop, as anything so heavy.
        let turned = open * open * (3.0 - 2.0 * open);
        let mut at = self.full;
        at.rotation = Quat::from_rotation_y(self.angle * turned) * at.rotation;
        at
    }
}

/// How far a leaf is closed, `overstep` of the way to the next tick.
fn standing(arena: &Arena, overstep: f32) -> f32 {
    if arena.preparing() {
        return 1.0;
    }
    // Practice has no preparation, and so nothing that opens.
    if arena.preparation_ticks() == 0 {
        return 0.0;
    }
    let since = arena.tick().saturating_sub(arena.preparation_ticks());
    (1.0 - (since as f32 + overstep) / SWINGS).max(0.0)
}

pub(crate) fn follow(
    practice: Res<Practice>,
    fixed: Res<Time<Fixed>>,
    mut gates: Query<(&mut Gate, &mut Transform)>,
) {
    let now = standing(&practice.arena, fixed.overstep_fraction());
    for (mut gate, mut at) in &mut gates {
        if gate.drawn != now {
            gate.drawn = now;
            *at = gate.at(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shut through the whole preparation, open 27 ticks after it, and for
    /// whoever joins later; without a preparation never shut.
    #[test]
    fn a_leaf_swings_open_as_the_round_begins() {
        let map = &arena_map::built_in("candle-crypt").unwrap().map;
        let full = Transform::from_xyz(-4.9, 0.0, 30.1);
        let (gate, open) = Gate::swinging(full, -1.5);
        let fighters = Practice::new(map, 1).arena.fighters().to_vec();
        let closed = |tick: u64, preparation: u64| {
            let arena = Arena::restore(map.layout.clone(), tick, fighters.clone(), None)
                .and_then(|arena| arena.with_preparation(preparation))
                .unwrap();
            standing(&arena, 0.0)
        };
        for tick in [0, 150, 299] {
            assert_eq!(closed(tick, 300), 1.0, "{tick}");
        }
        let turned: Vec<_> = (300..=330)
            .map(|tick| {
                gate.at(closed(tick, 300))
                    .rotation
                    .angle_between(open.rotation)
            })
            .collect();
        assert!(turned.windows(2).all(|pair| pair[1] <= pair[0] + 1e-3));
        assert!(
            (turned[0] - 1.5).abs() < 0.01 && turned[30] < 1e-3,
            "{turned:?}"
        );
        assert_eq!(gate.at(closed(5_000, 300)), open);
        assert_eq!(closed(0, 0), 0.0);
        assert_eq!(gate.at(1.0), full);
    }
}
