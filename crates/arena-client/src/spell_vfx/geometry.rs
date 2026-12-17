//! The reusable primitives every spell visual is built from (ADR 0122), all
//! written into one additive, unlit mesh in world space: a soft four-point
//! star (glows, orbs), a diamond (shards, motes), a ribbon (tails, trails,
//! streaks) and a star glyph lying on the floor. Vertex colours carry the
//! school's HDR tint; their alpha scales the additive contribution. The
//! buffers are kept between frames, so drawing allocates nothing once warm.
use bevy::{
    mesh::{Indices, VertexAttributeValues},
    prelude::*,
};

/// Fraction of a star's radius its notches sit at, between the points.
const NOTCH: f32 = 0.32;
/// Fraction of a star's radius its bright middle reaches.
const MIDDLE: f32 = 0.42;
/// Fraction of a glyph's radius its inner corners sit at.
const GLYPH_INNER: f32 = 0.55;

#[derive(Default)]
pub(crate) struct Geometry {
    pub(crate) positions: Vec<[f32; 3]>,
    pub(crate) colors: Vec<[f32; 4]>,
    pub(crate) indices: Vec<u32>,
    normals: Vec<[f32; 3]>,
}

fn rgba(color: Vec3, alpha: f32) -> [f32; 4] {
    color.extend(alpha.clamp(0.0, 1.0)).to_array()
}

impl Geometry {
    pub(crate) fn clear(&mut self) {
        self.positions.clear();
        self.colors.clear();
        self.indices.clear();
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    fn vertex(&mut self, at: Vec3, color: [f32; 4]) -> u32 {
        let index = self.positions.len() as u32;
        self.positions.push(at.to_array());
        self.colors.push(color);
        index
    }

    /// A soft four-point star facing the camera (`right`, `up`): `core` at
    /// its middle fading through `glow` to nothing at its tips, turned by
    /// `turn` radians.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn star(
        &mut self,
        centre: Vec3,
        (right, up): (Vec3, Vec3),
        radius: f32,
        core: Vec3,
        glow: Vec3,
        alpha: f32,
        turn: f32,
    ) {
        if radius <= 0.0 || alpha <= 0.0 {
            return;
        }
        const SIDES: u32 = 8;
        let middle = self.vertex(centre, rgba(core, alpha));
        let mut ring = [0u32; SIDES as usize];
        let mut tips = [0u32; SIDES as usize];
        for side in 0..SIDES {
            let angle = turn + side as f32 * std::f32::consts::TAU / SIDES as f32;
            let direction = right * angle.cos() + up * angle.sin();
            let reach = if side % 2 == 0 { 1.0 } else { NOTCH };
            ring[side as usize] = self.vertex(
                centre + direction * radius * reach * MIDDLE,
                rgba(glow, alpha * 0.6),
            );
            tips[side as usize] = self.vertex(centre + direction * radius * reach, rgba(glow, 0.0));
        }
        for side in 0..SIDES as usize {
            let next = (side + 1) % SIDES as usize;
            self.indices.extend([middle, ring[side], ring[next]]);
            self.indices.extend([
                ring[side], tips[side], tips[next], ring[side], tips[next], ring[next],
            ]);
        }
    }

    /// A diamond along `along` (a unit vector), turned to face `eye`:
    /// bright at its leading tip and middle, fading to its tail.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn diamond(
        &mut self,
        centre: Vec3,
        along: Vec3,
        eye: Vec3,
        length: f32,
        width: f32,
        core: Vec3,
        glow: Vec3,
        alpha: f32,
    ) {
        if length <= 0.0 || alpha <= 0.0 {
            return;
        }
        let along = along.normalize_or(Vec3::Y);
        let side = along
            .cross(eye - centre)
            .normalize_or(along.any_orthonormal_vector());
        let middle = self.vertex(centre, rgba(core, alpha));
        let tip = self.vertex(centre + along * length * 0.5, rgba(core, alpha * 0.8));
        let a = self.vertex(centre + side * width * 0.5, rgba(glow, alpha * 0.4));
        let tail = self.vertex(centre - along * length * 0.5, rgba(glow, 0.0));
        let b = self.vertex(centre - side * width * 0.5, rgba(glow, alpha * 0.4));
        self.indices.extend([
            middle, tip, a, middle, a, tail, middle, tail, b, middle, b, tip,
        ]);
    }

    /// A ribbon through `points` (oldest first) turned to face `eye`: a
    /// bright `core` line inside a soft `glow` edge, its alpha rising from
    /// `alphas.0` at the first point to `alphas.1` at the last, and its
    /// width tapering from a quarter to full.
    pub(crate) fn ribbon(
        &mut self,
        points: &[Vec3],
        eye: Vec3,
        width: f32,
        (core, glow): (Vec3, Vec3),
        alphas: (f32, f32),
    ) {
        if points.len() < 2 || width <= 0.0 || alphas.0.max(alphas.1) <= 0.0 {
            return;
        }
        let base = self.positions.len() as u32;
        let last = points.len() - 1;
        for (k, point) in points.iter().enumerate() {
            let tangent = (points[k.min(last - 1) + 1] - points[k.saturating_sub(1).min(last - 1)])
                .normalize_or(Vec3::Z);
            let side = tangent
                .cross(eye - *point)
                .normalize_or(tangent.any_orthonormal_vector());
            let along = k as f32 / last as f32;
            let alpha = alphas.0 + (alphas.1 - alphas.0) * along;
            let half = width * 0.5 * (0.25 + 0.75 * along);
            self.vertex(*point - side * half, rgba(glow, 0.0));
            self.vertex(*point, rgba(core, alpha));
            self.vertex(*point + side * half, rgba(glow, 0.0));
        }
        for k in 0..last as u32 {
            let [a, b] = [base + 3 * k, base + 3 * (k + 1)];
            for lane in 0..2 {
                let [a, b] = [a + lane, b + lane];
                self.indices.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
    }

    /// A star outline of `points` tips lying flat at `centre` (its height
    /// included), `radius` to the tips, turned by `turn` radians: a soft
    /// line `width` across.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn glyph(
        &mut self,
        centre: Vec3,
        radius: f32,
        points: u32,
        width: f32,
        turn: f32,
        (core, glow): (Vec3, Vec3),
        alpha: f32,
    ) {
        if points < 3 || radius <= 0.0 || alpha <= 0.0 {
            return;
        }
        let corners = points * 2;
        let base = self.positions.len() as u32;
        for corner in 0..corners {
            let angle = turn + corner as f32 * std::f32::consts::TAU / corners as f32;
            let outward = Vec3::new(angle.cos(), 0.0, angle.sin());
            let reach = if corner % 2 == 0 { 1.0 } else { GLYPH_INNER };
            let at = centre + outward * radius * reach;
            self.vertex(at - outward * width * 0.5, rgba(glow, 0.0));
            self.vertex(at, rgba(core, alpha));
            self.vertex(at + outward * width * 0.5, rgba(glow, 0.0));
        }
        for corner in 0..corners {
            let [a, b] = [base + 3 * corner, base + 3 * ((corner + 1) % corners)];
            for lane in 0..2 {
                let [a, b] = [a + lane, b + lane];
                self.indices.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
    }

    /// Writes the buffers into `mesh`, reusing its own storage.
    pub(crate) fn write(&mut self, mesh: &mut Mesh) {
        let count = self.positions.len();
        self.normals.resize(count, [0.0, 1.0, 0.0]);
        self.normals.truncate(count);
        match mesh.try_attribute_mut_option(Mesh::ATTRIBUTE_POSITION) {
            Ok(Some(VertexAttributeValues::Float32x3(values))) => {
                values.clear();
                values.extend_from_slice(&self.positions);
            }
            _ => mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions.clone()),
        }
        match mesh.try_attribute_mut_option(Mesh::ATTRIBUTE_NORMAL) {
            Ok(Some(VertexAttributeValues::Float32x3(values))) => {
                values.clear();
                values.extend_from_slice(&self.normals);
            }
            _ => mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals.clone()),
        }
        match mesh.try_attribute_mut_option(Mesh::ATTRIBUTE_COLOR) {
            Ok(Some(VertexAttributeValues::Float32x4(values))) => {
                values.clear();
                values.extend_from_slice(&self.colors);
            }
            _ => mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colors.clone()),
        }
        match mesh.try_indices_mut_option() {
            Ok(Some(Indices::U32(values))) => {
                values.clear();
                values.extend_from_slice(&self.indices);
            }
            _ => mesh.insert_indices(Indices::U32(self.indices.clone())),
        }
    }
}
