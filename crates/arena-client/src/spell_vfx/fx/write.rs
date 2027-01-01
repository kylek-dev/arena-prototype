//! Particles, sprites, meshes and ribbons as vertices: [`FxGeometry`], and
//! the [`Shapes`] meshes are made of.

use std::f32::consts::{PI, TAU};
use std::sync::LazyLock;

use bevy::mesh::{Indices, VertexAttributeValues};
use bevy::prelude::*;

use crate::arena_scene::ground::Ground;
use crate::spell_vfx::fx::{
    ATTRIBUTE_HOT, ATTRIBUTE_PARAMS, ATTRIBUTE_SHEET, Draw, Particle, frame, hash, lerp, nacre,
    sea, torn,
};
use crate::spell_vfx::fx_data::{Align, Blend, Emitter, Orient, Paint, ShapeName};
/// How bright a warp with no tint is drawn where it cannot bend anything.
const FAINT: f32 = 0.15;
/// How long before it goes a face begins to glow, as a share of `dissolve`.
const GOING: f32 = 0.14;
/// What the second byte of a vertex's `sheet` says for `paint = "picture"`;
/// the third is its layer. `fx.wesl` too.
const PICTURE: u8 = 5;
/// Pieces a crumbling mesh breaks into.
const PIECES: u32 = 24;
const SWEEP_TAIL: f32 = 0.35;
/// Share of a swept ribbon's life its head takes to cross the arc, and the
/// share after which its tail sets off.
const SWEEP_HEAD: f32 = 0.6;
/// Segments a ribbon is drawn in.
const RIBBON_SEGMENTS: usize = 32;
/// Towards the light the facets of broken glass catch: high, from the left
/// of a map's north. One fixed light, so a blade flashes as it turns.
pub(super) const FACET_LIGHT: Vec3 = Vec3::new(-0.46, 0.74, 0.49);
/// How far toward the eye what comes off a worn blade is drawn at least (m). In a
/// hand it may lie behind the blade; on a back that is inside the body.
const ON_BACK: f32 = 0.01;
/// Set on a sheet's `grid` in [`ATTRIBUTE_SHEET`]: its UVs wrap inside a
/// cell (a scrolling strip) rather than end at its edge. `fx.wesl` too.
pub(super) const TILED: u8 = 0x80;

/// Ground-lying quads sit this far above the floor, over the ground
/// areas' decals.
const GROUND_LIFT: f32 = 0.03;

/// The camera, for quads that face it and for sorting.
#[derive(Clone, Copy, Debug)]
pub(crate) struct View {
    pub eye: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub ground: Ground,
}

impl View {
    /// How high a level quad `size` metres across lies at `at`.
    pub(super) fn floor(&self, at: Vec3, size: f32) -> f32 {
        self.ground.mark(at, size * 0.5) + GROUND_LIFT
    }
}

/// The flipbook cell `frame` of `frames`, as a UV offset and scale.
pub(super) fn cell(frames: u32, frame: u32) -> (Vec2, Vec2) {
    let grid = match frames {
        4 => 2,
        16 => 4,
        _ => 1,
    };
    let frame = frame % (grid * grid);
    (
        Vec2::new((frame % grid) as f32, (frame / grid) as f32) / grid as f32,
        Vec2::splat(1.0 / grid as f32),
    )
}

/// A sheet's cells at `age` seconds into a life, `t` of the way through
/// it: the one shown, the next and how far between, as the shader takes
/// them. They cross-blend, so a sheet plays smoothly at any rate; at `fps`
/// it loops, otherwise it runs once from its first cell to its last.
pub(super) fn sheet_cells(e: &Emitter, age: f32, t: f32) -> [u8; 4] {
    if e.grid == 0 {
        return [0; 4];
    }
    let count = u32::from(e.grid) * u32::from(e.grid);
    let (at, next): (f32, fn(u32, u32) -> u32) = if e.fps > 0.0 {
        (age.max(0.0) * e.fps, |i, count| (i + 1) % count)
    } else {
        (t.clamp(0.0, 1.0) * (count - 1) as f32, |i, count| {
            (i + 1).min(count - 1)
        })
    };
    let shown = at as u32 % count;
    let between = (at.fract() * 255.0).round() as u8;
    [e.grid, shown as u8, next(shown, count) as u8, between]
}

/// Whether a flipbook stays upright, as a flame must: a layer's always
/// does, a sheet's unless it is given a `spin` (a tumbling puff of smoke,
/// which then also starts turned at random).
pub(super) fn upright(e: &Emitter) -> bool {
    e.align == Align::Upright || e.frames > 1 || (e.grid > 0 && e.spin == [0.0, 0.0])
}

fn frame_of(e: &Emitter, age: f32, t: f32) -> u32 {
    if e.frames <= 1 {
        return 0;
    }
    if e.fps > 0.0 {
        (age * e.fps) as u32 % e.frames
    } else {
        ((t * e.frames as f32) as u32).min(e.frames - 1)
    }
}

/// What a quad's vertices share.
#[derive(Clone, Copy)]
pub(super) struct Look {
    pub(super) body: [f32; 4],
    pub(super) hot: [f32; 4],
    pub(super) params: [f32; 4],
    pub(super) sheet: [u8; 4],
}

pub(super) fn look(e: &Emitter, body: Vec3, hot: Vec3, (age, t): (f32, f32), light: f32) -> Look {
    let brightness = e.brightness.at(t) * light;
    let alpha = e.alpha.at(t).clamp(0.0, 1.0);
    // A warp's colours are what it tints and lights its rim with; how much
    // is its own number.
    let shown = if e.blend == Blend::Warp {
        light
    } else {
        brightness
    };
    Look {
        body: (body * shown).extend(alpha).to_array(),
        hot: (hot * shown).extend(e.edge).to_array(),
        params: [
            // `fx.wesl` unpacks the two.
            f32::from(e.layer) + f32::from(e.bend) * 256.0,
            e.dissolve.at(t),
            e.distort,
            match e.blend {
                Blend::Alpha => 2.0 + e.wash,
                Blend::Add => e.cover,
                // How far it tints what it bends.
                Blend::Warp => brightness,
            },
        ],
        sheet: match e.paint {
            Paint::Sprite => sheet_cells(e, age, t),
            Paint::Torn => [0, torn::MODE, (e.lip * 255.0).round() as u8, 0],
            Paint::Water => [0, sea::MODE, (e.lip * 255.0).round() as u8, 0],
            Paint::Nacre => [0, nacre::MODE, 0, 0],
            Paint::Picture => [0, PICTURE, e.layer as u8, 0],
        },
    }
}

/// A quad centred on `centre` spanning `±u` and `±v`.
#[allow(clippy::too_many_arguments)]
pub(super) fn quad(
    out: &mut FxGeometry,
    centre: Vec3,
    (u, v): (Vec3, Vec3),
    (cell, span): (Vec2, Vec2),
    noise: (Vec2, f32),
    look: &Look,
) {
    let base = out.positions.len() as u32;
    for (corner, uv) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .into_iter()
        .zip([[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]])
    {
        out.positions
            .push((centre + u * corner.0 + v * corner.1).to_array());
        let uv = Vec2::from(uv);
        out.uvs.push((cell + uv * span).to_array());
        out.noise_uvs.push((noise.0 + uv * noise.1).to_array());
        out.bodies.push(look.body);
        out.hots.push(look.hot);
        out.params.push(look.params);
        out.sheets.push(look.sheet);
    }
    out.indices
        .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

/// The half-axes of a quad of `size` facing per `align`, turned `rot`.
pub(super) fn axes(
    align: Align,
    view: &View,
    size: f32,
    rot: f32,
    motion: Vec3,
    stretch: f32,
) -> (Vec3, Vec3) {
    let half = size * 0.5;
    match align {
        Align::Camera | Align::Upright => {
            let (sin, cos) = rot.sin_cos();
            (
                (view.right * cos + view.up * sin) * half,
                (view.up * cos - view.right * sin) * half,
            )
        }
        Align::Velocity => {
            let toward = view.right.cross(view.up);
            let flat = motion - toward * motion.dot(toward);
            let along = flat.normalize_or(view.right);
            let across = toward.cross(along).normalize_or(view.up);
            (
                along * (half + motion.length() * stretch * 0.5),
                across * half,
            )
        }
        Align::Along => {
            let way = Vec3::new(motion.x, 0.0, motion.z).normalize_or(Vec3::X);
            (
                way * (half + motion.length() * stretch * 0.5),
                Vec3::Y.cross(way) * half,
            )
        }
        // A scar's own axes are its line's (`scar`).
        Align::Ground | Align::Path => {
            let (sin, cos) = rot.sin_cos();
            (
                Vec3::new(cos, 0.0, sin) * half,
                Vec3::new(-sin, 0.0, cos) * half,
            )
        }
    }
}

pub(super) fn noise_origin(seed: u32) -> Vec2 {
    Vec2::new(
        (seed & 0xff) as f32 / 255.0,
        ((seed >> 8) & 0xff) as f32 / 255.0,
    )
}

/// `at`, brought `by` metres toward the eye.
pub(super) fn nearer(by: f32, at: Vec3, view: &View) -> Vec3 {
    at + (view.eye - at).normalize_or_zero() * by
}

pub(super) fn particle_quad(out: &mut FxGeometry, e: &Emitter, p: &Particle, view: &View) {
    let t = p.age / p.life;
    let size = e.size.at(t) * p.size;
    if size <= 0.0 {
        return;
    }
    let look = look(e, p.colour(e, t), p.hot, (p.age, t), p.light);
    if look.body[3] <= 0.0 {
        return;
    }
    let mut centre = nearer(
        if p.worn {
            e.nearer.max(ON_BACK)
        } else {
            e.nearer + p.clear.copysign(e.nearer)
        },
        p.position(),
        view,
    );
    if matches!(e.align, Align::Ground | Align::Along) {
        centre.y = centre.y.max(view.floor(centre, size));
    }
    let (mut across, high) = axes(e.align, view, size, p.rot, p.vel, e.stretch);
    if p.mirrored {
        across = -across;
    }
    let noise = noise_origin(p.seed) + Vec2::from(e.scroll) * p.age;
    quad(
        out,
        centre,
        (across, high),
        cell(e.frames, frame_of(e, p.age, t)),
        (noise, e.noise_scale),
        &look,
    );
}

/// The way a ball at `origin` is seen: toward the eye, and right and up
/// across that line.
fn ball_axes(origin: Vec3, view: &View) -> [Vec3; 3] {
    let toward = (view.eye - origin).normalize_or(Vec3::Z);
    let right = view.up.cross(toward).normalize_or(view.right);
    [toward, right, toward.cross(right)]
}

/// How many times the noise lies round a ball and from its top to its foot:
/// as large as over a sprite of its size, whole ones round it or they would
/// not meet.
fn noise_round(e: &Emitter) -> Vec2 {
    Vec2::new(
        (e.noise_scale * PI).round().max(1.0),
        e.noise_scale * PI * 0.5,
    )
}

/// A flying ball's faces round it and from its foot to its top. A fight throws
/// hundreds of them, each small and soft at its rim, so they are coarser than
/// the `shell` a single ball wears.
const BALL: (usize, usize) = (12, 6);
const BALL_CORNERS: usize = (BALL.0 + 1) * (BALL.1 + 1);

/// The corners of a ball of radius 1 with the place of each on the noise, laid
/// as on the `shell`, and its faces.
struct Ball {
    corners: Vec<(Vec3, Vec2)>,
    faces: Vec<[usize; 3]>,
}

static BALL_MESH: LazyLock<Ball> = LazyLock::new(|| {
    let (around, up) = BALL;
    let corners = (0..=up)
        .flat_map(|j| (0..=around).map(move |i| (i, j)))
        .map(|(i, j)| {
            let uv = Vec2::new(i as f32 / around as f32, j as f32 / up as f32);
            let (turn, rise) = ((TAU * uv.x).sin_cos(), (PI * (uv.y - 0.5)).sin_cos());
            let at = Vec3::new(rise.1 * turn.0, rise.0, -rise.1 * turn.1);
            // The exported shell counts from its top.
            (at, Vec2::new(uv.x, 1.0 - uv.y))
        })
        .collect();
    let faces = (0..up)
        .flat_map(|j| (0..around).map(move |i| (i, j)))
        .flat_map(|(i, j)| {
            let at = j * (around + 1) + i;
            let over = at + around + 1;
            // At a pole one side of the square is a point.
            let low = (j > 0).then_some([at, at + 1, over + 1]);
            let high = (j + 1 < up).then_some([at, over + 1, over]);
            [low, high]
        })
        .flatten()
        .collect();
    Ball { corners, faces }
});

/// A particle that is a ball (`round`), longer the way it flies by its
/// `stretch`: a body of fire or smoke that rolls by its `spin`. Only the half
/// toward the eye is written.
fn particle_ball(out: &mut FxGeometry, e: &Emitter, p: &Particle, view: &View) {
    let t = p.age / p.life;
    let size = e.size.at(t) * p.size;
    let look = look(e, p.colour(e, t), p.hot, (p.age, t), p.light);
    if size <= 0.0 || look.body[3] <= 0.0 {
        return;
    }
    let centre = p.position();
    let [toward, right, above] = ball_axes(centre, view);
    let pace = p.vel.length();
    let (turned, long) = if e.align == Align::Velocity && pace > 1e-3 {
        (
            Quat::from_rotation_arc(Vec3::Z, p.vel / pace) * Quat::from_rotation_z(p.rot),
            pace * e.stretch * 0.5,
        )
    } else {
        (Quat::from_rotation_y(p.rot), 0.0)
    };
    let scale = (e.scale * size + Vec3::Z * long).max(Vec3::splat(1e-3));
    let noise = noise_origin(p.seed) + (Vec2::from(e.scroll) * p.age).fract_gl();
    let tiles = noise_round(e);
    let (corner, span) = cell(e.frames, frame_of(e, p.age, t));
    let turned = Mat3::from_quat(turned);
    let (place, face) = (
        turned * Mat3::from_diagonal(scale),
        turned * Mat3::from_diagonal(scale.recip()),
    );
    let ball = &*BALL_MESH;
    let mut normals = [Vec3::Y; BALL_CORNERS];
    let mut facing = [0.0; BALL_CORNERS];
    for (k, (at, _)) in ball.corners.iter().enumerate() {
        normals[k] = (face * *at).normalize_or(Vec3::Y);
        facing[k] = normals[k].dot(toward);
    }
    let mut written = [u32::MAX; BALL_CORNERS];
    for face in &ball.faces {
        if face.iter().map(|k| facing[*k]).sum::<f32>() <= 0.0 {
            continue;
        }
        for &k in face {
            if written[k] == u32::MAX {
                written[k] = out.positions.len() as u32;
                let (at, uv) = ball.corners[k];
                let normal = normals[k];
                let shown = Vec2::new(normal.dot(right), -normal.dot(above)) * 0.5 + 0.5;
                out.positions.push((centre + place * at).to_array());
                out.uvs.push((corner + shown * span).to_array());
                out.noise_uvs.push((noise + uv * tiles).to_array());
            }
            out.indices.push(written[k]);
        }
    }
    // One look for the whole ball.
    let corners = out.positions.len();
    out.bodies.resize(corners, look.body);
    out.hots.resize(corners, look.hot);
    out.params.resize(corners, look.params);
    out.sheets.resize(corners, look.sheet);
}

/// A particle that is a thing of its own (`mesh`: a flying sliver of glass):
/// it tumbles about an axis of its own by its `spin`, and rests on the floor.
pub(super) fn particle_mesh(
    out: &mut FxGeometry,
    e: &Emitter,
    p: &Particle,
    shape: &Shape,
    view: &View,
) {
    if e.round {
        particle_ball(out, e, p, view);
        return;
    }
    let t = p.age / p.life;
    let size = e.size.at(t) * p.size;
    let look = look(e, p.colour(e, t), p.hot, (p.age, t), p.light);
    if size <= 0.0 || look.body[3] <= 0.0 {
        return;
    }
    let part = |n: u32| (hash(p.seed, n) >> 8) as f32 / (1 << 24) as f32 * 2.0 - 1.0;
    let axis = Vec3::new(part(1), part(2), part(3)).normalize_or(Vec3::Y);
    let turned = Quat::from_axis_angle(axis, p.rot)
        * Quat::from_euler(EulerRot::YXZ, part(4) * PI, part(5) * PI, part(6) * PI);
    let scale = e.scale * size;
    let mut centre = p.position();
    centre.y = centre.y.max(view.floor(centre, size) + 0.1 * size);
    let facing = scale.max(Vec3::splat(1e-3)).recip();
    let noise = noise_origin(p.seed);
    let sheet = tiled(look.sheet);
    let base = out.positions.len() as u32;
    let place = |index: usize| centre + turned * (shape.positions[index] * scale);
    for index in 0..shape.positions.len() {
        let at = place(index);
        let uv = shape.uvs[index];
        let (body, hot) = match shape.normals.get(index) {
            Some(normal) if e.facet > 0.0 => {
                let normal = (turned * (*normal * facing)).normalize_or(Vec3::Y);
                lit(
                    &look,
                    e.facet,
                    normal,
                    (view.eye - at).normalize_or(Vec3::Y),
                )
            }
            _ => (look.body, look.hot),
        };
        out.positions.push(at.to_array());
        out.uvs.push((uv * Vec2::from(e.uv_tile)).to_array());
        out.noise_uvs.push((noise + uv * e.noise_scale).to_array());
        out.bodies.push(body);
        out.hots.push(hot);
        out.params.push(look.params);
        out.sheets.push(sheet);
    }
    for face in shape.indices.as_chunks::<3>().0 {
        let [a, b, c] = face.map(|index| place(index as usize));
        if !e.solid || (b - a).cross(c - a).dot(view.eye - a) > 0.0 {
            out.indices.extend(face.iter().map(|index| base + index));
        }
    }
}

pub(super) fn sprite_quad(out: &mut FxGeometry, e: &Emitter, d: &Draw, view: &View) {
    let size = e.size.at(d.t) * d.size;
    if size <= 0.0 {
        return;
    }
    let body = e.color_at(&d.colors, d.t);
    let look = look(e, body, e.hot.resolve(&d.colors), (d.age, d.t), d.light);
    if look.body[3] <= 0.0 {
        return;
    }
    if e.align == Align::Path {
        scar(out, e, d, size, look, view);
        return;
    }
    let rot = if upright(e) {
        // Rolled on the screen by its tilt (a cut lies as its blade went).
        e.tilt
    } else {
        lerp(e.spin, 0.5) * d.clock + (d.seed % 628) as f32 / 100.0
    };
    let mut centre = nearer(e.nearer, d.at, view);
    if e.align == Align::Ground {
        // A mark left behind lies on the floor even
        // when its unit was in the air.
        let floor = view.floor(centre, size);
        centre.y = if e.pin { floor } else { centre.y.max(floor) };
    }
    let axes = axes(e.align, view, size, rot, d.forward, e.stretch.max(0.0));
    let noise = noise_origin(d.seed) + (Vec2::from(e.scroll) * d.clock).fract_gl();
    quad(
        out,
        centre,
        axes,
        cell(e.frames, frame_of(e, d.age, d.t)),
        (noise, e.noise_scale),
        &look,
    );
}

/// A scar: a quad on the floor along its moment's line, `width` wide, the
/// sprite's U from the line's start to its end.
pub(super) fn scar(
    out: &mut FxGeometry,
    e: &Emitter,
    d: &Draw,
    width: f32,
    mut look: Look,
    view: &View,
) {
    let long = d.path.0.xz().distance(d.path.1.xz());
    let level = view.floor(d.path.0.midpoint(d.path.1), long.max(width));
    let floor = |p: Vec3| Vec3::new(p.x, level, p.z);
    let (from, to) = (floor(d.path.0), floor(d.path.1));
    let along = (to - from) * 0.5;
    let Some(heading) = along.try_normalize() else {
        return;
    };
    let across = Vec3::Y.cross(heading) * width * 0.5;
    let mut tile = Vec2::from(e.uv_tile);
    if e.uv_metres > 0.0 {
        tile.x = along.length() * 2.0 / e.uv_metres;
    }
    let scroll = (Vec2::from(e.uv_scroll) * d.clock).fract_gl();
    if tile != Vec2::ONE || scroll != Vec2::ZERO {
        look.sheet = tiled(look.sheet);
    }
    let noise = noise_origin(d.seed) + (Vec2::from(e.scroll) * d.clock).fract_gl();
    quad(
        out,
        from + along,
        (along, across),
        (scroll, tile),
        (noise, e.noise_scale),
        &look,
    );
}

/// `sheet`'s cells with the UVs wrapping inside them.
pub(super) fn tiled(mut sheet: [u8; 4]) -> [u8; 4] {
    if sheet[0] > 0 {
        sheet[0] |= TILED;
    }
    sheet
}

/// How much of a thin sheet turned to `normal` shows from `to_eye` (both
/// unit): none from its edge, all of it from about 35 degrees off.
pub(super) fn seen(normal: Vec3, to_eye: Vec3) -> f32 {
    let t = ((normal.dot(to_eye).abs() - 0.12) / 0.45).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// What a face turned to `normal`, seen from `to_eye` (both unit), does to a
/// mesh's `look` by `facet`: its body lit or dark, and its hot colour lit,
/// flashing where the light bounces to the eye and gleaming seen edge-on.
/// Both sides of a face catch light alike: glass lets it through.
pub(super) fn lit(look: &Look, facet: f32, normal: Vec3, to_eye: Vec3) -> ([f32; 4], [f32; 4]) {
    let light = normal.dot(FACET_LIGHT).abs();
    let half = (FACET_LIGHT + to_eye).normalize_or_zero();
    let flash = normal.dot(half).abs().powi(40);
    let gleam = (1.0 - normal.dot(to_eye).abs()).powi(3);
    let body = 1.0 + facet * (1.6 * light - 0.75);
    let hot = 1.0 + facet * (1.3 * light + 3.0 * flash + 0.9 * gleam - 0.85);
    let shine = facet * (0.30 * flash + 0.05 * gleam);
    let mut out = (look.body, look.hot);
    for channel in 0..3 {
        out.1[channel] *= hot;
        out.0[channel] = look.body[channel] * body + look.hot[channel] * shine;
    }
    out.0[3] = (look.body[3] * (1.0 + facet * (0.5 * flash + 0.3 * gleam - 0.1))).min(1.0);
    out
}

/// A mesh effect: `shape`'s vertices scaled, leaned, spun and turned per
/// `orient`, its texture scrolled along it.
pub(super) fn mesh_effect(
    out: &mut FxGeometry,
    e: &Emitter,
    d: &Draw,
    shape: &Shape,
    view: &View,
    now: f32,
) {
    let size = e.size.at(d.t) * d.size;
    if size <= 0.0 {
        return;
    }
    let body = e.color_at(&d.colors, d.t);
    let look = look(e, body, e.hot.resolve(&d.colors), (d.age, d.t), d.light);
    if look.body[3] <= 0.0 {
        return;
    }
    for copy in 0..e.copies.max(1) {
        let apart = f32::from(copy) / f32::from(e.copies.max(1));
        let spin = Quat::from_rotation_y(-(e.turn * now + e.phase + apart) * TAU)
            * Quat::from_rotation_z(e.tilt + e.spin[0] * d.age);
        mesh_copy(
            out,
            e,
            d,
            shape,
            view,
            &look,
            size,
            spin,
            d.seed ^ (u32::from(copy) << 24),
        );
    }
}

/// One of a mesh effect's `copies`, turned by `spin`.
#[allow(clippy::too_many_arguments)]
fn mesh_copy(
    out: &mut FxGeometry,
    e: &Emitter,
    d: &Draw,
    shape: &Shape,
    view: &View,
    look: &Look,
    size: f32,
    spin: Quat,
    seed: u32,
) {
    let mut scale = e.scale * size;
    let (origin, basis) = match e.orient {
        Orient::Up if let Some((turn, stretch)) = d.stand => {
            scale *= stretch;
            (d.at, Mat3::from_quat(turn))
        }
        Orient::Up => {
            let (right, up, forward) = frame(d.forward);
            (d.at, Mat3::from_cols(right, up, -forward))
        }
        Orient::Camera => {
            let back = view.right.cross(view.up);
            (d.at, Mat3::from_cols(view.right, view.up, back))
        }
        Orient::Path => {
            let (from, to) = d.path;
            let along = to - from;
            let up = along.normalize_or(Vec3::Y);
            scale.y *= along.length();
            let toward = (view.eye - (from + to) * 0.5).normalize_or(Vec3::Z);
            let right = up.cross(toward).normalize_or(Vec3::X);
            (from, Mat3::from_cols(right, up, right.cross(up)))
        }
    };
    let base = out.positions.len() as u32;
    let sheet = tiled(look.sheet);
    // Wrapped: the sampler repeats, and a long-lasting moment's clock
    // would otherwise lose precision.
    let scroll = (Vec2::from(e.uv_scroll) * d.clock).fract_gl();
    let tile = Vec2::from(e.uv_tile);
    let noise = noise_origin(d.seed) + (Vec2::from(e.scroll) * d.clock).fract_gl();
    let facing = scale.max(Vec3::splat(1e-3)).recip();
    let shaded = matches!(e.paint, Paint::Water | Paint::Nacre | Paint::Picture);
    if shaded && !(e.crumble || e.round || e.solid || e.far || e.sheer) {
        let turn = basis * Mat3::from_quat(spin);
        let place = turn * Mat3::from_diagonal(scale);
        let face = turn * Mat3::from_diagonal(facing);
        let noise = (noise, e.noise_scale);
        let at = (origin, place, face);
        sea::body(out, shape, look, at, (scroll, tile), noise, sheet, view.eye);
        return;
    }
    // The ball's middle as the eye sees it, for `round` and `far`.
    let [toward, right, above] = ball_axes(origin, view);
    let normal_at = |index: usize| {
        let normal = shape.normals.get(index).copied().unwrap_or(Vec3::Y);
        (basis * (spin * (normal * facing))).normalize_or(Vec3::Y)
    };
    let vertex = |out: &mut FxGeometry, index: usize, look: &Look| {
        let uv = shape.uvs[index];
        let local = spin * (shape.positions[index] * scale);
        let at = origin + basis * local;
        out.positions.push(at.to_array());
        let (shown, bitten) = if e.round {
            let normal = normal_at(index);
            (
                Vec2::new(normal.dot(right), -normal.dot(above)) * 0.5 + 0.5,
                uv * noise_round(e),
            )
        } else {
            let flow = shape.flow.get(index).copied().unwrap_or(uv);
            (uv * tile + scroll, flow * e.noise_scale)
        };
        out.uvs.push(shown.to_array());
        out.noise_uvs.push((noise + bitten).to_array());
        let (body, hot) = match shape.normals.get(index) {
            Some(normal) if e.facet > 0.0 || e.sheer => {
                let normal = (basis * (spin * (*normal * facing))).normalize_or(Vec3::Y);
                let to_eye = (view.eye - at).normalize_or(Vec3::Y);
                let (mut body, hot) = if e.facet > 0.0 {
                    lit(look, e.facet, normal, to_eye)
                } else {
                    (look.body, look.hot)
                };
                if e.sheer {
                    body[3] *= seen(normal, to_eye);
                }
                (body, hot)
            }
            _ => (look.body, look.hot),
        };
        let (mut body, mut hot, mut params) = (body, hot, look.params);
        if shaded {
            sea::turned(normal_at(index), e.paint, &mut params, &mut hot);
        }
        if e.far && !e.round {
            body[3] *= beyond(basis * local, toward);
        }
        out.bodies.push(body);
        out.hots.push(hot);
        out.params.push(params);
        out.sheets.push(sheet);
    };
    let gone = look.params[1];
    let first = out.indices.len();
    if e.crumble && gone > 0.0 {
        // Broken, not eroded: the faces left are whole, each on its own.
        let mut next = base;
        shape.broken(seed, gone, |corners, near| {
            let mut look = *look;
            look.params[1] = 0.0;
            for channel in 0..3 {
                let glow = look.hot[channel] * e.edge * near;
                look.hot[channel] += glow;
                look.body[channel] += glow * 0.15;
            }
            for corner in corners {
                vertex(out, corner, &look);
            }
            // The far side of a picture would lie over its near one.
            let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(out.positions[(next + k) as usize]));
            if e.paint != Paint::Picture || (b - a).cross(c - a).dot(view.eye - a) > 0.0 {
                out.indices.extend([next, next + 1, next + 2]);
            }
            next += 3;
        });
        if e.paint == Paint::Picture {
            far_first(out, first, view.eye);
        }
        return;
    }
    for index in 0..shape.positions.len() {
        vertex(out, index, look);
    }
    if e.round {
        // One side of the ball: its near one, or with `far` the other.
        for face in shape.indices.as_chunks::<3>().0 {
            let faces: f32 = face
                .iter()
                .map(|k| normal_at(*k as usize).dot(toward))
                .sum();
            if (faces > 0.0) != e.far {
                out.indices.extend(face.iter().map(|index| base + index));
            }
        }
        return;
    }
    if e.solid {
        // What is painted keeps no depth: its far side would lie over it.
        for face in shape.indices.as_chunks::<3>().0 {
            let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(out.positions[(base + face[k]) as usize]));
            if (b - a).cross(c - a).dot(view.eye - a) > 0.0 {
                out.indices.extend(face.iter().map(|index| base + index));
            }
        }
        if e.paint == Paint::Picture {
            far_first(out, first, view.eye);
        }
        return;
    }
    out.indices
        .extend(shape.indices.iter().map(|index| base + index));
}

/// Orders the faces written since `first` from the farthest to the nearest:
/// what stands out of a relief hides what lies behind it, from any side.
fn far_first(out: &mut FxGeometry, first: usize, eye: Vec3) {
    let positions = &out.positions;
    let far = |face: &[u32; 3]| {
        let middle: Vec3 = (face.iter())
            .map(|index| Vec3::from(positions[*index as usize]))
            .sum();
        (middle / 3.0).distance_squared(eye)
    };
    let faces = out.indices[first..].as_chunks_mut::<3>().0;
    faces.sort_unstable_by(|a, b| far(b).total_cmp(&far(a)));
}

/// How much of a point `out` from the middle of what stands round a body
/// shows, seen from `toward`: all of it beyond the middle, none before.
fn beyond(out: Vec3, toward: Vec3) -> f32 {
    let level = |v: Vec3| Vec3::new(v.x, 0.0, v.z);
    let near = level(out)
        .normalize_or_zero()
        .dot(level(toward).normalize_or_zero());
    let x = ((0.3 - near) / 0.55).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The point `s` of the way from a ribbon's tail end to its head, on the
/// line it lies along, at `share` (tail, head) of that line.
pub(super) fn on_line(e: &Emitter, d: &Draw, (tail, head): (f32, f32), s: f32, now: f32) -> Vec3 {
    let along = tail + (head - tail) * s;
    if e.arc != 0.0 {
        let (right, up, forward) = frame(d.forward);
        let (sin, cos) = e.tilt.sin_cos();
        let side = right * cos + up * sin;
        let angle =
            e.arc * (0.5 - along) - (e.turn * now + e.phase).fract() * std::f32::consts::TAU;
        return d.at + (forward * angle.cos() + side * angle.sin()) * e.radius * d.size;
    }
    match d.flight {
        Some(flight) => flight.point(flight.at * along),
        None => d.path.0.lerp(d.path.1, along),
    }
}

/// A smooth wander in -1 to 1 at `x` metres along a line.
pub(super) fn wander(x: f32, seed: f32) -> f32 {
    0.6 * (x * 1.9 + seed).sin()
        + 0.3 * (x * 4.3 - seed * 1.7).sin()
        + 0.1 * (x * 9.1 + seed * 2.3).sin()
}

/// The way sheet `plane` of a ribbon's `planes` lies across its line
/// `along`: a fixed way in the world, whoever looks.
fn crossed(along: Vec3, plane: u8, planes: u8) -> Option<Vec3> {
    let along = along.try_normalize()?;
    let level = along.cross(Vec3::Y).normalize_or(Vec3::X);
    let turn = (f32::from(plane) + 0.5) / f32::from(planes) * PI;
    Some(level * turn.cos() + level.cross(along) * turn.sin())
}

/// A ribbon: a strip facing the camera (or with `planes` crossed sheets
/// that stand in the world) from its head back along its line,
/// as wide and as coloured as its curves say from head to tail, faded over
/// its life by the others.
pub(super) fn ribbon(out: &mut FxGeometry, e: &Emitter, d: &Draw, view: &View, now: f32) {
    let look = look(
        e,
        Vec3::ONE,
        e.hot.resolve(&d.colors),
        (d.age, d.t),
        d.light,
    );
    if look.body[3] <= 0.0 {
        return;
    }
    // The line's ends and length; a swept one's head leads its tail.
    let (head, chased) = if e.arc == 0.0 {
        (1.0, 0.0)
    } else {
        (
            (d.t / SWEEP_HEAD).min(1.0),
            ((d.t - SWEEP_TAIL) / (1.0 - SWEEP_TAIL)).max(0.0),
        )
    };
    let whole = if e.arc == 0.0 {
        d.path.0.distance(d.path.1)
    } else {
        e.arc.abs() * e.radius * d.size
    };
    let reach = if e.length > 0.0 {
        (e.length / whole.max(1e-3)).min(head)
    } else {
        head
    };
    let tail = chased.max(head - reach).min(head);
    let long = whole * (head - tail);
    if long < 0.02 {
        return;
    }
    // Its points, closer together toward the head, where its shape is.
    const POINTS: usize = RIBBON_SEGMENTS + 1;
    let share = |k: usize| (k as f32 / RIBBON_SEGMENTS as f32).powf(1.4);
    let mut points: [Vec3; POINTS] =
        std::array::from_fn(|k| on_line(e, d, (tail, head), 1.0 - share(k), now));
    if e.wobble > 0.0 {
        // Set by the place along the line, not the distance from the head,
        // so a flight's trail hangs where the head left it.
        let axis = (points[0] - points[POINTS - 1]).normalize_or(Vec3::Z);
        let (a, b) = axis.any_orthonormal_pair();
        let seed = (d.seed % 628) as f32 / 100.0;
        let drift = d.clock * e.wobble_speed;
        for (k, point) in points.iter_mut().enumerate() {
            let back = share(k);
            let x = (tail + (head - tail) * (1.0 - back)) * whole;
            *point +=
                (a * wander(x + drift, seed) + b * wander(x - drift, seed + 2.1)) * e.wobble * back;
        }
    }
    // Tiles of the sprite along it: by the metre, or spread over the
    // longest it gets, so a growing flight does not squeeze them.
    let tiles = if e.uv_metres > 0.0 {
        1.0 / e.uv_metres
    } else {
        let full = if e.length > 0.0 { e.length } else { long };
        e.uv_tile[0] / full
    };
    let scroll = (Vec2::from(e.uv_scroll) * d.clock).fract_gl();
    let noise = noise_origin(d.seed) + (Vec2::from(e.scroll) * d.clock).fract_gl();
    let sheet = tiled(look.sheet);
    if e.paint == Paint::Water {
        sea::rope(out, e, d, &points, share, &look, noise, now);
        return;
    }
    let torn = e.paint == Paint::Torn;
    let thin = torn::slender(e, long);
    for plane in 0..e.planes.max(1) {
        let base = out.positions.len() as u32;
        let mut side = Vec3::ZERO;
        let mut gone = 0.0;
        for k in 0..POINTS {
            let back = share(k);
            if k > 0 {
                gone += points[k].distance(points[k - 1]);
            }
            let ahead = points[k.saturating_sub(1)];
            let behind = points[(k + 1).min(POINTS - 1)];
            let across = (ahead - behind).cross(view.eye - points[k]);
            // Seen end on it has no side of its own: it keeps the last one,
            // and never flips over between two points.
            let turned = if e.planes > 0 {
                crossed(ahead - behind, plane, e.planes)
            } else {
                across.try_normalize()
            }
            .unwrap_or(if side == Vec3::ZERO { view.right } else { side });
            side = if turned.dot(side) < 0.0 {
                -turned
            } else {
                turned
            };
            let taper = if e.tip > 0.0 {
                (gone / e.tip).min(1.0).sqrt()
            } else {
                1.0
            };
            let mut half = side * e.size.at(back) * d.size * taper * 0.5;
            if torn {
                half *= torn::width(e, 1.0 - back, thin);
            }
            let colour = e.color_at(&d.colors, back);
            let [r, g, b, alpha] = look.body;
            let mut params = look.params;
            params[1] = 1.0 - (1.0 - params[1]) * (1.0 - e.tail_dissolve * back);
            for (edge, v) in [(half, 0.0), (-half, 1.0)] {
                let (uv, streaked) = if torn {
                    torn::uvs(e, 1.0 - back, gone, v)
                } else {
                    (
                        Vec2::new(gone * tiles, v * e.uv_tile[1]) + scroll,
                        Vec2::new(gone * 0.5, v) * e.noise_scale,
                    )
                };
                out.positions.push((points[k] + edge).to_array());
                out.uvs.push(uv.to_array());
                out.noise_uvs.push((noise + streaked).to_array());
                out.bodies
                    .push([r * colour.x, g * colour.y, b * colour.z, alpha]);
                out.hots.push(look.hot);
                out.params.push(params);
                out.sheets.push(sheet);
            }
            if k > 0 {
                let at = base + 2 * k as u32;
                out.indices
                    .extend_from_slice(&[at - 2, at - 1, at + 1, at - 2, at + 1, at]);
            }
        }
    }
}

/// One effect shape, copied out of the GLB once it loads.
#[derive(Clone, Debug, Default)]
pub(crate) struct Shape {
    pub positions: Vec<Vec3>,
    pub uvs: Vec<Vec2>,
    /// Where each point lies on the noise, when that is not its `uvs`.
    pub flow: Vec<Vec2>,
    /// What `facet` lights it by; empty for a mesh without any.
    pub normals: Vec<Vec3>,
    pub indices: Vec<u32>,
    /// It lies flat: seen from above, no part of it hides another.
    pub level: bool,
}

impl Shape {
    /// The faces still there with `gone` of the shape (0 to 1) broken away:
    /// `face` gets each one's corners and how near it is to going (0 to 1).
    /// They go in uneven pieces, ragged by a face here and there, in an
    /// order `seed` gives; what is gone at one share stays gone at more.
    pub(super) fn broken(&self, seed: u32, gone: f32, mut face: impl FnMut([usize; 3], f32)) {
        let faces = self.indices.len() as u32 / 3;
        if faces == 0 {
            return;
        }
        let corners = |k: u32| {
            let at = 3 * k as usize;
            [0, 1, 2].map(|c| self.indices[at + c] as usize)
        };
        let middle = |k: u32| corners(k).iter().map(|c| self.positions[*c]).sum::<Vec3>() / 3.0;
        let share = |n: u32| (hash(seed, n) >> 8) as f32 / (1 << 24) as f32;
        let hearts: [Vec3; PIECES as usize] =
            std::array::from_fn(|n| middle(hash(seed ^ 0x51, n as u32) % faces));
        for k in 0..faces {
            let at = middle(k);
            let piece = (0..PIECES)
                .min_by(|a, b| {
                    let far = |n: u32| hearts[n as usize].distance_squared(at);
                    far(*a).total_cmp(&far(*b))
                })
                .unwrap_or(0);
            let goes = 0.8 * share(piece) + 0.2 * share(PIECES + k);
            if goes >= gone {
                face(corners(k), (1.0 - (goes - gone) / GOING).max(0.0));
            }
        }
    }
}

/// The effect shapes by [`ShapeName`], as they arrive.
#[derive(Resource, Clone, Debug)]
pub(crate) struct Shapes {
    pub(super) shapes: [Option<Shape>; ShapeName::ALL.len()],
    pub(super) gltf: Handle<bevy::gltf::Gltf>,
}

// By hand: arrays longer than 32 have no `Default` of their own.
impl Default for Shapes {
    fn default() -> Self {
        Self {
            shapes: std::array::from_fn(|_| None),
            gltf: Handle::default(),
        }
    }
}

impl Shapes {
    pub(crate) fn get(&self, name: ShapeName) -> Option<&Shape> {
        self.shapes[name.index()].as_ref()
    }

    /// Whether the file has been read: all its shapes come at once.
    pub(crate) fn loaded(&self) -> bool {
        self.shapes.iter().any(Option::is_some)
    }

    /// Copies a loaded mesh's positions, UVs, normals and indices.
    pub(crate) fn copy(mesh: &Mesh) -> Option<Shape> {
        let positions = match mesh.attribute(Mesh::ATTRIBUTE_POSITION)? {
            VertexAttributeValues::Float32x3(values) => {
                values.iter().map(|p| Vec3::from(*p)).collect()
            }
            _ => return None,
        };
        let uvs = match mesh.attribute(Mesh::ATTRIBUTE_UV_0)? {
            VertexAttributeValues::Float32x2(values) => {
                values.iter().map(|p| Vec2::from(*p)).collect()
            }
            _ => return None,
        };
        let normals = match mesh.attribute(Mesh::ATTRIBUTE_NORMAL) {
            Some(VertexAttributeValues::Float32x3(values)) => {
                values.iter().map(|n| Vec3::from(*n)).collect()
            }
            _ => Vec::new(),
        };
        let indices = match mesh.indices()? {
            Indices::U16(values) => values.iter().map(|i| u32::from(*i)).collect(),
            Indices::U32(values) => values.clone(),
        };
        Some(Shape {
            positions,
            uvs,
            flow: Vec::new(),
            normals,
            indices,
            level: false,
        })
    }

    #[cfg(test)]
    #[cfg(test)]
    pub(crate) fn with(name: ShapeName, shape: Shape) -> Self {
        let mut shapes = Self::default();
        shapes.shapes[name.index()] = Some(shape);
        shapes
    }
}

/// The vertex buffers of the effect mesh, kept between frames.
#[derive(Default)]
pub(crate) struct FxGeometry {
    pub(crate) positions: Vec<[f32; 3]>,
    pub(crate) uvs: Vec<[f32; 2]>,
    pub(super) noise_uvs: Vec<[f32; 2]>,
    pub(crate) bodies: Vec<[f32; 4]>,
    pub(super) hots: Vec<[f32; 4]>,
    pub(crate) params: Vec<[f32; 4]>,
    pub(super) sheets: Vec<[u8; 4]>,
    pub(crate) indices: Vec<u32>,
}

macro_rules! write_attribute {
    ($mesh:expr, $attribute:expr, $variant:ident, $values:expr) => {
        match $mesh.try_attribute_mut_option($attribute) {
            Ok(Some(VertexAttributeValues::$variant(values))) => {
                values.clear();
                values.extend_from_slice(&$values);
            }
            _ => {
                $mesh.insert_attribute($attribute, VertexAttributeValues::$variant($values.clone()))
            }
        }
    };
}

impl FxGeometry {
    pub(crate) fn clear(&mut self) {
        self.positions.clear();
        self.uvs.clear();
        self.noise_uvs.clear();
        self.bodies.clear();
        self.hots.clear();
        self.params.clear();
        self.sheets.clear();
        self.indices.clear();
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// Turns the warps written from vertex `first` on into faint added
    /// light, for a renderer that cannot bend what is behind them.
    pub(super) fn faint(&mut self, first: usize) {
        for (body, params) in self.bodies[first..]
            .iter_mut()
            .zip(&mut self.params[first..])
        {
            let strength = FAINT + (1.0 - FAINT) * params[3].min(1.0);
            for channel in &mut body[..3] {
                *channel *= strength;
            }
            params[3] = 0.0;
            params[0] %= 256.0;
        }
        for hot in &mut self.hots[first..] {
            for channel in &mut hot[..3] {
                *channel *= FAINT;
            }
        }
    }

    /// Into `mesh`, reusing its buffers.
    pub(crate) fn write(&self, mesh: &mut Mesh) {
        write_attribute!(mesh, Mesh::ATTRIBUTE_POSITION, Float32x3, self.positions);
        write_attribute!(mesh, Mesh::ATTRIBUTE_UV_0, Float32x2, self.uvs);
        write_attribute!(mesh, Mesh::ATTRIBUTE_UV_1, Float32x2, self.noise_uvs);
        write_attribute!(mesh, Mesh::ATTRIBUTE_COLOR, Float32x4, self.bodies);
        write_attribute!(mesh, ATTRIBUTE_HOT, Float32x4, self.hots);
        write_attribute!(mesh, ATTRIBUTE_PARAMS, Float32x4, self.params);
        write_attribute!(mesh, ATTRIBUTE_SHEET, Uint8x4, self.sheets);
        match mesh.try_indices_mut_option() {
            Ok(Some(Indices::U32(values))) => {
                values.clear();
                values.extend_from_slice(&self.indices);
            }
            _ => mesh.insert_indices(Indices::U32(self.indices.clone())),
        }
    }

    /// A tiny invisible quad, so the mesh is never empty and the pipeline
    /// compiles before the first spell.
    pub(crate) fn sample(&mut self, at: Vec3) {
        let look = Look {
            body: [0.0; 4],
            hot: [0.0; 4],
            params: [1.0, 0.0, 0.0, 0.0],
            sheet: [0; 4],
        };
        quad(
            self,
            at,
            (Vec3::X * 0.01, Vec3::Y * 0.01),
            (Vec2::ZERO, Vec2::ONE),
            (Vec2::ZERO, 1.0),
            &look,
        );
    }
}

/// Copies each effect shape out of the GLB once it has loaded.
pub(crate) fn copy_shapes(
    mut shapes: ResMut<Shapes>,
    gltfs: Res<Assets<bevy::gltf::Gltf>>,
    gltf_meshes: Res<Assets<bevy::gltf::GltfMesh>>,
    meshes: Res<Assets<Mesh>>,
    mut events: MessageReader<AssetEvent<bevy::gltf::Gltf>>,
) {
    let wanted = shapes.gltf.id();
    let changed = events.read().any(|event| match event {
        AssetEvent::LoadedWithDependencies { id } | AssetEvent::Modified { id } => *id == wanted,
        _ => false,
    });
    if !changed && shapes.shapes.iter().all(Option::is_some) {
        return;
    }
    let Some(gltf) = gltfs.get(wanted) else {
        return;
    };
    for name in ShapeName::ALL {
        if !changed && shapes.shapes[name.index()].is_some() {
            continue;
        }
        let shape = sea::shape(name).or_else(|| {
            gltf.named_meshes
                .get(name.name())
                .and_then(|handle| gltf_meshes.get(handle))
                .and_then(|mesh| mesh.primitives.first())
                .and_then(|primitive| meshes.get(&primitive.mesh))
                .and_then(Shapes::copy)
        });
        if shape.is_some() {
            shapes.shapes[name.index()] = shape;
        }
    }
}
