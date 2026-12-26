//! The torn paint of a ribbon or a blade's wake: a sheet of streaks that
//! opens into holes and shreds from its tail to its head. This is its shape;
//! `fx.wesl`'s `torn` is its paint.
//!
//! The stroke's profile (its constants and [`soft`]), and the order in
//! which the paint tears, are ported from slashfx
//! (<https://github.com/KanghyuckMoon/slashfx>, `src/layers/mod.rs` and
//! `body.rs`), MIT, Copyright (c) 2026 KanghyuckMoon: see
//! `slashfx-LICENSE.txt` beside this file.
use bevy::math::{Vec2, Vec3};

use super::{
    Emitter,
    wake::{Edge, way},
};

/// What the second byte of a vertex's `sheet` says for this paint; the third
/// is its lip. `fx.wesl` too.
pub(super) const MODE: u8 = 2;
/// Metres along a strip that one tile of the noise covers, and tiles across
/// it: a cell of the noise is about a quarter of a tile, so its streaks are
/// some six times longer than wide on a strip half a metre wide. Longer ones
/// read as hair.
const TILE_METRES: f32 = 2.6;
const TILES_ACROSS: f32 = 1.3;
/// How many times longer than wide a strip is at least, about.
const LONGER: f32 = 3.0;
/// The least share of its width a wake is seen at: under it, it turns.
const SEEN: f32 = 0.75;
/// The cosine of the sharpest turn between two edges of one stroke.
const BACK: f32 = 0.3;
/// Edges a wake may have (`spell_vfx::blades` keeps as many), and how much
/// a strip narrows a metre toward a bend.
pub(super) const MOST: usize = 24;
const NARROWS: f32 = 0.7;

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A stroke's width, as a share of its widest, `at` of the way from its tail
/// to its head: a pointed tail, a neck, a heavy head.
fn stroke(at: f32) -> f32 {
    smooth(0.0, 0.22, at)
        * (0.6 + 0.4 * smooth(0.5, 0.85, at))
        * (1.0 - 0.3 * (-((at - 0.45) / 0.14).powi(2)).exp())
}

/// Nearly `x` while small and never over 1.
fn soft(x: f32) -> f32 {
    x / (1.0 + x.powi(4)).powf(0.25)
}

/// How much of its width a strip `long` (in the unit of its sizes) keeps: a
/// short path makes a thin stroke, not a stubby one.
pub(super) fn slender(e: &Emitter, long: f32) -> f32 {
    let widest = e.size.at(0.0).max(e.size.at(0.5)).max(1e-3);
    soft(long / (LONGER * widest))
}

/// The share of its `size` a strip is wide `at` of the way from its tail to
/// its head, `thin` being its [`slender`].
pub(super) fn width(e: &Emitter, at: f32, thin: f32) -> f32 {
    1.0 + (stroke(at) * thin - 1.0) * e.profile
}

/// The UVs of a point `at` of the way from tail to head, `gone` metres along
/// and `v` of the way in from the outer edge, and its place in the noise.
pub(super) fn uvs(e: &Emitter, at: f32, gone: f32, v: f32) -> (Vec2, Vec2) {
    (
        Vec2::new(at, v),
        Vec2::new(gone / TILE_METRES, v * TILES_ACROSS * e.streaks) * e.noise_scale,
    )
}

/// How many of `edges` make one stroke: up to where the tip turns back on
/// itself, as a blade does that ends its cut while its bearer runs on. Past
/// it a strip would fold over in a fan.
pub(super) fn stroke_of(edges: &[Edge]) -> usize {
    let mut last = Vec3::ZERO;
    for (k, two) in edges.windows(2).enumerate() {
        let step = two[1].tip - two[0].tip;
        // A held blade (a hit pause) goes nowhere.
        if step.length() < 0.02 {
            continue;
        }
        let step = step.normalize();
        if last != Vec3::ZERO && step.dot(last) < BACK {
            return k + 1;
        }
        last = step;
    }
    edges.len()
}

/// The widest a strip may be at each of `edges`: as far as the bend of its
/// path there is from its middle, or its inner side would run backwards;
/// narrowing toward such a bend, and to a point where the stroke is `cut`
/// short of the blade ([`stroke_of`]), so it ends in no barb.
pub(super) fn rooms(edges: &[Edge], cut: bool) -> [f32; MOST] {
    let mut rooms = [f32::MAX; MOST];
    let count = edges.len().min(MOST);
    let step = |k: usize| edges[k].tip.distance(edges[k + 1].tip) * NARROWS;
    for (k, room) in rooms[..count].iter_mut().enumerate() {
        let [a, b] = [-0.5, 0.5].map(|off| way(edges, k as f32 + off));
        if a.length() + b.length() > 0.02 {
            let long = (a.length() + b.length()) * 0.5;
            *room = long / a.angle_between(b).max(1e-3);
        }
    }
    if cut && count > 0 {
        rooms[count - 1] = 0.02;
    }
    for k in (1..count).rev() {
        rooms[k - 1] = rooms[k - 1].min(rooms[k] + step(k - 1));
    }
    for k in 1..count {
        rooms[k] = rooms[k].min(rooms[k - 1] + step(k - 1));
    }
    rooms
}

/// [`rooms`] between two edges.
pub(super) fn room(rooms: &[f32; MOST], x: f32) -> f32 {
    let k = (x as usize).min(MOST - 1);
    let next = rooms[(k + 1).min(MOST - 1)];
    rooms[k].min(1e3) + (next.min(1e3) - rooms[k].min(1e3)) * (x - k as f32)
}

/// The way across a strip that goes `way`, square to the eye `to_eye` from
/// it.
fn facing(way: Vec3, to_eye: Vec3) -> Vec3 {
    way.cross(to_eye).normalize_or_zero()
}

/// Which side of itself, as [`facing`] counts, a whole wake shows: 1 or -1,
/// one for all of it, so it never flips over halfway.
pub(super) fn side(edges: &[Edge], eye: Vec3) -> f32 {
    let shown = |k: usize| {
        let (edge, way) = (edges[k], way(edges, k as f32));
        way.length() * (edge.tip - edge.heel).dot(facing(way, eye - edge.tip))
    };
    if (0..edges.len()).map(shown).sum::<f32>() < 0.0 {
        -1.0
    } else {
        1.0
    }
}

/// Across a wake whose blade lay `along`: that way where it is seen broadly,
/// turned toward the eye where it would be seen as a line.
pub(super) fn turned(along: Vec3, way: Vec3, to_eye: Vec3, side: f32) -> Vec3 {
    let face = facing(way, to_eye) * side;
    let short = (1.0 - along.dot(face).max(0.0) / SEEN).max(0.0);
    along.lerp(face, short).normalize_or(along)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stroke_has_a_pointed_tail_a_neck_and_a_heavy_head() {
        assert_eq!(stroke(0.0), 0.0);
        assert!(stroke(0.45) < stroke(0.25) && stroke(0.45) < 0.6);
        assert!(stroke(1.0) > 0.99);
        assert!((0..=100).all(|k| (0.0..=1.0).contains(&stroke(k as f32 / 100.0))));
        // Short paths are thin ones, long ones as wide as asked.
        assert!(soft(0.2) < 0.21 && soft(3.0) > 0.99 && soft(9.0) <= 1.0);
    }
}
