//! Ropes of liquid round a coated blade (ADR 0200), blood first: real
//! geometry, fitted to the blade as it was measured. Every rope is a few
//! threads twisted about one another, broken in places, with tongues thrown
//! out of its bends and thin bridges to the steel; all of them melt into one
//! smooth skin (a distance field, meshed once a weapon). The infusion's own
//! `coil.wesl` moves that skin (it runs, swells and hangs down in drops,
//! whichever way the blade is held) and draws it. One draw a blade.
use bevy::{
    asset::RenderAssetUsages,
    material::{descriptor::RenderPipelineDescriptor, specialize::SpecializedMeshPipelineError},
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
};
use std::f32::consts::TAU;

use super::{
    Part,
    air::Which,
    coat::{self, Of},
    gutter, unit,
};
use crate::spell_vfx::{
    fx::hash,
    glows::{Coat, Coil},
};

pub(crate) type Liquid = ExtendedMaterial<StandardMaterial, Flow>;

/// `coil.wesl`'s numbers.
#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
pub(crate) struct FlowUniform {
    /// How bright the light in it, how clear it is, how fast it runs and how
    /// far its drops hang down (all 1: as made).
    look: Vec4,
    /// The infusion's own numbers.
    extra: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
#[bind_group_data(Which)]
pub(crate) struct Flow {
    #[uniform(100)]
    look: FlowUniform,
    kind: u8,
}

impl From<&Flow> for Which {
    fn from(flow: &Flow) -> Self {
        Self(flow.kind)
    }
}

impl MaterialExtension for Flow {
    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    /// See-through, but it hides its own far side.
    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(shader) = coat::shader(key.bind_group_data.0, Of::Coil) {
            descriptor.vertex.shader = shader.clone();
            if let Some(fragment) = &mut descriptor.fragment {
                fragment.shader = shader;
            }
        }
        if let Some(depth) = &mut descriptor.depth_stencil {
            depth.depth_write_enabled = Some(true);
        }
        Ok(())
    }
}

/// The liquid of `coat`; without a coil it is made all the same, and nothing
/// wears it.
pub(super) fn material(kind: u8, coat: &Coat) -> Liquid {
    let look = coat.coil.map_or(Vec4::ZERO, |coil| {
        Vec4::new(coil.light, coil.clear, coil.flow, coil.drip)
    });
    ExtendedMaterial {
        base: StandardMaterial {
            alpha_mode: AlphaMode::Premultiplied,
            ..default()
        },
        extension: Flow {
            look: FlowUniform {
                look,
                extra: Vec4::from(coat.extra),
            },
            kind,
        },
    }
}

/// One place on a thread.
#[derive(Clone, Copy)]
pub(super) struct Bead {
    pub at: Vec3,
    /// How thick the thread is here (its radius, m).
    pub thick: f32,
    /// How far along its rope, m: a rope's threads and tongues share it.
    pub run: f32,
    /// How thick the whole rope is here (its radius, m).
    pub rope: f32,
}

/// A place where a rope gathers into a hanging drop.
struct Site {
    at: Vec3,
    run: f32,
    rope: f32,
    seed: f32,
}

#[derive(Default)]
struct Ropes {
    threads: Vec<Vec<Bead>>,
    sites: Vec<Site>,
    /// Tips of splashes that let go of a drop now and then.
    tips: Vec<Site>,
}

/// How a rope lies: where it is at each part of its way.
struct Course<'a> {
    part: &'a Part,
    coil: &'a Coil,
    seed: u32,
    /// How wide the blade is at its widest (m).
    wide: f32,
    /// The way through the blade.
    through: Vec3,
    across: Vec3,
    start: f32,
    turns: f32,
    /// Its radius where it is of middling thickness (m).
    thick: f32,
    /// How far it stands off the blade, in the blade's widths.
    loose: f32,
}

impl Course<'_> {
    /// Which way round it winds.
    fn hand(&self) -> f32 {
        self.turns.signum()
    }

    /// Its middle at `t` of its way (0 to 1), and how far to the side it is
    /// there: 1 over an edge, 0 over a flat.
    fn at(&self, t: f32) -> (Vec3, f32) {
        let around = self.turns * TAU;
        let far = t * around.abs().max(TAU);
        let uneven = |rate: f32, n: u32| gutter(3.0 + far * rate, self.seed ^ n) - 0.5;
        let angle = self.start + around * t + 0.45 * uneven(0.21, 1) * around.abs().min(1.0);
        let along = self.coil.from + (self.coil.to - self.coil.from) * t;
        // Flatter over the blade, steeper round its edges.
        let pitch = (self.coil.to - self.coil.from) / self.turns.abs().max(1.0);
        let along =
            along + self.hand() * 0.05 * pitch * (2.0 * angle).sin() * self.turns.abs().min(1.0);
        let along = (along + 0.18 * self.wide / self.part.length() * uneven(0.33, 2))
            .clamp(self.coil.from * 0.8, 1.0);
        let (low, high) = self.part.width_at(along).unwrap_or_default();
        let (sin, cos) = angle.sin_cos();
        let loose = self.wide * self.loose * (0.7 + 0.6 * gutter(far * 0.45, self.seed ^ 3));
        // Wide of the edges, close to the flats.
        let side =
            (high - low) * 0.5 + loose + self.thick * if self.turns == 0.0 { -0.1 } else { 0.4 };
        let over = self.part.thick + self.thick * 0.9 + loose * 0.3;
        let mut p = self.part.heel.lerp(self.part.tip, along);
        p[self.part.wide] = (low + high) * 0.5;
        p += self.across * cos * side;
        p += self.through * sin.signum() * sin.abs().powf(0.75) * over;
        (p, cos * cos)
    }
}

/// How many places a full turn (or a blade width of a straight rope) has.
const FINE: f32 = 56.0;

/// One rope: its pieces, and what hangs, sticks and stands out of them.
fn rope(ropes: &mut Ropes, course: &Course, first: f32) {
    let long = course.part.length() * (course.coil.to - course.coil.from);
    let steps = (FINE * (course.turns.abs() + long / course.wide * 0.4))
        .ceil()
        .max(8.0) as usize;
    let coil = course.coil;
    // Where it is torn through: about once in a turn and a half.
    let spans = (course.turns.abs() / 1.6).max(long / course.wide / 7.0);
    let pieces = ((spans * 1.6 * coil.torn).round() as usize + 1).max(1);
    let mut run = first;
    for piece in 0..pieces {
        let n = pieces as f32;
        let gap = |k: usize| (unit(course.seed ^ 11, k as u32) - 0.5) * 0.3 / n;
        let torn = 0.10 / (n * spans.max(1.0)).sqrt();
        let from = if piece == 0 {
            0.0
        } else {
            piece as f32 / n + gap(piece) + torn
        };
        let to = if piece + 1 == pieces {
            1.0
        } else {
            (piece + 1) as f32 / n + gap(piece + 1) - torn
        };
        let seed = hash(course.seed, piece as u32 + 31);
        let count = (((to - from) * steps as f32) as usize).max(6);
        let mut middle: Vec<Bead> = Vec::with_capacity(count + 1);
        for k in 0..=count {
            let s = k as f32 / count as f32;
            let (mut at, side) = course.at(from + (to - from) * s);
            // Its ends stand off a little and run out thin.
            let end = s.min(1.0 - s) * (to - from) * steps as f32 / FINE;
            let end = (end / 0.33).clamp(0.0, 1.0);
            let off = (1.0 - end).powi(2) * course.wide * 0.03;
            at += course.across * off * (at - course.part.heel).dot(course.across).signum();
            if let Some(last) = middle.last() {
                run += last.at.distance(at);
            }
            let far = run / course.wide;
            // One smooth body that swells a little, thinner toward the point.
            let lumpy = if course.turns == 0.0 {
                // What only lies along an edge gathers in heavy places.
                0.3 + 1.5 * gutter(far * 1.9, seed ^ 5).powf(1.7)
            } else {
                (0.8 + 0.4 * gutter(far * 1.1, seed ^ 5)) * (1.12 - 0.42 * s)
            };
            let bead = 0.95 + 0.1 * gutter(far * 4.0, seed ^ 6);
            let rope = course.thick
                * lumpy
                * bead
                * (0.88 + 0.24 * side)
                * (0.07 + 0.93 * end * (1.3 - 0.3 * end));
            middle.push(Bead {
                at,
                thick: rope,
                run,
                rope,
            });
        }
        let last = middle.len() - 1;
        let way = |k: usize| {
            let (a, b) = (k.saturating_sub(1), (k + 1).min(last));
            (middle[b].at - middle[a].at).normalize_or(Vec3::Y)
        };
        // Its body, and two thinner threads twisted into its skin: folds of one
        // liquid. Here and there one lifts off and rejoins it.
        for thread in 0..3_u32 {
            let phase = unit(seed, 40 + thread) * TAU;
            let beads = (0..=last).map(|k| {
                let bead = middle[k];
                if thread == 0 {
                    return Bead {
                        thick: bead.rope * 0.8,
                        ..bead
                    };
                }
                let far = bead.run / course.wide;
                let axis = way(k);
                let a = axis.cross(course.through).normalize_or(course.across);
                let b = axis.cross(a);
                let apart = gutter(far * 0.9 + 5.0, seed ^ (50 + thread)).powi(4) * coil.braid;
                let turn = phase + TAU * thread as f32 / 2.0 + far * 2.3;
                let off = bead.rope * (0.62 + 1.6 * apart);
                Bead {
                    at: bead.at + (a * turn.cos() + b * turn.sin()) * off,
                    thick: (bead.rope * 0.36).max(course.wide * CELL * 0.9),
                    ..bead
                }
            });
            ropes.threads.push(beads.collect());
        }
        // At the outside of each turn a hooked splash that ends in a bead, and
        // beads that have come off below it.
        let from_heel = |p: Vec3| (p - course.part.heel).dot(course.across);
        let length = middle[last].run - middle[0].run;
        let mut bends: Vec<usize> = (3..last.saturating_sub(3))
            .filter(|k| {
                let out = |k: usize| from_heel(middle[k].at).abs();
                out(*k) > out(k - 1)
                    && out(*k) >= out(k + 1)
                    && middle[*k].rope > course.thick * 0.5
            })
            .collect();
        if course.turns == 0.0 {
            let n = (length / course.wide * 0.6).round() as usize;
            bends = (0..n).map(|k| (2 * k + 1) * last / (2 * n)).collect();
        }
        let tongues = (bends.len() as f32 * 1.4 * coil.spray).round() as usize;
        for tongue in 0..if bends.is_empty() { 0 } else { tongues } {
            let r = |n: u32| unit(seed ^ 0x70_6e, tongue as u32 * 8 + n);
            let spread = ((r(0) - 0.5) * 0.36 * FINE) as i32;
            let k = (bends[tongue % bends.len()] as i32 + spread).clamp(0, last as i32) as usize;
            let bead = middle[k];
            let out = course.across * from_heel(bead.at).signum();
            let up = course.part.way() * if r(1) < 0.7 { 1.0 } else { -1.0 };
            let reach = bead.rope * (1.1 + 1.5 * r(2));
            let lean = out * (0.75 + 0.35 * r(3)) + up * 0.25;
            let hook = up * (0.7 + 0.5 * r(5)) - out * 0.35;
            if tongue % 3 != 2 {
                ropes.tips.push(Site {
                    at: bead.at + (lean + hook) * reach,
                    run: bead.run,
                    rope: bead.rope * 0.55,
                    seed: r(8),
                });
            }
            ropes.threads.push(
                (0..=11)
                    .map(|k| {
                        let t = k as f32 / 11.0;
                        let ball = (1.0 - ((t - 0.93) / 0.13).powi(2)).max(0.0).sqrt() * 0.2;
                        Bead {
                            at: bead.at + (lean * t + hook * t * t) * reach,
                            thick: (bead.rope * (0.7 * (1.0 - t).powf(2.2) + 0.08 + ball))
                                .max(course.wide * CELL * 0.9),
                            ..bead
                        }
                    })
                    .collect(),
            );
            if r(6) < 0.7 {
                let at = bead.at + out * bead.rope * (0.6 + 1.6 * r(4))
                    - course.part.way() * bead.rope * (2.2 + 2.2 * r(7));
                let thick = (bead.rope * (0.16 + 0.14 * r(3))).max(course.wide * CELL * 1.2);
                ropes.threads.push(vec![Bead { at, thick, ..bead }]);
            }
        }
        // Side threads that leave it over a flat and run down to an edge.
        if course.turns != 0.0 {
            let flats: Vec<usize> = (4..last.saturating_sub(4))
                .filter(|k| (from_heel(middle[*k].at) > 0.0) != (from_heel(middle[k - 1].at) > 0.0))
                .collect();
            for (n, k) in flats.iter().enumerate() {
                let r = |m: u32| unit(seed ^ 0xf1_a7, n as u32 * 8 + m);
                for side in [-1.0_f32, 1.0] {
                    if r(if side > 0.0 { 1 } else { 0 }) > 0.8 {
                        continue;
                    }
                    let k = (*k as f32 + side * (0.03 + 0.05 * r(2)) * FINE) as usize;
                    let bead = middle[k.min(last)];
                    let toward = from_heel(bead.at).signum();
                    let down = if r(3) < 0.5 { 1.0 } else { -1.0 } * (0.45 + 0.4 * r(4));
                    let shift = down * course.wide / course.part.length();
                    let (edge, _) = course.part.edge_point(
                        (course.part.along(bead.at) + shift).clamp(coil.from, 1.0),
                        toward,
                    );
                    let above = (bead.at - course.part.heel).dot(course.through).signum();
                    let curl = course.part.way() * down * course.wide * 0.16;
                    ropes.threads.push(
                        (0..=14)
                            .map(|k| {
                                let t = k as f32 / 14.0;
                                let lie = (t * (1.0 - t) * 4.0).min(1.0);
                                let at = bead.at.lerp(edge, t) - curl * lie;
                                let low = (at - course.part.heel).dot(course.through) * above;
                                let lift = (course.part.thick * (1.0 - t * t) - low).max(0.0);
                                Bead {
                                    at: at + course.through * above * lift,
                                    thick: (bead.rope
                                        * (0.2 + 0.5 * (1.0 - t).powi(5) + 0.16 * t.powi(4)))
                                    .max(course.wide * CELL * 0.9),
                                    ..bead
                                }
                            })
                            .collect(),
                    );
                }
            }
        }
        // Thin bridges to the blade's edge, pulled thinnest in the middle.
        let bridges = (length / course.wide * 0.35).round() as u32;
        for bridge in 0..bridges {
            let r = |n: u32| unit(seed ^ 0xb1_d6, bridge * 4 + n);
            let k = (((bridge as f32 + r(0)) / bridges as f32 * last as f32) as usize).min(last);
            let bead = middle[k];
            let side = (bead.at - course.part.heel).dot(course.across).signum();
            let shift = (r(1) - 0.5) * 0.9 * course.wide / course.part.length();
            let (edge, out) = course
                .part
                .edge_point(course.part.along(bead.at) + shift, side);
            let edge = edge - out * course.wide * 0.05;
            if edge.distance(bead.at) > course.wide * 0.4 {
                continue;
            }
            ropes.threads.push(
                (0..=8)
                    .map(|k| {
                        let t = k as f32 / 8.0;
                        let waist = (2.0 * t - 1.0).powi(2);
                        Bead {
                            at: bead.at.lerp(edge, t),
                            thick: bead.rope * (0.15 + 0.4 * waist),
                            ..bead
                        }
                    })
                    .collect(),
            );
        }
        // Where it gathers and drips.
        let mut next = middle[0].run + course.wide * (0.15 + 0.4 * unit(seed, 90));
        for (k, bead) in middle.iter().enumerate() {
            if bead.run >= next && bead.rope > course.thick * 0.55 {
                ropes.sites.push(Site {
                    at: bead.at,
                    run: bead.run,
                    rope: bead.rope,
                    seed: unit(seed, 100 + k as u32),
                });
                next = bead.run + course.wide * (0.3 + 0.45 * unit(seed, 300 + k as u32));
            }
        }
        // Another piece's places are far from this one's.
        run += course.wide * 3.0;
    }
}

/// A distance field on a grid, and which bead is nearest to each point.
pub(super) struct Field {
    low: Vec3,
    cell: f32,
    size: [usize; 3],
    far: Vec<f32>,
    near: Vec<u32>,
}

pub(super) const NOBODY: u32 = u32::MAX;
/// The most points a field has; over that its cells are made larger.
const POINTS: f32 = 3_000_000.0;

impl Field {
    pub(super) fn of(threads: &[Vec<Bead>], cell: f32) -> Self {
        let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for bead in threads.iter().flatten() {
            low = low.min(bead.at - bead.thick);
            high = high.max(bead.at + bead.thick);
        }
        let room = high - low;
        let cell = cell.max((room.x * room.y * room.z / POINTS).cbrt());
        let low = low - cell * 4.0;
        let size = ((high - low) / cell + 5.0)
            .as_uvec3()
            .to_array()
            .map(|n| n as usize);
        let points = size.iter().product();
        Self {
            low,
            cell,
            size,
            far: vec![f32::MAX; points],
            near: vec![NOBODY; points],
        }
    }

    /// Makes it the distance `far` of every point.
    pub(super) fn fill(&mut self, far: impl Fn(Vec3) -> f32) {
        for z in 0..self.size[2] {
            for y in 0..self.size[1] {
                for x in 0..self.size[0] {
                    let at = self.point([x, y, z]);
                    let p = Vec3::new(x as f32, y as f32, z as f32);
                    self.far[at] = far(self.low + p * self.cell);
                }
            }
        }
    }

    fn point(&self, [x, y, z]: [usize; 3]) -> usize {
        (z * self.size[1] + y) * self.size[0] + x
    }

    /// Melts `thread`, whose first bead is the `first` of all, into it.
    fn melt(&mut self, thread: &[Bead], first: u32, own: &mut Vec<f32>, touched: &mut Vec<usize>) {
        own.resize(self.far.len(), f32::MAX);
        for k in 0..thread.len().saturating_sub(1).max(1) {
            let (a, b) = (thread[k], thread[(k + 1).min(thread.len() - 1)]);
            let around = a.thick.max(b.thick) * 1.6 + self.cell * 3.0;
            let low = ((a.at.min(b.at) - around - self.low) / self.cell).max(Vec3::ZERO);
            let high = (a.at.max(b.at) + around - self.low) / self.cell;
            let low = low.as_uvec3().to_array().map(|n| n as usize);
            let high = high.as_uvec3().to_array().map(|n| n as usize);
            let line = b.at - a.at;
            let square = line.length_squared().max(1e-12);
            for z in low[2]..=high[2].min(self.size[2] - 1) {
                for y in low[1]..=high[1].min(self.size[1] - 1) {
                    for x in low[0]..=high[0].min(self.size[0] - 1) {
                        let p = self.low + Vec3::new(x as f32, y as f32, z as f32) * self.cell;
                        let t = ((p - a.at).dot(line) / square).clamp(0.0, 1.0);
                        let thick = a.thick + (b.thick - a.thick) * t;
                        let d = p.distance(a.at + line * t) - thick;
                        let at = self.point([x, y, z]);
                        if own[at] == f32::MAX {
                            touched.push(at);
                        }
                        if d < own[at] {
                            own[at] = d;
                            if d < self.far[at] {
                                self.near[at] = first + k as u32;
                            }
                        }
                    }
                }
            }
        }
        // They run together where they are nearer than half their thickness.
        let soft = thread.iter().map(|bead| bead.rope).fold(0.0, f32::max) * 0.42;
        for at in touched.drain(..) {
            let (a, b) = (self.far[at], own[at]);
            let h = (soft - (a - b).abs()).max(0.0) / soft.max(1e-6);
            self.far[at] = a.min(b) - h * h * soft * 0.25;
            own[at] = f32::MAX;
        }
    }

    /// The field and its slope at `p`.
    pub(super) fn at(&self, p: Vec3) -> (f32, Vec3) {
        let g = (p - self.low) / self.cell;
        let base = g.floor().max(Vec3::ZERO);
        let f = g - base;
        let base: [usize; 3] = std::array::from_fn(|k| (base[k] as usize).min(self.size[k] - 2));
        let mut value = 0.0;
        let mut slope = Vec3::ZERO;
        for corner in 0..8 {
            let on = [corner & 1, corner >> 1 & 1, corner >> 2 & 1];
            let far =
                self.far[self.point(std::array::from_fn(|k| base[k] + on[k]))].min(self.cell * 4.0);
            let w: [f32; 3] = std::array::from_fn(|k| if on[k] == 1 { f[k] } else { 1.0 - f[k] });
            let d: [f32; 3] = std::array::from_fn(|k| if on[k] == 1 { 1.0 } else { -1.0 });
            value += far * w[0] * w[1] * w[2];
            slope += far * Vec3::new(d[0] * w[1] * w[2], w[0] * d[1] * w[2], w[0] * w[1] * d[2]);
        }
        (value, slope / self.cell)
    }

    /// Its skin, where it is 0: one corner in every cell it goes through
    /// (surface nets), with the bead nearest to it.
    pub(super) fn skin(&self) -> (Vec<(Vec3, u32)>, Vec<u32>) {
        let mut corner_of = vec![NOBODY; self.far.len()];
        let mut corners: Vec<(Vec3, u32)> = Vec::new();
        let step = [1, self.size[0], self.size[0] * self.size[1]];
        for z in 0..self.size[2] - 1 {
            for y in 0..self.size[1] - 1 {
                for x in 0..self.size[0] - 1 {
                    let base = self.point([x, y, z]);
                    let at = |c: usize| {
                        base + (c & 1) * step[0] + (c >> 1 & 1) * step[1] + (c >> 2 & 1) * step[2]
                    };
                    let inside = (0..8).filter(|c| self.far[at(*c)] < 0.0).count();
                    if inside == 0 || inside == 8 {
                        continue;
                    }
                    let (mut sum, mut cuts) = (Vec3::ZERO, 0.0);
                    for (a, b) in EDGES {
                        let (p, q) = (self.far[at(a)], self.far[at(b)]);
                        if (p < 0.0) != (q < 0.0) {
                            let place = |c: usize| {
                                Vec3::new((c & 1) as f32, (c >> 1 & 1) as f32, (c >> 2 & 1) as f32)
                            };
                            sum += place(a).lerp(place(b), p / (p - q));
                            cuts += 1.0;
                        }
                    }
                    let place = Vec3::new(x as f32, y as f32, z as f32) + sum / cuts;
                    let mut p = self.low + place * self.cell;
                    // Onto the skin itself, so that it is round and not stepped.
                    let (far, slope) = self.at(p);
                    p -= slope
                        * (far / slope.length_squared().max(0.05))
                            .clamp(-0.5 * self.cell, 0.5 * self.cell);
                    let near = (0..8)
                        .map(at)
                        .filter(|k| self.near[*k] != NOBODY)
                        .min_by(|a, b| self.far[*a].total_cmp(&self.far[*b]))
                        .map_or(0, |k| self.near[k]);
                    corner_of[base] = corners.len() as u32;
                    corners.push((p, near));
                }
            }
        }
        let mut indices = Vec::new();
        for z in 1..self.size[2] - 1 {
            for y in 1..self.size[1] - 1 {
                for x in 1..self.size[0] - 1 {
                    let base = self.point([x, y, z]);
                    for k in 0..3 {
                        let (p, q) = (self.far[base], self.far[base + step[k]]);
                        if (p < 0.0) == (q < 0.0) {
                            continue;
                        }
                        let (u, v) = (step[(k + 1) % 3], step[(k + 2) % 3]);
                        let [a, b, c, d] =
                            [base - u - v, base - v, base, base - u].map(|at| corner_of[at]);
                        if [a, b, c, d].contains(&NOBODY) {
                            continue;
                        }
                        if p < 0.0 {
                            indices.extend([a, b, c, a, c, d]);
                        } else {
                            indices.extend([a, c, b, a, d, c]);
                        }
                    }
                }
            }
        }
        (corners, indices)
    }
}

const EDGES: [(usize, usize); 12] = [
    (0, 1),
    (2, 3),
    (4, 5),
    (6, 7),
    (0, 2),
    (1, 3),
    (4, 6),
    (5, 7),
    (0, 4),
    (1, 5),
    (2, 6),
    (3, 7),
];

/// A coil's mesh is this fine: its cells in parts of the blade's width.
const CELL: f32 = 0.021;
/// Rows and columns of a falling drop.
const ROUND: (u32, u32) = (7, 10);
/// The second coordinate of a corner of a drop that falls.
const FALLS: f32 = 9.0;

/// The liquid round the blade `part`, in the weapon's space. With each
/// corner, on its first coordinates how far along its rope it is and how
/// thick that is there (its radius, m); on its second the number (0 to 1) of
/// the nearest place that drips, and how far from it (in its widths, 9 for
/// the drop that falls from it); its tangent the way along the rope.
pub(super) fn mesh(part: &Part, coat: &Coat) -> Option<Mesh> {
    let coil = coat.coil.as_ref()?;
    let wide = part.widths.iter().map(|(low, high)| high - low);
    let wide = wide.fold(0.0_f32, f32::max).max(0.01);
    let mut across = Vec3::ZERO;
    across[part.wide] = 1.0;
    let through = part.way().cross(across);
    if coil.slab > 0.0 {
        return Some(super::slime::mesh(part, coil, wide, across, through));
    }
    let long = part.length() * (coil.to - coil.from);
    let mut ropes = Ropes::default();
    for k in 0..u32::from(coil.strands) {
        let seed = hash(0xb1_00d, k);
        // The first is the heavy one; the next are far thinner, lie close to
        // the blade and every other one winds against it.
        let size = [1.0, 0.42, 0.34, 0.3][k as usize % 4];
        let course = Course {
            part,
            coil,
            seed,
            wide,
            through,
            across,
            start: [0.12, 0.58, 0.33, 0.8][k as usize % 4] * TAU,
            // As written for a blade six times as long as it is wide; a longer
            // one has a little more, not as many more as it is longer.
            turns: coil.turns
                * (long / (wide * 6.0)).powf(0.4)
                * [1.0, -0.8, 0.7, -0.6][k as usize % 4],
            thick: wide * coil.thickness * 0.5 * size,
            loose: coil.radius * [1.0, 0.25, 0.5, 0.25][k as usize % 4],
        };
        rope(&mut ropes, &course, 10.0 * k as f32 * wide * 6.0);
    }
    let beads: Vec<Bead> = ropes.threads.iter().flatten().copied().collect();
    if beads.is_empty() {
        return None;
    }
    let mut field = Field::of(&ropes.threads, wide * CELL);
    let (mut own, mut touched, mut first) = (Vec::new(), Vec::new(), 0);
    // The last bead of a thread has none after it.
    let mut ends = Vec::new();
    for thread in &ropes.threads {
        field.melt(thread, first, &mut own, &mut touched);
        first += thread.len() as u32;
        ends.push(first);
    }
    let (corners, mut indices) = field.skin();
    let (mut at, mut normals, mut uvs, mut drips, mut ways) =
        (vec![], vec![], vec![], vec![], vec![]);
    for (p, near) in &corners {
        let near = *near;
        let end = ends[ends.partition_point(|end| *end <= near)];
        let (a, b) = (
            beads[near as usize],
            beads[(near + 1).min(end - 1) as usize],
        );
        let line = b.at - a.at;
        let t = ((*p - a.at).dot(line) / line.length_squared().max(1e-12)).clamp(0.0, 1.0);
        let run = a.run + (b.run - a.run) * t;
        let site = ropes
            .sites
            .iter()
            .min_by(|a, b| (a.run - run).abs().total_cmp(&(b.run - run).abs()));
        let (seed, from) = site.map_or((0.0, 4.0), |site| {
            (
                site.seed,
                ((run - site.run) / (site.rope * 1.1)).clamp(-4.0, 4.0),
            )
        });
        at.push(p.to_array());
        normals.push(field.at(*p).1.normalize_or(Vec3::Y).to_array());
        uvs.push([run, a.rope + (b.rope - a.rope) * t]);
        drips.push([seed, from]);
        ways.push(line.normalize_or(part.way()).extend(1.0).to_array());
    }
    // A drop for every place that drips, folded into the rope until it falls.
    for site in ropes.sites.iter().chain(&ropes.tips) {
        let first = at.len() as u32;
        let (rows, columns) = ROUND;
        for row in 0..=rows {
            for column in 0..=columns {
                let (up, round) = (
                    std::f32::consts::PI * row as f32 / rows as f32,
                    TAU * column as f32 / columns as f32,
                );
                let n = Vec3::new(up.sin() * round.cos(), up.cos(), up.sin() * round.sin());
                at.push(site.at.to_array());
                normals.push(n.to_array());
                uvs.push([site.run, site.rope]);
                drips.push([site.seed, FALLS]);
                ways.push(part.way().extend(1.0).to_array());
            }
        }
        for row in 0..rows {
            for column in 0..columns {
                let a = first + row * (columns + 1) + column;
                let b = a + columns + 1;
                indices.extend([a, a + 1, b, a + 1, b + 1, b]);
            }
        }
    }
    Some(
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, drips)
        .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, ways)
        .with_inserted_indices(Indices::U32(indices)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_liquid_is_one_closed_skin_round_the_blade_above_the_guard() {
        for (length, wide) in [(0.34, 0.05), (0.93, 0.1)] {
            let steel = Mesh::from(Cuboid::new(0.01, length, wide))
                .translated_by(Vec3::Y * (0.1 + length * 0.5));
            let part = Part::measure([(&steel, Mat4::IDENTITY)]).unwrap();
            for (turns, slab) in [(0.0, 0.0), (2.2, 0.0), (0.0, 0.1)] {
                let mut coat = crate::spell_vfx::registry::Registry::embedded()
                    .glows()
                    .iter()
                    .find_map(|glow| glow.coat.filter(|coat| coat.coil.is_some()))
                    .unwrap();
                let coil = coat.coil.as_mut().unwrap();
                (coil.turns, coil.slab, coil.strings) = (turns, slab, 5);
                coil.from = 0.12;

                let liquid = mesh(&part, &coat).unwrap();
                let points = liquid.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
                let points = points.as_float3().unwrap();
                let normals = liquid.attribute(Mesh::ATTRIBUTE_NORMAL).unwrap();
                let normals = normals.as_float3().unwrap();
                assert!(
                    points.len() > 1_500 && points.len() < 40_000,
                    "{}",
                    points.len()
                );
                assert!(points.iter().all(|p| p[1] > 0.1 && p[2].abs() < wide * 2.0));
                // Round it, not only on one side.
                for side in [-1.0, 1.0] {
                    assert!(turns == 0.0 || points.iter().any(|p| p[2] * side > wide * 0.5));
                    assert!(turns == 0.0 || points.iter().any(|p| p[0] * side > 0.005));
                }
                // Faces look outward, the way their corners do.
                let corners: Vec<usize> = liquid.indices().unwrap().iter().collect();
                let (mut right, mut wrong) = (0, 0);
                for &[a, b, c] in corners.as_chunks::<3>().0 {
                    let [p, q, r] = [a, b, c].map(|k| Vec3::from(points[k]));
                    let face = (q - p).cross(r - p);
                    if face.length() < 1e-12 {
                        continue;
                    }
                    if face.dot(Vec3::from(normals[a])) > 0.0 {
                        right += 1;
                    } else {
                        wrong += 1;
                    }
                }
                assert!(wrong * 50 < right, "{wrong} of {right}");
            }
        }
    }
}
