//! Frost along a frozen blade's edges (ADR 0200): fine needles, thickest in
//! small bursts at uneven places and a crust of short ones between. They stand
//! on the blade's own outline, so they fit any blade, and join the ice's mesh:
//! still one opaque draw. `rime.wesl` knows them by their second coordinates.
use std::f32::consts::TAU;

use bevy::prelude::*;

use super::{Part, unit};
use crate::spell_vfx::{fx::hash, glows::Rime};

/// How many places along the blade its outline is measured at.
const STATIONS: usize = 240;
/// Where the needles begin and end along the blade: bare at the guard.
const FROM: f32 = 0.13;
const TO: f32 = 0.985;
/// In blade widths: from burst to burst, from crust needle to crust needle,
/// and the longest needle.
const BURSTS: f32 = 0.36;
const CRUST: f32 = 0.026;
const LONGEST: f32 = 0.19;
/// The needles of one burst.
const BURST: u32 = 10;

/// A needle: its foot, its tip, how thick it is at the foot, and how far
/// along the blade and on which side of it it stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Needle {
    pub foot: Vec3,
    pub tip: Vec3,
    pub thick: f32,
    pub along: f32,
    pub side: f32,
}

/// The blade's two edges, in the weapon's space.
struct Outline {
    low: Vec<Option<Vec3>>,
    high: Vec<Option<Vec3>>,
}

impl Outline {
    /// Every triangle's sides cut at each station; the furthest cut out on
    /// each side is the edge there.
    fn measure(steel: &[Vec3], corners: &[u32], part: &Part) -> Self {
        let mut low = vec![None::<Vec3>; STATIONS];
        let mut high = vec![None::<Vec3>; STATIONS];
        let last = (STATIONS - 1) as f32;
        for &[a, b, c] in corners.as_chunks::<3>().0 {
            for (a, b) in [(a, b), (b, c), (c, a)] {
                let (a, b) = (steel[a as usize], steel[b as usize]);
                let (from, to) = (part.along(a) * last, part.along(b) * last);
                let (a, b, from, to) = if from <= to {
                    (a, b, from, to)
                } else {
                    (b, a, to, from)
                };
                for k in from.ceil() as usize..=(to.floor() as usize).min(STATIONS - 1) {
                    let p = a.lerp(b, (k as f32 - from) / (to - from).max(1e-6));
                    let wide = p[part.wide];
                    if low[k].is_none_or(|was| wide < was[part.wide]) {
                        low[k] = Some(p);
                    }
                    if high[k].is_none_or(|was| wide > was[part.wide]) {
                        high[k] = Some(p);
                    }
                }
            }
        }
        Self { low, high }
    }

    /// The edge at `along` on `side`, and the way straight out of it.
    fn at(&self, along: f32, side: f32, part: &Part) -> Option<(Vec3, Vec3)> {
        let edge = if side > 0.0 { &self.high } else { &self.low };
        let place = along.clamp(0.0, 1.0) * (STATIONS - 1) as f32;
        let k = (place as usize).min(STATIONS - 2);
        let p = edge[k]?.lerp(edge[k + 1]?, place - k as f32);
        // Over a few stations, for a nick is not the edge's way.
        let run = edge[(k + 4).min(STATIONS - 1)]? - edge[k.saturating_sub(3)]?;
        let mut out = Vec3::ZERO;
        out[part.wide] = side;
        Some((
            p,
            out.reject_from(run.normalize_or_zero()).normalize_or(out),
        ))
    }

    fn width(&self, along: f32, part: &Part) -> f32 {
        let k = (along * (STATIONS - 1) as f32) as usize;
        match (self.low[k], self.high[k]) {
            (Some(low), Some(high)) => high[part.wide] - low[part.wide],
            _ => 0.0,
        }
    }
}

/// The needles of a blade whose surface is `steel`, in the weapon's space.
pub(super) fn grow(steel: &[Vec3], corners: &[u32], part: &Part, rime: &Rime) -> Vec<Needle> {
    let mut needles = Vec::new();
    if rime.needles <= 0.0 || rime.long <= 0.0 {
        return needles;
    }
    let outline = Outline::measure(steel, corners, part);
    let wide = outline.width(0.5, part).max(0.01);
    let run = part.length() / wide;
    let up = part.way();
    let mut one = |along: f32, side: f32, turn: f32, lift: f32, long: f32, seed: u32| {
        let Some((edge, out)) = outline.at(along, side, part) else {
            return;
        };
        // Shorter where the blade is slim, and none at the guard.
        let slim = (outline.width(along, part) / (wide * 0.7)).clamp(0.3, 1.0);
        let long =
            long * wide * LONGEST * rime.long * slim * ((along - FROM) / 0.08).clamp(0.0, 1.0);
        if long < 0.0003 {
            return;
        }
        let through = up.cross(out).normalize_or_zero();
        let way = (out * turn.cos() + up * turn.sin() + through * lift).normalize_or(out);
        needles.push(Needle {
            // Rooted in the ice, not on its rim.
            foot: edge - out * long * 0.12 + through * lift * part.thick * 0.25,
            tip: edge + way * long,
            thick: long * (0.2 + 0.16 * unit(seed, 7)),
            along,
            side,
        });
    };
    for (s, side) in [-1.0_f32, 1.0].into_iter().enumerate() {
        let bursts = (run * (TO - FROM) / BURSTS).ceil() as u32;
        for burst in 0..bursts {
            let seed = hash(0xf205 + s as u32, burst);
            let middle = FROM + (TO - FROM) * (burst as f32 + unit(seed, 1)) / bursts as f32;
            // Few are great, most are small.
            let great = 0.35 + 0.65 * unit(seed, 2).powi(2);
            let count = (BURST as f32 * rime.needles.sqrt() * (0.6 + 0.8 * unit(seed, 3))) as u32;
            for k in 0..count {
                let seed = hash(seed, 100 + k);
                // From the middle of it outward they lean away and shorten.
                let away = unit(seed, 1) + unit(seed, 2) - 1.0;
                let long = great * (0.25 + 0.75 * unit(seed, 3).powi(2)) * (1.0 - 0.5 * away.abs());
                // Every third lies back over a face of the blade: a star.
                let (turn, lift) = if k % 3 == 2 {
                    let face = if unit(seed, 4) < 0.5 { -1.0 } else { 1.0 };
                    ((unit(seed, 5) - 0.5) * 5.4, face * 0.75)
                } else {
                    (
                        away * 1.25 + (unit(seed, 5) - 0.5) * 0.6,
                        (unit(seed, 4) - 0.5) * 1.1,
                    )
                };
                one(
                    (middle + away * 0.09 / run).min(TO),
                    side,
                    turn,
                    lift,
                    long,
                    seed,
                );
            }
        }
        let crust = (run * (TO - FROM) / CRUST * rime.needles) as u32;
        for k in 0..crust {
            let seed = hash(0xc205 + s as u32, k);
            // Thick here and thin there.
            let patch = 0.5 + 0.5 * (k as f32 * CRUST / rime.needles * 5.1 + s as f32 * 2.0).sin();
            if unit(seed, 6) > 0.35 + 0.65 * patch {
                continue;
            }
            one(
                FROM + (TO - FROM) * (k as f32 + unit(seed, 1)) / crust as f32,
                side,
                (unit(seed, 2) - 0.5) * 1.9,
                (unit(seed, 3) - 0.5) * 1.6,
                0.09 + 0.2 * unit(seed, 4).powi(2),
                seed,
            );
        }
    }
    needles
}

/// `needle` as three flat faces: corners, and how far up it each is.
pub(super) fn faces(needle: &Needle, seed: u32) -> [[(Vec3, f32); 3]; 3] {
    let way = (needle.tip - needle.foot).normalize_or(Vec3::Y);
    let a = way.any_orthonormal_vector();
    let b = way.cross(a);
    let turn = unit(seed, 1) * TAU;
    let foot = |k: usize| {
        let (sin, cos) = (turn + k as f32 * TAU / 3.0).sin_cos();
        (needle.foot + (a * cos + b * sin) * needle.thick * 0.5, 0.0)
    };
    [0, 1, 2].map(|k| [foot(k), foot((k + 1) % 3), (needle.tip, 1.0)])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rime(needles: f32) -> Rime {
        Rime {
            light: 1.0,
            edge: 1.0,
            relief: 1.0,
            depth: 1.0,
            needles,
            long: 1.0,
        }
    }

    #[test]
    fn fine_needles_stand_on_both_edges_and_point_out_of_them() {
        for (length, wide) in [(0.34, 0.05), (0.93, 0.1)] {
            let steel = Mesh::from(Cuboid::new(0.01, length, wide))
                .translated_by(Vec3::Y * (0.1 + length * 0.5));
            let part = Part::measure([(&steel, Mat4::IDENTITY)]).unwrap();
            let at: Vec<Vec3> = steel
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap()
                .iter()
                .map(|p| Vec3::from(*p))
                .collect();
            let corners: Vec<u32> = steel.indices().unwrap().iter().map(|k| k as u32).collect();
            let needles = grow(&at, &corners, &part, &rime(1.0));
            assert!((200..1600).contains(&needles.len()), "{}", needles.len());
            for needle in &needles {
                assert!(needle.foot.z * needle.side > wide * 0.45, "{needle:?}");
                assert!(needle.tip.z * needle.side > wide * 0.3, "{needle:?}");
                assert!(needle.foot.distance(needle.tip) < wide * 0.25, "{needle:?}");
                assert!(needle.foot.y > 0.1 + length * 0.1, "{needle:?}");
            }
            for side in [-1.0, 1.0] {
                assert!(needles.iter().filter(|n| n.side == side).count() > 90);
            }
            assert!(grow(&at, &corners, &part, &rime(0.0)).is_empty());
            // Three faces, each turned outward.
            let faces = faces(&needles[0], 0);
            let middle = needles[0].foot.lerp(needles[0].tip, 0.25);
            for [a, b, c] in faces.map(|face| face.map(|(p, _)| p)) {
                assert!((b - a).cross(c - a).dot(a.midpoint(b) - middle) > 0.0);
            }
        }
    }
}
