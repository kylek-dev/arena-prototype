//! How the lab moves a weapon: made up here, not a character's clips. The
//! speeds are what matters to an infusion: a swing is fast enough to leave
//! its trail, nothing else is, as in the game.
use std::f32::consts::TAU;

use bevy::prelude::*;
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(super) enum Motion {
    #[default]
    Still,
    /// An idle hand's slow breath.
    Sway,
    /// A runner's arm, over ground going by.
    Run,
    /// One swing after another.
    Swing,
}

/// How fast (m/s) a run goes, and its arm swings a second.
pub(super) const RUN_SPEED: f32 = 7.0;
const RUN_RATE: f32 = 1.4;
/// A swing: the arm drawn back, the blow, the way back and a rest (s).
const DRAW: f32 = 0.4;
const BLOW: f32 = 0.2;
const BACK: f32 = 1.0;
pub(super) const SWING: f32 = DRAW + BLOW + BACK + 0.3;
/// The shoulder's height under the resting hand (m), which a swing turns
/// about, and how far it turns to either side (radians).
const ARM: f32 = 0.55;
const OUT: f32 = 1.5;

impl Motion {
    /// The hand `t` seconds in, from where it rests.
    pub(super) fn at(self, t: f32) -> Transform {
        match self {
            Self::Still => Transform::IDENTITY,
            Self::Sway => {
                let slow = (t * TAU * 0.22).sin();
                let slower = (t * TAU * 0.13 + 1.0).sin();
                Transform::from_xyz(0.02 * slower, 0.012 * slow, 0.0).with_rotation(
                    Quat::from_rotation_z(0.10 * slow) * Quat::from_rotation_x(0.07 * slower),
                )
            }
            Self::Run => {
                let turn = (t * TAU * RUN_RATE).sin();
                let step = (t * TAU * RUN_RATE * 2.0).sin();
                // It runs to +X, the blade low and forward.
                Transform::from_xyz(0.18 * turn, 0.03 * step, 0.0)
                    .with_rotation(Quat::from_rotation_z(-0.9 + 0.35 * turn))
            }
            Self::Swing => swing(t.rem_euclid(SWING)),
        }
    }
}

/// The hand `t` seconds into one swing.
pub(super) fn swing(t: f32) -> Transform {
    let ease = |t: f32| {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let angle = if t < DRAW {
        OUT * ease(t / DRAW)
    } else if t < DRAW + BLOW {
        OUT - 2.0 * OUT * ease((t - DRAW) / BLOW)
    } else {
        -OUT * (1.0 - ease((t - DRAW - BLOW) / BACK))
    };
    let turned = Quat::from_rotation_z(angle);
    Transform::from_translation(turned * (Vec3::Y * ARM) - Vec3::Y * ARM).with_rotation(turned)
}
