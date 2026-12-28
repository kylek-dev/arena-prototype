//! A weapon's glowing part, measured from its own mesh ([`Part`]), and the
//! meshes laid over it.

use bevy::prelude::*;
use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};

use crate::spell_vfx::weapon_tint::GlowShape;
use crate::weapon_glow::{ATTRIBUTE_ACROSS, ATTRIBUTE_HIGH, ATTRIBUTE_LOW};
/// How many slices the aura is drawn in, one behind another, each with its
/// share of the light, so what stands in it cuts it softly (ADR 0180).
pub(super) const AURA_SLICES: u16 = 6;
/// Where along a blade its aura knows its edges (`weapon_glow.wesl` too).
const STATIONS: [f32; 4] = [0.04, 0.34, 0.66, 0.9];

/// Bands up the blade the cutting edge is measured in.
const BANDS: usize = 32;

/// `mesh`'s corners in the weapon's space, and its triangles.
pub(super) fn on_weapon(mesh: &Mesh, to_weapon: Mat4) -> Option<(Vec<Vec3>, Vec<u32>)> {
    let at = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let at = at
        .iter()
        .map(|p| to_weapon.transform_point3(Vec3::from(*p)));
    let corners = mesh.indices()?.iter().map(|k| k as u32);
    Some((at.collect(), corners.collect()))
}

/// A weapon model's glowing part as its own geometry lays it out, in the
/// weapon's space: along its longest extent, from the end nearer the grip
/// (the heel, `along` 0) to the far one (the tip, 1), and across its
/// second longest (the cutting edge, for a blade).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Part {
    /// The axis it is longest along, and the one it is next widest across.
    pub(super) long: usize,
    pub(super) wide: usize,
    /// Its nearest and furthest reach from the grip along `long` (m).
    pub(super) near: f32,
    pub(super) far: f32,
    /// Which way along `long` the tip is from the grip.
    pub(super) sign: f32,
    pub heel: Vec3,
    pub tip: Vec3,
    /// Where its line begins: the heel, or for a double blade the other tip.
    pub(super) end: Vec3,
    /// Half its extent the third way, through it (m).
    pub(super) thick: f32,
    /// How wide it is across `wide` in each band from heel to tip.
    pub(super) widths: [(f32, f32); BANDS],
    /// How near its middle there is steel in each band (0 to 1 of its half
    /// width): over 0 between two prongs.
    pub(super) inner: [f32; BANDS],
    pub(super) shape: GlowShape,
}

impl Part {
    /// Measures the meshes of a glowing part, each with the transform that
    /// takes it into the weapon's space. `None` for no meshes, or none with
    /// positions.
    pub(crate) fn measure<'a>(meshes: impl IntoIterator<Item = (&'a Mesh, Mat4)>) -> Option<Self> {
        let mut points: Vec<Vec3> = Vec::new();
        let mut lines: Vec<(Vec3, Vec3)> = Vec::new();
        for (mesh, to_weapon) in meshes {
            let Some(positions) = mesh
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .and_then(|positions| positions.as_float3())
            else {
                continue;
            };
            let place = |k: usize| to_weapon.transform_point3(Vec3::from(positions[k]));
            points.extend((0..positions.len()).map(place));
            let corners: Vec<usize> = match mesh.indices() {
                Some(indices) => indices.iter().collect(),
                None => (0..positions.len()).collect(),
            };
            for &[a, b, c] in corners.as_chunks::<3>().0 {
                lines.extend([(a, b), (b, c), (c, a)].map(|(a, b)| (place(a), place(b))));
            }
        }
        let (low, high) = points.iter().fold(
            (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
            |(low, high), p| (low.min(*p), high.max(*p)),
        );
        if points.is_empty() {
            return None;
        }
        let size = high - low;
        let mut axes = [0, 1, 2];
        axes.sort_by(|a, b| size[*b].total_cmp(&size[*a]));
        let [long, wide, through] = axes;
        // From the grip (the weapon's origin) out along the part: a blade
        // above the hand, a staff's head, or each blade of a double one.
        let reach = |p: Vec3| p[long].abs();
        let (near, far) = points
            .iter()
            .fold((f32::INFINITY, 0.0_f32), |(near, far), p| {
                (near.min(reach(*p)), far.max(reach(*p)))
            });
        let sign = if high[long].abs() >= low[long].abs() {
            1.0
        } else {
            -1.0
        };
        let middle = (low + high) * 0.5;
        let mut heel = middle;
        heel[long] = sign * near;
        let mut tip = middle;
        tip[long] = sign * far;
        let mut end = heel;
        if low[long] < 0.0 && high[long] > 0.0 && near > 0.0 {
            end[long] = if sign > 0.0 { low[long] } else { high[long] };
        }
        let mut part = Self {
            long,
            wide,
            near,
            far,
            sign,
            heel,
            tip,
            end,
            thick: size[through] * 0.5,
            widths: [(f32::INFINITY, f32::NEG_INFINITY); BANDS],
            inner: [1.0; BANDS],
            shape: GlowShape::default(),
        };
        // Along every edge of every face, not only at its corners: a long
        // face with no corner in a band is as wide there all the same.
        for (a, b) in &lines {
            for p in part.stations(*a, *b) {
                let (low, high) = &mut part.widths[part.band(p)];
                *low = low.min(p[wide]);
                *high = high.max(p[wide]);
            }
        }
        for (a, b) in &lines {
            let crosses = part.across(*a) * part.across(*b) <= 0.0;
            for p in part.stations(*a, *b) {
                let near = if crosses { 0.0 } else { part.across(p).abs() };
                let inner = &mut part.inner[part.band(p)];
                *inner = inner.min(near);
            }
        }
        Some(part)
    }

    /// Places on the line from `a` to `b`, some in every band it crosses.
    pub(super) fn stations(&self, a: Vec3, b: Vec3) -> impl Iterator<Item = Vec3> + use<> {
        let steps = ((self.along(b) - self.along(a)).abs() * BANDS as f32 * 4.0).ceil();
        (0..=steps as usize).map(move |k| a.lerp(b, k as f32 / steps.max(1.0)))
    }

    /// The same part, of a weapon of this `shape`.
    pub(super) fn shaped(self, shape: GlowShape) -> Self {
        Self { shape, ..self }
    }

    /// The side across that its cutting edge is on.
    pub(super) fn cutting(&self) -> f32 {
        if self.shape.low_edge { -1.0 } else { 1.0 }
    }

    /// What the edge on `side` counts as: 1 the cutting one, -1 its back.
    /// Both outer edges of two prongs cut.
    pub(super) fn counts(&self, side: f32) -> f32 {
        if self.shape.prongs {
            1.0
        } else {
            side * self.cutting()
        }
    }

    /// The line that what it sheds is born on, if it names one: of each end
    /// how far along it is, and how far across and through it (m).
    pub(super) fn vent(&self) -> Option<[Vec3; 2]> {
        let through = {
            let mut across = Vec3::ZERO;
            across[self.wide] = 1.0;
            self.way().cross(across)
        };
        Some(self.shape.vent?.map(|end| {
            let from = Vec3::from(end) - self.heel;
            Vec3::new(
                from.dot(self.way()) / self.length(),
                from[self.wide],
                from.dot(through),
            )
        }))
    }

    /// Its length from heel to tip (m).
    pub(crate) fn length(&self) -> f32 {
        (self.far - self.near).max(1e-3)
    }

    /// Half its width where it is widest (m).
    pub(super) fn half_width(&self) -> f32 {
        let wide = |(low, high): &(f32, f32)| (high - low) * 0.5;
        self.widths.iter().map(wide).fold(0.0, f32::max)
    }

    /// The way along it from the grip to the tip.
    pub(super) fn way(&self) -> Vec3 {
        let mut way = Vec3::ZERO;
        way[self.long] = self.sign;
        way
    }

    /// How far along it `p` is, from the heel's 0 to the tip's 1.
    pub(super) fn along(&self, p: Vec3) -> f32 {
        ((p[self.long].abs() - self.near) / self.length()).clamp(0.0, 1.0)
    }

    pub(super) fn band(&self, p: Vec3) -> usize {
        ((self.along(p) * BANDS as f32) as usize).min(BANDS - 1)
    }

    /// How near its edge `p` is across it: 0 in the middle, 1 on the edge.
    pub(super) fn edge(&self, p: Vec3) -> f32 {
        self.side(p).abs()
    }

    /// Where `p` is across it: -1 on its back, 0 in the middle, 1 on its
    /// cutting edge; across its own prong where there are two.
    pub(super) fn side(&self, p: Vec3) -> f32 {
        let across = self.across(p);
        if self.shape.prongs {
            let inner = self.inner[self.band(p)].min(0.9);
            ((across.abs() - inner) / (1.0 - inner) * 2.0 - 1.0).clamp(-1.0, 1.0)
        } else {
            across * self.cutting()
        }
    }

    /// Where `p` is across it: -1 on its low edge, 1 on its high one.
    pub(super) fn across(&self, p: Vec3) -> f32 {
        let (low, high) = self.width_at(self.along(p)).unwrap_or_default();
        if high > low {
            ((p[self.wide] - (low + high) * 0.5) / ((high - low) * 0.5)).clamp(-1.0, 1.0)
        } else {
            0.0
        }
    }

    /// The point on its edge `along` it (0 the heel, 1 the tip) on `side`
    /// (+1 or -1), and the way straight out of that edge, in the weapon's
    /// space: as wide as the part is there.
    pub(crate) fn edge_point(&self, along: f32, side: f32) -> (Vec3, Vec3) {
        let along = along.clamp(0.0, 1.0);
        let mut p = self.heel.lerp(self.tip, along);
        if let Some((low, high)) = self.width_at(along) {
            p[self.wide] = if side >= 0.0 { high } else { low };
        }
        let mut out = Vec3::ZERO;
        out[self.wide] = side.signum();
        (p, out)
    }

    /// Its extent across at `along`, between the nearest measured bands
    /// below and above: a long face with no vertex in a band still has a
    /// width there. `None` when no band holds a vertex.
    pub(super) fn width_at(&self, along: f32) -> Option<(f32, f32)> {
        let filled = |band: usize| {
            let (low, high) = self.widths[band];
            (high >= low).then_some((band, low, high))
        };
        let centre = |band: usize| (band as f32 + 0.5) / BANDS as f32;
        let at = ((along * BANDS as f32) as usize).min(BANDS - 1);
        let below = (0..=at).rev().find_map(filled);
        let above = (at..BANDS).find_map(filled);
        match (below, above) {
            (Some((a, al, ah)), Some((b, bl, bh))) if a != b => {
                let t = ((along - centre(a)) / (centre(b) - centre(a))).clamp(0.0, 1.0);
                Some((al + (bl - al) * t, ah + (bh - ah) * t))
            }
            (Some((_, low, high)), _) | (None, Some((_, low, high))) => Some((low, high)),
            (None, None) => None,
        }
    }
}

/// `mesh`, a mesh of a weapon's glowing `part` (`to_weapon` takes it into
/// the weapon's space), made ready to glow: every triangle kept, its
/// normals smoothed over seams, each vertex
/// knowing how far along the part it is (0 to 1) and how near its edge
/// (0 in the middle, 1 on the edge), the part's length, and which side of
/// the middle it is (-1 to 1, for patterns that are not mirrored). `None` for a
/// mesh with no triangles.
pub(crate) fn blade_mesh(mesh: &Mesh, to_weapon: Mat4, part: &Part) -> Option<Mesh> {
    let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let normals = mesh
        .attribute(Mesh::ATTRIBUTE_NORMAL)
        .and_then(|normals| normals.as_float3());
    let indices: Vec<u32> = match mesh.indices() {
        Some(indices) => indices.iter().map(|i| i as u32).collect(),
        None => (0..positions.len() as u32).collect(),
    };
    if indices.len() < 3 {
        return None;
    }
    // Normals averaged over every vertex at the same place (to 0.1 mm).
    let place = |p: [f32; 3]| p.map(|x| (x * 10_000.0).round() as i32);
    let mut summed: HashMap<[i32; 3], Vec3> = HashMap::new();
    let mut face_normal = vec![Vec3::ZERO; positions.len()];
    for triangle in indices.as_chunks::<3>().0 {
        let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(positions[triangle[k] as usize]));
        let n = (b - a).cross(c - a);
        for &k in triangle {
            face_normal[k as usize] += n;
        }
    }
    for (k, p) in positions.iter().enumerate() {
        let n = normals.map_or(face_normal[k], |normals| Vec3::from(normals[k]));
        *summed.entry(place(*p)).or_default() += n.normalize_or_zero();
    }
    let mut out_normals = Vec::with_capacity(positions.len());
    let mut out_blade = Vec::with_capacity(positions.len());
    let mut sizes = Vec::with_capacity(positions.len());
    for p in positions {
        out_normals.push(summed[&place(*p)].normalize_or(Vec3::Y).to_array());
        let at = to_weapon.transform_point3(Vec3::from(*p));
        out_blade.push([part.along(at), part.edge(at)]);
        sizes.push([part.length(), part.side(at)]);
    }
    Some(
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions.to_vec())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, out_normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, out_blade)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, sizes)
        .with_inserted_indices(Indices::U32(indices)),
    )
}

/// The quad `part`'s aura is drawn on, in the weapon's space: every corner
/// at the line's beginning, its normal the way to the tip, its first
/// coordinates which corner it is, its second the slice's share and depth
/// (0 behind the blade to 1 at it), the furthest first. The shader turns it
/// to the camera.
pub(super) fn aura_mesh(part: &Part) -> Mesh {
    // Through the middle of the blade where it begins and ends, for a
    // curved one's point is not over the middle of its guard.
    let middle = |mut p: Vec3, along| {
        if let Some((low, high)) = part.width_at(along) {
            p[part.wide] = (low + high) * 0.5;
        }
        p
    };
    let tip = middle(part.tip, 1.0);
    let end = middle(part.end, if part.end == part.heel { 0.0 } else { 1.0 });
    let line = tip - end;
    // Its edges, from that line: a double blade's line runs from tip to tip,
    // so along it the blade narrows both ways.
    let double = part.end != part.heel;
    let edge = |t: f32, high: bool| {
        let along = if double { (2.0 * t - 1.0).abs() } else { t };
        let (from, to) = part.width_at(along).unwrap_or_default();
        let on_line = (end + line * t)[part.wide];
        (if high { to } else { from }) - on_line
    };
    let low = STATIONS.map(|t| edge(t, false));
    let high = STATIONS.map(|t| edge(t, true));
    let mut across = Vec3::ZERO;
    across[part.wide] = 1.0;
    let corners = 4 * usize::from(AURA_SLICES);
    let share = 1.0 / f32::from(AURA_SLICES);
    let slices: Vec<[f32; 2]> = (0..AURA_SLICES)
        .flat_map(|k| [[share, (f32::from(k) + 0.5) * share]; 4])
        .collect();
    let indices = (0..AURA_SLICES)
        .flat_map(|k| [0, 1, 2, 0, 2, 3].map(|corner| 4 * k + corner))
        .collect();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![end.to_array(); corners])
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![line.to_array(); corners])
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_UV_0,
        [[0.0, -1.0], [1.0, -1.0], [1.0, 1.0], [0.0, 1.0]].repeat(usize::from(AURA_SLICES)),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, slices)
    .with_inserted_attribute(
        ATTRIBUTE_ACROSS,
        vec![across.extend(part.thick).to_array(); corners],
    )
    .with_inserted_attribute(ATTRIBUTE_LOW, vec![low; corners])
    .with_inserted_attribute(ATTRIBUTE_HIGH, vec![high; corners])
    .with_inserted_indices(Indices::U16(indices))
}
