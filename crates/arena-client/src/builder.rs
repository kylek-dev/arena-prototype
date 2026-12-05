//! Mesh building blocks for procedural scenery (`scenery.rs`).
//!
//! Everything a generator emits goes through [`Builder`], one per material,
//! so a whole scene becomes a handful of meshes and draw calls. The pieces
//! are built to look modelled rather than generated:
//!
//! - [`Block`] is a chamfered box whose bevels blend the neighbouring face
//!   normals, so every edge catches a highlight instead of ending in a razor
//!   line.
//! - Vertex colours carry what a texture cannot: a tint per stone, darkening
//!   baked into joints and where pieces meet the ground, and slow colour
//!   drift across large surfaces that hides the texture's repeat.
//! - UVs are in metres divided by a tile size, so texel density is the same
//!   on every piece, and each block samples a different part of its texture.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::math::Affine3A;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

/// Small deterministic generator (PCG hash): the same seed always builds the
/// same scene.
#[derive(Clone)]
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(747_796_405).wrapping_add(2_891_336_453))
    }

    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
        let word = ((self.0 >> ((self.0 >> 28) + 4)) ^ self.0).wrapping_mul(277_803_737);
        (word >> 22) ^ word
    }

    /// Uniform in `0..1`.
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / 16_777_216.0
    }

    pub fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }

    /// Uniform in `-amount..amount`.
    pub fn spread(&mut self, amount: f32) -> f32 {
        self.range(-amount, amount)
    }
}

fn hash2(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h >> 8) as f32 / 16_777_216.0
}

/// Smooth value noise in `0..1`.
pub fn noise(p: Vec2) -> f32 {
    let cell = p.floor();
    let f = p - cell;
    let f = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let (x, y) = (cell.x as i32, cell.y as i32);
    let top = hash2(x, y) + (hash2(x + 1, y) - hash2(x, y)) * f.x;
    let bottom = hash2(x, y + 1) + (hash2(x + 1, y + 1) - hash2(x, y + 1)) * f.x;
    top + (bottom - top) * f.y
}

/// Two octaves of [`noise`], still in `0..1`.
pub fn cloud(p: Vec2) -> f32 {
    noise(p) * 0.65 + noise(p * 2.7 + Vec2::splat(17.3)) * 0.35
}

/// A local frame with unit axes: `x` right, `y` up, `z` toward the viewer.
pub fn frame(origin: Vec3, right: Vec3, up: Vec3) -> Affine3A {
    let right = right.normalize();
    let front = right.cross(up).normalize();
    let up = front.cross(right);
    Affine3A::from_cols(right.into(), up.into(), front.into(), origin.into())
}

pub const PX: u8 = 1;
pub const NX: u8 = 2;
pub const PY: u8 = 4;
pub const NY: u8 = 8;
pub const PZ: u8 = 16;
pub const NZ: u8 = 32;
pub const ALL: u8 = 63;
/// Every face but the hidden back: a stone set into a wall.
pub const FRONT: u8 = PX | NX | PY | NY | PZ;
/// Every face but the bottom: a piece standing on something.
pub const STANDING: u8 = ALL & !NY;

/// A chamfered box. Bevel strips blend the two faces' normals, which reads
/// as a rounded, worked edge.
#[derive(Clone, Copy)]
pub struct Block {
    pub frame: Affine3A,
    pub half: Vec3,
    pub bevel: f32,
    pub faces: u8,
    /// Faces set into something else: no bevel is cut toward them.
    pub buried: u8,
    pub tint: Vec3,
    /// Metres covered by one repeat of the texture.
    pub tile: f32,
    pub uv_offset: Vec2,
    /// Widens local x by this fraction from the centre to +y (arch stones).
    pub taper: f32,
    /// Colour multiplier at the local -z end (baked joint shadow).
    pub back_shade: f32,
    /// Colour multiplier at the local -y end (baked contact shadow).
    pub bottom_shade: f32,
    /// Turn the texture a quarter, for wood whose grain runs the other way.
    pub turn_uv: bool,
}

impl Block {
    pub fn new(frame: Affine3A, half: Vec3) -> Self {
        Self {
            frame,
            half,
            bevel: 0.02,
            faces: ALL,
            buried: 0,
            tint: Vec3::ONE,
            tile: 2.0,
            uv_offset: Vec2::ZERO,
            taper: 0.0,
            back_shade: 1.0,
            bottom_shade: 1.0,
            turn_uv: false,
        }
    }

    pub fn bevel(mut self, bevel: f32) -> Self {
        self.bevel = bevel;
        self
    }

    pub fn faces(mut self, faces: u8) -> Self {
        self.faces = faces;
        self
    }

    pub fn buried(mut self, buried: u8) -> Self {
        self.buried = buried;
        self
    }

    pub fn tint(mut self, tint: Vec3) -> Self {
        self.tint = tint;
        self
    }

    pub fn tile(mut self, tile: f32, offset: Vec2) -> Self {
        self.tile = tile;
        self.uv_offset = offset;
        self
    }

    pub fn taper(mut self, taper: f32) -> Self {
        self.taper = taper;
        self
    }

    pub fn shade(mut self, back: f32, bottom: f32) -> Self {
        self.back_shade = back;
        self.bottom_shade = bottom;
        self
    }

    pub fn turned(mut self) -> Self {
        self.turn_uv = true;
        self
    }
}

/// Face normal and its two in-plane axes, with `u × v = normal`.
const FACES: [(u8, Vec3, Vec3, Vec3); 6] = [
    (PX, Vec3::X, Vec3::NEG_Z, Vec3::Y),
    (NX, Vec3::NEG_X, Vec3::Z, Vec3::Y),
    (PY, Vec3::Y, Vec3::X, Vec3::NEG_Z),
    (NY, Vec3::NEG_Y, Vec3::X, Vec3::Z),
    (PZ, Vec3::Z, Vec3::X, Vec3::Y),
    (NZ, Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y),
];

#[derive(Default)]
pub struct Builder {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Builder {
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    pub fn vertex(&mut self, position: Vec3, normal: Vec3, uv: Vec2, color: Vec3) -> u32 {
        self.positions.push(position.into());
        self.normals.push(normal.normalize_or_zero().into());
        self.uvs.push(uv.into());
        self.colors.push([color.x, color.y, color.z, 1.0]);
        (self.positions.len() - 1) as u32
    }

    /// A triangle wound so that it faces along `outward`.
    fn triangle_facing(&mut self, corners: [u32; 3], outward: Vec3) {
        let [a, b, c] = corners.map(|i| Vec3::from(self.positions[i as usize]));
        if (b - a).cross(c - a).dot(outward) >= 0.0 {
            self.indices.extend(corners);
        } else {
            self.indices.extend([corners[0], corners[2], corners[1]]);
        }
    }

    /// A quad from four vertices in ring order, facing along `outward`.
    pub fn quad_facing(&mut self, ring: [u32; 4], outward: Vec3) {
        self.triangle_facing([ring[0], ring[1], ring[2]], outward);
        self.triangle_facing([ring[0], ring[2], ring[3]], outward);
    }

    /// A flat quad with world-anchored UVs: `u_axis` and `v_axis` are the
    /// texture's right and up directions in the world, so neighbouring
    /// panels continue one pattern. Corners in ring order; one shade each.
    pub fn panel(
        &mut self,
        corners: [Vec3; 4],
        outward: Vec3,
        axes: (Vec3, Vec3),
        tile: f32,
        shades: [Vec3; 4],
    ) {
        let ring = std::array::from_fn(|i| {
            let p = corners[i];
            let uv = Vec2::new(p.dot(axes.0), -p.dot(axes.1)) / tile;
            self.vertex(p, outward, uv, shades[i])
        });
        self.quad_facing(ring, outward);
    }

    /// A panel split into cells no larger than `cell`, coloured per vertex by
    /// `shade` (slow colour drift, dirt toward the walls and so on).
    /// `along` runs down the texture (south on the ground, down a roof).
    #[allow(clippy::too_many_arguments)]
    pub fn sheet(
        &mut self,
        origin: Vec3,
        across: Vec3,
        along: Vec3,
        outward: Vec3,
        cell: f32,
        tile: f32,
        shade: &dyn Fn(Vec3) -> Vec3,
    ) {
        let axes = (across.normalize(), -along.normalize());
        let columns = (across.length() / cell).ceil().max(1.0) as u32;
        let rows = (along.length() / cell).ceil().max(1.0) as u32;
        let start = self.positions.len() as u32;
        for row in 0..=rows {
            for column in 0..=columns {
                let p = origin
                    + across * (column as f32 / columns as f32)
                    + along * (row as f32 / rows as f32);
                let uv = Vec2::new(p.dot(axes.0), -p.dot(axes.1)) / tile;
                self.vertex(p, outward, uv, shade(p));
            }
        }
        for row in 0..rows {
            for column in 0..columns {
                let a = start + row * (columns + 1) + column;
                let ring = [a, a + 1, a + columns + 2, a + columns + 1];
                self.quad_facing(ring, outward);
            }
        }
    }

    pub fn block(&mut self, block: Block) {
        let Block { half, tile, .. } = block;
        let bevel = block.bevel.min(half.min_element() * 0.9).max(0.0);
        let inner = half - Vec3::splat(bevel);
        let place = |local: Vec3| {
            let widen = if half.y > 0.0 {
                1.0 + block.taper * (local.y / half.y)
            } else {
                1.0
            };
            block
                .frame
                .transform_point3(Vec3::new(local.x * widen, local.y, local.z))
        };
        let shade = |local: Vec3| {
            let lift = |value: f32, half: f32, low: f32| {
                let t = if half > 0.0 {
                    (value / half * 0.5 + 0.5).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                low + (1.0 - low) * t * t * (3.0 - 2.0 * t)
            };
            block.tint
                * lift(local.z, half.z, block.back_shade)
                * lift(local.y, half.y, block.bottom_shade)
        };
        let texture = |local: Vec3, u: Vec3, v: Vec3| {
            let uv = Vec2::new(local.dot(u), -local.dot(v)) / tile + block.uv_offset;
            if block.turn_uv {
                Vec2::new(uv.y, uv.x)
            } else {
                uv
            }
        };
        let world = |normal: Vec3| block.frame.transform_vector3(normal);
        let on = |normal: Vec3| {
            FACES
                .iter()
                .any(|face| face.1 == normal && block.faces & face.0 != 0)
        };
        let buried = |normal: Vec3| {
            FACES
                .iter()
                .any(|face| face.1 == normal && block.buried & face.0 != 0)
        };

        for (bit, normal, u, v) in FACES {
            if block.faces & bit == 0 {
                continue;
            }
            let extent = |axis: Vec3| axis.abs().dot(inner);
            let centre = normal * normal.abs().dot(half);
            let ring = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(su, sv)| {
                let local = centre + u * su * extent(u) + v * sv * extent(v);
                self.vertex(
                    place(local),
                    world(normal),
                    texture(local, u, v),
                    shade(local),
                )
            });
            self.quad_facing(ring, world(normal));
        }
        if bevel <= 0.0 {
            return;
        }
        // Edge strips between each pair of neighbouring faces.
        for (index, &(_, a, u, v)) in FACES.iter().enumerate() {
            for &(_, b, ..) in &FACES[index + 1..] {
                if a.dot(b) != 0.0 || !(on(a) || on(b)) || buried(a) || buried(b) {
                    continue;
                }
                // Texture the strip as face `a` unfolded, or as `b` when
                // only `b` is drawn.
                let (a, b, u, v) = if on(a) {
                    (a, b, u, v)
                } else {
                    let face = FACES.iter().find(|face| face.1 == b).expect("a face");
                    (b, a, face.2, face.3)
                };
                let edge = a.cross(b);
                let reach = edge.abs().dot(inner);
                let ring = [(a, b, -1.0), (a, b, 1.0), (b, a, 1.0), (b, a, -1.0)].map(
                    |(full, inset, side)| {
                        let local = full * full.abs().dot(half)
                            + inset * inset.abs().dot(inner)
                            + edge * side * reach;
                        // Unfold the far side into face a's plane.
                        let flat = if full == a {
                            local
                        } else {
                            a * a.abs().dot(half)
                                + b * (b.abs().dot(inner) + bevel)
                                + edge * side * reach
                        };
                        self.vertex(place(local), world(full), texture(flat, u, v), shade(local))
                    },
                );
                self.quad_facing(ring, world(a + b));
            }
        }
        // Corner triangles.
        for corner in 0..8 {
            let sign = Vec3::new(
                if corner & 1 == 0 { -1.0 } else { 1.0 },
                if corner & 2 == 0 { -1.0 } else { 1.0 },
                if corner & 4 == 0 { -1.0 } else { 1.0 },
            );
            let normals = [Vec3::X * sign.x, Vec3::Y * sign.y, Vec3::Z * sign.z];
            if !normals.iter().any(|&normal| on(normal))
                || normals.iter().any(|&normal| buried(normal))
            {
                continue;
            }
            let (u, v) = (Vec3::X, Vec3::Y);
            let ring = normals.map(|normal| {
                let local = sign * inner + normal * bevel;
                self.vertex(
                    place(local),
                    world(normal),
                    texture(local, u, v),
                    shade(local),
                )
            });
            self.triangle_facing(ring, world(sign));
        }
    }

    /// A surface of revolution about the vertical through `base`. `profile`
    /// is `(radius, height)` pairs from the bottom up; each segment is flat
    /// along the profile and smooth around. `turn_uv` runs the texture's
    /// rows up the surface instead of around it.
    #[allow(clippy::too_many_arguments)]
    pub fn lathe(
        &mut self,
        base: Vec3,
        profile: &[(f32, f32)],
        segments: u32,
        tile: f32,
        turn_uv: bool,
        shade: &dyn Fn(f32, f32) -> Vec3,
    ) {
        let widest = profile.iter().map(|p| p.0).fold(0.0, f32::max);
        let repeats = (TAU * widest / tile).round().max(1.0);
        let mut run = 0.0;
        for pair in profile.windows(2) {
            let ((r0, y0), (r1, y1)) = (pair[0], pair[1]);
            let length = Vec2::new(r1 - r0, y1 - y0).length();
            if length <= 0.0 {
                continue;
            }
            let slope = Vec2::new(y1 - y0, r0 - r1) / length;
            let start = self.positions.len() as u32;
            for step in 0..=segments {
                let turn = step as f32 / segments as f32;
                let (sin, cos) = (turn * TAU).sin_cos();
                let outward = Vec3::new(cos * slope.x, slope.y, sin * slope.x);
                for (radius, height, distance) in [(r0, y0, run), (r1, y1, run + length)] {
                    let p = base + Vec3::new(cos * radius, height, sin * radius);
                    let uv = Vec2::new(turn * repeats, -distance / tile);
                    let uv = if turn_uv { Vec2::new(uv.y, uv.x) } else { uv };
                    self.vertex(p, outward, uv, shade(turn, height));
                }
            }
            for step in 0..segments {
                let a = start + step * 2;
                let turn = (step as f32 + 0.5) / segments as f32;
                let (sin, cos) = (turn * TAU).sin_cos();
                let outward = Vec3::new(cos * slope.x, slope.y, sin * slope.x);
                if r0 > 0.0 {
                    self.triangle_facing([a, a + 2, a + 3], outward);
                }
                if r1 > 0.0 {
                    self.triangle_facing([a, a + 3, a + 1], outward);
                }
            }
            run += length;
        }
    }

    /// Adds another builder's geometry, moved by `transform`.
    pub fn append(&mut self, other: Builder, transform: Affine3A) {
        let base = self.positions.len() as u32;
        self.positions.extend(
            other
                .positions
                .iter()
                .map(|p| transform.transform_point3(Vec3::from(*p)).to_array()),
        );
        self.normals.extend(other.normals.iter().map(|n| {
            transform
                .transform_vector3(Vec3::from(*n))
                .normalize_or_zero()
                .to_array()
        }));
        self.uvs.extend(other.uvs);
        self.colors.extend(other.colors);
        self.indices
            .extend(other.indices.iter().map(|index| index + base));
    }

    /// The corners of the box around every vertex, if there are any.
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        self.positions
            .iter()
            .map(|p| Vec3::from(*p))
            .fold(None, |bounds, p| {
                Some(bounds.map_or((p, p), |(low, high): (Vec3, Vec3)| {
                    (low.min(p), high.max(p))
                }))
            })
    }

    pub fn build(self) -> Mesh {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
        mesh.insert_indices(Indices::U32(self.indices));
        // Normal and parallax mapping need tangents.
        mesh.generate_tangents()
            .expect("procedural meshes have positions, normals and UVs");
        mesh
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outward_error(builder: &Builder, centre: Vec3) -> usize {
        builder
            .indices
            .chunks(3)
            .filter(|t| {
                let [a, b, c] =
                    [t[0], t[1], t[2]].map(|i| Vec3::from(builder.positions[i as usize]));
                (b - a).cross(c - a).dot((a + b + c) / 3.0 - centre) < 0.0
            })
            .count()
    }

    #[test]
    fn a_full_block_is_closed_faces_outward_and_fits_its_box() {
        let mut builder = Builder::default();
        let half = Vec3::new(0.6, 0.25, 0.4);
        builder.block(Block::new(Affine3A::IDENTITY, half).bevel(0.05));
        // 6 faces, 12 edge strips and 8 corners.
        assert_eq!(builder.triangle_count(), 12 + 24 + 8);
        assert_eq!(outward_error(&builder, Vec3::ZERO), 0);
        for p in &builder.positions {
            assert!(Vec3::from(*p).abs().cmple(half + 1e-5).all());
        }
        // Every bevel vertex keeps a face normal, so edges shade as rounded.
        for n in &builder.normals {
            assert!((Vec3::from(*n).abs().max_element() - 1.0).abs() < 1e-5);
        }
    }

    #[test]
    fn a_wall_stone_has_no_back_and_darkens_into_its_joint() {
        let mut builder = Builder::default();
        builder.block(
            Block::new(Affine3A::IDENTITY, Vec3::new(0.5, 0.25, 0.1))
                .faces(FRONT)
                .buried(NZ)
                .shade(0.3, 1.0),
        );
        assert!(
            builder
                .positions
                .iter()
                .zip(&builder.normals)
                .all(|(_, n)| n[2] > -0.5)
        );
        let (front, back): (Vec<_>, Vec<_>) = builder
            .positions
            .iter()
            .zip(&builder.colors)
            .partition(|(p, _)| p[2] > 0.0);
        let mean = |side: &[(&[f32; 3], &[f32; 4])]| {
            side.iter().map(|(_, c)| c[0]).sum::<f32>() / side.len() as f32
        };
        assert!(mean(&back) < mean(&front) * 0.6);
    }

    #[test]
    fn texel_density_follows_metres_and_the_tile_size() {
        let mut builder = Builder::default();
        builder.block(
            Block::new(Affine3A::IDENTITY, Vec3::new(2.0, 1.0, 0.5))
                .bevel(0.0)
                .faces(PZ)
                .tile(2.0, Vec2::ZERO),
        );
        let us: Vec<f32> = builder.uvs.iter().map(|uv| uv[0]).collect();
        let vs: Vec<f32> = builder.uvs.iter().map(|uv| uv[1]).collect();
        let span = |values: &[f32]| {
            values.iter().copied().fold(f32::MIN, f32::max)
                - values.iter().copied().fold(f32::MAX, f32::min)
        };
        // A 4 m × 2 m face at 2 m per repeat covers 2 × 1 repeats.
        assert!((span(&us) - 2.0).abs() < 1e-5);
        assert!((span(&vs) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn a_lathe_faces_away_from_its_axis() {
        let mut builder = Builder::default();
        builder.lathe(
            Vec3::ZERO,
            &[(1.0, 0.0), (1.2, 1.0), (1.0, 2.0)],
            16,
            1.0,
            false,
            &|_, _| Vec3::ONE,
        );
        assert_eq!(builder.triangle_count(), 2 * 16 * 2);
        for t in builder.indices.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(builder.positions[i as usize]));
            let centre = (a + b + c) / 3.0;
            let away = Vec3::new(centre.x, 0.0, centre.z);
            assert!((b - a).cross(c - a).dot(away) > 0.0);
        }
    }

    #[test]
    fn the_generator_repeats_for_a_seed() {
        let (mut a, mut b) = (Rng::new(7), Rng::new(7));
        assert!((0..32).all(|_| a.unit() == b.unit()));
        let mut c = Rng::new(8);
        assert!((0..32).any(|_| a.unit() != c.unit()));
        assert!((0..256).all(|_| (0.0..1.0).contains(&c.unit())));
    }
}
