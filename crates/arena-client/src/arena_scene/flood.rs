//! The flood on a map's floor: flat water with a reflection worked out, notn//! rendered, and rings where feet come down.
use bevy::prelude::*;

/// How many of the rain's rings are drawn, 0 to 1 (`rain.rs` sets it).
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub(crate) struct RainRings(pub f32);

impl Default for RainRings {
    fn default() -> Self {
        Self(1.0)
    }
}

pub(crate) struct FloodPlugin;

impl Plugin for FloodPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RainRings>();
    }
}
