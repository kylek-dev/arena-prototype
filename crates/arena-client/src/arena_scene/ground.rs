//! The drawn floor's heights, which the rules do not know: bodies and groundn//! marks are drawn up or down by them.
use bevy::prelude::*;

pub(crate) struct GroundPlugin;

impl Plugin for GroundPlugin {
    fn build(&self, _app: &mut App) {}
}
