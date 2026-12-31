//! Shells grown over a body's upper half (ADR 0225, Nacre Mantle): scallops
//! that hug the chest, the back, the shoulders and the upper arms and stand a
//! little off them, each lip lying over the hinge of the next. `fx.wesl`'s
//! `nacre` paints them: it cuts their ridged, chipped rims.
use bevy::math::{Vec2, Vec3};

use super::{
    sea::{along, join, sheet},
    write::Shape,
};

/// What the second byte of a vertex's `sheet` says for this paint.
pub(super) const MODE: u8 = 4;

/// One scallop: its hinge on the body, its size across and down (m), how far
/// it leans to a side (radians) and how far its lip stands off.
type Valve = ([f32; 2], [f32; 2], f32, f32);

/// The trunk: the hinge is `[turns round from the front (radians), height
/// from the chest]`. Unlike sizes and leans; the gaps between show the body.
const TRUNK: [Valve; 13] = [
    // Low ones first: the higher lie over them.
    ([-0.66, 0.02], [0.27, 0.25], 0.16, 0.030),
    ([0.56, 0.04], [0.31, 0.28], -0.10, 0.034),
    ([2.55, 0.13], [0.32, 0.29], 0.12, 0.034),
    ([3.62, 0.15], [0.33, 0.30], -0.14, 0.036),
    ([1.55, 0.03], [0.20, 0.21], 0.20, 0.024),
    ([4.66, 0.07], [0.21, 0.23], -0.16, 0.026),
    ([-0.10, 0.18], [0.29, 0.25], 0.08, 0.040),
    ([-0.80, 0.33], [0.31, 0.28], 0.22, 0.040),
    ([0.78, 0.335], [0.29, 0.26], -0.24, 0.040),
    ([2.48, 0.38], [0.33, 0.32], -0.12, 0.046),
    ([3.82, 0.385], [0.32, 0.29], 0.16, 0.046),
    ([0.04, 0.32], [0.24, 0.22], -0.08, 0.052),
    ([3.10, 0.42], [0.28, 0.25], 0.06, 0.060),
];

/// A shoulder and its upper arm: the hinge is `[how far down it from the neck
/// (m), round it to the front (radians)]`.
const ARM: [Valve; 4] = [
    ([0.22, -0.50], [0.23, 0.22], 0.12, 0.028),
    ([0.20, 0.52], [0.25, 0.23], -0.14, 0.030),
    ([0.10, -0.42], [0.28, 0.24], 0.16, 0.040),
    ([0.03, 0.30], [0.32, 0.26], -0.08, 0.052),
];

/// A shoulder from the neck out and down the upper arm (out, up).
const SHOULDER: [(f32, f32); 6] = [
    (0.115, 0.325),
    (0.195, 0.330),
    (0.275, 0.285),
    (0.325, 0.205),
    (0.355, 0.110),
    (0.375, 0.010),
];
/// How long that line is (m).
const SHOULDER_LONG: f32 = 0.45;

/// The trunk's skin at `turn` from the front and `high` over the chest, and
/// its way out. Squarer than round, deeper behind than in front.
fn trunk(turn: f32, high: f32) -> (Vec3, Vec3) {
    let (sin, cos) = turn.sin_cos();
    // A breast in front, shoulder blades behind.
    let full = (high.clamp(-0.10, 0.20) + 0.10) / 0.30;
    let wide = 0.215 + 0.030 * full - 0.35 * (high - 0.26).max(0.0);
    let deep = if cos > 0.0 {
        0.215 + 0.085 * full - 0.40 * (high - 0.20).max(0.0)
    } else {
        0.250 + 0.105 * full - 0.35 * (high - 0.32).max(0.0)
    };
    let bent = |x: f32| x.abs().powf(0.8).copysign(x);
    let at = Vec3::new(wide * bent(sin), high, -deep * bent(cos));
    (at, Vec3::new(sin / wide, 0.0, -cos / deep).normalize())
}

/// A shoulder's skin `far` down it and `turn` round it to the front.
fn shoulder(side: f32, far: f32, turn: f32) -> (Vec3, Vec3) {
    const THICK: f32 = 0.105;
    // A body on guard carries its shoulders behind its feet's middle.
    const BACK: f32 = 0.085;
    let at = |far: f32| {
        let (out, up) = along(&SHOULDER, far / SHOULDER_LONG);
        Vec2::new(out, up)
    };
    let way = (at(far + 0.03) - at(far - 0.03)).normalize_or(Vec2::NEG_Y);
    let away = Vec2::new(-way.y, way.x);
    let (sin, cos) = turn.sin_cos();
    let ridge = at(far) - away * THICK * (1.0 - cos);
    let out = Vec3::new(away.x * cos * side, away.y * cos, -sin);
    (Vec3::new(ridge.x * side, ridge.y, BACK - THICK * sin), out)
}

/// A scallop on the skin `on` gives for a point `(across, down)` from its
/// hinge. `place` sets its patch of the noise.
fn valve(
    (_, [wide, long], lean, lift): Valve,
    place: f32,
    on: impl Fn(Vec2) -> (Vec3, Vec3),
) -> Shape {
    // How far the fan opens to each side.
    const OPEN: f32 = 1.05;
    let turn = Vec2::from_angle(lean);
    sheet(9, 5, move |u, v| {
        let far = 0.10 + 0.90 * v;
        let (sin, cos) = ((u - 0.5) * 2.0 * OPEN).sin_cos();
        let flat = Vec2::new(
            sin / OPEN.sin() * 0.5 * wide * far.powf(0.8),
            far * long * (0.35 * cos + 0.65 * cos.sqrt()),
        );
        let (skin, out) = on(turn.rotate(flat));
        // Domed across, and its lip off the skin.
        let side = 2.0 * u - 1.0;
        let dome = 0.036 * (1.0 - side * side) * (3.0 * v).min(1.0);
        (
            skin + out * (0.006 + lift * v.powf(1.3) + dome),
            Vec2::new(place * 0.37 + u * 0.42, place * 0.61 + v * 0.42),
        )
    })
}

/// All of them, about a chest at 0.
pub(super) fn valves() -> Shape {
    let mut all = Shape::default();
    let mut place = 0.0;
    for one in TRUNK {
        let [turn, high] = one.0;
        place += 1.0;
        join(
            &mut all,
            valve(one, place, |at| trunk(turn + at.x / 0.23, high - at.y)),
        );
    }
    for side in [-1.0, 1.0] {
        for one in ARM {
            let [far, turn] = one.0;
            place += 1.0;
            join(
                &mut all,
                valve(one, place, |at| {
                    shoulder(side, far + at.y, turn - side * at.x / 0.125)
                }),
            );
        }
    }
    all
}
