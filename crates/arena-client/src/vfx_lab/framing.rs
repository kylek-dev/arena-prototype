//! The lab's camera and the caster's run past it.

use crate::vfx_lab::seat::{BESIDE_MM, beside};
use crate::vfx_lab::{CAST_AT, Lab, Staging, walls};
use crate::{Orbit, Practice};
use bevy::prelude::*;

/// Which camera the lab looks through.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    /// The game's own boom at its default distance and pitch.
    #[default]
    Game,
    /// Low over the caster's shoulder, both fighters in view.
    Close,
    /// A few metres from the struck unit.
    Impact,
    /// Walking slowly round the spot beside the enemy where an anchor
    /// opens, at a player's eye height.
    Around,
    /// Once round the struck unit, or the caster, every [`ORBIT`] seconds,
    /// from where the game's camera stands: to see that nothing of an effect
    /// turns with the eye.
    Orbit,
    OrbitCaster,
    /// Before a raised wall at a player's height, along it from past its end,
    /// and from behind it.
    Wall,
    WallEnd,
    WallBehind,
    /// The same round the caster's ally (`--ally`), whom a heal lands on.
    OrbitAlly,
    /// Going along with the player, whole, from before them, from their
    /// right and from behind: to judge how a body stands and moves.
    Front,
    Side,
    Back,
    /// Their face, close.
    Face,
    /// From before them and to their right, as far and as high as the
    /// game's own boom starts: what an opponent sees of them.
    Across,
    /// Their hands and what they hold, close, from their right: to judge a
    /// weapon's infusion (ADR 0150).
    Blade,
}

/// Seconds an orbiting camera takes once round.
const ORBIT: f32 = 2.0;

/// Seconds a running caster takes round its ring.
const LAP: f32 = 3.0;

/// When the player sets off with [`Staging::go`] and when it stands again,
/// and when it jumps.
const GOES: (f32, f32) = (0.05, 1.7);
const JUMPS_AT: f32 = CAST_AT - 0.2;

/// Keeps the player running round ([`Staging::run`]), over what the keys
/// said: first away to the side, then back behind where it stood; or sends
/// it one way ([`Staging::go`]).
pub(super) fn run(
    staging: Res<Staging>,
    lab: Res<Lab>,
    mut practice: ResMut<Practice>,
    mut jumped: Local<bool>,
) {
    if let Some(way) = staging.go {
        let goes = (GOES.0..GOES.1).contains(&lab.clock);
        // It faces its enemy, away from the camera.
        practice.movement = if goes {
            way.normalize_or_zero()
        } else {
            Vec2::ZERO
        };
        practice.facing = 0.0;
    }
    let jumps = staging.jump && lab.clock >= JUMPS_AT;
    if jumps && !std::mem::replace(&mut *jumped, jumps) {
        practice.jump = true;
    }
    *jumped = jumps;
    if staging.run && lab.clock >= 0.0 {
        let angle = lab.clock / LAP * std::f32::consts::TAU;
        let way = Vec2::new(-angle.cos(), angle.sin());
        practice.movement = way;
        practice.facing = (-way.x).atan2(-way.y);
    }
}

/// Places the camera for the views that are not the game's own, over what
/// `present` chose this frame.
pub(super) fn frame_view(
    staging: Res<Staging>,
    startup: Res<crate::startup::State>,
    practice: Res<Practice>,
    (lab, statures): (Res<Lab>, Res<crate::stature::Statures>),
    bodies: Query<(&crate::FighterVisual, &Transform), Without<Camera3d>>,
    mut cameras: Query<&mut Transform, With<Camera3d>>,
) {
    if staging.view == View::Game || startup.sweep().is_some() {
        return;
    }
    let fighters = practice.arena.fighters();
    let (Some(viewer), Some(target)) = (fighters.first(), fighters.get(staging.cast_by().1)) else {
        return;
    };
    let wall = arena_sim::walls::rule_of(lab.current().spell).map(|_| {
        let (point, turn) = walls::aimed(target.position, *staging);
        let half = staging.wall.length_mm.unwrap_or(8_000) as f32 / 2_000.0;
        (crate::world(point), turn, half)
    });
    let placed = if let (Some(wall), View::Wall | View::WallEnd | View::WallBehind | View::Orbit) =
        (wall, staging.view)
    {
        before_wall(staging.view, wall, lab.clock - CAST_AT)
    } else if staging.view == View::Around {
        around(
            crate::world(beside(target.position, BESIDE_MM)),
            lab.clock.max(0.0),
        )
    } else if matches!(
        staging.view,
        View::Orbit | View::OrbitCaster | View::OrbitAlly
    ) {
        let (caster, target) = (crate::world(viewer.position), crate::world(target.position));
        let spot = match staging.view {
            View::Orbit => target,
            View::OrbitAlly => fighters
                .get(2)
                .map_or(caster, |ally| crate::world(ally.position)),
            _ => caster,
        };
        orbit(spot, target - caster, lab.clock - CAST_AT)
    } else {
        view(
            staging.view,
            match staging.view {
                // With the body as it is drawn, between two ticks too.
                View::Front | View::Side | View::Back | View::Face | View::Across | View::Blade => {
                    bodies
                        .iter()
                        .find(|(body, _)| body.0 == 0)
                        .map_or(crate::world(viewer.position), |(_, at)| at.translation)
                }
                _ => crate::world(viewer.position),
            },
            crate::world(target.position),
            statures.factor(0),
        )
    };
    for mut transform in &mut cameras {
        *transform = placed;
    }
}

/// The camera of a raised wall's views: where it stands, its turn and half its
/// length (m), `clock` seconds after the cast.
fn before_wall(view: View, (at, turn, half): (Vec3, u16, f32), clock: f32) -> Transform {
    let turn = f32::from(turn) / 65_536.0 * std::f32::consts::TAU;
    let (out, up) = match view {
        View::WallEnd => (Vec3::new(half + 3.4, 0.0, 1.3), 1.9),
        View::WallBehind => (Vec3::new(1.5, 0.0, -5.5), 1.9),
        View::Orbit => {
            let round = Quat::from_rotation_y(clock / ORBIT * std::f32::consts::TAU);
            (round * Vec3::Z * 8.0, 3.4)
        }
        _ => (Vec3::new(-1.5, 0.0, 5.5), 1.9),
    };
    let out = Quat::from_rotation_y(-turn) * out;
    Transform::from_translation(at + out + Vec3::Y * up).looking_at(at + Vec3::Y * 1.5, Vec3::Y)
}

/// The camera `clock` seconds into a walk round `spot`.
pub(super) fn around(spot: Vec3, clock: f32) -> Transform {
    let away = Quat::from_rotation_y(0.35 + clock * 0.9) * Vec3::Z * 4.0;
    Transform::from_translation(spot + away + Vec3::Y * 1.75)
        .looking_at(spot + Vec3::Y * 1.05, Vec3::Y)
}

/// The camera `clock` seconds after the cast on its way round `spot`,
/// setting off from behind a caster that looks `ahead`.
pub(super) fn orbit(spot: Vec3, ahead: Vec3, clock: f32) -> Transform {
    let behind = -ahead.normalize_or(Vec3::NEG_Z);
    let away = Quat::from_rotation_y(clock / ORBIT * std::f32::consts::TAU) * behind * 5.0;
    Transform::from_translation(spot + away + Vec3::Y * 2.6)
        .looking_at(spot + Vec3::Y * 1.0, Vec3::Y)
}

/// The camera of `view` for fighters standing at `caster` and `target`;
/// the views of the caster's body frame it as tall as it is drawn
/// (`stature`, its height over the visuals file's).
pub(super) fn view(view: View, caster: Vec3, target: Vec3, stature: f32) -> Transform {
    let ahead = (target - caster).normalize_or(Vec3::NEG_Z);
    let right = ahead.cross(Vec3::Y).normalize_or(Vec3::X);
    // Its heading is the one it started with, so the camera never turns.
    let along = |from: Vec3| {
        // It rises less than a jump does, so the jump is seen.
        let at = Vec3::new(caster.x, caster.y * 0.6, caster.z);
        Transform::from_translation(at + from * 4.2 + Vec3::Y * 1.3 * stature)
            .looking_at(at + Vec3::Y * 1.05 * stature, Vec3::Y)
    };
    match view {
        View::Front => along(Vec3::NEG_Z),
        View::Side => along(Vec3::X),
        View::Back => along(Vec3::Z),
        View::Face => Transform::from_translation(caster + Vec3::new(0.25, 1.75 * stature, -0.95))
            .looking_at(caster + Vec3::Y * 1.67 * stature, Vec3::Y),
        View::Across => {
            let Orbit {
                distance, pitch, ..
            } = Orbit::default();
            let focus = caster + Vec3::Y * 1.1 * stature;
            let flat = (ahead * 0.8 + right).normalize_or(Vec3::X);
            let away = flat * pitch.cos() + Vec3::Y * pitch.sin();
            Transform::from_translation(focus + away * distance).looking_at(focus, Vec3::Y)
        }
        View::Blade => Transform::from_translation(
            caster + right * 1.7 + ahead * 0.9 + Vec3::Y * 1.45 * stature,
        )
        .looking_at(caster + Vec3::Y * stature, Vec3::Y),
        View::Game | View::Close => {
            let eye = caster - ahead * 3.2 + right * 2.5 + Vec3::Y * 1.9;
            let toward = Quat::from_rotation_y(0.35) * ahead - Vec3::Y * 0.09;
            Transform::from_translation(eye).looking_to(toward, Vec3::Y)
        }
        View::Impact
        | View::Wall
        | View::WallEnd
        | View::WallBehind
        | View::Around
        | View::Orbit
        | View::OrbitCaster
        | View::OrbitAlly => {
            let eye = target - ahead * 4.0 + right * 2.6 + Vec3::Y * 1.9;
            Transform::from_translation(eye).looking_at(target + Vec3::Y * 1.2, Vec3::Y)
        }
    }
}
