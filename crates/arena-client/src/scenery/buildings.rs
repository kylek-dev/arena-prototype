//! Town buildings ([ADR 0068](../../../../docs/decisions/0068-hub-buildings.md)):
//! one timber-framed house on a stone ground floor, made into a tavern,
//! guildhall, shop, armorer or townhouse by its ground-floor openings, its
//! roof and a few fittings, and a square bell tower.
//!
//! Every building is laid out in a local frame: the ground floor's front
//! face runs along +x from the origin, the front looks along +z and the
//! building reaches back to `z = -depth`. Upper floors jut forward.

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::math::Affine3A;
use bevy::prelude::*;

use super::{
    COTTAGE, Courses, JOINT, Kit, Masonry, RAMPART, Surface, ground_contact, house_stone,
    rampart_stone, smooth, tint,
};
use crate::builder::{ALL, Block, FRONT, NY, PY, STANDING, cloud, frame};
use crate::palette;

/// What a building is for, which decides its openings and fittings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trade {
    /// The lab's small inn: a door, a window and one floor above.
    Cottage,
    /// A long front, a double door, a hanging sign and two chimneys.
    Tavern,
    /// An arcade of arches, a hall floor with banners.
    Guildhall,
    /// A shop counter under a striped awning, the gable to the street.
    Shop,
    /// A forge behind a wide arch, shields on the wall, a tall chimney.
    Armorer,
    /// A narrow house, gable to the street, with window boxes.
    Townhouse,
}

impl Trade {
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "tavern" => Trade::Tavern,
            "guildhall" => Trade::Guildhall,
            "shop" => Trade::Shop,
            "armorer" => Trade::Armorer,
            "townhouse" => Trade::Townhouse,
            _ => return None,
        })
    }

    /// Timber floors above the stone ground floor when a file names none.
    pub fn floors(self) -> u32 {
        match self {
            Trade::Tavern | Trade::Townhouse => 2,
            _ => 1,
        }
    }
}

/// The limewash on a building's plaster.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wash {
    Sand,
    Ochre,
    Rose,
    Sky,
    Leaf,
}

impl Wash {
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "sand" => Wash::Sand,
            "ochre" => Wash::Ochre,
            "rose" => Wash::Rose,
            "sky" => Wash::Sky,
            "leaf" => Wash::Leaf,
            _ => return None,
        })
    }

    /// A multiplier on the plaster's own tint (sand).
    fn colour(self) -> Vec3 {
        let sand = tint(palette::SAND_8);
        let wash = match self {
            Wash::Sand => sand,
            Wash::Ochre => tint(palette::GOLD_6).lerp(sand, 0.2),
            Wash::Rose => tint(palette::EMBER_6).lerp(sand, 0.45),
            Wash::Sky => tint(palette::SKY_7).lerp(tint(palette::SKY_6), 0.25),
            Wash::Leaf => tint(palette::LEAF_7).lerp(tint(palette::LEAF_6), 0.2),
        };
        wash / sand
    }
}

/// Smaller stones than a rampart's, larger than the cottage's: the hub's
/// buildings are seen from across the square.
const TOWN: Masonry = Masonry {
    course: 0.55,
    widths: (0.8, 1.6),
    bevel: (0.04, 0.055),
};

/// A building's proportions, worked out from what the file gives.
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    pub trade: Trade,
    pub width: f32,
    pub depth: f32,
    /// Height of the stone ground floor.
    ground: f32,
    /// Height of each timber floor above it.
    upper: f32,
    uppers: u32,
    /// How far each timber floor juts past the one below.
    jetty: f32,
    /// The ridge runs back from the front, so a gable faces the street.
    across: bool,
    pitch: f32,
    /// Sides that stand against a neighbour, left and right as seen from
    /// the front: built plain, as nobody sees them.
    shared: [bool; 2],
}

impl Plan {
    pub fn new(trade: Trade, width: f32, depth: f32, floors: u32, shared: [bool; 2]) -> Self {
        let (ground, upper, jetty, across, pitch) = match trade {
            Trade::Cottage => (3.0, 2.7, 0.45, false, 48.0),
            Trade::Tavern => (4.0, 3.0, 0.4, false, 42.0),
            Trade::Guildhall => (4.5, 3.4, 0.3, false, 44.0),
            Trade::Shop => (3.8, 3.0, 0.45, true, 42.0),
            Trade::Armorer => (4.0, 3.0, 0.4, false, 40.0),
            Trade::Townhouse => (3.6, 2.9, 0.4, true, 46.0),
        };
        Self {
            trade,
            width,
            depth,
            ground,
            upper,
            uppers: floors.max(1),
            jetty,
            across,
            pitch: (pitch as f32).to_radians(),
            shared,
        }
    }

    /// Where the face of timber floor `storey` (1 the lowest) stands.
    fn front(&self, storey: u32) -> f32 {
        self.jetty * storey as f32
    }

    /// The sill of timber floor `k` (0 the lowest).
    fn floor(&self, k: u32) -> f32 {
        self.ground + 0.3 + self.upper * k as f32
    }

    fn eave(&self) -> f32 {
        self.floor(self.uppers)
    }

    /// The roof's run from eave to ridge, and its rise.
    fn rise(&self) -> f32 {
        let span = if self.across {
            self.width
        } else {
            self.depth + self.front(self.uppers)
        };
        span * 0.5 * self.pitch.tan()
    }

    /// The top of the ridge.
    pub fn height(&self) -> f32 {
        self.eave() + self.rise() + 0.2
    }

    /// How far anything stands out in front of the ground floor's face:
    /// jetties, the roof's eaves, signs, awnings and props at the door.
    pub fn reach(&self) -> f32 {
        let roof = self.front(self.uppers) + if self.across { 0.56 } else { 0.7 };
        let fitting = match self.trade {
            Trade::Tavern => 1.85,
            Trade::Shop => 2.0,
            Trade::Armorer => 1.5,
            Trade::Townhouse => 0.7,
            _ => 0.62,
        };
        roof.max(fitting)
    }

    fn masonry(&self) -> Masonry {
        if self.trade == Trade::Cottage {
            COTTAGE
        } else {
            TOWN
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Door,
    DoubleDoor,
    Window,
    /// A shop counter: a wide opening above a stone sill.
    Counter,
    /// A round arch with a door set back in it.
    ArchDoor,
    /// A round arch opening onto a dark recess.
    Arch,
    /// A wide round arch onto a forge.
    Forge,
}

/// An opening in the ground floor's front. For arches `y.1` is where the
/// arch springs and it rises half its width above that.
#[derive(Clone, Copy, Debug)]
struct Opening {
    kind: Kind,
    x: (f32, f32),
    y: (f32, f32),
}

impl Opening {
    fn arched(&self) -> bool {
        matches!(self.kind, Kind::ArchDoor | Kind::Arch | Kind::Forge)
    }

    fn span(&self) -> f32 {
        (self.x.1 - self.x.0) * 0.5
    }

    fn mid(&self) -> f32 {
        (self.x.0 + self.x.1) * 0.5
    }

    fn top(&self) -> f32 {
        if self.arched() {
            self.y.1 + self.span()
        } else {
            self.y.1
        }
    }

    /// The stretch of the course between `y0` and `y1` left open.
    fn hole(&self, y0: f32, y1: f32) -> Option<(f32, f32)> {
        if y1 <= self.y.0 + 0.05 || y0 >= self.top() - 0.05 {
            return None;
        }
        if !self.arched() || y0 < self.y.1 {
            return Some(self.x);
        }
        let r = self.span();
        let reach = (r * r - (y0 - self.y.1).powi(2)).max(0.0).sqrt();
        Some((self.mid() - reach, self.mid() + reach))
    }
}

/// What fills one bay of a timber frame.
#[derive(Clone, Copy, PartialEq)]
enum Infill {
    Window,
    /// A window with a box of flowers under it.
    Flowers,
    Brace,
    Stud,
}

impl Kit {
    /// A town building of the given plan, built at the origin (see the
    /// module's notes for the frame).
    pub(super) fn building(&mut self, plan: &Plan, wash: Wash, roof: Surface) {
        let keep = (self.style, self.stone);
        self.style = plan.masonry();
        self.stone = house_stone();
        let mirror = self.rng.unit() < 0.5;
        let openings = self.openings(plan, mirror);
        self.ground_floor(plan, &openings);
        let wash = wash.colour();
        for k in 0..plan.uppers {
            self.timber_floor(plan, k, wash);
        }
        self.roof_over(plan, roof, wash);
        self.fittings(plan, &openings, mirror);
        (self.style, self.stone) = keep;
    }

    /// Lays out the ground floor's front: equal slots across it, each
    /// taking a door, a window or part of a wider opening by trade.
    fn openings(&self, plan: &Plan, mirror: bool) -> Vec<Opening> {
        let g = plan.ground;
        let course = plan.masonry().course;
        // Openings start and stop on a course, so no sliver of stone shows.
        let snap = |y: f32| (y / course).round() * course;
        let width = plan.width;
        let slots = ((width - 1.2) / 2.8).round().max(2.0) as usize;
        let slot = (width - 1.2) / slots as f32;
        let centre = |i: usize| 0.6 + slot * (i as f32 + 0.5);
        let door = |c: f32| Opening {
            kind: Kind::Door,
            x: (c - 0.72, c + 0.72),
            y: (0.0, snap(g * 0.7)),
        };
        let window = |c: f32| {
            let half = ((slot - 1.0) * 0.5).clamp(0.45, 0.72);
            Opening {
                kind: Kind::Window,
                x: (c - half, c + half),
                y: (snap(g * 0.34), snap(g * 0.78)),
            }
        };
        let end = if mirror { slots - 1 } else { 0 };
        let mut list = Vec::new();
        match plan.trade {
            Trade::Cottage => {
                // As the lab's inn always was: door left, window right.
                list.push(Opening {
                    kind: Kind::Door,
                    x: (1.15, 2.45),
                    y: (0.0, 2.2),
                });
                list.push(Opening {
                    kind: Kind::Window,
                    x: (width - 3.7, width - 1.7),
                    y: (0.88, 2.2),
                });
            }
            Trade::Townhouse => {
                for i in 0..slots {
                    list.push(if i == end {
                        door(centre(i))
                    } else {
                        window(centre(i))
                    });
                }
            }
            Trade::Tavern => {
                let c = width * 0.5;
                list.push(Opening {
                    kind: Kind::DoubleDoor,
                    x: (c - 1.25, c + 1.25),
                    y: (0.0, snap(g * 0.72)),
                });
                for i in 0..slots {
                    let w = window(centre(i));
                    if w.x.1 < c - 1.9 || w.x.0 > c + 1.9 {
                        list.push(w);
                    }
                }
            }
            Trade::Guildhall => {
                // An arcade, a door under the middle arch.
                let middle = (0..slots)
                    .min_by(|a, b| {
                        (centre(*a) - width * 0.5)
                            .abs()
                            .total_cmp(&(centre(*b) - width * 0.5).abs())
                    })
                    .unwrap_or(0);
                let span = (slot * 0.36).min(1.25);
                for i in 0..slots {
                    let c = centre(i);
                    list.push(Opening {
                        kind: if i == middle {
                            Kind::ArchDoor
                        } else {
                            Kind::Arch
                        },
                        x: (c - span, c + span),
                        y: (0.0, snap(g * 0.52)),
                    });
                }
            }
            Trade::Shop => {
                list.push(door(centre(end)));
                let (first, last) = if mirror {
                    (0, slots - 2)
                } else {
                    (1, slots - 1)
                };
                list.push(Opening {
                    kind: Kind::Counter,
                    x: (
                        centre(first) - slot * 0.5 + 0.35,
                        centre(last) + slot * 0.5 - 0.35,
                    ),
                    y: (snap(0.9), snap(g * 0.72)),
                });
            }
            Trade::Armorer => {
                list.push(door(centre(end)));
                // The forge takes the middle slots, a window any left over.
                let (first, last) = if mirror {
                    (1.min(slots - 2), slots - 2)
                } else {
                    (1, (slots - 2).max(1))
                };
                let (a, b) = (
                    centre(first) - slot * 0.5 + 0.4,
                    centre(last) + slot * 0.5 - 0.4,
                );
                let c = (a + b) * 0.5;
                let span = ((b - a) * 0.5).min(2.1);
                list.push(Opening {
                    kind: Kind::Forge,
                    x: (c - span, c + span),
                    y: (0.0, snap(g * 0.4)),
                });
                for i in 0..slots {
                    if i != end && (i < first || i > last) {
                        list.push(window(centre(i)));
                    }
                }
            }
        }
        list
    }

    fn ground_floor(&mut self, plan: &Plan, openings: &[Opening]) {
        let (width, depth, g) = (plan.width, plan.depth, plan.ground);
        let front = frame(Vec3::ZERO, Vec3::X, Vec3::Y);
        let holes = |y0: f32, y1: f32| openings.iter().filter_map(|o| o.hole(y0, y1)).collect();
        self.courses(Courses {
            frame: front,
            length: width,
            from: 0.0,
            to: g,
            course: self.style.course,
            proud: 0.0,
            widths: self.style.widths,
            bevel: self.style.bevel,
            holes: &holes,
            shade: &|_, y| ground_contact(y),
        });
        let left = frame(Vec3::new(0.0, 0.0, -depth), Vec3::Z, Vec3::Y);
        let right = frame(Vec3::new(width, 0.0, 0.0), Vec3::NEG_Z, Vec3::Y);
        for (side, shared) in [(left, plan.shared[0]), (right, plan.shared[1])] {
            if shared {
                self.plain(side, depth, 0.0, g, Surface::Masonry, Vec3::splat(0.8));
            } else {
                self.stonework(side, depth, 0.0, g, &|_, y| ground_contact(y));
            }
        }
        // Corner stones, long and short in turn, standing a little proud so
        // they never lie in the plane of the faces they tie together.
        let course = self.style.course;
        for (x, sign) in [(0.0, 1.0), (width, -1.0)] {
            let mut y = 0.0;
            let mut long = true;
            while y < g - 0.01 {
                let tall = course.min(g - y);
                let (a, b) = if long { (0.36, 0.22) } else { (0.22, 0.36) };
                let centre = Vec3::new(x + sign * (a - 0.08), y + tall * 0.5, 0.08 - b);
                let half = Vec3::new(a, tall * 0.5 - JOINT, b);
                self.stone(
                    front,
                    centre,
                    half,
                    0.04,
                    ALL,
                    1.05 * ground_contact(y + tall * 0.5),
                );
                y += tall;
                long = !long;
            }
        }
        for opening in openings {
            match opening.kind {
                Kind::Door => self.door(front, opening, 1),
                Kind::DoubleDoor => self.door(front, opening, 2),
                Kind::Window => {
                    let (x, y) = (opening.x, opening.y);
                    self.window(front, x, y, -0.1, true);
                    self.stone(
                        front,
                        Vec3::new(opening.mid(), y.0 - 0.07, 0.03),
                        Vec3::new(opening.span() + 0.14, 0.07, 0.16),
                        0.03,
                        ALL,
                        1.05,
                    );
                }
                Kind::Counter => self.counter(front, opening),
                Kind::Arch | Kind::ArchDoor | Kind::Forge => self.arched(front, opening),
            }
        }
    }

    /// A plain face, for the sides nobody sees: one textured panel.
    fn plain(
        &mut self,
        wall: Affine3A,
        length: f32,
        from: f32,
        to: f32,
        surface: Surface,
        shade: Vec3,
    ) {
        let corners = [
            Vec3::new(0.0, from, -0.02),
            Vec3::new(length, from, -0.02),
            Vec3::new(length, to, -0.02),
            Vec3::new(0.0, to, -0.02),
        ]
        .map(|p| wall.transform_point3(p));
        self.on(surface).panel(
            corners,
            wall.transform_vector3(Vec3::Z),
            (wall.transform_vector3(Vec3::X), Vec3::Y),
            surface.tile(),
            [shade; 4],
        );
    }

    /// A boarded door in a timber frame, of one or two leaves, with a step.
    fn door(&mut self, front: Affine3A, opening: &Opening, leaves: u32) {
        let (d0, d1) = opening.x;
        let dh = opening.y.1;
        let dm = opening.mid();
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
        let leaf = (d1 - d0 - 0.36) / leaves as f32;
        for l in 0..leaves {
            let start = d0 + 0.18 + leaf * l as f32;
            let boards = (leaf / 0.28).round().max(3.0) as u32;
            let board = leaf / boards as f32;
            for i in 0..boards {
                let x = start + (i as f32 + 0.5) * board;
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
            let lm = start + leaf * 0.5;
            for y in [dh * 0.2, dh * 0.76] {
                let local = front * Affine3A::from_translation(Vec3::new(lm, y, -0.08));
                self.on(Surface::Iron).block(
                    Block::new(local, Vec3::new(leaf * 0.5 - 0.08, 0.04, 0.012)).bevel(0.006),
                );
            }
            // The handle, toward the meeting edge.
            let toward = if leaves == 1 || l == 1 {
                start + leaf - 0.22
            } else {
                start + 0.22
            };
            let local = front * Affine3A::from_translation(Vec3::new(toward, dh * 0.45, -0.06));
            self.on(Surface::Iron)
                .block(Block::new(local, Vec3::new(0.035, 0.09, 0.03)).bevel(0.015));
        }
        self.stone(
            front,
            Vec3::new(dm, 0.07, 0.3),
            Vec3::new((d1 - d0) * 0.5 + 0.25, 0.09, 0.32),
            0.04,
            STANDING,
            0.95,
        );
        self.reveal(front, (d0, d1), (0.0, dh), 0.2);
    }

    /// A shop counter: a stone sill, a board, a lintel and goods inside.
    fn counter(&mut self, front: Affine3A, opening: &Opening) {
        let (x0, x1) = opening.x;
        let (sill, head) = opening.y;
        let mid = opening.mid();
        self.reveal(front, opening.x, opening.y, 1.3);
        // The shop's dark back wall.
        let corners = [
            Vec3::new(x0, sill, -1.3),
            Vec3::new(x1, sill, -1.3),
            Vec3::new(x1, head, -1.3),
            Vec3::new(x0, head, -1.3),
        ]
        .map(|p| front.transform_point3(p));
        self.on(Surface::Planks).panel(
            corners,
            front.transform_vector3(Vec3::Z),
            (front.transform_vector3(Vec3::X), Vec3::Y),
            Surface::Planks.tile(),
            [
                Vec3::splat(0.22),
                Vec3::splat(0.22),
                Vec3::splat(0.12),
                Vec3::splat(0.12),
            ],
        );
        self.timber(
            front,
            Vec3::new(mid, head + 0.16, -0.02),
            Vec3::new((x1 - x0) * 0.5 + 0.2, 0.16, 0.14),
            0.78,
        );
        let tint = self.wood_tint() * 1.08;
        let offset = self.uv_offset();
        let board = front * Affine3A::from_translation(Vec3::new(mid, sill + 0.05, -0.2));
        self.on(Surface::Planks).block(
            Block::new(board, Vec3::new((x1 - x0) * 0.5 + 0.08, 0.05, 0.55))
                .bevel(0.02)
                .tint(tint)
                .tile(Surface::Planks.tile(), offset),
        );
        // Posts dividing a wide counter.
        let posts = ((x1 - x0) / 2.6).floor() as u32;
        for i in 1..=posts {
            let x = x0 + (x1 - x0) * i as f32 / (posts + 1) as f32;
            self.timber(
                front,
                Vec3::new(x, (sill + head) * 0.5 + 0.05, -0.06),
                Vec3::new(0.09, (head - sill) * 0.5 - 0.05, 0.1),
                0.8,
            );
        }
        // Goods on the counter: crates and a barrel or two.
        let mut x = x0 + 0.45;
        while x < x1 - 0.5 {
            let size = self.rng.range(0.32, 0.48);
            if self.rng.unit() < 0.3 {
                let base = front.transform_point3(Vec3::new(x, sill + 0.1, -0.25));
                self.barrel(base, size * 0.55, size * 1.2);
            } else {
                let base = front.transform_point3(Vec3::new(x, sill + 0.1, -0.2));
                let turn = self.rng.spread(0.3);
                let frame_turn = front.transform_vector3(Vec3::X);
                let yaw = frame_turn.z.atan2(frame_turn.x);
                self.crate_box(base, size, -yaw + turn);
            }
            x += size + self.rng.range(0.25, 0.6);
        }
    }

    /// A round-arched opening: voussoirs, the reveal and a dark recess, a
    /// door set back in it or a forge glowing at its back.
    fn arched(&mut self, front: Affine3A, opening: &Opening) {
        let (mid, span, spring) = (opening.mid(), opening.span(), opening.y.1);
        let stones = ((PI * span) / 0.42).round().max(7.0) as u32 | 1;
        self.arch_stones(front, mid, span, spring, 0.55, stones);
        let deep = match opening.kind {
            Kind::ArchDoor => 0.7,
            Kind::Forge => 2.2,
            _ => 1.2,
        };
        self.vault(front, mid, span, spring, deep, (0.85, 0.3));
        // The back of the recess.
        let back = |kit: &mut Kit, z: f32, shade: f32| {
            let steps = 16;
            let local = |p: Vec2| front.transform_point3(Vec3::new(p.x, p.y, -z));
            let out = front.transform_vector3(Vec3::Z);
            let axes = (front.transform_vector3(Vec3::X), Vec3::Y);
            let rect = [
                Vec2::new(mid - span, 0.0),
                Vec2::new(mid + span, 0.0),
                Vec2::new(mid + span, spring),
                Vec2::new(mid - span, spring),
            ];
            kit.on(Surface::Masonry).panel(
                rect.map(local),
                out,
                axes,
                Surface::Masonry.tile(),
                [
                    Vec3::splat(shade * 0.7),
                    Vec3::splat(shade * 0.7),
                    Vec3::splat(shade),
                    Vec3::splat(shade),
                ],
            );
            for i in 0..steps {
                let a = PI * i as f32 / steps as f32;
                let b = PI * (i + 1) as f32 / steps as f32;
                let centre = Vec2::new(mid, spring);
                let corners = [
                    centre,
                    centre + Vec2::new(a.cos(), a.sin()) * span,
                    centre + Vec2::new(b.cos(), b.sin()) * span,
                    centre,
                ];
                kit.on(Surface::Masonry).panel(
                    corners.map(local),
                    out,
                    axes,
                    Surface::Masonry.tile(),
                    [Vec3::splat(shade); 4],
                );
            }
        };
        match opening.kind {
            Kind::ArchDoor => {
                back(self, deep, 0.4);
                let set = -deep + 0.06;
                let boards = 8;
                let board = span * 2.0 / boards as f32;
                for i in 0..boards {
                    let x = mid - span + (i as f32 + 0.5) * board;
                    let u = (x - mid) / span;
                    let top = spring + (1.0 - u * u).max(0.0).sqrt() * span - 0.05;
                    let tint = self.wood_tint() * 0.95;
                    let offset = self.uv_offset();
                    let local = front * Affine3A::from_translation(Vec3::new(x, top * 0.5, set));
                    self.on(Surface::Planks).block(
                        Block::new(local, Vec3::new(board * 0.5 - 0.006, top * 0.5, 0.05))
                            .bevel(0.012)
                            .faces(FRONT)
                            .tint(tint)
                            .tile(Surface::Planks.tile(), offset)
                            .shade(0.5, 0.75)
                            .turned(),
                    );
                }
                for band in [spring * 0.25, spring * 0.8] {
                    let local =
                        front * Affine3A::from_translation(Vec3::new(mid, band, set + 0.06));
                    self.on(Surface::Iron)
                        .block(Block::new(local, Vec3::new(span - 0.08, 0.06, 0.014)).bevel(0.008));
                }
            }
            Kind::Arch => back(self, deep, 0.28),
            Kind::Forge => {
                back(self, deep, 0.22);
                // A hearth at the back with coals in it, and a hood.
                let hearth = front * Affine3A::from_translation(Vec3::new(mid, 0.45, -deep + 0.55));
                self.stone(
                    hearth,
                    Vec3::ZERO,
                    Vec3::new(0.95, 0.45, 0.5),
                    0.05,
                    STANDING,
                    0.55,
                );
                // A bed of dark coals, a few embers glowing in it: the glow
                // is one strength for the whole surface, so it is kept to
                // small lumps rather than spread over a face.
                let bed = front * Affine3A::from_translation(Vec3::new(mid, 0.9, -deep + 0.55));
                let coal = tint(palette::NIGHT_2);
                for i in 0..18 {
                    let x = self.rng.range(-0.75, 0.75);
                    let z = self.rng.range(-0.35, 0.35);
                    let size = self.rng.range(0.08, 0.14);
                    let turn = self.rng.range(0.0, PI);
                    let shade = coal * self.rng.range(0.7, 1.3);
                    let local = bed
                        * Affine3A::from_translation(Vec3::new(x, size * 0.4, z))
                        * Affine3A::from_rotation_y(turn);
                    self.on(Surface::Stone).block(
                        Block::new(local, Vec3::new(size, size * 0.6, size * 0.8))
                            .bevel(size * 0.5)
                            .faces(STANDING)
                            .tint(shade),
                    );
                    if i % 3 != 2 {
                        let ember =
                            bed * Affine3A::from_translation(Vec3::new(
                                x + self.rng.spread(0.1),
                                size * 0.55,
                                z + self.rng.spread(0.1),
                            )) * Affine3A::from_rotation_y(turn + 0.8);
                        let glow = self.rng.range(0.05, 0.08);
                        self.on(Surface::Glow).block(
                            Block::new(ember, Vec3::new(glow, glow * 0.6, glow))
                                .bevel(glow * 0.5)
                                .faces(STANDING),
                        );
                    }
                }
                // A smoke-stained stone hood over the hearth and its flue.
                let soot = self.stone * 0.45;
                for (y, half, taper) in [
                    (2.3, Vec3::new(1.0, 0.45, 0.5), -0.35),
                    (3.15, Vec3::new(0.55, 0.4, 0.35), 0.0),
                ] {
                    let local = front * Affine3A::from_translation(Vec3::new(mid, y, -deep + 0.55));
                    let offset = self.uv_offset();
                    self.on(Surface::Stone).block(
                        Block::new(local, half)
                            .bevel(0.04)
                            .tint(soot)
                            .tile(Surface::Stone.tile(), offset)
                            .taper(taper),
                    );
                }
            }
            _ => {}
        }
    }

    /// Timber floor `k`: joists under its jetty, then a frame and plaster
    /// on the front and both sides.
    fn timber_floor(&mut self, plan: &Plan, k: u32, wash: Vec3) {
        let (width, depth) = (plan.width, plan.depth);
        let floor = plan.floor(k);
        let below = plan.front(k);
        let z = plan.front(k + 1);
        if z > below {
            let reach = (z + 0.06 - (below - 0.2)) * 0.5;
            let mut x = 0.2;
            while x < width - 0.1 {
                self.timber(
                    frame(Vec3::ZERO, Vec3::Z, Vec3::Y),
                    Vec3::new(below - 0.2 + reach, floor - 0.32, -x),
                    Vec3::new(reach, 0.1, 0.075),
                    0.7,
                );
                x += 0.62;
            }
        }
        let front = frame(Vec3::new(0.0, 0.0, z), Vec3::X, Vec3::Y);
        let left = frame(Vec3::new(0.0, 0.0, -depth), Vec3::Z, Vec3::Y);
        let right = frame(Vec3::new(width, 0.0, z), Vec3::NEG_Z, Vec3::Y);
        let top = k + 1 == plan.uppers;
        let trade = plan.trade;
        let pattern = move |bay: usize, bays: usize| {
            if bay == 0 || bay == bays - 1 {
                return Infill::Brace;
            }
            match trade {
                Trade::Guildhall => {
                    // Banners hang on the bays a quarter of the way in.
                    let quarter = (bays as f32 * 0.25).round() as usize;
                    if bay == quarter || bay == bays - 1 - quarter {
                        Infill::Stud
                    } else {
                        Infill::Window
                    }
                }
                Trade::Townhouse | Trade::Shop if bay % 2 == 1 => {
                    if top || trade == Trade::Shop {
                        Infill::Window
                    } else {
                        Infill::Flowers
                    }
                }
                _ if bay % 2 == 1 => Infill::Window,
                _ => Infill::Stud,
            }
        };
        let sides = |bay: usize, bays: usize| {
            if bay == 0 || bay == bays - 1 {
                Infill::Brace
            } else if bay % 2 == 1 && bay + 1 < bays - 1 {
                Infill::Window
            } else {
                Infill::Stud
            }
        };
        self.frame_wall(front, width, floor, plan.upper, wash, &pattern);
        for (wall, shared) in [(left, plan.shared[0]), (right, plan.shared[1])] {
            let length = depth + z;
            if shared {
                let shade = wash * 0.85;
                self.plain(
                    wall,
                    length,
                    floor - 0.3,
                    floor + plan.upper,
                    Surface::Plaster,
                    shade,
                );
            } else {
                self.frame_wall(wall, length, floor, plan.upper, wash, &sides);
            }
        }
        if trade == Trade::Guildhall {
            let bays = ((width / 1.6).round() as usize).max(3);
            let quarter = (bays as f32 * 0.25).round() as usize;
            let post = 0.13;
            for bay in [quarter, bays - 1 - quarter] {
                let x = post + (width - 2.0 * post) * (bay as f32 + 0.5) / bays as f32;
                let colour = tint(palette::SKY_3).lerp(tint(palette::SKY_2), 0.5);
                self.banner(
                    front,
                    Vec3::new(x, floor + plan.upper - 0.35, 0.08),
                    0.95,
                    plan.upper * 0.82,
                    colour,
                );
            }
        }
    }

    /// One floor of timber frame and plaster on a face whose outside is at
    /// z = 0: sill, posts, rail, top plate and what fills each bay.
    fn frame_wall(
        &mut self,
        wall: Affine3A,
        length: f32,
        floor: f32,
        height: f32,
        wash: Vec3,
        infill: &dyn Fn(usize, usize) -> Infill,
    ) {
        let eave = floor + height;
        let post = 0.13;
        let tone = |p: Vec3| {
            let world = wall.transform_point3(p);
            let n = cloud(Vec2::new(world.x + world.z, world.y) * 0.35);
            wash * ((0.88 + 0.2 * n) * (0.82 + 0.18 * smooth(0.0, 0.9, eave - p.y)))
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
                Vec3::new(a, floor, -0.03),
                Vec3::new(b, floor, -0.03),
                Vec3::new(b, eave, -0.03),
                Vec3::new(a, eave, -0.03),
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
        let z = 0.04;
        self.batten(
            wall,
            Vec3::new(length * 0.5, floor - 0.15, z - 0.14),
            Vec3::new(length * 0.5 + 0.02, 0.16, 0.14),
            0.78,
        );
        self.batten(
            wall,
            Vec3::new(length * 0.5, eave - 0.13, z - 0.12),
            Vec3::new(length * 0.5 + 0.02, 0.13, 0.12),
            0.78,
        );
        let bays = ((length / 1.6).round() as usize).max(3);
        let posts: Vec<f32> = (0..=bays)
            .map(|i| post + (length - 2.0 * post) * i as f32 / bays as f32)
            .collect();
        for &x in &posts {
            self.batten(
                wall,
                Vec3::new(x, floor + height * 0.5 - 0.13, z - 0.11),
                Vec3::new(post, height * 0.5 - 0.13, 0.11),
                0.8,
            );
        }
        let rail = floor + height * 0.34;
        let glass = (height * 0.46).min(1.45);
        for (bay, pair) in posts.windows(2).enumerate() {
            let (a, b) = (pair[0] + post, pair[1] - post);
            self.batten(
                wall,
                Vec3::new((a + b) * 0.5, rail, z - 0.1),
                Vec3::new((b - a) * 0.5, 0.08, 0.09),
                0.82,
            );
            match infill(bay, bays) {
                Infill::Window | Infill::Flowers => {
                    let top = rail + glass;
                    self.batten(
                        wall,
                        Vec3::new((a + b) * 0.5, top, z - 0.1),
                        Vec3::new((b - a) * 0.5, 0.08, 0.09),
                        0.82,
                    );
                    self.window(wall, (a, b), (rail + 0.08, top - 0.08), z - 0.06, false);
                    if infill(bay, bays) == Infill::Flowers {
                        self.window_box(wall, (a - 0.05, b + 0.05), rail - 0.02);
                    }
                }
                Infill::Brace => {
                    // A brace from the foot of the corner post up to the next.
                    let (low, high) = if bay == 0 { (a, b) } else { (b, a) };
                    let from = Vec2::new(low, rail + 0.08);
                    let to = Vec2::new(high, eave - 0.26);
                    let middle = (from + to) * 0.5;
                    let angle = (to - from).to_angle();
                    let local = wall
                        * Affine3A::from_translation(Vec3::new(middle.x, middle.y, z - 0.1))
                        * Affine3A::from_rotation_z(angle);
                    self.batten(
                        local,
                        Vec3::ZERO,
                        Vec3::new((to - from).length() * 0.5, 0.075, 0.085),
                        0.84,
                    );
                }
                Infill::Stud => {
                    self.batten(
                        wall,
                        Vec3::new((a + b) * 0.5, (rail + eave) * 0.5 - 0.09, z - 0.1),
                        Vec3::new(0.07, (eave - rail) * 0.5 - 0.2, 0.085),
                        0.84,
                    );
                }
            }
        }
    }

    /// A planted box under a window: boards, then leaves and flowers.
    fn window_box(&mut self, wall: Affine3A, x: (f32, f32), y: f32) {
        let paint = self.wood_tint() * (tint(palette::TEAL_2) / tint(palette::WOOD_3));
        let offset = self.uv_offset();
        let mid = (x.0 + x.1) * 0.5;
        let local = wall * Affine3A::from_translation(Vec3::new(mid, y - 0.14, 0.2));
        self.on(Surface::Planks).block(
            Block::new(local, Vec3::new((x.1 - x.0) * 0.5, 0.14, 0.15))
                .bevel(0.02)
                .tint(paint)
                .tile(Surface::Planks.tile(), offset)
                .turned(),
        );
        let leaves = [palette::LEAF_2, palette::LEAF_3, palette::LEAF_4];
        let flowers = [
            palette::EMBER_4,
            palette::GOLD_4,
            palette::EMBER_6,
            palette::SKY_6,
        ];
        let pick = self.rng.range(0.0, flowers.len() as f32) as usize % flowers.len();
        let mut at = x.0 + 0.1;
        while at < x.1 - 0.08 {
            for row in 0..2 {
                let size = self.rng.range(0.08, 0.13);
                let leaf = leaves[(self.rng.unit() * 2.99) as usize];
                let centre = Vec3::new(
                    at + self.rng.spread(0.04),
                    y + 0.02 + size * 0.6 + self.rng.range(0.0, 0.1),
                    0.12 + row as f32 * 0.14 + self.rng.spread(0.03),
                );
                let turn = self.rng.range(0.0, PI);
                let local = wall
                    * Affine3A::from_translation(centre)
                    * Affine3A::from_rotation_y(turn)
                    * Affine3A::from_rotation_x(0.4);
                let shade = tint(leaf) * self.rng.range(0.85, 1.15);
                self.on(Surface::Cloth).block(
                    Block::new(local, Vec3::splat(size))
                        .bevel(size * 0.6)
                        .tint(shade),
                );
                if self.rng.unit() < 0.45 {
                    let flower = if self.rng.unit() < 0.7 {
                        flowers[pick]
                    } else {
                        palette::SAND_8
                    };
                    let bloom = wall
                        * Affine3A::from_translation(centre + Vec3::new(0.0, size * 0.8, 0.05));
                    self.on(Surface::Cloth).block(
                        Block::new(bloom, Vec3::splat(0.05))
                            .bevel(0.04)
                            .tint(tint(flower)),
                    );
                }
            }
            at += 0.13;
        }
    }

    /// The roof over the top floor, and its chimneys.
    fn roof_over(&mut self, plan: &Plan, roof: Surface, wash: Vec3) {
        let (width, depth) = (plan.width, plan.depth);
        let eave = plan.eave();
        let z = plan.front(plan.uppers);
        let pitch = plan.pitch;
        let window = matches!(plan.trade, Trade::Townhouse | Trade::Shop);
        let (at, yaw, length, span) = if plan.across {
            (Vec3::new(width * 0.5, eave, z), FRAC_PI_2, depth + z, width)
        } else {
            (
                Vec3::new(0.0, eave, (z - depth) * 0.5),
                0.0,
                width,
                depth + z,
            )
        };
        // Dormers along a long front roof.
        let dormers = if plan.across || length < 13.0 {
            0
        } else {
            (length / 7.0).floor() as u32
        };
        self.placed(at, yaw, |kit| {
            kit.gabled_roof(length, span, pitch, roof, wash, window);
            for i in 0..dormers {
                let x = length * (i as f32 + 0.5) / dormers as f32;
                kit.dormer(x, span * 0.5, pitch, roof, wash);
            }
        });
        let ridge = plan.height();
        let run = span * 0.5;
        let stacks: Vec<(Vec3, f32, f32)> = match plan.trade {
            Trade::Tavern => vec![
                (
                    Vec3::new(width * 0.18, 0.0, (z - depth) * 0.5 - run * 0.4),
                    ridge + 1.0,
                    0.48,
                ),
                (
                    Vec3::new(width * 0.82, 0.0, (z - depth) * 0.5 - run * 0.4),
                    ridge + 1.0,
                    0.48,
                ),
            ],
            Trade::Armorer => vec![(
                Vec3::new(width * 0.78, 0.0, (z - depth) * 0.5 - run * 0.3),
                ridge + 2.4,
                0.7,
            )],
            Trade::Guildhall => vec![(
                Vec3::new(width * 0.3, 0.0, (z - depth) * 0.5 - run * 0.42),
                ridge + 0.9,
                0.48,
            )],
            _ if plan.across => vec![(
                Vec3::new(width * 0.5 + run * 0.42, 0.0, -depth * 0.55),
                ridge + 0.9,
                0.42,
            )],
            _ => vec![(
                Vec3::new(width * 0.76, 0.0, (z - depth) * 0.5 - run * 0.42),
                ridge + 1.1,
                0.48,
            )],
        };
        for (base, top, half) in stacks {
            self.chimney(base, eave + 0.6, top, half, roof);
        }
    }

    /// A gabled roof in its own frame: the ridge runs along +x from 0 to
    /// `length` at the middle of `span`, the eaves at y = 0. Both ends get a
    /// plastered, timbered gable; `window` puts a small window in each.
    fn gabled_roof(
        &mut self,
        length: f32,
        span: f32,
        pitch: f32,
        roof: Surface,
        wash: Vec3,
        window: bool,
    ) {
        let over = 0.55;
        let gable = 0.5;
        let run = span * 0.5;
        let rise = run * pitch.tan();
        let slope = (run + over) / pitch.cos();
        let seed = self.rng.range(0.0, 40.0);
        for side in [1.0, -1.0] {
            let down = Vec3::new(0.0, -pitch.sin(), side * pitch.cos());
            let out = Vec3::new(0.0, pitch.cos(), side * pitch.sin());
            let top = Vec3::new(-gable, rise, 0.0) + out * 0.1;
            let along = Vec3::X * (length + 2.0 * gable);
            let tiles = move |p: Vec3| {
                let n = cloud(Vec2::new(p.x * 0.5 + seed, p.y * 0.8 + p.z * 0.3));
                Vec3::splat(0.84 + 0.3 * n)
            };
            self.on(roof)
                .sheet(top, along, down * slope, out, 0.9, roof.tile(), &tiles);
            let under = Vec3::new(-gable, rise, 0.0) - out * 0.02;
            self.on(Surface::Planks).sheet(
                under,
                along,
                down * slope,
                -out,
                4.0,
                Surface::Planks.tile(),
                &|_| Vec3::splat(0.42),
            );
            let eaves = frame(top + down * slope + along * 0.5 - out * 0.06, Vec3::X, out);
            self.timber(
                eaves,
                Vec3::ZERO,
                Vec3::new(length * 0.5 + gable, 0.07, 0.03),
                0.7,
            );
            let mut x = 0.3;
            while x < length {
                let local = frame(
                    Vec3::new(x, rise, 0.0) + down * (slope - 0.42) - out * 0.1,
                    down,
                    out,
                );
                self.timber(local, Vec3::ZERO, Vec3::new(0.4, 0.07, 0.05), 0.72);
                x += 0.7;
            }
            for x in [-gable, length + gable] {
                let local = frame(
                    Vec3::new(x, rise, 0.0) + down * slope * 0.5 + out * 0.02,
                    down,
                    out,
                );
                self.timber(local, Vec3::ZERO, Vec3::new(slope * 0.5, 0.12, 0.035), 0.7);
            }
        }
        let ridge = frame(Vec3::new(length * 0.5, rise + 0.12, 0.0), Vec3::X, Vec3::Y);
        let mut x = -length * 0.5 - gable;
        while x < length * 0.5 + gable - 0.01 {
            let shade = Vec3::splat(0.78 + self.rng.spread(0.1));
            let offset = self.uv_offset();
            let local = ridge * Affine3A::from_translation(Vec3::new(x + 0.21, 0.0, 0.0));
            self.on(roof).block(
                Block::new(local, Vec3::new(0.2, 0.09, 0.17))
                    .bevel(0.07)
                    .faces(STANDING)
                    .tint(shade)
                    .tile(roof.tile(), offset),
            );
            x += 0.42;
        }
        // Gable ends: x runs across the span, the outside along the ridge.
        let ends = [
            frame(Vec3::new(0.0, 0.0, -run), Vec3::Z, Vec3::Y),
            frame(Vec3::new(length, 0.0, run), Vec3::NEG_Z, Vec3::Y),
        ];
        for wall in ends {
            let peak = Vec3::new(run, rise, -0.03);
            let corners = [
                Vec3::new(0.0, 0.0, -0.03),
                Vec3::new(span, 0.0, -0.03),
                peak,
                peak,
            ];
            let shades = [0.95, 0.95, 0.88, 0.88].map(|v| wash * v);
            let axes = (wall.transform_vector3(Vec3::X), Vec3::Y);
            self.on(Surface::Plaster).panel(
                corners.map(|p| wall.transform_point3(p)),
                wall.transform_vector3(Vec3::Z),
                axes,
                Surface::Plaster.tile(),
                shades,
            );
            // A tie beam along the foot of the gable.
            self.batten(
                wall,
                Vec3::new(run, 0.1, -0.06),
                Vec3::new(run, 0.1, 0.1),
                0.8,
            );
            let collar = rise * 0.42;
            let king_from = if window { collar + 0.1 } else { 0.0 };
            self.batten(
                wall,
                Vec3::new(run, (king_from + rise) * 0.5 - 0.1, -0.06),
                Vec3::new(0.11, (rise - king_from) * 0.5 - 0.2, 0.1),
                0.8,
            );
            self.batten(
                wall,
                Vec3::new(run, collar, -0.07),
                Vec3::new(run * (1.0 - 0.42) - 0.05, 0.085, 0.09),
                0.82,
            );
            for side in [-1.0, 1.0] {
                let from = Vec2::new(run + side * span * 0.26, 0.2);
                let to = Vec2::new(run + side * (if window { 0.9 } else { 0.2 }), collar);
                let middle = (from + to) * 0.5;
                let local = wall
                    * Affine3A::from_translation(Vec3::new(middle.x, middle.y, -0.07))
                    * Affine3A::from_rotation_z((to - from).to_angle());
                self.batten(
                    local,
                    Vec3::ZERO,
                    Vec3::new((to - from).length() * 0.5, 0.07, 0.08),
                    0.84,
                );
            }
            if window {
                let half = 0.55;
                let (y0, y1) = (0.45, collar - 0.15);
                if y1 - y0 > 0.6 {
                    for x in [run - half - 0.08, run + half + 0.08] {
                        self.batten(
                            wall,
                            Vec3::new(x, (y0 + y1) * 0.5, -0.06),
                            Vec3::new(0.08, (y1 - y0) * 0.5 + 0.08, 0.09),
                            0.8,
                        );
                    }
                    self.window(wall, (run - half, run + half), (y0, y1), -0.02, false);
                }
            }
        }
    }

    /// A gabled dormer on the +z slope of a roof built by
    /// [`Self::gabled_roof`], centred at `x` along the ridge.
    fn dormer(&mut self, x: f32, run: f32, pitch: f32, roof: Surface, wash: Vec3) {
        let tan = pitch.tan();
        let rise = run * tan;
        let half = 0.85;
        let tall = 1.55;
        // The front stands where the roof is a little under half its rise.
        let z = run * 0.55;
        let y0 = rise - z * tan;
        let eave = y0 + tall;
        let ridge = eave + half;
        if ridge > rise - 0.15 {
            return;
        }
        let front = frame(Vec3::new(x - half, 0.0, z), Vec3::X, Vec3::Y);
        let shade = |v: f32| wash * v;
        // Front wall and its gable, plastered.
        let out = Vec3::Z;
        let axes = (Vec3::X, Vec3::Y);
        let face = [
            Vec3::new(x - half, y0 - 0.3, z),
            Vec3::new(x + half, y0 - 0.3, z),
            Vec3::new(x + half, eave, z),
            Vec3::new(x - half, eave, z),
        ];
        self.on(Surface::Plaster)
            .panel(face, out, axes, Surface::Plaster.tile(), [shade(0.9); 4]);
        let peak = Vec3::new(x, ridge, z);
        self.on(Surface::Plaster).panel(
            [
                Vec3::new(x - half, eave, z),
                Vec3::new(x + half, eave, z),
                peak,
                peak,
            ],
            out,
            axes,
            Surface::Plaster.tile(),
            [shade(0.85); 4],
        );
        // Cheeks down to the roof.
        let back = (rise - eave) / tan;
        for side in [-1.0, 1.0] {
            let sx = x + side * half;
            let corners = [
                Vec3::new(sx, y0 - 0.3, z),
                Vec3::new(sx, eave, z),
                Vec3::new(sx, eave, back),
                Vec3::new(sx, eave, back),
            ];
            self.on(Surface::Plaster).panel(
                corners,
                Vec3::X * side,
                (Vec3::Z, Vec3::Y),
                Surface::Plaster.tile(),
                [shade(0.8); 4],
            );
        }
        // Frame and window.
        for (cx, cy, hx, hy) in [
            (
                0.08,
                (y0 + eave) * 0.5 - 0.15,
                0.08,
                (eave - y0) * 0.5 + 0.15,
            ),
            (
                half * 2.0 - 0.08,
                (y0 + eave) * 0.5 - 0.15,
                0.08,
                (eave - y0) * 0.5 + 0.15,
            ),
            (half, eave - 0.08, half, 0.08),
            (half, y0 + 0.1, half, 0.08),
        ] {
            self.batten(
                front,
                Vec3::new(cx, cy, -0.06),
                Vec3::new(hx, hy, 0.09),
                0.8,
            );
        }
        // The glass stands just proud of the plaster, inside the frame.
        self.window(
            front,
            (0.25, half * 2.0 - 0.25),
            (y0 + 0.28, eave - 0.24),
            0.01,
            false,
        );
        // The dormer's own little roof, running back into the main one.
        let over = 0.25;
        let slope = (half + over) * std::f32::consts::SQRT_2;
        let length = z + 0.3 - (rise - ridge) / tan + 0.2;
        for side in [-1.0, 1.0] {
            let down = Vec3::new(side, -1.0, 0.0).normalize();
            let out = Vec3::new(side, 1.0, 0.0).normalize();
            let top = Vec3::new(x, ridge + 0.08, z + 0.3);
            self.on(roof).sheet(
                top,
                Vec3::NEG_Z * length,
                down * slope,
                out,
                0.9,
                roof.tile(),
                &|_| Vec3::splat(0.9),
            );
            self.on(Surface::Planks).sheet(
                top - out * 0.03,
                Vec3::NEG_Z * length,
                down * slope,
                -out,
                4.0,
                Surface::Planks.tile(),
                &|_| Vec3::splat(0.4),
            );
            let barge = frame(top + down * slope * 0.5 + Vec3::Z * 0.02, down, Vec3::Z);
            self.timber(barge, Vec3::ZERO, Vec3::new(slope * 0.5, 0.035, 0.1), 0.7);
        }
    }

    /// A stone chimney stack from `from` to `top`, `half` across.
    fn chimney(&mut self, base: Vec3, from: f32, top: f32, half: f32, roof: Surface) {
        let mut y = from;
        let mut turned = false;
        while y < top - 0.01 {
            let local = frame(
                base + Vec3::Y * (y + 0.15),
                if turned { Vec3::Z } else { Vec3::X },
                Vec3::Y,
            );
            for side in [-1.0, 1.0] {
                self.stone(
                    local,
                    Vec3::new(0.0, 0.0, side * half * 0.5),
                    Vec3::new(half, 0.15 - 0.008, half * 0.5 - 0.008),
                    0.03,
                    ALL,
                    0.92,
                );
            }
            y += 0.3;
            turned = !turned;
        }
        let keep = (self.style, self.stone);
        self.style = RAMPART;
        self.stone = rampart_stone();
        let cap = frame(base + Vec3::Y * (top + 0.07), Vec3::X, Vec3::Y);
        self.stone(
            cap,
            Vec3::ZERO,
            Vec3::new(half + 0.1, 0.08, half + 0.1),
            0.04,
            ALL,
            1.0,
        );
        (self.style, self.stone) = keep;
        let pots = if half > 0.6 { 3 } else { 2 };
        for i in 0..pots {
            let side = (i as f32 - (pots - 1) as f32 * 0.5) * half * 0.9;
            self.on(roof).lathe(
                base + Vec3::new(side, top + 0.15, 0.0),
                &[(0.15, 0.0), (0.12, 0.42), (0.14, 0.46), (0.1, 0.46)],
                12,
                roof.tile(),
                false,
                &|_, _| Vec3::splat(0.8),
            );
        }
    }

    /// What a trade hangs on its front or sets at its door.
    fn fittings(&mut self, plan: &Plan, openings: &[Opening], mirror: bool) {
        let front = frame(Vec3::ZERO, Vec3::X, Vec3::Y);
        let g = plan.ground;
        match plan.trade {
            Trade::Tavern => {
                let door = openings
                    .iter()
                    .find(|o| o.kind == Kind::DoubleDoor)
                    .copied();
                if let Some(door) = door {
                    let x = door.x.1 + 1.1;
                    self.sign(front, x, g - 0.35);
                    // Barrels by the door.
                    let by = door.x.0 - 0.75;
                    self.barrel(Vec3::new(by, 0.0, 0.55), 0.42, 1.02);
                    self.barrel(Vec3::new(by - 0.95, 0.0, 0.5), 0.4, 0.98);
                    self.barrel(Vec3::new(by - 0.45, 0.0, 1.25), 0.36, 0.86);
                }
            }
            Trade::Shop => {
                if let Some(counter) = openings.iter().find(|o| o.kind == Kind::Counter) {
                    let colours = [palette::EMBER_3, palette::TEAL_3, palette::GOLD_3];
                    let colour = colours[(self.rng.unit() * 2.99) as usize];
                    self.awning(
                        front,
                        (counter.x.0 - 0.3, counter.x.1 + 0.3),
                        counter.y.1 + 0.55,
                        colour,
                    );
                    let x = if mirror {
                        counter.x.0 + 0.6
                    } else {
                        counter.x.1 - 0.6
                    };
                    self.crate_box(Vec3::new(x, 0.0, 0.75), 0.7, 0.2);
                    self.crate_box(Vec3::new(x - 0.2, 0.7, 0.8), 0.5, -0.3);
                }
            }
            Trade::Armorer => {
                if let Some(forge) = openings.iter().find(|o| o.kind == Kind::Forge) {
                    let crown = forge.top();
                    for side in [-1.0, 1.0] {
                        let x = forge.mid() + side * (forge.span() + 1.05);
                        if x > 0.8 && x < plan.width - 0.8 {
                            let colour = if side < 0.0 {
                                palette::EMBER_2
                            } else {
                                palette::SKY_2
                            };
                            self.shield(front, Vec3::new(x, crown - 0.5, 0.06), 0.55, colour);
                        }
                    }
                    self.anvil(Vec3::new(forge.mid() + 0.4, 0.0, 0.85));
                }
            }
            _ => {}
        }
    }

    /// A hanging sign on an iron bracket, `x` along the front at height `y`:
    /// a painted board with a gilt tankard on each side.
    fn sign(&mut self, front: Affine3A, x: f32, y: f32) {
        let reach = 1.8;
        let iron = |kit: &mut Kit, centre: Vec3, half: Vec3| {
            let local = front * Affine3A::from_translation(centre);
            kit.on(Surface::Iron)
                .block(Block::new(local, half).bevel(0.012));
        };
        iron(
            self,
            Vec3::new(x, y, reach * 0.5),
            Vec3::new(0.035, 0.035, reach * 0.5),
        );
        iron(
            self,
            Vec3::new(x, y - 0.06, 0.05),
            Vec3::new(0.12, 0.2, 0.04),
        );
        // A diagonal stay under the arm.
        let stay = front
            * Affine3A::from_translation(Vec3::new(x, y - 0.32, reach * 0.3))
            * Affine3A::from_rotation_x(-0.62);
        self.on(Surface::Iron)
            .block(Block::new(stay, Vec3::new(0.025, 0.025, reach * 0.36)).bevel(0.01));
        // The board hangs under the arm, its faces looking along the front.
        let (w, h) = (0.66, 0.5);
        let middle = reach - 0.1 - w;
        for z in [middle - w * 0.8, middle + w * 0.8] {
            iron(
                self,
                Vec3::new(x, y - 0.1, z),
                Vec3::new(0.012, 0.09, 0.012),
            );
        }
        let board = front
            * Affine3A::from_translation(Vec3::new(x, y - 0.22 - h, middle))
            * Affine3A::from_rotation_y(FRAC_PI_2);
        let paint = tint(palette::EMBER_2) / tint(palette::WOOD_3);
        self.on(Surface::Planks).block(
            Block::new(board, Vec3::new(w, h, 0.04))
                .bevel(0.02)
                .tint(paint)
                .tile(Surface::Planks.tile(), Vec2::ZERO)
                .turned(),
        );
        let gold = tint(palette::GOLD_3) / tint(palette::NIGHT_7);
        for (cx, cy, hx, hy) in [
            (0.0, h + 0.03, w + 0.03, 0.03),
            (0.0, -h - 0.03, w + 0.03, 0.03),
        ] {
            let local = board * Affine3A::from_translation(Vec3::new(cx, cy, 0.0));
            self.on(Surface::Iron).block(
                Block::new(local, Vec3::new(hx, hy, 0.05))
                    .bevel(0.015)
                    .tint(gold),
            );
        }
        for side in [-1.0, 1.0] {
            let local = board * Affine3A::from_translation(Vec3::new(side * (w + 0.03), 0.0, 0.0));
            self.on(Surface::Iron).block(
                Block::new(local, Vec3::new(0.03, h + 0.06, 0.05))
                    .bevel(0.015)
                    .tint(gold),
            );
            // The tankard: body, rim, foot and handle, raised on the board.
            let face =
                |p: Vec3| board * Affine3A::from_translation(Vec3::new(p.x, p.y, side * p.z));
            for (centre, half) in [
                (Vec3::new(-0.06, -0.02, 0.06), Vec3::new(0.17, 0.22, 0.025)),
                (Vec3::new(-0.06, 0.23, 0.07), Vec3::new(0.2, 0.04, 0.03)),
                (Vec3::new(-0.06, -0.26, 0.07), Vec3::new(0.2, 0.035, 0.03)),
                (Vec3::new(0.19, 0.1, 0.06), Vec3::new(0.09, 0.03, 0.025)),
                (Vec3::new(0.25, -0.02, 0.06), Vec3::new(0.03, 0.12, 0.025)),
                (Vec3::new(0.19, -0.13, 0.06), Vec3::new(0.09, 0.03, 0.025)),
            ] {
                self.on(Surface::Iron)
                    .block(Block::new(face(centre), half).bevel(0.012).tint(gold));
            }
        }
    }

    /// A striped awning on two iron stays, its top edge at height `y`.
    fn awning(&mut self, front: Affine3A, x: (f32, f32), y: f32, colour: palette::Swatch) {
        let reach = 1.5;
        let drop = 0.6;
        let stripes = ((x.1 - x.0) / 0.42).round().max(4.0) as u32;
        let width = (x.1 - x.0) / stripes as f32;
        let colours = [tint(colour), tint(palette::SAND_8)];
        for i in 0..stripes {
            let (a, b) = (x.0 + width * i as f32, x.0 + width * (i + 1) as f32);
            let c = colours[i as usize % 2];
            let sag = 0.05;
            let rows = 4;
            for r in 0..rows {
                let t0 = r as f32 / rows as f32;
                let t1 = (r + 1) as f32 / rows as f32;
                let at = |x: f32, t: f32| {
                    let middle = 1.0 - ((x - (a + b) * 0.5) / (b - a) * 2.0).powi(2);
                    Vec3::new(
                        x,
                        y - drop * t - sag * (PI * t).sin() * (0.6 + 0.4 * middle),
                        reach * t,
                    )
                };
                let corners = [at(a, t0), at(b, t0), at(b, t1), at(a, t1)];
                let world = corners.map(|p| front.transform_point3(p));
                let normal = (world[1] - world[0]).cross(world[3] - world[0]).normalize();
                let shade = c * (0.95 - 0.15 * t0);
                for face in [normal, -normal] {
                    self.on(Surface::Cloth).panel(
                        world,
                        face,
                        (front.transform_vector3(Vec3::X), Vec3::Y),
                        1.0,
                        [shade, shade, shade * 0.95, shade * 0.95],
                    );
                }
            }
            // A scalloped valance along the front edge.
            let edge = |x: f32, down: f32| {
                front.transform_point3(Vec3::new(x, y - drop - down, reach + 0.01))
            };
            let m = (a + b) * 0.5;
            let corners = [edge(a, 0.0), edge(b, 0.0), edge(b, 0.22), edge(m, 0.34)];
            let corners2 = [edge(a, 0.0), edge(m, 0.34), edge(a, 0.22), edge(a, 0.22)];
            for quad in [corners, corners2] {
                let out = front.transform_vector3(Vec3::Z);
                for face in [out, -out] {
                    self.on(Surface::Cloth).panel(
                        quad,
                        face,
                        (front.transform_vector3(Vec3::X), Vec3::Y),
                        1.0,
                        [c * 0.85; 4],
                    );
                }
            }
        }
        for xs in [x.0 + 0.1, x.1 - 0.1] {
            let from = Vec3::new(xs, y - drop - 0.9, 0.02);
            let to = Vec3::new(xs, y - drop, reach);
            let middle = (from + to) * 0.5;
            let dir = to - from;
            let local = frame(
                front.transform_point3(middle),
                front.transform_vector3(dir),
                front
                    .transform_vector3(Vec3::X)
                    .cross(front.transform_vector3(dir))
                    .normalize(),
            );
            self.on(Surface::Iron)
                .block(Block::new(local, Vec3::new(dir.length() * 0.5, 0.022, 0.022)).bevel(0.01));
        }
        // The roller box the awning comes out of.
        self.timber(
            front,
            Vec3::new((x.0 + x.1) * 0.5, y + 0.06, 0.1),
            Vec3::new((x.1 - x.0) * 0.5 + 0.08, 0.1, 0.12),
            0.75,
        );
    }

    /// A round shield on the wall: painted boards, an iron rim and boss.
    fn shield(&mut self, front: Affine3A, centre: Vec3, radius: f32, colour: palette::Swatch) {
        let paint = tint(colour) / tint(palette::WOOD_3);
        let place =
            front * Affine3A::from_translation(centre) * Affine3A::from_rotation_x(FRAC_PI_2);
        let gold = tint(palette::GOLD_3) / tint(palette::NIGHT_7);
        self.placed_by(place, |kit| {
            kit.on(Surface::Planks).lathe(
                Vec3::ZERO,
                &[
                    (radius, 0.0),
                    (radius, 0.04),
                    (radius * 0.7, 0.08),
                    (0.0, 0.1),
                ],
                28,
                Surface::Planks.tile(),
                true,
                &|_, _| paint,
            );
            kit.on(Surface::Iron).lathe(
                Vec3::ZERO,
                &[
                    (radius + 0.025, 0.0),
                    (radius + 0.03, 0.05),
                    (radius - 0.04, 0.07),
                ],
                28,
                Surface::Iron.tile(),
                false,
                &|_, _| gold,
            );
            kit.on(Surface::Iron).lathe(
                Vec3::Y * 0.08,
                &[(0.15, 0.0), (0.13, 0.07), (0.06, 0.12), (0.0, 0.13)],
                16,
                Surface::Iron.tile(),
                false,
                &|_, _| Vec3::ONE,
            );
        });
        // Two spears crossed behind it.
        for side in [-1.0, 1.0] {
            let local = front
                * Affine3A::from_translation(centre + Vec3::new(0.0, 0.0, -0.03))
                * Affine3A::from_rotation_z(side * 0.7);
            self.timber(
                local,
                Vec3::ZERO,
                Vec3::new(0.035, radius * 2.2, 0.035),
                0.9,
            );
            let head = local * Affine3A::from_translation(Vec3::new(0.0, radius * 2.2 + 0.18, 0.0));
            self.on(Surface::Iron).block(
                Block::new(head, Vec3::new(0.06, 0.2, 0.02))
                    .bevel(0.02)
                    .taper(-0.8),
            );
        }
    }

    /// An anvil on an oak stump.
    fn anvil(&mut self, base: Vec3) {
        let tint = self.wood_tint() * 0.9;
        self.on(Surface::Planks).lathe(
            base,
            &[(0.32, 0.0), (0.3, 0.5), (0.0, 0.5)],
            14,
            Surface::Planks.tile(),
            true,
            &|_, y| tint * (0.7 + 0.3 * smooth(0.0, 0.3, y)),
        );
        let iron = |kit: &mut Kit, centre: Vec3, half: Vec3| {
            kit.on(Surface::Iron)
                .block(Block::new(Affine3A::from_translation(base + centre), half).bevel(0.02));
        };
        iron(self, Vec3::new(0.0, 0.56, 0.0), Vec3::new(0.18, 0.06, 0.13));
        iron(self, Vec3::new(0.0, 0.68, 0.0), Vec3::new(0.09, 0.07, 0.08));
        iron(self, Vec3::new(0.02, 0.81, 0.0), Vec3::new(0.26, 0.06, 0.1));
        let horn = Affine3A::from_translation(base + Vec3::new(-0.33, 0.81, 0.0))
            * Affine3A::from_rotation_z(FRAC_PI_2);
        self.on(Surface::Iron).block(
            Block::new(horn, Vec3::new(0.06, 0.1, 0.06))
                .bevel(0.03)
                .taper(-0.7),
        );
    }

    /// A square bell tower `size` across, its belfry's cornice at `height`,
    /// built with its front face along +x from the origin like a building.
    pub(super) fn belfry(&mut self, size: f32, height: f32, roof: Surface) {
        let keep = (self.style, self.stone);
        self.style = RAMPART;
        self.stone = house_stone();
        let s = size;
        let stage = height - 5.2;
        let faces = [
            frame(Vec3::ZERO, Vec3::X, Vec3::Y),
            frame(Vec3::new(s, 0.0, 0.0), Vec3::NEG_Z, Vec3::Y),
            frame(Vec3::new(s, 0.0, -s), Vec3::NEG_X, Vec3::Y),
            frame(Vec3::new(0.0, 0.0, -s), Vec3::Z, Vec3::Y),
        ];
        let mid = (s - 0.3) * 0.5;
        let span = (s * 0.2).min(1.15);
        let sill = stage + 0.6;
        let spring = stage + 2.4;
        let belfry = Opening {
            kind: Kind::Arch,
            x: (mid - span, mid + span),
            y: (sill, spring),
        };
        let slit = Opening {
            kind: Kind::Arch,
            x: (mid - 0.3, mid + 0.3),
            y: (stage * 0.42, stage * 0.42 + 1.4),
        };
        for (i, face) in faces.into_iter().enumerate() {
            let front = i == 0;
            let holes = |y0: f32, y1: f32| {
                let mut list: Vec<(f32, f32)> = belfry.hole(y0, y1).into_iter().collect();
                if front {
                    list.extend(slit.hole(y0, y1));
                }
                list
            };
            // Each face stops a stone's depth short of the next corner,
            // whose face's first stone turns it.
            let foot = self.plinth(face, s - 0.3, &|_, _| Vec::new());
            self.courses(Courses {
                frame: face,
                length: s - 0.3,
                from: foot,
                to: height,
                course: self.style.course,
                proud: 0.0,
                widths: self.style.widths,
                bevel: self.style.bevel,
                holes: &holes,
                shade: &|_, y| 0.82 + 0.18 * smooth(0.0, 1.4, height - y),
            });
            // Bands at the belfry's foot and under the cornice.
            for (from, to) in [(stage - 0.3, stage), (height, height + 0.3)] {
                self.courses(Courses {
                    frame: face,
                    length: s - 0.3,
                    from,
                    to,
                    course: 0.3,
                    proud: 0.14,
                    widths: (1.2, 2.0),
                    bevel: (0.06, 0.075),
                    holes: &|_, _| Vec::new(),
                    shade: &|_, _| 1.0,
                });
            }
            self.arch_stones(face, mid, span, spring, 0.6, 11);
            self.vault_from(face, mid, span, spring, sill, 0.42, (0.85, 0.55));
            // The sill the arch stands on.
            self.stone(
                face,
                Vec3::new(mid, sill - 0.08, 0.02),
                Vec3::new(span + 0.2, 0.08, 0.22),
                0.03,
                ALL,
                1.05,
            );
            // Inside: the wall's back, dark, round the opening.
            let lining = |kit: &mut Kit, quad: [Vec2; 4]| {
                let inward = face.transform_vector3(Vec3::NEG_Z);
                let corners = quad.map(|p| face.transform_point3(Vec3::new(p.x, p.y, -0.42)));
                kit.on(Surface::Masonry).panel(
                    corners,
                    inward,
                    (face.transform_vector3(Vec3::X), Vec3::Y),
                    Surface::Masonry.tile(),
                    [Vec3::splat(0.32); 4],
                );
            };
            let crown = spring + span;
            let top = height + 0.3;
            for quad in [
                [
                    Vec2::new(0.0, sill),
                    Vec2::new(mid - span, sill),
                    Vec2::new(mid - span, top),
                    Vec2::new(0.0, top),
                ],
                [
                    Vec2::new(mid + span, sill),
                    Vec2::new(s, sill),
                    Vec2::new(s, top),
                    Vec2::new(mid + span, top),
                ],
                [
                    Vec2::new(mid - span, crown),
                    Vec2::new(mid + span, crown),
                    Vec2::new(mid + span, top),
                    Vec2::new(mid - span, top),
                ],
            ] {
                lining(self, quad);
            }
            let steps = 10;
            for side in [-1.0, 1.0] {
                for k in 0..steps {
                    let a = FRAC_PI_2 * k as f32 / steps as f32;
                    let b = FRAC_PI_2 * (k + 1) as f32 / steps as f32;
                    let p =
                        |t: f32| Vec2::new(mid + side * span * t.cos(), spring + span * t.sin());
                    lining(
                        self,
                        [
                            p(a),
                            p(b),
                            Vec2::new(p(b).x, crown),
                            Vec2::new(p(a).x, crown),
                        ],
                    );
                }
            }
        }
        // Corner stones over every corner, proud of both faces.
        for (i, face) in faces.into_iter().enumerate() {
            let mut y = 0.0;
            let mut long = i % 2 == 0;
            while y < height - 0.01 {
                let tall = self.style.course.min(height - y);
                let (a, b) = if long { (0.42, 0.26) } else { (0.26, 0.42) };
                let centre = Vec3::new(a - 0.1 - 0.0, y + tall * 0.5, 0.1 - b);
                let shade = ground_contact(y + tall * 0.5);
                self.stone(
                    face,
                    centre,
                    Vec3::new(a, tall * 0.5 - JOINT, b),
                    0.045,
                    ALL,
                    shade,
                );
                y += tall;
                long = !long;
            }
        }
        // The belfry's floor and ceiling, the bell and its beam.
        let inner = Vec3::new(s * 0.5, 0.0, -s * 0.5);
        let floor = Affine3A::from_translation(inner + Vec3::Y * (sill - 0.12));
        self.on(Surface::Planks).block(
            Block::new(floor, Vec3::new(s * 0.5 - 0.3, 0.1, s * 0.5 - 0.3))
                .faces(PY)
                .tint(Vec3::splat(0.5))
                .tile(Surface::Planks.tile(), Vec2::ZERO),
        );
        let ceiling = Affine3A::from_translation(inner + Vec3::Y * (height + 0.2));
        self.on(Surface::Planks).block(
            Block::new(ceiling, Vec3::new(s * 0.5 - 0.3, 0.1, s * 0.5 - 0.3))
                .faces(NY)
                .tint(Vec3::splat(0.3))
                .tile(Surface::Planks.tile(), Vec2::ZERO),
        );
        let beam_y = spring + span - 0.25;
        self.timber(
            frame(inner + Vec3::Y * beam_y, Vec3::X, Vec3::Y),
            Vec3::ZERO,
            Vec3::new(s * 0.5 - 0.3, 0.16, 0.16),
            0.6,
        );
        let bronze = tint(palette::GOLD_2) / tint(palette::NIGHT_7);
        let bell = 1.0;
        self.on(Surface::Iron).lathe(
            inner + Vec3::Y * (beam_y - 0.16 - 1.55 * bell),
            &[
                (0.82 * bell, 0.0),
                (0.78 * bell, 0.1 * bell),
                (0.6 * bell, 0.32 * bell),
                (0.47 * bell, 0.85 * bell),
                (0.45 * bell, 1.3 * bell),
                (0.3 * bell, 1.5 * bell),
                (0.0, 1.55 * bell),
            ],
            24,
            Surface::Iron.tile(),
            false,
            &|_, y| bronze * (0.75 + 0.25 * smooth(0.0, 1.0, y)),
        );
        // The clock below the belfry.
        let clock_y = stage - 1.7;
        let face = frame(Vec3::new(mid, clock_y, 0.12), Vec3::X, Vec3::Y);
        let gold = tint(palette::GOLD_3) / tint(palette::NIGHT_7);
        let dial = tint(palette::SAND_8) / tint(palette::SAND_8);
        self.placed_by(face * Affine3A::from_rotation_x(FRAC_PI_2), |kit| {
            kit.on(Surface::Plaster).lathe(
                Vec3::ZERO,
                &[(1.05, 0.0), (1.05, 0.06), (0.0, 0.08)],
                32,
                Surface::Plaster.tile(),
                false,
                &|_, _| dial,
            );
            kit.on(Surface::Iron).lathe(
                Vec3::ZERO,
                &[(1.2, 0.0), (1.2, 0.1), (1.04, 0.12), (1.04, 0.06)],
                32,
                Surface::Iron.tile(),
                false,
                &|_, _| gold,
            );
        });
        for hour in 0..12 {
            let angle = hour as f32 / 12.0 * std::f32::consts::TAU;
            let at = Vec3::new(angle.sin() * 0.85, angle.cos() * 0.85, 0.1);
            let local = face * Affine3A::from_translation(at) * Affine3A::from_rotation_z(-angle);
            let long = hour % 3 == 0;
            self.on(Surface::Iron).block(
                Block::new(
                    local,
                    Vec3::new(0.035, if long { 0.12 } else { 0.07 }, 0.02),
                )
                .bevel(0.01)
                .tint(Vec3::splat(0.4)),
            );
        }
        for (angle, length) in [(0.9, 0.5), (-0.5, 0.75)] {
            let local = face
                * Affine3A::from_rotation_z(angle)
                * Affine3A::from_translation(Vec3::new(0.0, length * 0.5, 0.13));
            self.on(Surface::Iron).block(
                Block::new(local, Vec3::new(0.04, length * 0.5, 0.015))
                    .bevel(0.01)
                    .tint(Vec3::splat(0.4)),
            );
        }
        // Corbels under the eaves, then a steep slate spire.
        let corbels = ((s - 0.3) / 1.1).round().max(2.0) as u32;
        for face in faces {
            for i in 0..corbels {
                let x = (i as f32 + 0.5) * (s - 0.3) / corbels as f32;
                self.stone(
                    face,
                    Vec3::new(x, height + 0.42, 0.2),
                    Vec3::new(0.17, 0.13, 0.2),
                    0.04,
                    ALL,
                    0.86,
                );
            }
        }
        let eave = height + 0.6;
        let reach = s * 0.5 + 0.55;
        let apex = eave + s * 1.35;
        let centre = Vec3::new(s * 0.5, 0.0, -s * 0.5);
        let corners = [
            Vec3::new(-reach, eave, reach),
            Vec3::new(reach, eave, reach),
            Vec3::new(reach, eave, -reach),
            Vec3::new(-reach, eave, -reach),
        ]
        .map(|p| centre + p);
        let top = centre + Vec3::Y * apex;
        for i in 0..4 {
            let (a, b) = (corners[i], corners[(i + 1) % 4]);
            let along = (b - a).normalize();
            let up = (top - (a + b) * 0.5).normalize();
            let out = along.cross(up).normalize();
            let out = if out.dot((a + b) * 0.5 - centre) < 0.0 {
                -out
            } else {
                out
            };
            self.on(roof).panel(
                [a, b, top, top],
                out,
                (along, up),
                roof.tile(),
                [
                    Vec3::splat(0.9),
                    Vec3::splat(0.9),
                    Vec3::splat(1.05),
                    Vec3::splat(1.05),
                ],
            );
            // Soffit under the overhang and a fascia board.
            let soffit = [
                a,
                b,
                centre + (b - centre) * 0.0 + Vec3::Y * eave,
                centre + Vec3::Y * eave,
            ];
            self.on(Surface::Planks).panel(
                soffit,
                Vec3::NEG_Y,
                (along, out),
                Surface::Planks.tile(),
                [Vec3::splat(0.4); 4],
            );
            let fascia = frame((a + b) * 0.5 - Vec3::Y * 0.06, along, Vec3::Y);
            self.timber(fascia, Vec3::ZERO, Vec3::new(reach + 0.04, 0.08, 0.04), 0.7);
        }
        self.on(Surface::Iron).lathe(
            top - Vec3::Y * 0.3,
            &[
                (0.18, 0.0),
                (0.22, 0.14),
                (0.08, 0.34),
                (0.05, 0.9),
                (0.14, 1.02),
                (0.0, 1.25),
            ],
            12,
            Surface::Iron.tile(),
            false,
            &|_, _| gold,
        );
        (self.style, self.stone) = keep;
    }
}
