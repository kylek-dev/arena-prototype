//! Sea water as an effect (ADR 0225): the shapes `paint = "water"` is drawn
//! on, worked out here instead of being read from `shapes.glb`, and what the
//! paint needs of a vertex. `fx.wesl`'s `water` is the paint: a dark, heavy
//! body lit by the sky and one fixed light, with foam where it breaks.
use std::f32::consts::{PI, TAU};

use bevy::math::{Mat3, Vec2, Vec3};

use super::{
    Draw, Emitter, hash, nacre,
    write::{FxGeometry, Look, Shape, wander},
};
use crate::spell_vfx::fx_data::{Paint, ShapeName};

/// What the second byte of a vertex's `sheet` says for this paint; the third
/// is how much of it is foam. `fx.wesl` too.
pub(super) const MODE: u8 = 3;
/// Sides of a rope of water (a ribbon with this paint).
pub(super) const SIDES: usize = 6;

/// `normal` where `water` reads it: the sprite's layer, the noise's bend and
/// the glow of an eroding edge mean nothing to it.
pub(super) fn turned(normal: Vec3, paint: Paint, params: &mut [f32; 4], hot: &mut [f32; 4]) {
    if matches!(paint, Paint::Water | Paint::Nacre | Paint::Picture) {
        (params[0], hot[3], params[2]) = (normal.x, normal.y, normal.z);
    }
}

/// A sheet of `across` by `down` faces. `at` gives a point and its place in
/// the noise from two shares, across it and from its crest (0) to its foot (1).
pub(super) fn sheet(across: usize, down: usize, at: impl Fn(f32, f32) -> (Vec3, Vec2)) -> Shape {
    let mut shape = Shape::default();
    for j in 0..=down {
        for i in 0..=across {
            let (u, v) = (i as f32 / across as f32, j as f32 / down as f32);
            let (point, flow) = at(u, v);
            let step = 0.004;
            let along = at(u + step, v).0 - at(u - step, v).0;
            let below = at(u, (v + step).min(1.0)).0 - at(u, (v - step).max(0.0)).0;
            shape.positions.push(point);
            shape.uvs.push(Vec2::new(u, v));
            shape.flow.push(flow);
            shape.normals.push(along.cross(below).normalize_or(Vec3::Y));
        }
    }
    let row = across as u32 + 1;
    for j in 0..down as u32 {
        for i in 0..across as u32 {
            let a = j * row + i;
            shape
                .indices
                .extend([a, a + row, a + 1, a + 1, a + row, a + row + 1]);
        }
    }
    shape
}

/// A point `share` of the way along `way`.
pub(super) fn along(way: &[(f32, f32)], share: f32) -> (f32, f32) {
    let x = share.clamp(0.0, 1.0) * (way.len() - 1) as f32;
    let k = (x as usize).min(way.len() - 2);
    let f = x - k as f32;
    let (p, q) = (way[k.saturating_sub(1)], way[k]);
    let (r, s) = (way[k + 1], way[(k + 2).min(way.len() - 1)]);
    // Catmull-Rom: a wave has no corners.
    let bend = |p: f32, q: f32, r: f32, s: f32| {
        0.5 * (2.0 * q
            + (r - p) * f
            + (2.0 * p - 5.0 * q + 4.0 * r - s) * f * f
            + (3.0 * q - p - 3.0 * r + s) * f * f * f)
    };
    (bend(p.0, q.0, r.0, s.0), bend(p.1, q.1, r.1, s.1))
}

/// A breaking wave seen from its end: from the lip back over the crest and
/// down (height, forward).
const BACK: [(f32, f32); 8] = [
    (0.62, 0.50),
    (0.86, 0.43),
    (1.00, 0.27),
    (0.92, 0.08),
    (0.66, -0.12),
    (0.40, -0.38),
    (0.17, -0.74),
    (-0.04, -1.16),
];
/// And from the lip down the hollow to the foot.
const FACE: [(f32, f32); 7] = [
    (0.62, 0.50),
    (0.76, 0.34),
    (0.76, 0.14),
    (0.58, 0.01),
    (0.33, 0.02),
    (0.12, 0.16),
    (-0.04, 0.42),
];

/// A breaking wave, 1 across and 1 high, rolling forward (-Z): a long back, a
/// crest thrown over and a hollow face. It is lower to its ends, and uneven.
fn breaker() -> Shape {
    let side = |way: &'static [(f32, f32)], wide: f32, reach: f32| {
        sheet(28, 12, move |u, v| {
            let s = 2.0 * u - 1.0;
            let tall = (1.0 - s.abs().powi(11)).max(0.0)
                * (0.84 - 0.10 * s * s + 0.10 * (s * 4.3 + 0.6).sin() + 0.07 * (s * 10.3).sin());
            // The ends lag behind the middle and curl less.
            let lags = 0.12 * s * s + 0.05 * (s * 7.0 + 1.0).sin();
            let (high, ahead) = along(way, v);
            (
                Vec3::new(0.5 * s, high * tall, lags - ahead * (0.35 + 0.65 * tall)),
                Vec2::new(u * wide, v * reach),
            )
        })
    };
    let mut wave = side(&FACE, 2.6, 0.35);
    join(&mut wave, side(&BACK, 2.0, 1.0));
    wave
}

impl Shape {
    /// Water lying on the floor: level all over, its middle as thick as the
    /// rest.
    fn lying(mut self) -> Self {
        self.normals.fill(Vec3::Y);
        self.level = true;
        for uv in &mut self.uvs {
            uv.y = 1.0 - 0.70 * uv.y;
        }
        self
    }
}

/// Lumps of water flung apart, the farthest 1 out: long drops, thick at the
/// head, that grow and part as the shape grows.
fn gouts() -> Shape {
    let mut all = Shape::default();
    for k in 0..26u32 {
        let roll = |salt: u32| hash(k * 7 + 3, salt) as f32 / u32::MAX as f32;
        let (sin, cos) = ((k as f32 + 0.8 * roll(1)) / 26.0 * TAU).sin_cos();
        // Up and out, never down through the floor.
        let up = 0.15 + 1.1 * roll(2);
        let way = Vec3::new(sin, up, -cos).normalize();
        let head = way * (0.45 + 0.55 * roll(3));
        let long = 0.10 + 0.16 * roll(4);
        let thick = 0.014 + 0.030 * roll(5) * roll(5);
        let side = way.any_orthonormal_vector();
        let other = way.cross(side);
        join(
            &mut all,
            sheet(5, 4, move |u, v| {
                let (sin, cos) = (u * TAU).sin_cos();
                let round = (v * PI).sin() * (1.0 - 0.55 * v);
                (
                    head - way * (v * long) + (side * cos + other * sin) * thick * round,
                    Vec2::new(k as f32 * 0.37 + u * 0.3, v * 0.3),
                )
            }),
        );
    }
    for uv in &mut all.uvs {
        // Foam at the head, and no foot: a lump is whole.
        uv.y = 0.12 + 0.3 * uv.y;
    }
    all
}

/// `more` added to `shape`.
pub(super) fn join(shape: &mut Shape, more: Shape) {
    let base = shape.positions.len() as u32;
    shape.positions.extend(more.positions);
    shape.uvs.extend(more.uvs);
    shape.flow.extend(more.flow);
    shape.normals.extend(more.normals);
    shape
        .indices
        .extend(more.indices.iter().map(|index| base + index));
}

/// How high the water of a `splash` stands at `turn` of the way round: thrown
/// up in a few unlike tongues.
fn thrown(turn: f32) -> f32 {
    let a = turn * TAU;
    0.74 + 0.15 * (a + 0.7).sin() + 0.08 * (3.0 * a + 2.1).sin() + 0.05 * (7.0 * a).sin()
}

/// Water standing round a body, 1 out at its foot and up to 1 high: narrower
/// at the waist, falling open at its uneven top.
fn splash() -> Shape {
    sheet(48, 8, |u, v| {
        let (sin, cos) = (u * TAU).sin_cos();
        let rise = 1.0 - v;
        let a = u * TAU;
        let lean = 0.06 * (3.0 * a + 1.0).sin();
        // Its foot is no circle either.
        let runs =
            0.07 * (2.0 * a + 2.3).sin() + 0.05 * (5.0 * a + 0.8).sin() + 0.035 * (11.0 * a).sin();
        let out = 1.0 - 0.30 * (rise * PI * 0.55).sin()
            + 0.26 * rise.powi(4)
            + lean * rise
            + runs * (1.0 - 0.6 * rise)
            // It bulges and hollows as it stands, never a curtain.
            + 0.05 * (v * 8.0 + 4.0 * a).sin()
            + 0.03 * (v * 13.0 - 7.0 * a + 1.0).sin();
        (
            Vec3::new(sin * out, rise * thrown(u) - 0.02, -cos * out),
            Vec2::new(u * 8.0, v * 0.9),
        )
    })
}

/// A wave reared at a body's left and curling over its head, 1 out and up to
/// 1 high: hollow toward the body, and falling away before and behind it.
fn curl() -> Shape {
    // From the lip back over the crest and down the face (height, out).
    const FACE: [(f32, f32); 9] = [
        (0.70, -0.52),
        (0.88, -0.36),
        (0.99, -0.04),
        (1.00, 0.36),
        (0.90, 0.72),
        (0.68, 0.94),
        (0.40, 1.00),
        (0.16, 0.98),
        (-0.02, 1.12),
    ];
    sheet(40, 14, |u, v| {
        let s = 2.0 * u - 1.0;
        let a = s * 1.12;
        // It runs down to nothing at both ends, so neither shows an edge.
        let tall = (1.0 - s.abs().powf(3.4)).max(0.0)
            * (0.92 + 0.06 * (s * 5.0 + 0.6).sin() + 0.04 * (s * 13.0).sin());
        let (high, out) = along(&FACE, v);
        // Its ends are low, and do not reach over.
        let over = ((tall - 0.1) / 0.65).clamp(0.0, 1.0);
        let out = 1.0
            + (out - 1.0) * over * (0.9 + 0.1 * (s * 9.0).sin())
            + 0.03 * (v * 9.0 + s * 6.0).sin();
        let (sin, cos) = a.sin_cos();
        (
            Vec3::new(-cos * out, high * tall, sin * (0.75 + 0.25 * out.abs())),
            Vec2::new(u * 4.0, v * 1.5),
        )
    })
}

/// A breaking wave bent about one side of a body (forward, -Z), some 1 out and
/// up to 1 high: its back to the body, its crest thrown out away from it. It
/// runs down to nothing at both ends.
fn lee() -> Shape {
    let side = |way: &'static [(f32, f32)], reach: f32| {
        sheet(20, 8, move |u, v| {
            let s = 2.0 * u - 1.0;
            let (sin, cos) = (s * 0.98).sin_cos();
            let tall = (1.0 - s.abs().powi(5)).max(0.0)
                * (0.90 + 0.05 * (s * 4.3 + 0.6).sin() + 0.04 * (s * 9.3).sin());
            let (high, ahead) = along(way, v);
            let out = 0.86 + ahead * 0.42 * (0.35 + 0.65 * tall) + 0.03 * (s * 7.0 + 1.0).sin();
            (
                Vec3::new(sin * out, high * tall, -cos * out),
                Vec2::new(u * 3.0, v * reach),
            )
        })
    };
    let mut wave = side(&FACE, 0.35);
    join(&mut wave, side(&BACK, 1.0));
    wave
}

/// Water welling up through the floor, 1 out and 1 high: one uneven mound.
fn boil() -> Shape {
    let mut mound = sheet(30, 9, |u, v| {
        let a = u * TAU;
        let (sin, cos) = a.sin_cos();
        let edge = 0.90 + 0.06 * (2.0 * a + 1.1).sin() + 0.05 * (3.0 * a + 0.2).sin();
        let lumps = 0.80 + 0.16 * v * (3.0 * a + 0.9).sin() + 0.10 * v * (5.0 * a + 2.0).sin();
        let high = (0.5 + 0.5 * (v * PI).cos()) * lumps;
        let at = Vec3::new(sin * v * edge, high - 0.02, -cos * v * edge);
        (at, Vec2::new(at.x, at.z) * 0.9)
    });
    for uv in &mut mound.uvs {
        // Its middle is its top, not a torn crest.
        uv.y = 0.24 + 0.76 * uv.y;
    }
    mound
}

/// Shallow water on the floor, 1 out: an uneven, rounded rim and a level
/// middle. Its noise lies flat, so it can stand still while its unit turns.
fn pool() -> Shape {
    sheet(40, 6, |u, v| {
        let a = u * TAU;
        let (sin, cos) = a.sin_cos();
        let edge = 0.90
            + 0.05 * (2.0 * a + 0.4).sin()
            + 0.04 * (3.0 * a + 2.0).sin()
            + 0.025 * (7.0 * a).sin();
        let out = (1.0 - v).powf(0.7) * edge;
        let deep = (1.0 - (1.0 - v).powi(6)).sqrt();
        let at = Vec3::new(sin * out, 0.028 * deep, -cos * out);
        (at, Vec2::new(at.x, at.z) * 0.8)
    })
    .lying()
}

/// Water turning into a hole, 1 out: a raised, uneven rim, and long furrows
/// wound down to its middle. It is meant to be turned clockwise, as seen from above.
fn eddy() -> Shape {
    let mut eddy = sheet(56, 12, |u, v| {
        let out = 1.0 - v * 0.985;
        // Two arms stand higher than the water between them.
        let wound = u * TAU + 2.4 * (1.0 - out).powf(0.8);
        let (sin, cos) = (u * TAU).sin_cos();
        let rim = (-((out - 0.80) / 0.17).powi(2)).exp();
        let arm = 0.5 + 0.5 * (2.0 * wound + 0.6).sin();
        let high = (0.030 + 0.075 * rim * (0.45 + 0.55 * arm) + 0.030 * arm * out)
            * (1.0 - ((out - 0.93) / 0.07).clamp(0.0, 1.0));
        (
            Vec3::new(sin * out, high, -cos * out),
            // Furrows: long round it, close together across.
            Vec2::new(out * 2.6, u * 3.0 + 1.15 * (1.0 - out).powf(0.8)),
        )
    });
    eddy.level = true;
    eddy
}

/// A bell, its mouth down at 0 and its crown at 1, with a clapper. It wears a
/// piece of the `verdict` layer, beaten metal.
fn bell() -> Shape {
    // Outside from the crown to the lip, then in under it (height, out).
    const SIDE: [(f32, f32); 10] = [
        (0.90, 0.02),
        (0.90, 0.17),
        (0.83, 0.25),
        (0.62, 0.29),
        (0.36, 0.33),
        (0.16, 0.41),
        (0.05, 0.50),
        (0.00, 0.50),
        (0.04, 0.42),
        (0.30, 0.28),
    ];
    let turned = |side: &'static [(f32, f32)], down: usize, off: Vec3| {
        sheet(18, down, move |u, v| {
            let (sin, cos) = (u * TAU).sin_cos();
            let (high, out) = along(side, v);
            (
                off + Vec3::new(sin * out, high, -cos * out),
                Vec2::new(u, v),
            )
        })
    };
    let mut bell = turned(&SIDE, 18, Vec3::ZERO);
    // The loop it hung from, and the clapper.
    const LOOP: [(f32, f32); 5] = [
        (1.06, 0.0),
        (1.05, 0.06),
        (0.98, 0.08),
        (0.92, 0.06),
        (0.88, 0.05),
    ];
    const CLAPPER: [(f32, f32); 6] = [
        (0.45, 0.02),
        (0.10, 0.025),
        (0.04, 0.07),
        (-0.03, 0.085),
        (-0.09, 0.05),
        (-0.11, 0.0),
    ];
    join(&mut bell, turned(&LOOP, 4, Vec3::ZERO));
    join(&mut bell, turned(&CLAPPER, 8, Vec3::ZERO));
    // On the metal of the layer, none of its edges; tiles there and back.
    for uv in &mut bell.uvs {
        let fold = |x: f32, times: f32| ((x * times).rem_euclid(2.0) - 1.0).abs();
        *uv = Vec2::new(0.40 + 0.22 * fold(uv.x, 4.0), 0.36 + 0.36 * fold(uv.y, 2.0));
    }
    bell.flow.clear();
    bell
}

/// The farthest first, of `faces` of `shape`: painted over one another, they
/// hide what is behind them, the shape's own far side too. `near` is how far
/// each point of it is from the eye (squared). In `STEPS` steps from the
/// nearest to the farthest, a hand's width at most, instead of face by face.
fn far_first(shape: &Shape, near: &[f32], base: u32, out: &mut Vec<u32>) {
    const STEPS: usize = 128;
    let (low, high) = near
        .iter()
        .fold((f32::MAX, f32::MIN), |(l, h), d| (l.min(*d), h.max(*d)));
    let scale = (STEPS - 1) as f32 / (3.0 * (high - low).max(1e-6));
    let faces = shape.indices.as_chunks::<3>().0;
    let step = |face: &[u32; 3]| {
        let sum = near[face[0] as usize] + near[face[1] as usize] + near[face[2] as usize];
        STEPS - 1 - (((sum - 3.0 * low) * scale) as usize).min(STEPS - 1)
    };
    let mut starts = [0usize; STEPS + 1];
    for face in faces {
        starts[step(face) + 1] += 1;
    }
    for k in 0..STEPS {
        starts[k + 1] += starts[k];
    }
    let first = out.len();
    out.resize(first + faces.len() * 3, 0);
    for face in faces {
        let at = &mut starts[step(face)];
        let to = first + *at * 3;
        *at += 1;
        for (slot, index) in out[to..to + 3].iter_mut().zip(face) {
            *slot = base + index;
        }
    }
}

/// Writes a copy of `shape` painted as water or shell: `place` and `face` take its
/// points and normals into the world from `origin`, `eye` sees it.
#[allow(clippy::too_many_arguments)]
pub(super) fn body(
    out: &mut FxGeometry,
    shape: &Shape,
    look: &Look,
    (origin, place, face): (Vec3, Mat3, Mat3),
    (scroll, tile): (Vec2, Vec2),
    (noise, scale): (Vec2, f32),
    sheet: [u8; 4],
    eye: Vec3,
) {
    let base = out.positions.len() as u32;
    let count = shape.positions.len();
    let mut near = Vec::with_capacity(count);
    out.positions.extend(shape.positions.iter().map(|point| {
        let at = origin + place * *point;
        near.push(at.distance_squared(eye));
        at.to_array()
    }));
    out.uvs
        .extend(shape.uvs.iter().map(|uv| (*uv * tile + scroll).to_array()));
    let flow = if shape.flow.len() == count {
        &shape.flow
    } else {
        &shape.uvs
    };
    out.noise_uvs
        .extend(flow.iter().map(|at| (noise + *at * scale).to_array()));
    let [_, gone, _, solid] = look.params;
    let [r, g, b, _] = look.hot;
    for normal in &shape.normals {
        let n = (face * *normal).normalize_or(Vec3::Y);
        // As `turned`.
        out.params.push([n.x, gone, n.z, solid]);
        out.hots.push([r, g, b, n.y]);
    }
    let whole = out.positions.len();
    out.params.resize(whole, look.params);
    out.hots.resize(whole, look.hot);
    out.bodies.resize(whole, look.body);
    out.sheets.resize(whole, sheet);
    if shape.level {
        // Nothing of it stands before the rest of it.
        out.indices
            .extend(shape.indices.iter().map(|index| base + index));
    } else {
        far_first(shape, &near, base, &mut out.indices);
    }
}

/// The shapes this file makes.
pub(super) fn shape(name: ShapeName) -> Option<Shape> {
    Some(match name {
        ShapeName::Breaker => breaker(),
        ShapeName::Splash => splash(),
        ShapeName::Pool => pool(),
        ShapeName::Eddy => eddy(),
        ShapeName::Bell => bell(),
        ShapeName::Gouts => gouts(),
        ShapeName::Curl => curl(),
        ShapeName::Lee => lee(),
        ShapeName::Boil => boil(),
        ShapeName::Valves => nacre::valves(),
        _ => return None,
    })
}

/// A rope of water along `points`, from its head back: round, thicker and
/// thinner along its length, its `size` across. `share` is how far back a
/// point lies.
#[allow(clippy::too_many_arguments)]
pub(super) fn rope(
    out: &mut FxGeometry,
    e: &Emitter,
    d: &Draw,
    points: &[Vec3],
    share: impl Fn(usize) -> f32,
    look: &Look,
    noise: Vec2,
    now: f32,
) {
    let last = points.len() - 1;
    let base = out.positions.len() as u32;
    let mut side = Vec3::ZERO;
    let mut gone = 0.0;
    for (k, point) in points.iter().enumerate() {
        let back = share(k);
        if k > 0 {
            gone += point.distance(points[k - 1]);
        }
        let way = (points[k.saturating_sub(1)] - points[(k + 1).min(last)]).normalize_or(Vec3::Z);
        // Carried along the line, so the rope never twists on itself.
        let start = if side == Vec3::ZERO {
            way.any_orthonormal_vector()
        } else {
            side
        };
        side = (start - way * start.dot(way)).normalize_or(way.any_orthonormal_vector());
        let other = way.cross(side);
        let taper = if e.tip > 0.0 {
            (gone / e.tip).min(1.0).sqrt()
        } else {
            1.0
        };
        let lumps = 1.0 + 0.38 * wander(gone * 2.2 - now * 5.0, (d.seed % 97) as f32);
        // Both ends close.
        let shut = if k == 0 || k == last { 0.0 } else { 1.0 };
        let half = e.size.at(back) * d.size * taper * 0.5 * lumps * shut;
        let colour = e.color_at(&d.colors, back);
        for turn in 0..=SIDES {
            let round = turn as f32 / SIDES as f32;
            let (sin, cos) = (round * TAU).sin_cos();
            let normal = side * cos + other * sin;
            let (mut params, mut hot) = (look.params, look.hot);
            params[1] = 1.0 - (1.0 - params[1]) * (1.0 - e.tail_dissolve * back);
            turned(normal, e.paint, &mut params, &mut hot);
            out.positions.push((*point + normal * half).to_array());
            // Just under the crest of a wave: foam runs in it, and it frays.
            out.uvs.push([back, 0.17]);
            let place = Vec2::new(gone * 0.9 * e.noise_scale, round);
            out.noise_uvs.push((noise + place).to_array());
            let [r, g, b, alpha] = look.body;
            out.bodies
                .push([r * colour.x, g * colour.y, b * colour.z, alpha]);
            out.hots.push(hot);
            out.params.push(params);
            out.sheets.push(look.sheet);
        }
        if k > 0 {
            let row = SIDES as u32 + 1;
            let at = base + k as u32 * row;
            for turn in 0..SIDES as u32 {
                let (a, b) = (at + turn - row, at + turn);
                out.indices.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
    }
}
