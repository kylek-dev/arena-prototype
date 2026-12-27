//! Slime on a coated blade (ADR 0200), Adder's Weep first: one thick mass
//! that starts at one edge and creeps over both flats, with a round lip, a
//! few beads that have run off it, domes that swell and burst, and strings
//! that hang from its lip. Real geometry, fitted to the blade as measured and
//! meshed once a weapon like the ropes of [`super::coil`], whose shader file
//! and draw it shares: with `slab` over 0 a coil is this instead.
//!
//! With each corner: on its first coordinates how far along the blade it is
//! (m) and how thick the slime is there (0 to 1; for a dome or a string its
//! radius, m); on its second a number of its own (0 to 1) and what it is: up
//! to 1 the mass (0 its foot, 1 its top), [`DOME`] or [`STRING`]. Its tangent
//! is the way along the blade, a dome's the way out of the steel, a string's
//! the way round it (xy) and how far down it (z) of how long it is (w, m).
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use std::f32::consts::{PI, TAU};

use super::{
    Part,
    coil::{Bead, Field, NOBODY},
    gutter, unit,
};
use crate::spell_vfx::glows::Coil;

const DOME: f32 = 10.0;
const STRING: f32 = 11.0;
/// Its cells, in parts of the blade's width.
const CELL: f32 = 0.024;
/// Rows and columns of a dome and of a string.
const ROUND: (u32, u32) = (9, 16);
const LONG: (u32, u32) = (30, 12);

/// How large the lobes are one after another (in widths): no two neighbors
/// alike, and long bare stretches between the great ones.
const LOBES: [f32; 9] = [0.17, 0.40, 0.12, 0.26, 0.47, 0.10, 0.32, 0.14, 0.38];
/// How long the strings are (in widths).
const STRINGS: [f32; 6] = [1.75, 0.65, 2.3, 0.95, 0.5, 1.4];

/// A round patch of it: where along and across the blade (m), and how large.
#[derive(Clone, Copy)]
struct Patch {
    along: f32,
    side: f32,
    size: f32,
}

struct Slime<'a> {
    part: &'a Part,
    wide: f32,
    /// How thick it lies (m).
    high: f32,
    /// Which edge it hangs from.
    lip: f32,
    /// The run along that edge, on both faces, and each face's own lobes.
    run: Vec<Patch>,
    lobes: [Vec<Patch>; 2],
    /// Where it hangs over the edge, and a string from each.
    bulges: Vec<Patch>,
    /// Beads on the bare steel, and the face each is on.
    beads: Vec<(Patch, f32)>,
}

/// Two distances run together over `soft`.
fn meet(a: f32, b: f32, soft: f32) -> f32 {
    let h = (soft - (a - b).abs()).max(0.0) / soft;
    a.min(b) - h * h * soft * 0.25
}

impl<'a> Slime<'a> {
    fn of(part: &'a Part, coil: &Coil, wide: f32, lip: f32) -> Self {
        let long = part.length();
        let r = |n: u32| unit(0x51_1e, n);
        let mut slime = Self {
            part,
            wide,
            high: wide * coil.slab,
            lip,
            run: Vec::new(),
            lobes: [Vec::new(), Vec::new()],
            bulges: Vec::new(),
            beads: Vec::new(),
        };
        let (from, to) = (coil.from * long, coil.to * long);
        // The run: thick and thin, its lip a little over the edge.
        let steps = ((to - from) / (wide * 0.09)).ceil().max(4.0) as usize;
        for k in 0..=steps {
            let t = k as f32 / steps as f32;
            let along = from + (to - from) * t;
            let far = along / wide;
            let end = (t.min(1.0 - t) * (to - from) / (wide * 0.35)).min(1.0);
            let heavy = gutter(far * 1.15 + 3.0, 0x71).powf(1.5);
            slime.run.push(Patch {
                along,
                side: slime.half(along) * lip - lip * wide * (0.035 - 0.05 * heavy),
                size: wide * (0.045 + 0.13 * heavy) * (0.25 + 0.75 * end),
            });
        }
        // Its lobes: a few great ones that reach over the ridge.
        let mut along = from + wide * 0.35;
        let mut k = 0;
        while along < to - wide * 0.25 {
            for (face, lobes) in slime.lobes.iter_mut().enumerate() {
                let n = k as u32 * 16 + face as u32 * 8;
                let size = wide * LOBES[(k + face * 4) % LOBES.len()] * (0.75 + 0.3 * r(n));
                let half = part.half(along);
                let mut at = Patch {
                    along: along + wide * 0.25 * (r(n + 1) - 0.5),
                    side: lip * (half - size * 0.62),
                    size,
                };
                lobes.push(at);
                // It creeps on, narrower, over the flat and toward the heel.
                let creeps = if size > wide * 0.2 { 11 } else { 3 };
                let turn = (r(n + 2) - 0.25) * 0.24;
                let mut way = Vec2::new(-0.75, -lip * 0.65).normalize();
                for step in 0..creeps {
                    way = Vec2::from_angle(turn * lip).rotate(way);
                    at.along += way.x * at.size * 0.7;
                    at.side += way.y * at.size * 0.7;
                    at.size =
                        (at.size * if step + 3 >= creeps { 1.18 } else { 0.72 }).max(wide * 0.045);
                    if at.along < coil.from * 0.6 * long || at.side * lip < -half * 0.9 {
                        break;
                    }
                    lobes.push(at);
                }
            }
            along += wide * (0.62 + 0.75 * r(k as u32 + 900));
            k += 1;
        }
        // Where it hangs over: the heaviest places of its lip.
        let first = (from + wide * 0.8).max(long * 0.3);
        for k in 0..u32::from(coil.strings) {
            let t = (k as f32 + 0.5 + 0.7 * (r(k + 7_000) - 0.5)) / f32::from(coil.strings);
            let along = first + (to - wide * 0.2 - first) * t;
            let size = wide * (0.075 + 0.045 * r(k + 7_050));
            slime.bulges.push(Patch {
                along,
                side: lip * (part.half(along) + size * 0.55),
                size,
            });
        }
        // Beads that have run off it, on steel that is bare.
        let count = (long / wide * 1.5).round() as u32;
        for k in 0..count * 3 {
            let face = if r(k * 4 + 300) < 0.5 { -1.0 } else { 1.0 };
            let along = long * (0.12 + 0.76 * r(k * 4 + 301));
            let half = part.half(along);
            let bead = Patch {
                along,
                side: half * (1.5 * r(k * 4 + 302) - 0.95) * lip,
                size: wide * (0.018 + 0.045 * r(k * 4 + 303).powi(3)),
            };
            let clear = slime.outline(along, bead.side, face) > bead.size + wide * 0.03
                && bead.side.abs() < half * 0.85
                && slime.beads.iter().all(|(other, on)| {
                    *on != face || (other.along - along).hypot(other.side - bead.side) > wide * 0.2
                });
            if clear && slime.beads.len() < count as usize {
                slime.beads.push((bead, face));
            }
        }
        slime
    }

    fn half(&self, along: f32) -> f32 {
        self.part.half(along)
    }

    /// How far a place on the blade is outside the mass (m; less than 0:
    /// under it), on the face `face`.
    fn outline(&self, along: f32, side: f32, face: f32) -> f32 {
        let to = |patch: &Patch| (along - patch.along).hypot(side - patch.side) - patch.size;
        let mut all = f32::MAX;
        for pair in self.run.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let t = ((along - a.along) / (b.along - a.along)).clamp(0.0, 1.0);
            let far = (along - along.clamp(a.along, b.along))
                .hypot(side - (a.side + (b.side - a.side) * t));
            all = all.min(far - a.size - (b.size - a.size) * t);
        }
        for bulge in &self.bulges {
            all = meet(all, to(bulge), self.wide * 0.09);
        }
        for lobe in &self.lobes[usize::from(face > 0.0)] {
            all = meet(all, to(lobe), self.wide * 0.2);
        }
        // One side of the steel stays free along the whole blade.
        let far = Vec2::new(along, side) / self.wide;
        let half = self.half(along).min(self.wide * 0.6);
        let reach = 0.34 - 0.62 * gutter(far.x * 1.3 + face * 2.0, 0x5e);
        let free = reach * half - side * self.lip;
        all = -meet(-all, -free, self.wide * 0.32);
        all + self.wide
            * 0.016
            * ((far.x * 13.0 + 1.9 * (far.y * 9.0).sin()).sin()
                + 0.7 * (far.y * 17.0 + 1.3 * (far.x * 11.0).sin() + face).sin())
    }

    /// How high the steel stands at `side` (m from its middle plane).
    fn steel(&self, along: f32, side: f32) -> f32 {
        let out = (side.abs() / self.half(along).max(1e-4)).min(1.0);
        self.part.thick * (1.0 - 0.75 * ((out - 0.45) / 0.55).max(0.0).powi(2))
    }

    /// How thick it lies here (m): heavy at its lip and in its great lobes.
    fn thick(&self, along: f32, side: f32, outline: f32) -> f32 {
        let far = along / self.wide;
        let heap = (-outline / (self.wide * 0.3)).clamp(0.0, 1.0);
        self.high
            * (0.55
                + 0.55 * heap
                + 0.35 * gutter(far * 2.1, 0x33)
                + 0.12 * (far * 7.0 + side / self.wide * 9.0).sin())
    }

    /// How far a point is outside the slime (m).
    fn far(&self, plan: &Plan, along: f32, side: f32, out: f32) -> f32 {
        let face = if out < 0.0 { -1.0 } else { 1.0 };
        let [outline, thick, steel] = plan.round(along, side, out, self.high);
        // A round lip.
        let lip = (thick * 0.85).min(self.wide * 0.09);
        let (a, b) = (outline + lip, out.abs() - steel - thick + lip);
        let mut far = a.max(b).min(0.0) + a.max(0.0).hypot(b.max(0.0)) - lip;
        for (bead, on) in &self.beads {
            if *on == face {
                let up = (out.abs() - steel) / 0.62;
                let d = Vec3::new(along - bead.along, side - bead.side, up).length() - bead.size;
                far = far.min(d * 0.8);
            }
        }
        far
    }
}

/// A face's outline, and how thick slime and steel are, on a flat grid: they
/// do not change through the blade, and there are many points through it.
struct Plan {
    cell: f32,
    /// Half its height across the blade (m).
    reach: f32,
    rows: usize,
    faces: [Vec<[f32; 3]>; 2],
}

impl Plan {
    fn of(slime: &Slime, cell: f32) -> Self {
        let reach = slime.wide * 1.1;
        let rows = (reach * 2.0 / cell).ceil() as usize + 2;
        let columns = (slime.part.length() * 1.05 / cell).ceil() as usize + 2;
        let face = |face: f32| {
            (0..rows * columns)
                .map(|k| {
                    let along = (k / rows) as f32 * cell;
                    let side = (k % rows) as f32 * cell - reach;
                    let outline = slime.outline(along, side, face);
                    [
                        outline,
                        slime.thick(along, side, outline),
                        slime.steel(along, side),
                    ]
                })
                .collect()
        };
        Self {
            cell,
            reach,
            rows,
            faces: [face(-1.0), face(1.0)],
        }
    }

    /// The two faces run into one another round the lip.
    fn round(&self, along: f32, side: f32, out: f32, high: f32) -> [f32; 3] {
        let over = (out / (high * 1.6) + 0.5).clamp(0.0, 1.0);
        let over = over * over * (3.0 - 2.0 * over);
        let (a, b) = (self.at(along, side, -1.0), self.at(along, side, 1.0));
        std::array::from_fn(|k| a[k] + (b[k] - a[k]) * over)
    }

    fn at(&self, along: f32, side: f32, face: f32) -> [f32; 3] {
        let table = &self.faces[usize::from(face > 0.0)];
        let columns = table.len() / self.rows;
        let x = (along / self.cell).clamp(0.0, columns as f32 - 1.001);
        let y = ((side + self.reach) / self.cell).clamp(0.0, self.rows as f32 - 1.001);
        let (i, j, fx, fy) = (x as usize, y as usize, x.fract(), y.fract());
        let get = |i: usize, j: usize| table[i * self.rows + j];
        let (a, b, c, d) = (get(i, j), get(i + 1, j), get(i, j + 1), get(i + 1, j + 1));
        std::array::from_fn(|k| {
            (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy
        })
    }
}

impl Part {
    /// Half its width `along` metres from its heel.
    fn half(&self, along: f32) -> f32 {
        let (low, high) = self.width_at(along / self.length()).unwrap_or_default();
        (high - low) * 0.5
    }
}

#[derive(Default)]
struct Skin {
    at: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    first: Vec<[f32; 2]>,
    second: Vec<[f32; 2]>,
    ways: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Skin {
    /// The faces of a sheet of `rows` by `columns` that begins at `first`.
    fn sheet(&mut self, first: u32, (rows, columns): (u32, u32)) {
        for row in 0..rows {
            for column in 0..columns {
                let a = first + row * (columns + 1) + column;
                let b = a + columns + 1;
                self.indices.extend([a, a + 1, b, a + 1, b + 1, b]);
            }
        }
    }
}

/// The slime on its cutting edge, or on both outer ones of two prongs.
pub(super) fn mesh(part: &Part, coil: &Coil, wide: f32, across: Vec3, through: Vec3) -> Mesh {
    let on = |lip| on_edge(part, coil, wide, (across, through), lip);
    let mut mesh = on(part.cutting());
    if part.shape.prongs {
        // Both are made alike, so nothing keeps them from being one.
        let _ = mesh.merge(&on(-part.cutting()));
    }
    mesh
}

fn on_edge(part: &Part, coil: &Coil, wide: f32, (across, through): (Vec3, Vec3), lip: f32) -> Mesh {
    let slime = Slime::of(part, coil, wide, lip);
    let long = part.length();
    let way = part.way();
    let place = |along: f32, side: f32, out: f32| {
        let (low, high) = part.width_at(along / long).unwrap_or_default();
        let mut p = part.heel.lerp(part.tip, along / long);
        p[part.wide] = (low + high) * 0.5;
        p + across * side + through * out
    };
    let measure = |p: Vec3| {
        let along = (p - part.heel).dot(way);
        let (low, high) = part
            .width_at((along / long).clamp(0.0, 1.0))
            .unwrap_or_default();
        let side = p[part.wide] - (low + high) * 0.5;
        (along, side, (p - part.heel).dot(through))
    };
    // The mass: its distance field, and its skin.
    let edge = part.widths.iter().filter(|(low, high)| high >= low);
    let (low, high) = edge.fold((f32::MAX, f32::MIN), |(l, h), (low, high)| {
        (l.min(*low), h.max(*high))
    });
    let deep = part.thick + slime.high * 1.8;
    let corner = |along: f32, side: f32, out: f32| {
        let mut p = part.heel.lerp(part.tip, along);
        p[part.wide] = side;
        Bead {
            at: p + through * out,
            thick: wide * 0.12,
            run: 0.0,
            rope: 0.0,
        }
    };
    let bounds = [vec![corner(0.04, low, -deep), corner(1.0, high, deep)]];
    let mut field = Field::of(&bounds, wide * CELL);
    let plan = Plan::of(&slime, wide * CELL);
    field.fill(|p| {
        let (along, side, out) = measure(p);
        slime.far(&plan, along, side, out)
    });
    let mut skin = Skin::default();
    let (corners, indices) = field.skin();
    skin.indices = indices;
    for (p, _) in corners {
        let (along, side, out) = measure(p);
        let [outline, thick, steel] = plan.round(along, side, out, slime.high);
        // Past the edge there is no steel under it.
        let past = (side.abs() - slime.half(along)) / (wide * 0.05) + 0.6;
        let foot = ((out.abs() - steel) / thick).max(past).clamp(0.0, 1.0);
        // A bead that lies alone is of middling depth.
        let in_from_lip = if outline > wide * 0.02 {
            0.55
        } else {
            (-outline / (wide * 0.10)).clamp(0.0, 1.0)
        };
        skin.at.push(p.to_array());
        skin.normals
            .push(field.at(p).1.normalize_or(Vec3::Y).to_array());
        skin.first
            .push([along, in_from_lip * (thick / slime.high).min(1.4) / 1.4]);
        skin.second.push([0.0, foot]);
        skin.ways.push(way.extend(1.0).to_array());
    }
    // Domes in its deep places.
    let r = |n: u32| unit(0xb0_bb, n);
    let mut domes: Vec<(Patch, f32)> = Vec::new();
    let wanted = (7.0 + long / wide * 1.5) as usize;
    // Each great one has smaller ones crowded round it, and those have too.
    let mut crowd = 0;
    for k in 0..600 {
        if domes.len() >= wanted {
            break;
        }
        let first = crowd == 0;
        let beside = domes
            .len()
            .wrapping_sub(1 + (r(k * 4 + 3) * crowd as f32) as usize);
        let (at, face, size) = if let (false, Some((great, face))) = (first, domes.get(beside)) {
            let size = (great.size * (0.35 + 0.55 * r(k * 4 + 2))).max(wide * 0.014);
            let round = TAU * r(k * 4);
            let apart = great.size + size * 0.75;
            let at = Vec2::new(great.along, great.side) + Vec2::from_angle(round) * apart;
            (at, *face, size)
        } else {
            let face = if r(k * 4 + 3) < 0.5 { 1.0 } else { -1.0 };
            let along = long * (coil.from + (coil.to - coil.from) * r(k * 4));
            let side = slime.half(along) * (2.0 * r(k * 4 + 1) - 1.0);
            (
                Vec2::new(along, side),
                face,
                wide * (0.05 + 0.055 * r(k * 4 + 2)),
            )
        };
        let (along, side) = (at.x, at.y);
        let room = if first { 2.6 } else { 0.72 };
        let apart = |(other, on): &(Patch, f32)| {
            *on != face
                || (other.along - along).hypot(other.side - side) > (other.size + size) * room
        };
        if slime.outline(along, side, face) < -size * 0.8 && domes.iter().all(apart) {
            domes.push((Patch { along, side, size }, face));
            crowd += 1;
        }
        // On to the next place, now and then with a lone one behind.
        if crowd > 0 && k % 23 == 22 {
            crowd = 0;
        }
    }
    for (k, (dome, face)) in domes.iter().enumerate() {
        let first = skin.at.len() as u32;
        let outline = slime.outline(dome.along, dome.side, *face);
        let top = slime.steel(dome.along, dome.side) + slime.thick(dome.along, dome.side, outline)
            - dome.size * 0.12;
        let at = place(dome.along, dome.side, face * top);
        let up = through * *face;
        for row in 0..=ROUND.0 {
            for column in 0..=ROUND.1 {
                // From its top down to a little under its foot.
                let down = PI * 0.56 * row as f32 / ROUND.0 as f32;
                let round = TAU * column as f32 / ROUND.1 as f32;
                let a = way.cross(up);
                let n = up * down.cos() + (way * round.cos() + a * round.sin()) * down.sin();
                skin.at.push(at.to_array());
                skin.normals.push(n.to_array());
                skin.first.push([dome.along, dome.size]);
                skin.second.push([r(k as u32 + 5_000), DOME]);
                skin.ways.push(up.extend(1.0).to_array());
            }
        }
        skin.sheet(first, ROUND);
    }
    // Strings from where it hangs over.
    for (k, bulge) in slime.bulges.iter().enumerate() {
        let k = k as u32;
        // Held point up, none reaches the guard.
        let length = (wide * STRINGS[k as usize % 6]).min(bulge.along * 0.85);
        let at = place(
            bulge.along - bulge.size * 0.1,
            bulge.side + slime.lip * bulge.size * 0.6,
            0.0,
        );
        let thick = wide * (0.062 + 0.026 * r(k + 7_100));
        let first = skin.at.len() as u32;
        for row in 0..=LONG.0 {
            // Half its rows are for the drop, close together at its ends.
            let half = LONG.0 / 2;
            let down = if row <= half {
                0.8 * row as f32 / half as f32
            } else {
                0.9 - 0.1 * (PI * (row - half) as f32 / half as f32).cos()
            };
            for column in 0..=LONG.1 {
                let round = TAU * column as f32 / LONG.1 as f32;
                skin.at.push(at.to_array());
                skin.normals.push([round.cos(), 0.0, round.sin()]);
                skin.first.push([bulge.along, thick]);
                // Their turns come one after another, not in a row.
                let turn = (k * 2 % 5) as f32 / 5.0 + 0.08 * r(k + 7_200);
                skin.second.push([turn, STRING]);
                skin.ways.push([round.cos(), round.sin(), down, length]);
            }
        }
        skin.sheet(first, LONG);
    }
    debug_assert!(skin.indices.iter().all(|k| *k != NOBODY));
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, skin.at)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, skin.normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, skin.first)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, skin.second)
    .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, skin.ways)
    .with_inserted_indices(Indices::U32(skin.indices))
}
