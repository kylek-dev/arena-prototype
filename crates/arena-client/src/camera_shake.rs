//! Camera shake for heavy spells (presentation only): where the spell looks
//! ask for it. This holds the requests alone; the module that moves the
//! camera takes its place.
use bevy::prelude::*;

/// Requests kept until something reads them.
const HELD: usize = 16;

/// What the spell looks ask the view to shake by.
#[derive(Resource, Clone, Debug, Default)]
pub(crate) struct CameraShake {
    asked: Vec<(f32, Vec3)>,
}

impl CameraShake {
    /// Shakes the view for a blow of `amount` (0 to 1) landing `at`.
    pub(crate) fn add(&mut self, amount: f32, at: Vec3) {
        if self.asked.len() >= HELD {
            self.asked.remove(0);
        }
        self.asked.push((amount, at));
    }
}
