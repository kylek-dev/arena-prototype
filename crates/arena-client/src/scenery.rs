//! Procedural scenery ([ADR 0066](../../../docs/decisions/0066-procedural-scenery.md)):
//! town pieces built from a few numbers each. Coursed stone walls with
//! battlements, round towers, an arched gate, a timber-framed house, paving
//! and a few props.
//!
//! A generator lays out every stone, beam and board itself, so a map is a
//! short list of pieces ([`Piece`], read from JSON) and not a folder of
//! models. Geometry goes through [`Builder`], one per [`Surface`], so a whole
//! scene is a handful of meshes. Colours are palette swatches: each surface's
//! texture is near-neutral and the swatch tints it.
//!
//! Presentation only: nothing here is read by the rules. A piece that looks
//! solid must stand where the rules already stop bodies (art rule 7).

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::math::Affine3A;
use bevy::prelude::*;

use crate::builder::{ALL, Block, Builder, FRONT, PZ, Rng, STANDING, cloud, frame};
use crate::palette;

/// The texture set a piece of geometry wears. One mesh is built per surface.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Surface {
    /// Plain dressed stone for modelled blocks, coloured per stone.
    Stone,
    /// Ashlar masonry as a tiling texture, for flat fields.
    Masonry,
    Cobbles,
    RoofTiles,
    Slate,
    Plaster,
    Timber,
    Planks,
    Iron,
    Glass,
    /// Untextured cloth, coloured per vertex.
    Cloth,
}

impl Surface {
    pub const ALL: [Surface; 11] = [
        Surface::Stone,
        Surface::Masonry,
        Surface::Cobbles,
        Surface::RoofTiles,
        Surface::Slate,
        Surface::Plaster,
        Surface::Timber,
        Surface::Planks,
        Surface::Iron,
        Surface::Glass,
        Surface::Cloth,
    ];

    /// Metres covered by one repeat of the texture.
    pub fn tile(self) -> f32 {
        match self {
            Surface::Stone => 1.6,
            Surface::Masonry => 3.0,
            Surface::Cobbles => 2.2,
            Surface::RoofTiles => 2.6,
            Surface::Slate => 2.8,
            Surface::Plaster => 3.0,
            Surface::Timber => 1.3,
            Surface::Planks => 1.9,
            Surface::Iron | Surface::Glass | Surface::Cloth => 1.0,
        }
    }

    /// The prepared texture set's name (`assets/textures/scenery/<name>.jpg`
    /// and `<name>-normal.jpg`), for surfaces that have one.
    pub fn texture(self) -> Option<&'static str> {
        Some(match self {
            Surface::Stone => "stone",
            Surface::Masonry => "masonry",
            Surface::Cobbles => "cobbles",
            Surface::RoofTiles => "roof-tiles",
            Surface::Slate => "slate",
            Surface::Plaster => "plaster",
            Surface::Timber => "timber",
            Surface::Planks => "planks",
            Surface::Iron => "iron",
            Surface::Glass | Surface::Cloth => return None,
        })
    }

    /// The colour and normal map paths, as the asset server loads them.
    pub fn texture_paths(self) -> Option<(&'static str, &'static str)> {
        Some(match self.texture()? {
            "stone" => (
                "textures/scenery/stone.jpg",
                "textures/scenery/stone-normal.jpg",
            ),
            "masonry" => (
                "textures/scenery/masonry.jpg",
                "textures/scenery/masonry-normal.jpg",
            ),
            "cobbles" => (
                "textures/scenery/cobbles.jpg",
                "textures/scenery/cobbles-normal.jpg",
            ),
            "roof-tiles" => (
                "textures/scenery/roof-tiles.jpg",
                "textures/scenery/roof-tiles-normal.jpg",
            ),
            "slate" => (
                "textures/scenery/slate.jpg",
                "textures/scenery/slate-normal.jpg",
            ),
            "plaster" => (
                "textures/scenery/plaster.jpg",
                "textures/scenery/plaster-normal.jpg",
            ),
            "timber" => (
                "textures/scenery/timber.jpg",
                "textures/scenery/timber-normal.jpg",
            ),
            "planks" => (
                "textures/scenery/planks.jpg",
                "textures/scenery/planks-normal.jpg",
            ),
            _ => (
                "textures/scenery/iron.jpg",
                "textures/scenery/iron-normal.jpg",
            ),
        })
    }

    /// The colour that tints the surface's texture: a palette swatch, or a
    /// blend of two. Stone and cloth are coloured stone by stone and strip
    /// by strip instead.
    fn colour(self) -> Option<Vec3> {
        Some(match self {
            Surface::Stone | Surface::Cloth => return None,
            Surface::Masonry => rampart_stone(),
            Surface::Cobbles => tint(palette::STONE_6),
            // Terracotta: ember toward wood.
            Surface::RoofTiles => tint(palette::EMBER_3).lerp(tint(palette::WOOD_3), 0.4),
            Surface::Slate => tint(palette::STONE_4),
            Surface::Plaster => tint(palette::SAND_8),
            Surface::Timber => tint(palette::WOOD_2),
            Surface::Planks => tint(palette::WOOD_3),
            Surface::Iron => tint(palette::NIGHT_7),
            Surface::Glass => tint(palette::NIGHT_2),
        })
    }

    /// The surface's material, before its textures have loaded.
    pub fn material(self) -> StandardMaterial {
        // A texture averages `TEXTURE_MEAN`; lifting the tint by its inverse
        // keeps the surface's average colour on the swatch.
        let lift = if self.texture().is_some() {
            1.0 / TEXTURE_MEAN
        } else {
            1.0
        };
        let colour = self.colour().unwrap_or(Vec3::ONE) * lift;
        let (roughness, metallic) = match self {
            Surface::Iron => (0.55, 0.6),
            Surface::Glass => (0.08, 0.0),
            Surface::Timber | Surface::Planks => (0.82, 0.0),
            _ => (0.9, 0.0),
        };
        StandardMaterial {
            base_color: LinearRgba::rgb(colour.x, colour.y, colour.z).into(),
            perceptual_roughness: roughness,
            metallic,
            ..default()
        }
    }
}

/// Mean brightness of the prepared colour textures, in linear light (`MEAN`
/// in scripts/scenery/prepare_textures.py).
const TEXTURE_MEAN: f32 = 0.5;

/// A swatch in linear light: the vertex colour, or material tint, that
/// gives a surface that colour.
fn tint(swatch: palette::Swatch) -> Vec3 {
    palette::color(swatch).to_linear().to_vec3()
}

/// Cool stone for ramparts, warm for houses and paving, so ground and walls
/// read apart.
fn rampart_stone() -> Vec3 {
    tint(palette::STONE_5).lerp(tint(palette::STONE_6), 0.5)
}

fn house_stone() -> Vec3 {
    tint(palette::SAND_5)
}

fn paving_stone() -> Vec3 {
    tint(palette::SAND_6)
}

/// How a structure's stones are cut: big blocks for ramparts, smaller for
/// a house.
#[derive(Clone, Copy)]
struct Masonry {
    course: f32,
    widths: (f32, f32),
    bevel: (f32, f32),
}

const RAMPART: Masonry = Masonry {
    course: 0.7,
    widths: (1.0, 1.9),
    bevel: (0.045, 0.07),
};
const COTTAGE: Masonry = Masonry {
    course: 0.44,
    widths: (0.5, 1.05),
    bevel: (0.03, 0.045),
};
const JOINT: f32 = 0.016;
/// How dark the mortar and the backs of joints are baked.
const JOINT_SHADE: f32 = 0.34;

pub struct Kit {
    parts: Vec<Builder>,
    rng: Rng,
    style: Masonry,
    /// The colour of the stone being laid.
    stone: Vec3,
}

/// Coursed stonework on a flat face. The frame's origin is the face's
/// bottom-left corner: x runs along it, y up, z out toward the viewer.
struct Courses<'a> {
    frame: Affine3A,
    length: f32,
    from: f32,
    to: f32,
    course: f32,
    /// How far the stones stand out of the face.
    proud: f32,
    widths: (f32, f32),
    bevel: (f32, f32),
    /// Stretches of a course (between heights `y0` and `y1`) left open.
    holes: &'a dyn Fn(f32, f32) -> Vec<(f32, f32)>,
    /// Baked shading by position on the face.
    shade: &'a dyn Fn(f32, f32) -> f32,
}

fn no_holes(_: f32, _: f32) -> Vec<(f32, f32)> {
    Vec::new()
}

fn smooth(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Darkening where a wall meets the ground.
fn ground_contact(y: f32) -> f32 {
    0.62 + 0.38 * smooth(0.0, 1.4, y)
}

impl Kit {
    pub fn new(seed: u32) -> Self {
        Self {
            parts: Surface::ALL.iter().map(|_| Builder::default()).collect(),
            rng: Rng::new(seed),
            style: RAMPART,
            stone: rampart_stone(),
        }
    }

    pub fn into_parts(self) -> Vec<(Surface, Builder)> {
        Surface::ALL.into_iter().zip(self.parts).collect()
    }

    fn on(&mut self, surface: Surface) -> &mut Builder {
        &mut self.parts[Surface::ALL
            .iter()
            .position(|s| *s == surface)
            .expect("listed")]
    }

    /// A stone's own colour: lighter or darker, and a little warm or cool.
    fn stone_tint(&mut self) -> Vec3 {
        let value = 1.0 + self.rng.spread(0.13);
        let warm = self.rng.spread(1.0);
        Vec3::new(1.0 + 0.05 * warm, 1.0, 1.0 - 0.07 * warm) * value * self.stone
    }

    fn wood_tint(&mut self) -> Vec3 {
        let value = 1.0 + self.rng.spread(0.12);
        Vec3::new(
            1.0,
            1.0 - self.rng.range(0.0, 0.04),
            1.0 - self.rng.range(0.0, 0.07),
        ) * value
    }

    fn uv_offset(&mut self) -> Vec2 {
        Vec2::new(self.rng.range(0.0, 4.0), self.rng.range(0.0, 4.0))
    }

    /// One dressed stone, centred at `centre` in `frame`.
    fn stone(
        &mut self,
        frame: Affine3A,
        centre: Vec3,
        half: Vec3,
        bevel: f32,
        faces: u8,
        shade: f32,
    ) {
        let tint = self.stone_tint() * shade;
        let offset = self.uv_offset();
        let frame = frame * Affine3A::from_translation(centre);
        self.on(Surface::Stone).block(
            Block::new(frame, half)
                .bevel(bevel)
                .faces(faces)
                .buried(if faces & crate::builder::NZ == 0 {
                    crate::builder::NZ
                } else {
                    0
                })
                .tint(tint)
                .tile(Surface::Stone.tile(), offset)
                .shade(
                    if faces & crate::builder::NZ == 0 {
                        JOINT_SHADE
                    } else {
                        1.0
                    },
                    1.0,
                ),
        );
    }

    /// One timber: a beam along local x.
    fn timber(&mut self, frame: Affine3A, centre: Vec3, half: Vec3, tint: f32) {
        let colour = self.wood_tint() * tint;
        let offset = self.uv_offset();
        let frame = frame * Affine3A::from_translation(centre);
        // The wood's grain runs up the texture; turn it along the beam.
        let block = Block::new(frame, half)
            .bevel(0.016)
            .tint(colour)
            .tile(Surface::Timber.tile(), offset);
        let block = if half.x >= half.y {
            block.turned()
        } else {
            block
        };
        self.on(Surface::Timber).block(block);
    }

    fn courses(&mut self, courses: Courses) {
        let depth = 0.3;
        let mut y0 = courses.from;
        let mut row = 0;
        while y0 < courses.to - 0.02 {
            let y1 = (y0 + courses.course).min(courses.to);
            let mut holes = (courses.holes)(y0, y1);
            holes.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut spans = Vec::new();
            let mut start = 0.0;
            for (low, high) in holes {
                if low > start + 0.05 {
                    spans.push((start, low.min(courses.length)));
                }
                start = start.max(high);
            }
            if courses.length > start + 0.05 {
                spans.push((start, courses.length));
            }
            for (low, high) in spans {
                // Mortar behind the stones, where their joints open.
                let shade = self.stone * JOINT_SHADE * (courses.shade)((low + high) * 0.5, y0);
                let z = courses.proud - 0.09;
                let corners = [
                    Vec3::new(low, y0, z),
                    Vec3::new(high, y0, z),
                    Vec3::new(high, y1, z),
                    Vec3::new(low, y1, z),
                ]
                .map(|p| courses.frame.transform_point3(p));
                let out = courses.frame.transform_vector3(Vec3::Z);
                let axes = (courses.frame.transform_vector3(Vec3::X), Vec3::Y);
                self.on(Surface::Stone).panel(
                    corners,
                    out,
                    axes,
                    Surface::Stone.tile(),
                    [shade; 4],
                );

                let mut x = low;
                // Break the bond: odd rows start with a short stone.
                let mut first = row % 2 == 1;
                while x < high - 0.01 {
                    let mut width = self.rng.range(courses.widths.0, courses.widths.1);
                    if first {
                        width *= 0.55;
                        first = false;
                    }
                    if high - (x + width) < courses.widths.0 * 0.6 {
                        width = high - x;
                    }
                    let proud = courses.proud + self.rng.range(0.0, 0.05);
                    let centre = Vec3::new(x + width * 0.5, (y0 + y1) * 0.5, proud - depth * 0.5);
                    let half = Vec3::new(width * 0.5 - JOINT, (y1 - y0) * 0.5 - JOINT, depth * 0.5);
                    let bevel = self.rng.range(courses.bevel.0, courses.bevel.1);
                    let shade = (courses.shade)(centre.x, centre.y);
                    let world = courses.frame.transform_point3(centre);
                    let damp = (1.0 - smooth(0.2, 2.6, centre.y))
                        * smooth(
                            0.35,
                            0.75,
                            cloud(Vec2::new(world.x + world.z, centre.y) * 0.22),
                        );
                    let keep = self.stone;
                    self.stone = keep.lerp(tint(palette::LEAF_4) * 0.6, damp * 0.22);
                    self.stone(courses.frame, centre, half, bevel, FRONT, shade);
                    self.stone = keep;
                    x += width;
                }
            }
            y0 = y1;
            row += 1;
        }
    }

    /// A plain coursed face.
    fn stonework(
        &mut self,
        frame: Affine3A,
        length: f32,
        from: f32,
        to: f32,
        shade: &dyn Fn(f32, f32) -> f32,
    ) {
        self.courses(Courses {
            frame,
            length,
            from,
            to,
            course: self.style.course,
            proud: 0.0,
            widths: self.style.widths,
            bevel: self.style.bevel,
            holes: &no_holes,
            shade,
        });
    }

    /// A sloped-looking plinth: two proud courses under a weathered ledge.
    /// Returns the height the wall proper starts at.
    fn plinth(
        &mut self,
        frame: Affine3A,
        length: f32,
        holes: &dyn Fn(f32, f32) -> Vec<(f32, f32)>,
    ) -> f32 {
        let top = self.style.course * 2.0;
        self.courses(Courses {
            frame,
            length,
            from: 0.0,
            to: top,
            course: self.style.course,
            proud: 0.2,
            widths: (1.2, 2.1),
            bevel: (0.06, 0.08),
            holes,
            shade: &|_, y| ground_contact(y),
        });
        self.courses(Courses {
            frame,
            length,
            from: top,
            to: top + 0.26,
            course: 0.26,
            proud: 0.27,
            widths: (1.4, 2.3),
            bevel: (0.07, 0.085),
            holes,
            shade: &|_, _| 1.0,
        });
        top + 0.26
    }

    /// Corbels, parapet and merlons along the top of a face, starting at
    /// height `base`. `depth` is how far the wall walk reaches back.
    fn battlements(&mut self, frame: Affine3A, length: f32, base: f32, depth: f32) {
        // A band the corbels spring from.
        self.courses(Courses {
            frame,
            length,
            from: base,
            to: base + 0.3,
            course: 0.3,
            proud: 0.14,
            widths: (1.4, 2.3),
            bevel: (0.06, 0.075),
            holes: &no_holes,
            shade: &|_, _| 1.0,
        });
        let reach = 0.55;
        let count = (length / 1.25).round().max(1.0) as u32;
        for i in 0..count {
            let x = (i as f32 + 0.5) * length / count as f32;
            self.stone(
                frame,
                Vec3::new(x, base + 0.46, 0.17),
                Vec3::new(0.19, 0.15, 0.22),
                0.05,
                ALL,
                0.84,
            );
            self.stone(
                frame,
                Vec3::new(x, base + 0.78, 0.26),
                Vec3::new(0.21, 0.17, reach * 0.5 + 0.05),
                0.05,
                ALL,
                0.92,
            );
        }
        // The parapet stands on the corbels.
        let foot = base + 0.95;
        let thick = 0.6;
        let z = reach - thick * 0.5;
        let mut x = 0.0;
        while x < length - 0.01 {
            let mut width = self.rng.range(1.6, 2.6);
            if length - (x + width) < 1.0 {
                width = length - x;
            }
            let half = Vec3::new(width * 0.5 - JOINT, 0.14, thick * 0.5 + 0.04);
            self.stone(
                frame,
                Vec3::new(x + width * 0.5, foot + 0.14, z),
                half,
                0.055,
                ALL,
                1.0,
            );
            x += width;
        }
        let row = 0.62;
        let rows = [
            (foot + 0.28, false),
            (foot + 0.28 + row, true),
            (foot + 0.28 + row * 2.0, true),
        ];
        let merlon = 1.7;
        let gap = 1.1;
        let pitch = merlon + gap;
        let merlons = ((length + gap) / pitch).floor().max(1.0) as u32;
        let margin = (length - (merlons as f32 * pitch - gap)) * 0.5;
        for (y, toothed) in rows {
            if !toothed {
                let mut x = 0.0;
                while x < length - 0.01 {
                    let mut width = self.rng.range(1.0, 1.8);
                    if length - (x + width) < 0.7 {
                        width = length - x;
                    }
                    let half = Vec3::new(width * 0.5 - JOINT, row * 0.5 - JOINT, thick * 0.5);
                    self.stone(
                        frame,
                        Vec3::new(x + width * 0.5, y + row * 0.5, z),
                        half,
                        0.05,
                        ALL,
                        1.0,
                    );
                    x += width;
                }
                continue;
            }
            for m in 0..merlons {
                let left = margin + m as f32 * pitch;
                // Two stones per course, the joint shifting between courses.
                let split = merlon * self.rng.range(0.36, 0.64);
                for (a, b) in [(0.0, split), (split, merlon)] {
                    let half = Vec3::new((b - a) * 0.5 - JOINT, row * 0.5 - JOINT, thick * 0.5);
                    self.stone(
                        frame,
                        Vec3::new(left + (a + b) * 0.5, y + row * 0.5, z),
                        half,
                        0.05,
                        ALL,
                        1.0,
                    );
                }
            }
        }
        for m in 0..merlons {
            let left = margin + m as f32 * pitch;
            let half = Vec3::new(merlon * 0.5 + 0.07, 0.1, thick * 0.5 + 0.07);
            self.stone(
                frame,
                Vec3::new(left + merlon * 0.5, foot + 0.28 + row * 3.0 + 0.1, z),
                half,
                0.065,
                ALL,
                1.04,
            );
        }
        // The wall walk behind the parapet.
        let corners = [
            Vec3::new(0.0, foot + 0.26, z),
            Vec3::new(length, foot + 0.26, z),
            Vec3::new(length, foot + 0.26, -depth),
            Vec3::new(0.0, foot + 0.26, -depth),
        ]
        .map(|p| frame.transform_point3(p));
        let axes = (
            frame.transform_vector3(Vec3::X),
            frame.transform_vector3(Vec3::NEG_Z),
        );
        self.on(Surface::Masonry).panel(
            corners,
            Vec3::Y,
            axes,
            Surface::Masonry.tile(),
            [Vec3::splat(0.8); 4],
        );
    }

    /// A curtain wall: plinth, coursed face and battlements.
    pub fn wall(&mut self, start: Vec3, right: Vec3, length: f32, height: f32) {
        let frame = frame(start, right, Vec3::Y);
        let foot = self.plinth(frame, length, &no_holes);
        let under = move |_: f32, y: f32| 0.78 + 0.22 * smooth(0.0, 1.4, height - y);
        self.stonework(frame, length, foot, height, &under);
        self.battlements(frame, length, height, 2.4);
    }

    /// A gatehouse: a taller block of wall with a round arch, a recessed
    /// tunnel and a pair of banded doors.
    /// `open` leaves the arch clear to walk and see through.
    pub fn gatehouse(&mut self, centre: Vec3, right: Vec3, width: f32, height: f32, open: bool) {
        let origin = centre - right.normalize() * width * 0.5;
        let frame = frame(origin, right, Vec3::Y);
        let mid = width * 0.5;
        let (span, spring) = ((width * 0.23).clamp(2.2, 4.0), 3.7);
        let crown = spring + span;
        let opening = move |y0: f32, _y1: f32| {
            if y0 < spring {
                vec![(mid - span, mid + span)]
            } else if y0 < crown {
                let reach = (span * span - (y0 - spring).powi(2)).sqrt();
                vec![(mid - reach, mid + reach)]
            } else {
                Vec::new()
            }
        };
        let foot = self.plinth(frame, width, &opening);
        let under = move |_: f32, y: f32| 0.78 + 0.22 * smooth(0.0, 1.4, height - y);
        self.courses(Courses {
            frame,
            length: width,
            from: foot,
            to: height,
            course: self.style.course,
            proud: 0.0,
            widths: self.style.widths,
            bevel: self.style.bevel,
            holes: &opening,
            shade: &under,
        });
        self.battlements(frame, width, height, 3.2);
        // The gatehouse's flanks, where it stands out from the curtain wall.
        for (x, turn) in [(0.0, -1.0), (width, 1.0)] {
            let side = frame
                * Affine3A::from_translation(Vec3::new(x, 0.0, 0.0))
                * Affine3A::from_rotation_y(turn * FRAC_PI_2);
            let side = if turn < 0.0 {
                side * Affine3A::from_translation(Vec3::new(-1.2, 0.0, 0.0))
            } else {
                side
            };
            self.stonework(side, 1.2, 0.0, height + 0.3, &|_, y| ground_contact(y));
        }

        for side in [-1.0, 1.0] {
            let top = Vec3::new(mid + side * 3.95, height - 1.0, 0.1);
            self.banner(frame, top, 1.25, 4.6, tint(palette::TEAL_3));
        }
        // Arch stones standing a little proud of the face, the keystone most.
        let ring = 0.85;
        let stones = 11;
        for i in 0..stones {
            let angle = PI * (i as f32 + 0.5) / stones as f32;
            let key = i == stones / 2;
            let depth = if key { ring + 0.32 } else { ring };
            let radius = span + depth * 0.5;
            let radial = Vec3::new(angle.cos(), angle.sin(), 0.0);
            let along = Vec3::new(angle.sin(), -angle.cos(), 0.0);
            let centre = Vec3::new(mid, spring, 0.0) + radial * radius;
            let local = frame
                * Affine3A::from_cols(along.into(), radial.into(), Vec3::Z.into(), centre.into());
            let half_width = radius * PI / stones as f32 * 0.5 - JOINT;
            let proud = if key {
                0.24
            } else {
                0.12 + self.rng.range(0.0, 0.03)
            };
            let tint = self.stone_tint() * 1.06;
            let offset = self.uv_offset();
            self.on(Surface::Stone).block(
                Block::new(
                    local * Affine3A::from_translation(Vec3::new(0.0, 0.0, proud - 0.2)),
                    Vec3::new(half_width, depth * 0.5, 0.2),
                )
                .bevel(0.065)
                .tint(tint)
                .tile(Surface::Stone.tile(), offset)
                .taper(depth * 0.5 / radius),
            );
        }
        // Jamb stones under the arch, long and short in turn.
        let mut y = 0.0;
        let mut long = true;
        while y < spring - 0.01 {
            let height = (spring - y).min(0.74);
            let width = if long { 1.15 } else { 0.8 };
            for side in [-1.0, 1.0] {
                let x = mid + side * (span + width * 0.5);
                let half = Vec3::new(width * 0.5 - JOINT, height * 0.5 - JOINT, 0.2);
                self.stone(
                    frame,
                    Vec3::new(x, y + height * 0.5, 0.13 - 0.2),
                    half,
                    0.06,
                    ALL,
                    1.04 * ground_contact(y + 0.3),
                );
            }
            y += height;
            long = !long;
        }

        // The tunnel: jambs and vault in tiling masonry, darkening inward.
        let deep = if open { 3.4 } else { 2.6 };
        let steps = 20;
        let tile = Surface::Masonry.tile();
        let mut outline = vec![Vec2::new(mid + span, 0.0)];
        outline.extend((0..=steps).map(|i| {
            let angle = PI * i as f32 / steps as f32;
            Vec2::new(mid + span * angle.cos(), spring + span * angle.sin())
        }));
        outline.push(Vec2::new(mid - span, 0.0));
        let mut run = 0.0;
        for pair in outline.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let length = (b - a).length();
            let inward = Vec2::new(b.y - a.y, a.x - b.x).normalize();
            let inward = if inward.dot(Vec2::new(mid, spring * 0.6) - (a + b) * 0.5) < 0.0 {
                -inward
            } else {
                inward
            };
            let normal = |edge: Vec2| {
                // Smooth around the vault, flat on the jambs.
                if edge.y > spring + 0.001 || (a.y >= spring && b.y >= spring) {
                    let n = Vec2::new(mid, spring) - edge;
                    Vec3::new(n.x, n.y, 0.0).normalize()
                } else {
                    Vec3::new(inward.x, inward.y, 0.0)
                }
            };
            let ring = [
                (a, 0.0, run),
                (b, 0.0, run + length),
                (b, deep, run + length),
                (a, deep, run),
            ]
            .map(|(edge, back, distance)| {
                let shade = Vec3::splat(0.95 - 0.7 * smooth(0.0, deep, back));
                let p = frame.transform_point3(Vec3::new(edge.x, edge.y, -back));
                let n = frame.transform_vector3(normal(edge));
                let uv = Vec2::new(back, distance) / tile;
                self.on(Surface::Masonry).vertex(p, n, uv, shade)
            });
            let out = frame.transform_vector3(Vec3::new(inward.x, inward.y, 0.0));
            self.on(Surface::Masonry).quad_facing(ring, out);
            run += length;
        }

        if open {
            return;
        }
        // Doors, set back in the tunnel: boards, iron bands and studs.
        let set = -1.15;
        let leaf = span - 0.02;
        for side in [-1.0, 1.0] {
            let boards = 6;
            let board = leaf / boards as f32;
            for i in 0..boards {
                let x = mid + side * (i as f32 + 0.5) * board;
                let tint = self.wood_tint() * 0.95;
                let offset = self.uv_offset();
                let local = frame * Affine3A::from_translation(Vec3::new(x, spring * 0.5, set));
                self.on(Surface::Planks).block(
                    Block::new(local, Vec3::new(board * 0.5 - 0.006, spring * 0.5, 0.06))
                        .bevel(0.012)
                        .faces(FRONT)
                        .tint(tint)
                        .tile(Surface::Planks.tile(), offset)
                        .shade(0.5, 0.75)
                        .turned(),
                );
            }
            for band in [0.55, 1.85, 3.15] {
                let centre = Vec3::new(mid + side * leaf * 0.5, band, set + 0.075);
                let local = frame * Affine3A::from_translation(centre);
                self.on(Surface::Iron).block(
                    Block::new(local, Vec3::new(leaf * 0.5 - 0.05, 0.075, 0.016))
                        .bevel(0.008)
                        .tile(Surface::Iron.tile(), Vec2::new(band, side)),
                );
                for stud in 0..6 {
                    let x = mid + side * (stud as f32 + 0.5) * board;
                    let local = frame * Affine3A::from_translation(Vec3::new(x, band, set + 0.1));
                    self.on(Surface::Iron)
                        .block(Block::new(local, Vec3::splat(0.028)).bevel(0.02));
                }
            }
        }
        // A timber lintel and boarded tympanum above the doors.
        self.timber(
            frame,
            Vec3::new(mid, spring + 0.17, set + 0.04),
            Vec3::new(span, 0.17, 0.13),
            0.8,
        );
        let boards = 12;
        for i in 0..boards {
            let x = (i as f32 + 0.5) / boards as f32 * 2.0 - 1.0;
            let top = (1.0 - x * x).max(0.0).sqrt() * span;
            if top < 0.5 {
                continue;
            }
            let tint = self.wood_tint() * 0.8;
            let offset = self.uv_offset();
            let centre = Vec3::new(mid + x * span, spring + 0.34 + (top - 0.34) * 0.5, set);
            let local = frame * Affine3A::from_translation(centre);
            self.on(Surface::Planks).block(
                Block::new(
                    local,
                    Vec3::new(span / boards as f32 - 0.006, (top - 0.34) * 0.5, 0.05),
                )
                .bevel(0.01)
                .faces(PZ)
                .tint(tint)
                .tile(Surface::Planks.tile(), offset)
                .turned(),
            );
        }
    }

    /// A banner hung from an iron rod: `top` is the middle of its top edge
    /// and it faces along `frame`'s z.
    pub fn banner(&mut self, frame: Affine3A, top: Vec3, width: f32, length: f32, colour: Vec3) {
        let rows = 14;
        // Trim, body and trim: each strip keeps one colour, so the edge of
        // the trim stays crisp.
        let columns = [-0.5, -0.4, -0.2, 0.0, 0.2, 0.4, 0.5];
        let trim = tint(palette::GOLD_3);
        let phase = self.rng.range(0.0, 6.0);
        let at = |u: f32, row: u32| {
            let v = row as f32 / rows as f32;
            // A swallow-tailed foot and a slow ripple that grows down the cloth.
            let foot = if row == rows {
                0.2 * length * (1.0 - (u * 2.0).abs())
            } else {
                0.0
            };
            let ripple = (v * 5.5 + phase + u * 1.4).sin() * 0.05 * v;
            (
                top + Vec3::new(u * width, -v * length + foot, 0.1 + ripple),
                v,
            )
        };
        for row in 0..rows {
            for pair in columns.windows(2) {
                let corners = [
                    at(pair[0], row + 1),
                    at(pair[1], row + 1),
                    at(pair[1], row),
                    at(pair[0], row),
                ];
                let world = corners.map(|corner| frame.transform_point3(corner.0));
                let normal = (world[1] - world[0]).cross(world[3] - world[0]).normalize();
                let edge = (pair[0] + pair[1]).abs() > 0.8 || row == 0 || row == rows - 1;
                let shades =
                    corners.map(|(_, v)| (if edge { trim } else { colour }) * (1.0 - 0.22 * v));
                for face in [normal, -normal] {
                    self.on(Surface::Cloth).panel(
                        world,
                        face,
                        (frame.transform_vector3(Vec3::X), Vec3::Y),
                        1.0,
                        shades,
                    );
                }
            }
        }
        let rod = frame * Affine3A::from_translation(top + Vec3::new(0.0, 0.03, 0.1));
        self.on(Surface::Iron)
            .block(Block::new(rod, Vec3::new(width * 0.5 + 0.14, 0.03, 0.03)).bevel(0.012));
        for side in [-1.0, 1.0] {
            let arm = frame
                * Affine3A::from_translation(
                    top + Vec3::new(side * (width * 0.5 + 0.08), 0.03, 0.03),
                );
            self.on(Surface::Iron)
                .block(Block::new(arm, Vec3::new(0.025, 0.025, 0.1)).bevel(0.01));
        }
    }

    /// A round tower with a corbelled head under a conical slate roof.
    /// `roof` is the cone's surface: slate or tiles.
    pub fn tower(&mut self, base: Vec3, radius: f32, height: f32, roof: Surface) {
        let mortar = self.stone * JOINT_SHADE;
        let ring = |kit: &mut Kit,
                    y: f32,
                    course: f32,
                    radius: f32,
                    proud: f32,
                    widths: (f32, f32),
                    shade: f32| {
            let mut angle = kit.rng.range(0.0, 1.0);
            let end = angle + TAU;
            while angle < end - 0.001 {
                let mut width = kit.rng.range(widths.0, widths.1);
                if (end - angle) * radius - width < widths.0 * 0.6 {
                    width = (end - angle) * radius;
                }
                let middle = angle + width / radius * 0.5;
                let outward = Vec3::new(middle.cos(), 0.0, middle.sin());
                let along = Vec3::new(middle.sin(), 0.0, -middle.cos());
                let out = proud + kit.rng.range(0.0, 0.05);
                let local = frame(
                    base + outward * (radius + out - 0.1) + Vec3::Y * (y + course * 0.5),
                    along,
                    Vec3::Y,
                );
                let half = Vec3::new(width * 0.5 - JOINT, course * 0.5 - JOINT, 0.1);
                let bevel = if course < 0.4 {
                    0.05
                } else {
                    kit.rng.range(kit.style.bevel.0, kit.style.bevel.1)
                };
                kit.stone(local, Vec3::ZERO, half, bevel, FRONT, shade);
                angle += width / radius;
            }
        };
        let course = self.style.course;
        let mut y = 0.0;
        while y < height - 0.01 {
            let plinth = y < course * 2.0 - 0.01;
            let shade = ground_contact(y + 0.25) * (0.78 + 0.22 * smooth(0.0, 1.4, height - y));
            let tall = course.min(height - y);
            ring(
                self,
                y,
                tall,
                radius,
                if plinth { 0.2 } else { 0.0 },
                (1.0, 1.7),
                shade,
            );
            y += tall;
        }
        // Mortar core behind the stones.
        self.on(Surface::Stone).lathe(
            base,
            &[(radius - 0.05, 0.0), (radius - 0.05, height + 1.6)],
            48,
            Surface::Stone.tile(),
            false,
            &|_, _| mortar,
        );
        // A corbelled head, wider than the shaft.
        ring(self, height, 0.3, radius, 0.14, (1.4, 2.2), 1.0);
        let corbels = (TAU * radius / 1.25).round() as u32;
        for i in 0..corbels {
            let angle = TAU * i as f32 / corbels as f32;
            let outward = Vec3::new(angle.cos(), 0.0, angle.sin());
            let along = Vec3::new(angle.sin(), 0.0, -angle.cos());
            let local = frame(base + outward * radius + Vec3::Y * height, along, Vec3::Y);
            self.stone(
                local,
                Vec3::new(0.0, 0.46, 0.17),
                Vec3::new(0.19, 0.15, 0.22),
                0.05,
                ALL,
                0.84,
            );
            self.stone(
                local,
                Vec3::new(0.0, 0.78, 0.26),
                Vec3::new(0.21, 0.17, 0.32),
                0.05,
                ALL,
                0.92,
            );
        }
        let head = radius + 0.55;
        ring(self, height + 0.95, 0.28, head, 0.04, (1.6, 2.4), 1.0);
        ring(self, height + 1.23, course, head, 0.0, (1.0, 1.7), 1.0);
        self.on(Surface::Stone).lathe(
            base,
            &[(head - 0.05, height + 0.9), (head - 0.05, height + 1.93)],
            48,
            Surface::Stone.tile(),
            false,
            &|_, _| mortar,
        );
        // The roof: a timber soffit, a slate cone with a slight bell at the
        // eaves, and an iron finial.
        let eaves = height + 1.23 + course;
        let reach = head + 0.55;
        self.on(Surface::Timber).lathe(
            base,
            &[(reach, eaves + 0.06), (head - 0.2, eaves + 0.02)],
            48,
            Surface::Timber.tile(),
            false,
            &|_, _| Vec3::splat(0.55),
        );
        self.on(Surface::Timber).lathe(
            base,
            &[(reach, eaves + 0.06), (reach, eaves + 0.16)],
            48,
            Surface::Timber.tile(),
            true,
            &|_, _| Vec3::splat(0.8),
        );
        let rise = head * 1.75;
        let seed = self.rng.range(0.0, 50.0);
        self.on(roof).lathe(
            base,
            &[
                (reach + 0.03, eaves + 0.16),
                (head * 0.78, eaves + rise * 0.2),
                (head * 0.4, eaves + rise * 0.58),
                (0.0, eaves + rise),
            ],
            48,
            roof.tile(),
            false,
            &|turn, y| Vec3::splat(0.86 + 0.28 * cloud(Vec2::new(turn * 9.0 + seed, y * 0.6))),
        );
        self.on(Surface::Iron).lathe(
            base + Vec3::Y * (eaves + rise - 0.25),
            &[
                (0.16, 0.0),
                (0.2, 0.12),
                (0.07, 0.3),
                (0.05, 0.75),
                (0.12, 0.86),
                (0.0, 1.05),
            ],
            12,
            Surface::Iron.tile(),
            false,
            &|_, _| Vec3::ONE,
        );
    }

    /// Paving: flagstones with a cobbled road through them, edged with kerb
    /// stones. `shade` bakes dirt and contact shadow by position.
    pub fn paving(&mut self, min: Vec2, max: Vec2, road: (f32, f32), shade: &dyn Fn(Vec3) -> f32) {
        let drift = |p: Vec3, scale: f32, seed: f32| {
            0.86 + 0.28 * cloud(Vec2::new(p.x, p.z) * scale + Vec2::splat(seed))
        };
        let cobble = |p: Vec3| Vec3::splat(drift(p, 0.16, 40.0) * shade(p) * 0.97);
        let depth = max.y - min.y;
        self.stone = paving_stone();
        for (x0, x1) in [(min.x, road.0 - 0.17), (road.1 + 0.17, max.x)] {
            // Dark bedding that shows through the joints.
            self.on(Surface::Stone).sheet(
                Vec3::new(x0, -0.035, min.y),
                Vec3::X * (x1 - x0),
                Vec3::Z * depth,
                Vec3::Y,
                8.0,
                Surface::Stone.tile(),
                &|_| Vec3::splat(0.2),
            );
            let mut z = min.y;
            while z < max.y - 0.01 {
                let mut deep = self.rng.range(0.85, 1.35);
                if max.y - (z + deep) < 0.6 {
                    deep = max.y - z;
                }
                let mut x = x0;
                while x < x1 - 0.01 {
                    let mut wide = self.rng.range(0.9, 2.1);
                    if x1 - (x + wide) < 0.6 {
                        wide = x1 - x;
                    }
                    let centre = Vec3::new(x + wide * 0.5, 0.0, z + deep * 0.5);
                    let lift = self.rng.range(-0.012, 0.0);
                    // Mostly warm sandstone, with the odd cooler slab.
                    self.stone = if self.rng.unit() < 0.22 {
                        tint(palette::STONE_6)
                    } else {
                        paving_stone()
                    };
                    let tint = self.stone_tint() * drift(centre, 0.09, 3.0) * shade(centre) * 1.06;
                    let offset = self.uv_offset();
                    let local = Affine3A::from_translation(centre + Vec3::Y * (lift - 0.06));
                    self.on(Surface::Stone).block(
                        Block::new(
                            local,
                            Vec3::new(wide * 0.5 - 0.011, 0.06, deep * 0.5 - 0.011),
                        )
                        .bevel(0.028)
                        .faces(crate::builder::PY)
                        .tint(tint)
                        .tile(Surface::Stone.tile(), offset),
                    );
                    x += wide;
                }
                z += deep;
            }
        }
        self.stone = rampart_stone();
        self.on(Surface::Cobbles).sheet(
            Vec3::new(road.0, -0.03, min.y),
            Vec3::X * (road.1 - road.0),
            Vec3::Z * depth,
            Vec3::Y,
            1.5,
            Surface::Cobbles.tile(),
            &cobble,
        );
        for x in [road.0, road.1] {
            let mut z = min.y;
            while z < max.y - 0.01 {
                let mut length = self.rng.range(0.7, 1.15);
                if max.y - (z + length) < 0.5 {
                    length = max.y - z;
                }
                let centre = Vec3::new(x, 0.0, z + length * 0.5);
                let lift = self.rng.range(0.0, 0.015);
                let local = frame(centre + Vec3::Y * (lift - 0.07), Vec3::Z, Vec3::Y);
                let half = Vec3::new(length * 0.5 - 0.008, 0.12, 0.17);
                self.stone(
                    local,
                    Vec3::ZERO,
                    half,
                    0.035,
                    STANDING,
                    shade(centre) * 1.02,
                );
                z += length;
            }
        }
    }

    /// A timber-framed house on a stone ground floor, front facing +z.
    /// `corner` is the front-left corner at ground level.
    pub fn house(&mut self, corner: Vec3, width: f32, depth: f32, roof: Surface) {
        self.style = COTTAGE;
        self.stone = house_stone();
        let front = frame(corner, Vec3::X, Vec3::Y);
        let left = frame(corner + Vec3::new(0.0, 0.0, -depth), Vec3::Z, Vec3::Y);
        let right = frame(corner + Vec3::new(width, 0.0, 0.0), Vec3::NEG_Z, Vec3::Y);
        let ground = 3.0;
        let door = (1.15, 2.45, 2.3);
        let window = (4.7, 6.7, 1.05, 2.35);
        let openings = move |y0: f32, y1: f32| {
            let mut holes = Vec::new();
            if y0 < door.2 - 0.05 {
                holes.push((door.0, door.1));
            }
            if y1 > window.2 + 0.05 && y0 < window.3 - 0.05 {
                holes.push((window.0, window.1));
            }
            holes
        };
        self.courses(Courses {
            frame: front,
            length: width,
            from: 0.0,
            to: ground,
            course: self.style.course,
            proud: 0.0,
            widths: self.style.widths,
            bevel: self.style.bevel,
            holes: &openings,
            shade: &|_, y| ground_contact(y),
        });
        for side in [left, right] {
            self.stonework(side, depth, 0.0, ground, &|_, y| ground_contact(y));
        }
        // Corner stones, long and short in turn, tying the faces together.
        for (x, sign) in [(0.0, 1.0), (width, -1.0)] {
            let mut y = 0.0;
            let mut long = true;
            while y < ground - 0.01 {
                let (a, b) = if long { (0.34, 0.2) } else { (0.2, 0.34) };
                let centre = Vec3::new(x + sign * (a - 0.03), y + 0.25, 0.03 - b);
                let half = Vec3::new(a, 0.25 - JOINT, b);
                self.stone(
                    front,
                    centre,
                    half,
                    0.04,
                    ALL,
                    1.05 * ground_contact(y + 0.25),
                );
                y += 0.5;
                long = !long;
            }
        }

        // The door: frame, boards, strap hinges and a stone step.
        let (d0, d1, dh) = door;
        let dm = (d0 + d1) * 0.5;
        for x in [d0 + 0.09, d1 - 0.09] {
            self.timber(
                front,
                Vec3::new(x, dh * 0.5, -0.04),
                Vec3::new(0.09, dh * 0.5, 0.11),
                0.8,
            );
        }
        self.timber(
            front,
            Vec3::new(dm, dh + 0.1, -0.02),
            Vec3::new((d1 - d0) * 0.5 + 0.12, 0.12, 0.13),
            0.8,
        );
        let boards = 4;
        let board = (d1 - d0 - 0.36) / boards as f32;
        for i in 0..boards {
            let x = d0 + 0.18 + (i as f32 + 0.5) * board;
            let tint = self.wood_tint() * 1.05;
            let offset = self.uv_offset();
            let local = front * Affine3A::from_translation(Vec3::new(x, dh * 0.5, -0.12));
            self.on(Surface::Planks).block(
                Block::new(local, Vec3::new(board * 0.5 - 0.004, dh * 0.5, 0.03))
                    .bevel(0.01)
                    .faces(FRONT)
                    .tint(tint)
                    .tile(Surface::Planks.tile(), offset)
                    .shade(0.5, 0.8)
                    .turned(),
            );
        }
        for y in [0.45, 1.75] {
            let local = front * Affine3A::from_translation(Vec3::new(dm - 0.06, y, -0.08));
            self.on(Surface::Iron).block(
                Block::new(local, Vec3::new((d1 - d0) * 0.5 - 0.26, 0.04, 0.012)).bevel(0.006),
            );
        }
        let local = front * Affine3A::from_translation(Vec3::new(d1 - 0.36, 1.1, -0.06));
        self.on(Surface::Iron)
            .block(Block::new(local, Vec3::new(0.035, 0.09, 0.03)).bevel(0.015));
        self.stone(
            front,
            Vec3::new(dm, 0.07, 0.3),
            Vec3::new((d1 - d0) * 0.5 + 0.25, 0.09, 0.32),
            0.04,
            STANDING,
            0.95,
        );
        // The doorway's dark reveal.
        self.reveal(front, (d0, d1), (0.0, dh), 0.2);

        // Ground-floor window with shutters.
        let (w0, w1, wy0, wy1) = window;
        self.window(front, (w0, w1), (wy0, wy1), -0.1, true);
        self.stone(
            front,
            Vec3::new((w0 + w1) * 0.5, wy0 - 0.07, 0.03),
            Vec3::new((w1 - w0) * 0.5 + 0.14, 0.07, 0.16),
            0.03,
            ALL,
            1.05,
        );

        // The jettied upper floor: joist ends, then the frame and plaster.
        let jetty = 0.45;
        let floor = ground + 0.3;
        let upper = 2.7;
        let eave = floor + upper;
        let mut x = 0.2;
        while x < width - 0.1 {
            self.timber(
                front * Affine3A::from_rotation_y(FRAC_PI_2),
                Vec3::new(-0.16, ground - 0.02, x),
                Vec3::new(0.34, 0.1, 0.075),
                0.7,
            );
            x += 0.62;
        }
        let post = 0.13;
        let face = jetty + 0.04;
        let plaster = jetty - 0.03;
        let walls: [(Affine3A, f32, f32, bool); 3] = [
            (front, width, face, true),
            (left, depth + jetty, 0.04, false),
            (right, depth + jetty, 0.04, false),
        ];
        for (wall, length, z, is_front) in walls {
            // On the sides the frame starts at the back and ends at the jetty.
            let wall = if is_front || wall.transform_vector3(Vec3::X).z > 0.0 {
                wall
            } else {
                wall * Affine3A::from_translation(Vec3::new(-jetty, 0.0, 0.0))
            };
            let back = if is_front { plaster } else { -0.03 };
            let tone = |p: Vec3| {
                let world = wall.transform_point3(p);
                let n = cloud(Vec2::new(world.x + world.z, world.y) * 0.35);
                Vec3::splat((0.88 + 0.2 * n) * (0.82 + 0.18 * smooth(0.0, 0.9, eave - p.y)))
            };
            let out = wall.transform_vector3(Vec3::Z);
            let axes = (wall.transform_vector3(Vec3::X), Vec3::Y);
            let cells = (length / 1.4).ceil() as u32;
            for cell in 0..cells {
                let (a, b) = (
                    length * cell as f32 / cells as f32,
                    length * (cell + 1) as f32 / cells as f32,
                );
                let corners = [
                    Vec3::new(a, floor, back),
                    Vec3::new(b, floor, back),
                    Vec3::new(b, eave, back),
                    Vec3::new(a, eave, back),
                ];
                let shades = corners.map(tone);
                self.on(Surface::Plaster).panel(
                    corners.map(|p| wall.transform_point3(p)),
                    out,
                    axes,
                    Surface::Plaster.tile(),
                    shades,
                );
            }
            // Sill beam, top plate and posts.
            self.timber(
                wall,
                Vec3::new(length * 0.5, floor - 0.15, z - 0.14),
                Vec3::new(length * 0.5 + 0.02, 0.16, 0.14),
                0.78,
            );
            self.timber(
                wall,
                Vec3::new(length * 0.5, eave - 0.13, z - 0.12),
                Vec3::new(length * 0.5 + 0.02, 0.13, 0.12),
                0.78,
            );
            let bays = if is_front { 5 } else { 3 };
            let posts: Vec<f32> = (0..=bays)
                .map(|i| post + (length - 2.0 * post) * i as f32 / bays as f32)
                .collect();
            for &x in &posts {
                self.timber(
                    wall,
                    Vec3::new(x, floor + upper * 0.5 - 0.13, z - 0.11),
                    Vec3::new(post, upper * 0.5 - 0.13, 0.11),
                    0.8,
                );
            }
            let rail = floor + 0.95;
            for (bay, pair) in posts.windows(2).enumerate() {
                let (a, b) = (pair[0] + post, pair[1] - post);
                let glazed = if is_front {
                    bay == 1 || bay == 3
                } else {
                    bay == 1
                };
                let outer = bay == 0 || bay == bays - 1;
                self.timber(
                    wall,
                    Vec3::new((a + b) * 0.5, rail, z - 0.1),
                    Vec3::new((b - a) * 0.5, 0.08, 0.09),
                    0.82,
                );
                if glazed {
                    let top = rail + 1.3;
                    self.timber(
                        wall,
                        Vec3::new((a + b) * 0.5, top, z - 0.1),
                        Vec3::new((b - a) * 0.5, 0.08, 0.09),
                        0.82,
                    );
                    self.window(wall, (a, b), (rail + 0.08, top - 0.08), z - 0.06, false);
                } else if outer {
                    // A brace from the foot of the corner post up to the next.
                    let (low, high) = if bay == 0 { (a, b) } else { (b, a) };
                    let from = Vec2::new(low, rail + 0.08);
                    let to = Vec2::new(high, eave - 0.26);
                    let middle = (from + to) * 0.5;
                    let angle = (to - from).to_angle();
                    let local = wall
                        * Affine3A::from_translation(Vec3::new(middle.x, middle.y, z - 0.1))
                        * Affine3A::from_rotation_z(angle);
                    self.timber(
                        local,
                        Vec3::ZERO,
                        Vec3::new((to - from).length() * 0.5, 0.075, 0.085),
                        0.84,
                    );
                } else {
                    // A short stud over the rail.
                    self.timber(
                        wall,
                        Vec3::new((a + b) * 0.5, (rail + eave) * 0.5 - 0.09, z - 0.1),
                        Vec3::new(0.07, (eave - rail) * 0.5 - 0.2, 0.085),
                        0.84,
                    );
                }
            }
        }

        // The roof: ridge along the front, tiles on both slopes.
        let over = 0.55;
        let gable = 0.5;
        let run = (depth + jetty) * 0.5;
        let pitch = 48f32.to_radians();
        let ridge_z = (jetty - depth) * 0.5;
        let ridge_y = eave + run * pitch.tan();
        let slope = (run + over) / pitch.cos();
        let seed = self.rng.range(0.0, 40.0);
        for side in [1.0, -1.0] {
            let down = Vec3::new(0.0, -pitch.sin(), side * pitch.cos());
            let out = Vec3::new(0.0, pitch.cos(), side * pitch.sin());
            let top = corner + Vec3::new(-gable, ridge_y, ridge_z) + out * 0.1;
            let span = Vec3::X * (width + 2.0 * gable);
            let tiles = move |p: Vec3| {
                let n = cloud(Vec2::new(p.x * 0.5 + seed, p.y * 0.8 + p.z * 0.3));
                Vec3::splat(0.84 + 0.3 * n)
            };
            self.on(roof)
                .sheet(top, span, down * slope, out, 0.9, roof.tile(), &tiles);
            // Boarded underside.
            let under = corner + Vec3::new(-gable, ridge_y, ridge_z) - out * 0.02;
            self.on(Surface::Planks).sheet(
                under,
                span,
                down * slope,
                -out,
                4.0,
                Surface::Planks.tile(),
                &|_| Vec3::splat(0.42),
            );
            // Eaves board and rafter ends.
            let eaves = frame(top + down * slope + span * 0.5 - out * 0.06, Vec3::X, out);
            self.timber(
                eaves,
                Vec3::ZERO,
                Vec3::new(width * 0.5 + gable, 0.07, 0.03),
                0.7,
            );
            let mut x = 0.3;
            while x < width {
                let local = frame(
                    corner + Vec3::new(x, ridge_y, ridge_z) + down * (slope - 0.42) - out * 0.1,
                    down,
                    out,
                );
                self.timber(local, Vec3::ZERO, Vec3::new(0.4, 0.07, 0.05), 0.72);
                x += 0.7;
            }
            // Barge boards down each gable.
            for x in [-gable, width + gable] {
                let local = frame(
                    corner + Vec3::new(x, ridge_y, ridge_z) + down * slope * 0.5 + out * 0.02,
                    down,
                    out,
                );
                self.timber(local, Vec3::ZERO, Vec3::new(slope * 0.5, 0.12, 0.035), 0.7);
            }
        }
        // Ridge tiles.
        let ridge = frame(
            corner + Vec3::new(width * 0.5, ridge_y + 0.12, ridge_z),
            Vec3::X,
            Vec3::Y,
        );
        let mut x = -width * 0.5 - gable;
        while x < width * 0.5 + gable - 0.01 {
            let tint = Vec3::splat(0.78 + self.rng.spread(0.1));
            let offset = self.uv_offset();
            let local = ridge * Affine3A::from_translation(Vec3::new(x + 0.21, 0.0, 0.0));
            self.on(roof).block(
                Block::new(local, Vec3::new(0.2, 0.09, 0.17))
                    .bevel(0.07)
                    .faces(STANDING)
                    .tint(tint)
                    .tile(roof.tile(), offset),
            );
            x += 0.42;
        }
        // Gable ends: plaster with a king post and struts.
        for (wall, length) in [(left, depth + jetty), (right, depth + jetty)] {
            let wall = if wall.transform_vector3(Vec3::X).z > 0.0 {
                wall
            } else {
                wall * Affine3A::from_translation(Vec3::new(-jetty, 0.0, 0.0))
            };
            let peak = Vec3::new(length * 0.5, ridge_y, -0.03);
            let corners = [
                Vec3::new(0.0, eave, -0.03),
                Vec3::new(length, eave, -0.03),
                peak,
                peak,
            ];
            let shades = [0.95, 0.95, 0.88, 0.88].map(Vec3::splat);
            let axes = (wall.transform_vector3(Vec3::X), Vec3::Y);
            self.on(Surface::Plaster).panel(
                corners.map(|p| wall.transform_point3(p)),
                wall.transform_vector3(Vec3::Z),
                axes,
                Surface::Plaster.tile(),
                shades,
            );
            let rise = ridge_y - eave;
            self.timber(
                wall,
                Vec3::new(length * 0.5, eave + rise * 0.5 - 0.2, -0.06),
                Vec3::new(0.11, rise * 0.5 - 0.2, 0.1),
                0.8,
            );
            self.timber(
                wall,
                Vec3::new(length * 0.5, eave + rise * 0.42, -0.07),
                Vec3::new(length * 0.29, 0.085, 0.09),
                0.82,
            );
            for side in [-1.0, 1.0] {
                let from = Vec2::new(length * 0.5 + side * length * 0.26, eave + 0.1);
                let to = Vec2::new(length * 0.5 + side * 0.2, eave + rise * 0.42);
                let middle = (from + to) * 0.5;
                let local = wall
                    * Affine3A::from_translation(Vec3::new(middle.x, middle.y, -0.07))
                    * Affine3A::from_rotation_z((to - from).to_angle());
                self.timber(
                    local,
                    Vec3::ZERO,
                    Vec3::new((to - from).length() * 0.5, 0.07, 0.08),
                    0.84,
                );
            }
        }
        // Chimney.
        let stack = corner + Vec3::new(width * 0.76, 0.0, ridge_z - run * 0.42);
        let mut y = eave + 0.6;
        let top = ridge_y + 1.1;
        let mut turned = false;
        while y < top - 0.01 {
            let local = frame(
                stack + Vec3::Y * (y + 0.15),
                if turned { Vec3::Z } else { Vec3::X },
                Vec3::Y,
            );
            for side in [-1.0, 1.0] {
                self.stone(
                    local,
                    Vec3::new(0.0, 0.0, side * 0.24),
                    Vec3::new(0.48, 0.15 - 0.008, 0.24 - 0.008),
                    0.03,
                    ALL,
                    0.92,
                );
            }
            y += 0.3;
            turned = !turned;
        }
        self.style = RAMPART;
        self.stone = rampart_stone();
        let cap = frame(stack + Vec3::Y * (top + 0.07), Vec3::X, Vec3::Y);
        self.stone(cap, Vec3::ZERO, Vec3::new(0.58, 0.08, 0.58), 0.04, ALL, 1.0);
        for side in [-0.22, 0.22] {
            self.on(roof).lathe(
                stack + Vec3::new(side, top + 0.15, 0.0),
                &[(0.15, 0.0), (0.12, 0.42), (0.14, 0.46), (0.1, 0.46)],
                12,
                roof.tile(),
                false,
                &|_, _| Vec3::splat(0.8),
            );
        }
    }

    /// The dark inside of an opening: four reveals and a back, `deep` behind
    /// the face.
    fn reveal(&mut self, frame: Affine3A, x: (f32, f32), y: (f32, f32), deep: f32) {
        let dark = Vec3::splat(0.16);
        let lit = Vec3::splat(0.55);
        let sides = [
            ([(x.0, y.0), (x.0, y.1)], Vec3::X),
            ([(x.1, y.1), (x.1, y.0)], Vec3::NEG_X),
            ([(x.0, y.1), (x.1, y.1)], Vec3::NEG_Y),
            ([(x.1, y.0), (x.0, y.0)], Vec3::Y),
        ];
        for ([a, b], normal) in sides {
            let corners = [
                Vec3::new(a.0, a.1, 0.0),
                Vec3::new(b.0, b.1, 0.0),
                Vec3::new(b.0, b.1, -deep),
                Vec3::new(a.0, a.1, -deep),
            ]
            .map(|p| frame.transform_point3(p));
            let axes = (frame.transform_vector3(Vec3::Z), Vec3::Y);
            self.on(Surface::Stone).panel(
                corners,
                frame.transform_vector3(normal),
                axes,
                Surface::Stone.tile(),
                [lit, lit, dark, dark],
            );
        }
    }

    /// A glazed window in a timber frame, its glass at depth `z`.
    fn window(&mut self, frame: Affine3A, x: (f32, f32), y: (f32, f32), z: f32, shutters: bool) {
        let (w, h) = (x.1 - x.0, y.1 - y.0);
        let mid = Vec3::new((x.0 + x.1) * 0.5, (y.0 + y.1) * 0.5, z);
        if shutters {
            self.reveal(frame, x, y, -z + 0.02);
        }
        let corners = [
            Vec3::new(x.0, y.0, z),
            Vec3::new(x.1, y.0, z),
            Vec3::new(x.1, y.1, z),
            Vec3::new(x.0, y.1, z),
        ]
        .map(|p| frame.transform_point3(p));
        let axes = (frame.transform_vector3(Vec3::X), Vec3::Y);
        self.on(Surface::Glass).panel(
            corners,
            frame.transform_vector3(Vec3::Z),
            axes,
            1.0,
            [Vec3::ONE; 4],
        );
        let bar = 0.055;
        for side in [-1.0, 1.0] {
            self.timber(
                frame,
                mid + Vec3::new(side * (w * 0.5 - bar), 0.0, 0.05),
                Vec3::new(bar, h * 0.5, 0.06),
                0.72,
            );
            self.timber(
                frame,
                mid + Vec3::new(0.0, side * (h * 0.5 - bar), 0.05),
                Vec3::new(w * 0.5, bar, 0.06),
                0.72,
            );
        }
        // Leaded lights: one upright and two cross bars.
        self.timber(
            frame,
            mid + Vec3::new(0.0, 0.0, 0.03),
            Vec3::new(0.028, h * 0.5 - bar, 0.03),
            0.6,
        );
        for part in [-1.0, 1.0] {
            self.timber(
                frame,
                mid + Vec3::new(0.0, part * h / 6.0, 0.03),
                Vec3::new(w * 0.5 - bar, 0.022, 0.028),
                0.6,
            );
        }
        if shutters {
            for side in [-1.0, 1.0] {
                let boards = 3;
                let board = 0.2;
                for i in 0..boards {
                    let centre = Vec3::new(
                        mid.x + side * (w * 0.5 + 0.06 + (i as f32 + 0.5) * board),
                        mid.y,
                        0.05,
                    );
                    // Painted shutters: teal over the boards.
                    let tint = self.wood_tint() * (tint(palette::TEAL_2) / tint(palette::WOOD_3));
                    let offset = self.uv_offset();
                    let local = frame * Affine3A::from_translation(centre);
                    self.on(Surface::Planks).block(
                        Block::new(local, Vec3::new(board * 0.5 - 0.004, h * 0.5 + 0.04, 0.022))
                            .bevel(0.008)
                            .tint(tint)
                            .tile(Surface::Planks.tile(), offset)
                            .turned(),
                    );
                }
                for part in [-0.3, 0.3] {
                    let centre = Vec3::new(
                        mid.x + side * (w * 0.5 + 0.06 + 0.3),
                        mid.y + part * h,
                        0.08,
                    );
                    let local = frame * Affine3A::from_translation(centre);
                    self.on(Surface::Iron)
                        .block(Block::new(local, Vec3::new(0.28, 0.028, 0.01)).bevel(0.005));
                }
            }
        }
    }

    /// A coopered barrel standing at `base`.
    pub fn barrel(&mut self, base: Vec3, radius: f32, height: f32) {
        let tint = self.wood_tint();
        let bulge = |t: f32| radius * (0.86 + 0.14 * (PI * t).sin());
        let profile: Vec<(f32, f32)> = (0..=8)
            .map(|i| {
                let t = i as f32 / 8.0;
                (bulge(t), height * t)
            })
            .collect();
        self.on(Surface::Planks).lathe(
            base,
            &profile,
            20,
            Surface::Planks.tile(),
            true,
            &|_, y| tint * (0.7 + 0.3 * smooth(0.0, 0.25, y)),
        );
        // The head, set a little down inside the staves.
        self.on(Surface::Planks).lathe(
            base,
            &[
                (bulge(1.0), height),
                (bulge(1.0) - 0.03, height),
                (bulge(1.0) - 0.03, height - 0.04),
                (0.0, height - 0.04),
            ],
            20,
            Surface::Planks.tile(),
            false,
            &|_, _| tint * 0.8,
        );
        for t in [0.1, 0.34, 0.66, 0.9] {
            let r = bulge(t) + 0.012;
            self.on(Surface::Iron).lathe(
                base,
                &[
                    (r - 0.012, height * t - 0.035),
                    (r, height * t - 0.03),
                    (r, height * t + 0.03),
                    (r - 0.012, height * t + 0.035),
                ],
                20,
                Surface::Iron.tile(),
                false,
                &|_, _| Vec3::ONE,
            );
        }
    }

    /// A boarded crate with a frame on every face.
    pub fn crate_box(&mut self, base: Vec3, size: f32, turn: f32) {
        let half = size * 0.5;
        let local = frame(
            base + Vec3::Y * half,
            Vec3::new(turn.cos(), 0.0, turn.sin()),
            Vec3::Y,
        );
        let tint = self.wood_tint() * 1.1;
        let offset = self.uv_offset();
        self.on(Surface::Planks).block(
            Block::new(local, Vec3::splat(half - 0.03))
                .bevel(0.01)
                .tint(tint)
                .tile(Surface::Planks.tile(), offset)
                .shade(1.0, 0.7),
        );
        let rail = 0.055;
        for axis in 0..3 {
            for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let mut centre = Vec3::ZERO;
                let mut extent = Vec3::splat(rail);
                extent[axis] = half;
                centre[(axis + 1) % 3] = a * (half - rail);
                centre[(axis + 2) % 3] = b * (half - rail);
                let tint = self.wood_tint() * 0.82;
                let offset = self.uv_offset();
                let block = Block::new(local * Affine3A::from_translation(centre), extent)
                    .bevel(0.012)
                    .tint(tint)
                    .tile(Surface::Timber.tile(), offset);
                let block = if axis == 1 { block } else { block.turned() };
                self.on(Surface::Timber).block(block);
            }
        }
    }

    /// A stretch of coursed wall with its plinth and a top band but no
    /// battlements: a garden wall, or a sample of the stonework.
    pub fn masonry_sample(&mut self, start: Vec3, right: Vec3, length: f32, height: f32) {
        let frame = frame(start, right, Vec3::Y);
        let foot = self.plinth(frame, length, &no_holes);
        self.stonework(frame, length, foot, height - 0.3, &|_, _| 1.0);
        self.courses(Courses {
            frame,
            length,
            from: height - 0.3,
            to: height,
            course: 0.3,
            proud: 0.14,
            widths: (1.4, 2.3),
            bevel: (0.06, 0.075),
            holes: &no_holes,
            shade: &|_, _| 1.0,
        });
    }

    /// Builds with `build` at the origin, then turns the result by `yaw`
    /// about the vertical and moves it to `at`.
    fn placed(&mut self, at: Vec3, yaw: f32, build: impl FnOnce(&mut Kit)) {
        let mut part = Kit {
            parts: Surface::ALL.iter().map(|_| Builder::default()).collect(),
            rng: self.rng.clone(),
            style: self.style,
            stone: self.stone,
        };
        build(&mut part);
        self.rng = part.rng;
        let transform = Affine3A::from_translation(at) * Affine3A::from_rotation_y(yaw);
        for (mine, theirs) in self.parts.iter_mut().zip(part.parts) {
            mine.append(theirs, transform);
        }
    }

    /// Builds one piece of a map's scenery.
    pub fn add(&mut self, piece: &Piece) {
        match *piece {
            Piece::Wall { from, to, height } => {
                let (from, to) = (ground(from), ground(to));
                self.wall(from, to - from, (to - from).length(), height);
            }
            Piece::Tower {
                at,
                radius,
                height,
                roof,
            } => self.tower(ground(at), radius, height, roof.surface()),
            Piece::Gate {
                at,
                facing,
                width,
                height,
                open,
            } => self.gatehouse(
                ground(at),
                Vec3::Y.cross(bearing(facing)),
                width,
                height,
                open,
            ),
            Piece::House {
                at,
                facing,
                width,
                depth,
                roof,
            } => {
                // Built facing +z, then turned to its bearing.
                let yaw = PI - facing.to_radians();
                self.placed(ground(at), yaw, |kit| {
                    kit.house(
                        Vec3::new(-width * 0.5, 0.0, 0.0),
                        width,
                        depth,
                        roof.surface(),
                    );
                });
            }
        }
    }
}

fn ground(at: Vec2) -> Vec3 {
    Vec3::new(at.x, 0.0, at.y)
}

/// The horizontal direction of a compass bearing in degrees: 0 north (-z),
/// 90 east (+x), 180 south, 270 west.
fn bearing(degrees: f32) -> Vec3 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    Vec3::new(sin, 0.0, -cos)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Roof {
    Tiles,
    Slate,
}

impl Roof {
    fn surface(self) -> Surface {
        match self {
            Roof::Tiles => Surface::RoofTiles,
            Roof::Slate => Surface::Slate,
        }
    }
}

/// One piece of a map's scenery, as its file describes it. Positions are
/// `[x, z]` in metres on the ground (x east, z south).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Piece {
    /// A curtain wall. Its dressed face is on the right of someone walking
    /// from `from` to `to`, so walls listed clockwise face inward.
    Wall { from: Vec2, to: Vec2, height: f32 },
    /// A round tower; `height` is to the foot of its corbelled head.
    Tower {
        at: Vec2,
        radius: f32,
        height: f32,
        roof: Roof,
    },
    /// A gatehouse whose arch looks along `facing`; `at` is the middle of
    /// that face at the ground.
    Gate {
        at: Vec2,
        facing: f32,
        width: f32,
        height: f32,
        open: bool,
    },
    /// A timber-framed house whose front looks along `facing`; `at` is the
    /// middle of the front wall at the ground.
    House {
        at: Vec2,
        facing: f32,
        width: f32,
        depth: f32,
        roof: Roof,
    },
}

/// The ground a piece stands on, for checking it against where bodies walk.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Footprint {
    Quad([Vec2; 4]),
    Circle { centre: Vec2, radius: f32 },
}

impl Piece {
    /// The piece's footprint, including the plinth standing out of a face.
    pub fn footprint(&self) -> Footprint {
        // A face's plinth stands 0.27 m proud; what is behind the face
        // reaches back as far as the wall walk or the building.
        let quad = |at: Vec2, along: Vec2, half: f32, front: f32, back: f32| {
            let out = Vec2::new(-along.y, along.x);
            Footprint::Quad([
                at - along * half + out * front,
                at + along * half + out * front,
                at + along * half - out * back,
                at - along * half - out * back,
            ])
        };
        let flat = |direction: Vec3| Vec2::new(direction.x, direction.z);
        match *self {
            Piece::Wall { from, to, .. } => {
                let along = (to - from).normalize_or_zero();
                quad(
                    (from + to) * 0.5,
                    along,
                    (to - from).length() * 0.5,
                    0.3,
                    2.4,
                )
            }
            Piece::Tower { at, radius, .. } => Footprint::Circle {
                centre: at,
                radius: radius + 0.25,
            },
            Piece::Gate {
                at, facing, width, ..
            } => quad(
                at,
                flat(Vec3::Y.cross(bearing(facing))),
                width * 0.5,
                0.3,
                3.4,
            ),
            Piece::House {
                at,
                facing,
                width,
                depth,
                ..
            } => quad(
                at,
                flat(Vec3::Y.cross(bearing(facing))),
                width * 0.5 + 0.55,
                1.05,
                depth + 0.6,
            ),
        }
    }
}

/// A map's scenery: what to build and which placed models it stands in for.
#[derive(Clone, Debug, PartialEq)]
pub struct Scenery {
    pub seed: u32,
    /// Model ids from the map's layout that these pieces replace.
    pub replaces: Vec<String>,
    pub pieces: Vec<Piece>,
}

impl Scenery {
    /// Reads a scenery file (see `assets/hub/scenery.json` and
    /// `scripts/hub/README.md` for the format).
    pub fn parse(text: &str) -> Result<Self, String> {
        let file: serde_json::Value =
            serde_json::from_str(text).map_err(|error| error.to_string())?;
        if file["version"] != 1 {
            return Err("scenery version must be 1".into());
        }
        let seed = file["seed"]
            .as_u64()
            .ok_or("scenery needs a whole-number seed")? as u32;
        let replaces = match &file["replaces"] {
            serde_json::Value::Null => Vec::new(),
            list => list
                .as_array()
                .ok_or("replaces must be a list of model ids")?
                .iter()
                .map(|id| {
                    id.as_str()
                        .map(str::to_owned)
                        .ok_or("replaces must be a list of model ids")
                })
                .collect::<Result<_, _>>()?,
        };
        let pieces = file["pieces"]
            .as_array()
            .ok_or("scenery needs a list of pieces")?
            .iter()
            .enumerate()
            .map(|(index, piece)| {
                parse_piece(piece).map_err(|error| format!("piece {index}: {error}"))
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            seed,
            replaces,
            pieces,
        })
    }

    /// Builds every piece. The same file always builds the same meshes.
    pub fn build(&self) -> Kit {
        let mut kit = Kit::new(self.seed);
        for piece in &self.pieces {
            kit.add(piece);
        }
        kit
    }
}

fn parse_piece(piece: &serde_json::Value) -> Result<Piece, String> {
    let number = |key: &str, min: f32, max: f32| {
        let value = piece[key]
            .as_f64()
            .ok_or(format!("{key} must be a number"))? as f32;
        if (min..=max).contains(&value) {
            Ok(value)
        } else {
            Err(format!("{key} must be between {min} and {max}"))
        }
    };
    let point = |key: &str| {
        let list = piece[key].as_array().filter(|list| list.len() == 2);
        let coordinate = |i: usize| list?.get(i)?.as_f64().filter(|v| v.abs() <= 500.0);
        match (coordinate(0), coordinate(1)) {
            (Some(x), Some(z)) => Ok(Vec2::new(x as f32, z as f32)),
            _ => Err(format!("{key} must be [x, z] within 500 m")),
        }
    };
    let roof = || match piece["roof"].as_str() {
        Some("tiles") => Ok(Roof::Tiles),
        Some("slate") => Ok(Roof::Slate),
        _ => Err("roof must be \"tiles\" or \"slate\"".to_string()),
    };
    match piece["kind"].as_str() {
        Some("wall") => {
            let (from, to) = (point("from")?, point("to")?);
            if from.distance(to) < 2.0 {
                return Err("a wall must be at least 2 m long".into());
            }
            Ok(Piece::Wall {
                from,
                to,
                height: number("height", 3.0, 20.0)?,
            })
        }
        Some("tower") => Ok(Piece::Tower {
            at: point("at")?,
            radius: number("radius", 2.0, 8.0)?,
            height: number("height", 4.0, 30.0)?,
            roof: roof()?,
        }),
        Some("gate") => Ok(Piece::Gate {
            at: point("at")?,
            facing: number("facing", 0.0, 360.0)?,
            width: number("width", 9.0, 20.0)?,
            // The arch and its stones need this much wall above them.
            height: number("height", 9.5, 24.0)?,
            open: piece["open"]
                .as_bool()
                .ok_or("open must be true or false")?,
        }),
        Some("house") => Ok(Piece::House {
            at: point("at")?,
            facing: number("facing", 0.0, 360.0)?,
            width: number("width", 7.5, 14.0)?,
            depth: number("depth", 5.0, 10.0)?,
            roof: roof()?,
        }),
        Some(kind) => Err(format!("unknown kind {kind}")),
        None => Err("a piece names its kind".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
        "version": 1, "seed": 3, "replaces": ["city-wall"],
        "pieces": [
            {"kind": "wall", "from": [-10, 5], "to": [10, 5], "height": 7.5},
            {"kind": "tower", "at": [12, 5], "radius": 3.8, "height": 11, "roof": "tiles"},
            {"kind": "gate", "at": [0, -20], "facing": 180, "width": 14, "height": 11.5, "open": true},
            {"kind": "house", "at": [30, 0], "facing": 270, "width": 8.4, "depth": 6.4, "roof": "slate"}
        ]
    }"#;

    #[test]
    fn a_scenery_file_reads_as_its_pieces() {
        let scenery = Scenery::parse(SAMPLE).unwrap();
        assert_eq!(scenery.seed, 3);
        assert_eq!(scenery.replaces, ["city-wall"]);
        assert_eq!(scenery.pieces.len(), 4);
        assert_eq!(
            scenery.pieces[0],
            Piece::Wall {
                from: Vec2::new(-10.0, 5.0),
                to: Vec2::new(10.0, 5.0),
                height: 7.5
            }
        );
        assert!(matches!(
            scenery.pieces[3],
            Piece::House {
                roof: Roof::Slate,
                ..
            }
        ));
    }

    #[test]
    fn a_bad_scenery_file_says_which_piece_and_why() {
        let with = |piece: &str| {
            Scenery::parse(&format!(r#"{{"version":1,"seed":1,"pieces":[{piece}]}}"#)).unwrap_err()
        };
        assert!(with(r#"{"kind":"moat"}"#).contains("piece 0: unknown kind moat"));
        assert!(with(r#"{"kind":"wall","from":[0,0],"to":[1,0],"height":7}"#).contains("2 m"));
        assert!(with(r#"{"kind":"wall","from":[0,0],"to":[9,0],"height":70}"#).contains("height"));
        assert!(
            with(r#"{"kind":"tower","at":[0],"radius":3,"height":9,"roof":"tiles"}"#)
                .contains("at")
        );
        assert!(
            with(r#"{"kind":"tower","at":[0,0],"radius":3,"height":9,"roof":"thatch"}"#)
                .contains("roof")
        );
        assert!(
            with(r#"{"kind":"gate","at":[0,0],"facing":0,"width":14,"height":11}"#)
                .contains("open")
        );
        assert!(Scenery::parse(r#"{"version":2,"seed":1,"pieces":[]}"#).is_err());
        assert!(Scenery::parse("not json").is_err());
    }

    #[test]
    fn the_same_file_builds_the_same_scenery() {
        let scenery = Scenery::parse(SAMPLE).unwrap();
        let count = |kit: Kit| -> Vec<usize> {
            kit.into_parts()
                .iter()
                .map(|(_, part)| part.triangle_count())
                .collect()
        };
        let first = count(scenery.build());
        assert_eq!(first, count(scenery.build()));
        // Stone, timber, plaster, both roofs, glass and iron are all used.
        assert!(first.iter().filter(|&&triangles| triangles > 0).count() >= 8);
        let other = Scenery {
            seed: 4,
            ..scenery.clone()
        };
        assert_ne!(
            first,
            count(other.build()),
            "another seed lays other stones"
        );
    }

    #[test]
    fn a_wall_faces_the_right_of_its_direction_and_stands_on_the_ground() {
        // Walking east, the dressed face looks south (+z).
        let mut kit = Kit::new(1);
        kit.add(&Piece::Wall {
            from: Vec2::new(0.0, 0.0),
            to: Vec2::new(12.0, 0.0),
            height: 7.5,
        });
        let (_, stone) = kit
            .into_parts()
            .into_iter()
            .find(|(surface, _)| *surface == Surface::Stone)
            .unwrap();
        let (low, high) = stone.bounds().unwrap();
        assert!(low.y > -0.01 && low.y < 0.1, "{low}");
        // Wall, corbels, parapet and merlons.
        assert!(high.y > 9.0 && high.y < 11.5, "{high}");
        assert!(low.x > -0.1 && high.x < 12.1);
        // The face stands toward +z and the wall walk reaches back.
        assert!(
            high.z > 0.25 && high.z < 1.0 && low.z < -0.2,
            "{low} {high}"
        );
    }

    #[test]
    fn a_house_turns_to_its_bearing() {
        let facing = |degrees: f32| {
            let mut kit = Kit::new(1);
            kit.add(&Piece::House {
                at: Vec2::ZERO,
                facing: degrees,
                width: 8.4,
                depth: 6.4,
                roof: Roof::Tiles,
            });
            let (_, stone) = kit.into_parts().into_iter().next().unwrap();
            stone.bounds().unwrap()
        };
        // Facing south, the body lies to the north (-z); facing west, east.
        let (low, high) = facing(180.0);
        assert!(low.z < -6.0 && high.z < 1.2 && low.x < -4.0 && high.x > 4.0);
        let (low, high) = facing(270.0);
        assert!(high.x > 6.0 && low.x > -1.2 && low.z < -4.0 && high.z > 4.0);
    }

    #[test]
    fn footprints_cover_what_stands_on_the_ground() {
        let wall = Piece::Wall {
            from: Vec2::new(0.0, 0.0),
            to: Vec2::new(10.0, 0.0),
            height: 7.5,
        };
        let Footprint::Quad(quad) = wall.footprint() else {
            panic!("a wall's footprint is a quad");
        };
        let (low, high) = quad.iter().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), p| {
            (lo.min(*p), hi.max(*p))
        });
        assert!(
            low.distance(Vec2::new(0.0, -2.4)) < 1e-4 && high.distance(Vec2::new(10.0, 0.3)) < 1e-4
        );
        let tower = Piece::Tower {
            at: Vec2::new(3.0, 4.0),
            radius: 3.8,
            height: 11.0,
            roof: Roof::Slate,
        };
        assert_eq!(
            tower.footprint(),
            Footprint::Circle {
                centre: Vec2::new(3.0, 4.0),
                radius: 4.05
            }
        );
    }

    #[test]
    fn textured_surfaces_average_their_colour() {
        for surface in Surface::ALL {
            let material = surface.material();
            let base = material.base_color.to_linear().to_vec3();
            match (surface.colour(), surface.texture()) {
                (Some(colour), Some(_)) => assert!((base * TEXTURE_MEAN).distance(colour) < 1e-5),
                (Some(colour), None) => assert!(base.distance(colour) < 1e-5),
                (None, Some(_)) => assert!(base.distance(Vec3::splat(1.0 / TEXTURE_MEAN)) < 1e-5),
                (None, None) => assert_eq!(base, Vec3::ONE),
            }
            assert_eq!(
                surface.texture().is_some(),
                surface.texture_paths().is_some()
            );
        }
    }
}
