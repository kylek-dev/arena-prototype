//! Exact shapes on the floor (ADR 0194): rings, cones, lanes, lines, the
//! grid and labels, each a flat quad whose fragment works out its own
//! distance to the shape's edge (`ink.wesl`), so an edge is crisp at any
//! zoom and lies where the numbers say. The visible line runs *inside* a
//! shape: its outer side is the shape's edge.
//!
//! [`Form::edge`] is the shader's distance in Rust, for the tests that hold
//! it against the rules.
use std::f32::consts::PI;

use arena_sim::{
    area::{Placement, Shape, UNIT},
    arena::Position,
};
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use super::glyphs;

/// The width of a shape's outline (m).
pub(crate) const BAND: f32 = 0.06;
/// Room round a shape for its edge's smoothing at a far camera (m).
const MARGIN: f32 = 0.5;

/// A shape in its own frame: `y` runs the way it opens, `x` across, from
/// where it starts. Metres and radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Form {
    /// The metre grid between two corners: its 1 m lines within `fine`
    /// metres of the player, 0 for all of them. Its fill and band are the
    /// strengths of the 1 m and the 5 m lines.
    Grid { fine: f32, min: Vec2, max: Vec2 },
    /// A circle about its place.
    Ring { radius: f32 },
    /// The part of a circle's line within `half_angle` of the way it opens.
    Arc { radius: f32, half_angle: f32 },
    /// A cone of at most a half turn, its apex at its place.
    Cone { radius: f32, half_angle: f32 },
    /// A rectangle that starts at its place.
    Lane { length: f32, width: f32 },
}

impl Form {
    /// The signed distance (m) from `at` to the shape's edge, negative
    /// inside: what `ink.wesl` draws. Past a corner it is a lower bound.
    #[cfg(test)]
    pub(crate) fn edge(self, at: Vec2) -> f32 {
        match self {
            Form::Grid { min, max, .. } => (min - at).max(at - max).max_element(),
            Form::Ring { radius } | Form::Arc { radius, .. } => at.length() - radius,
            Form::Cone { radius, half_angle } => {
                let side = at.x.abs() * half_angle.cos() - at.y * half_angle.sin();
                (at.length() - radius).max(side)
            }
            Form::Lane { length, width } => {
                (-at.y).max(at.y - length).max(at.x.abs() - width / 2.0)
            }
        }
    }

    /// The shader's kind and the two numbers it needs.
    fn parts(self) -> (f32, [f32; 2]) {
        match self {
            Form::Grid { fine, .. } => (0.0, [0.0, fine]),
            Form::Ring { radius } => (1.0, [radius, 0.0]),
            Form::Arc { radius, half_angle } => (2.0, [radius, half_angle]),
            Form::Cone { radius, half_angle } => (3.0, [radius, half_angle]),
            Form::Lane { length, width } => (4.0, [length, width]),
        }
    }

    /// The corners (min, max) of the quad that holds it.
    fn bounds(self) -> (Vec2, Vec2) {
        match self {
            Form::Grid { min, max, .. } => (min, max),
            Form::Ring { radius } | Form::Arc { radius, .. } => {
                (Vec2::splat(-radius - MARGIN), Vec2::splat(radius + MARGIN))
            }
            Form::Cone { radius, half_angle } => {
                let across = radius * half_angle.sin() + MARGIN;
                (
                    Vec2::new(-across, -MARGIN),
                    Vec2::new(across, radius + MARGIN),
                )
            }
            Form::Lane { length, width } => {
                let across = width / 2.0 + MARGIN;
                (
                    Vec2::new(-across, -MARGIN),
                    Vec2::new(across, length + MARGIN),
                )
            }
        }
    }
}

/// Where the player must be for a mark to show: within `reach` metres of
/// `of`, whole from three quarters of that; or `away`, the other way about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Near {
    pub(crate) of: Vec2,
    pub(crate) reach: f32,
    pub(crate) away: bool,
}

/// How far a label may go from its place to lie clear of the lines (m).
const ROAM: f32 = 1.2;

/// One shape or label on the floor.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Mark {
    Shape {
        /// Its place and the unit direction it opens in, on the floor (x, z).
        at: Vec2,
        along: Vec2,
        form: Form,
        color: LinearRgba,
        /// The share of its colour that fills it; its outline is whole.
        fill: f32,
        /// The outline's width (m).
        band: f32,
        /// The length of its dashes (m); 0 for a whole line.
        dash: f32,
        near: Option<Near>,
    },
    Label {
        /// The middle of the text, and the direction its letters stand.
        at: Vec2,
        up: Vec2,
        text: String,
        /// The height of a capital (m).
        size: f32,
        color: LinearRgba,
        near: Option<Near>,
        /// How far it may go to lie clear of the lines (m).
        roam: f32,
    },
}

/// A rules position on the floor in metres.
pub(crate) fn metres(at: Position) -> Vec2 {
    Vec2::new(at.x as f32 / 1000.0, at.z as f32 / 1000.0)
}

/// The way text standing along `up` runs.
pub(crate) fn right_of(up: Vec2) -> Vec2 {
    Vec2::new(-up.y, up.x)
}

fn mm(value: u32) -> f32 {
    value as f32 / 1000.0
}

/// A rules half angle (65536 to a turn) in radians.
pub(crate) fn radians(half_angle: u16) -> f32 {
    f32::from(half_angle) / 65_536.0 * std::f32::consts::TAU
}

/// The way a rules facing looks, on the floor.
pub(crate) fn toward(facing: u16) -> Vec2 {
    let (sin, cos) = radians(facing).sin_cos();
    Vec2::new(-sin, -cos)
}

/// An area's outline as the rules placed it: `None` for a chain, which has
/// no fixed shape (its links are drawn instead).
pub(crate) fn outline(shape: Shape, place: &Placement) -> Option<(Vec2, Vec2, Form)> {
    let along = Vec2::new(place.direction.0 as f32, place.direction.1 as f32) / UNIT as f32;
    Some(match shape {
        Shape::Circle { radius, .. } => (
            metres(place.centre),
            Vec2::NEG_Y,
            Form::Ring { radius: mm(radius) },
        ),
        Shape::Cone {
            radius, half_angle, ..
        } => (
            metres(place.origin),
            along,
            Form::Cone {
                radius: mm(radius),
                half_angle: radians(half_angle),
            },
        ),
        Shape::Line { length, width, .. } => (
            metres(place.origin),
            along,
            Form::Lane {
                length: mm(length),
                width: mm(width),
            },
        ),
        Shape::Chain { .. } => return None,
    })
}

impl Mark {
    pub(crate) fn shape(at: Vec2, along: Vec2, form: Form, color: LinearRgba, fill: f32) -> Self {
        Mark::Shape {
            at,
            along,
            form,
            color,
            fill,
            band: BAND,
            dash: 0.0,
            near: None,
        }
    }

    pub(crate) fn ring(at: Vec2, radius: f32, color: LinearRgba, fill: f32) -> Self {
        Self::shape(at, Vec2::NEG_Y, Form::Ring { radius }, color, fill)
    }

    /// A line `width` metres across from `from` to `to`; nothing for two
    /// points on one spot.
    pub(crate) fn line(from: Vec2, to: Vec2, width: f32, color: LinearRgba) -> Option<Self> {
        let along = (to - from).try_normalize()?;
        Some(Self::shape(
            from,
            along,
            Form::Lane {
                length: from.distance(to),
                width,
            },
            color,
            1.0,
        ))
    }

    pub(crate) fn label(
        at: Vec2,
        up: Vec2,
        text: impl Into<String>,
        size: f32,
        color: LinearRgba,
    ) -> Self {
        Mark::Label {
            at,
            up,
            text: text.into(),
            size,
            color,
            near: None,
            roam: ROAM,
        }
    }

    /// Text that starts at `from` and runs to the right of `up`.
    pub(crate) fn text(
        from: Vec2,
        up: Vec2,
        text: impl Into<String>,
        size: f32,
        color: LinearRgba,
    ) -> Self {
        let text = text.into();
        let half = right_of(up) * glyphs::width(&text) * size / 2.0;
        Self::label(from + half, up, text, size, color)
    }

    /// The corners (min, max) of the floor under a label standing square
    /// to the grid; none for a shape.
    pub(crate) fn words(&self) -> Option<(Vec2, Vec2)> {
        let Mark::Label {
            at, up, text, size, ..
        } = self
        else {
            return None;
        };
        let half = Vec2::new(glyphs::width(text), 1.0) * *size / 2.0;
        let half = (right_of(*up) * half.x + *up * half.y).abs();
        Some((*at - half, *at + half))
    }

    /// The same mark, shown only within `reach` metres of `of`.
    pub(crate) fn near(self, of: Vec2, reach: f32) -> Self {
        let away = false;
        self.shown(Near { of, reach, away })
    }

    /// The same mark, shown as `when` says.
    pub(crate) fn shown(mut self, when: Near) -> Self {
        let (Mark::Shape { near, .. } | Mark::Label { near, .. }) = &mut self;
        *near = Some(when);
        self
    }

    pub(crate) fn shows_near(&self) -> Option<Near> {
        let (Mark::Shape { near, .. } | Mark::Label { near, .. }) = self;
        *near
    }

    /// The same label, kept within `far` metres of its place.
    pub(crate) fn roaming(mut self, far: f32) -> Self {
        if let Mark::Label { roam, .. } = &mut self {
            *roam = far;
        }
        self
    }

    pub(crate) fn roams(&self) -> f32 {
        match self {
            Mark::Label { roam, .. } => *roam,
            Mark::Shape { .. } => 0.0,
        }
    }

    /// Whether it is a dummy's own label, which finds its place about it.
    pub(crate) fn of_dummy(&self) -> bool {
        self.roams() > ROAM
    }

    /// The same line in dashes `length` metres long.
    pub(crate) fn dashed(mut self, length: f32) -> Self {
        if let Mark::Shape { dash, .. } = &mut self {
            *dash = length;
        }
        self
    }

    /// The same shape with an outline `width` metres wide.
    pub(crate) fn banded(mut self, width: f32) -> Self {
        if let Mark::Shape { band, .. } = &mut self {
            *band = width;
        }
        self
    }

    /// The signed distance (m) from a rules position to a shape's edge.
    #[cfg(test)]
    pub(crate) fn edge(&self, point: Position) -> Option<f32> {
        let Mark::Shape {
            at, along, form, ..
        } = self
        else {
            return None;
        };
        let offset = metres(point) - *at;
        let across = Vec2::new(-along.y, along.x);
        Some(form.edge(Vec2::new(offset.dot(across), offset.dot(*along))))
    }
}

/// The mesh that draws `marks`, later ones over earlier ones.
pub(crate) fn mesh(marks: &[Mark]) -> Mesh {
    let mut ink = Ink::default();
    for mark in marks {
        ink.add(mark);
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, ink.positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, ink.places)
    .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, ink.forms)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, ink.styles)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, ink.colors)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, ink.nears)
    .with_inserted_indices(Indices::U32(ink.indices))
}

/// The shader's kind for a letter: its place is in the glyph atlas.
const LETTER: f32 = 5.0;

#[derive(Default)]
struct Ink {
    positions: Vec<[f32; 3]>,
    /// The place in the shape's frame (m), or in the atlas.
    places: Vec<[f32; 2]>,
    /// Kind, its two numbers, and the length of its dashes.
    forms: Vec<[f32; 4]>,
    /// Fill and band.
    styles: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    /// The place and reach of its [`Near`]: 0 always shows, below 0 is away.
    nears: Vec<[f32; 3]>,
    indices: Vec<u32>,
}

impl Ink {
    /// A quad from `corners` (min, max) in the frame at `at` along `along`,
    /// with `places` at the same two corners.
    #[allow(clippy::too_many_arguments)]
    fn quad(
        &mut self,
        (at, along): (Vec2, Vec2),
        (min, max): (Vec2, Vec2),
        (place_min, place_max): (Vec2, Vec2),
        form: [f32; 4],
        style: [f32; 2],
        color: LinearRgba,
    ) {
        let across = Vec2::new(-along.y, along.x);
        let first = self.positions.len() as u32;
        for (x, y) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
            let share = Vec2::new(x, y);
            let local = min + (max - min) * share;
            let spot = at + across * local.x + along * local.y;
            self.positions.push([spot.x, 0.0, spot.y]);
            self.places
                .push((place_min + (place_max - place_min) * share).to_array());
            self.forms.push(form);
            self.styles.push(style);
            self.colors.push(color.to_f32_array());
        }
        self.indices
            .extend([0, 2, 1, 0, 3, 2].map(|corner| first + corner));
    }

    /// A circle's line alone, `turned` to either side: a strip of short
    /// quads along it, so the floor inside costs nothing.
    fn strip(
        &mut self,
        (at, along): (Vec2, Vec2),
        radius: f32,
        turned: f32,
        (form, style, color): ([f32; 4], [f32; 2], LinearRgba),
    ) {
        let across = right_of(along);
        let steps = (turned / PI * 48.0).ceil().max(4.0) as u32;
        // Past an arc's two ends, for their smoothing.
        let turned = (turned + MARGIN / radius).min(PI);
        let step = 2.0 * turned / steps as f32;
        let outer = (radius + MARGIN) / (step / 2.0).cos();
        let inner = (radius - MARGIN).max(0.0);
        let first = self.positions.len() as u32;
        for index in 0..=steps {
            let (sin, cos) = (index as f32 * step - turned).sin_cos();
            for reach in [inner, outer] {
                let local = Vec2::new(sin, cos) * reach;
                let spot = at + across * local.x + along * local.y;
                self.positions.push([spot.x, 0.0, spot.y]);
                self.places.push(local.to_array());
                self.forms.push(form);
                self.styles.push(style);
                self.colors.push(color.to_f32_array());
            }
        }
        for index in 0..steps {
            let corner = first + index * 2;
            self.indices
                .extend([0, 1, 2, 1, 3, 2].map(|other| corner + other));
        }
    }

    fn add(&mut self, mark: &Mark) {
        self.draw(mark);
        let (Mark::Shape { near, .. } | Mark::Label { near, .. }) = mark;
        let near = near.map_or([0.0; 3], |near| {
            let reach = if near.away { -near.reach } else { near.reach };
            [near.of.x, near.of.y, reach]
        });
        self.nears.resize(self.positions.len(), near);
    }

    fn draw(&mut self, mark: &Mark) {
        match mark {
            Mark::Shape {
                at,
                along,
                form,
                color,
                fill,
                band,
                dash,
                ..
            } => {
                let (kind, [a, b]) = form.parts();
                let turned = match form {
                    Form::Ring { .. } => PI,
                    Form::Arc { half_angle, .. } => *half_angle,
                    _ => 0.0,
                };
                if *fill == 0.0 && turned > 0.0 {
                    let style = ([kind, a, b, *dash], [*fill, *band], *color);
                    self.strip((*at, *along), a, turned, style);
                    return;
                }
                let bounds = form.bounds();
                self.quad(
                    (*at, *along),
                    bounds,
                    bounds,
                    [kind, a, b, *dash],
                    [*fill, *band],
                    *color,
                );
            }
            Mark::Label {
                at,
                up,
                text,
                size,
                color,
                ..
            } => {
                let mut x = -glyphs::width(text) / 2.0;
                for letter in text.chars() {
                    if let Some(cell) = glyphs::cell(letter) {
                        let min = Vec2::new(x - glyphs::PAD, -0.5 - glyphs::PAD);
                        self.quad(
                            (*at, *up),
                            (min * *size, (min + glyphs::CELL) * *size),
                            (
                                Vec2::new(cell.min.x, cell.max.y),
                                Vec2::new(cell.max.x, cell.min.y),
                            ),
                            [LETTER, 0.0, 0.0, 0.0],
                            [1.0, 0.0],
                            *color,
                        );
                    }
                    x += glyphs::advance(letter);
                }
            }
        }
    }
}
