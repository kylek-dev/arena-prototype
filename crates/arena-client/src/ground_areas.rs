//! Ground decals for telegraphs and zones (ADR 0102): each area a fighter
//! holds lies on the floor as a ring with a translucent fill, the size of
//! its circle. Ember for an enemy's area, teal for an ally's (as the target
//! marker); a telegraph is a thin ring with a faint fill, brightening in
//! its warning phase, and a zone a wider, darker ring with a fuller fill.
//! While a timed cast of a spell whose area is a circle at its ground
//! point (Brimwater's 8 m) or a line (Rolling Breaker's 18 m strip) runs,
//! its footprint lies there as a telegraph too, where the cast will land
//! (the line from the caster toward its target): the warning ADR 0102
//! gives a telegraph, for a cast's own time (the Tidesinger's kit file).
//! Unlit, just above the floor and under the reticle, palette colours.
//! A spell whose look asks for `decal = "outline"` (assets/data/visuals/) draws no
//! fill in any phase, and its zone's ring as a thin, soft line, so the
//! look's own pool fills the circle; its telegraph and warning rings stay
//! as every area's, so the danger still reads. One that asks for
//! `decal = "tint"` has no ring at all: an enemy's area reddens the floor a
//! little, fading out at its edge, and an ally's draws nothing (the user,
//! 2027-01-01; each class gets it as it is reworked).
//! Presentation only: the areas and casts are the server's state. Cone
//! telegraphs and a line's lasting area are not drawn yet (no data uses
//! them).
use std::collections::HashMap;

use arena_sim::{
    area::{Aim, Centre, Shape},
    arena::Arena,
    zones::{GroundArea, Phase},
};
use bevy::{
    light::{NotShadowCaster, NotShadowReceiver},
    prelude::*,
};

use crate::{
    Practice,
    arena_scene::ground::{self, Ground},
    ground_reticle::annulus,
    palette,
    spell_vfx::fx_data::DecalStyle,
    world,
};

/// Ring widths (m): a telegraph's thin, a zone's wider.
const TELEGRAPH_BAND: f32 = 0.08;
const ZONE_BAND: f32 = 0.22;
/// Above the floor, under the reticle (0.025 m); each decal a little higher
/// than the last so overlapping ones never share a plane.
const LIFT: f32 = 0.008;
const STACK: f32 = 0.0004;
const STACK_LEVELS: usize = 32;
/// Over-bright, so the thresholded bloom gives the ring a soft glow.
const GLOW: f32 = 1.4;
/// An outline zone's ring (`decal = "outline"`): a line this wide (m),
/// brightest along its middle and fading to nothing at both edges.
const OUTLINE_BAND: f32 = 0.14;
/// How far out from its middle an enemy's red tint keeps its strength, as a
/// share of the radius; from there it fades to nothing at the edge.
const TINT_FULL: f32 = 0.72;

/// One decal to draw: where, its outline, whose and in which phase.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Decal {
    pub(crate) at: Vec3,
    pub(crate) footprint: Footprint,
    pub(crate) hostile: bool,
    pub(crate) phase: Phase,
    /// How its spell's look asks for it (`decal`).
    pub(crate) style: DecalStyle,
}

impl Decal {
    /// Its middle, and how far it reaches from there (m).
    fn reach(&self) -> (Vec3, f32) {
        match self.footprint {
            Footprint::Circle { radius_mm } => (self.at, radius_mm as f32 / 1000.0),
            Footprint::Strip {
                length_mm,
                width_mm,
                along,
            } => {
                let half = Vec2::new(length_mm as f32, width_mm as f32) / 2000.0;
                (self.at + along * half.x, half.length())
            }
        }
    }
}

/// A decal's outline on the floor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Footprint {
    /// A circle of `radius_mm` about the decal's place.
    Circle { radius_mm: u32 },
    /// A strip `length_mm` long and `width_mm` across, from the decal's
    /// place along `along` (a level unit direction): a line area.
    Strip {
        length_mm: u32,
        width_mm: u32,
        along: Vec3,
    },
}

/// The circle of an area, if it is one (also the spell visuals' glyph
/// size, ADR 0122).
pub(crate) fn radius(area: &GroundArea) -> Option<u32> {
    radius_of(area.spell)
}

/// The radius (mm) of the circle `spell` lays, if it lays one.
pub(crate) fn radius_of(spell: arena_sim::spells::SpellId) -> Option<u32> {
    match spell.spell().area.as_ref()?.shape {
        Shape::Circle { radius, .. } => Some(radius),
        _ => None,
    }
}

/// How `spell`'s look draws its decals.
fn style(spell: arena_sim::spells::SpellId) -> DecalStyle {
    crate::spell_vfx::registry::Registry::embedded()
        .look(spell)
        .decal
}

/// Whether anything of a decal is drawn: an ally's tint is not.
fn drawn(decal: &Decal) -> bool {
    decal.hostile || decal.style != DecalStyle::Tint
}

/// Every circle area in `arena`, owner by owner, hostile when its owner is
/// on the other side from the player (actor 0).
pub(crate) fn decals(arena: &Arena) -> Vec<Decal> {
    let own = arena.team(0);
    arena
        .fighters()
        .iter()
        .enumerate()
        .flat_map(|(owner, fighter)| {
            let hostile = arena.team(owner) != own;
            fighter.areas.iter().filter_map(move |area| {
                Some(Decal {
                    at: world(area.centre),
                    footprint: Footprint::Circle {
                        radius_mm: radius(area)?,
                    },
                    hostile,
                    phase: area.phase(),
                    style: style(area.spell),
                })
            })
        })
        .collect()
}

/// The circle round each anchor that flares (ADR 0117: Seam Collapse's
/// 5 m round every Tear, in the 0.4 s before it), in its warning: where
/// the spell will catch, in its owner's side's colour. For every viewer,
/// as the anchors are.
pub(crate) fn flaring(arena: &Arena) -> Vec<Decal> {
    let own = arena.team(0);
    let fighters = arena.fighters().iter().enumerate();
    fighters
        .flat_map(|(owner, fighter)| {
            let hostile = arena.team(owner) != own;
            fighter.anchors.iter().filter_map(move |anchor| {
                let spell = anchor.flare?.spell;
                Some(Decal {
                    at: world(anchor.centre),
                    footprint: Footprint::Circle {
                        radius_mm: crate::spell_vfx::circle(spell)?,
                    },
                    hostile,
                    phase: Phase::Warning,
                    style: style(spell),
                })
            })
        })
        .collect()
}

/// The footprint of each timed cast under way in `arena` by a unit
/// `shows` lets the viewer see, as a telegraph: a circle about the
/// cast's ground point (Brimwater), or a line's strip from the caster
/// toward its target when the viewer sees it (else along its facing;
/// Rolling Breaker). Instant
/// casts land at once and draw none; other shapes draw none yet.
pub(crate) fn casting(arena: &Arena, shows: impl Fn(usize) -> bool) -> Vec<Decal> {
    (0..arena.fighters().len())
        .filter_map(|caster| telegraph(arena, caster, &shows))
        .collect()
}

/// `caster`'s own, of [`casting`].
fn telegraph(arena: &Arena, caster: usize, shows: impl Fn(usize) -> bool) -> Option<Decal> {
    let own = arena.team(0);
    let fighters = arena.fighters();
    let fighter = fighters.get(caster)?;
    let cast = fighter.active_cast?;
    if cast.total_ticks == 0 || fighter.health == 0 || !shows(caster) {
        return None;
    }
    let area = cast.spell.spell().area.as_ref()?;
    let hostile = arena.team(caster) != own;
    let from = world(fighter.position);
    let (at, footprint) = match area.shape {
        Shape::Circle {
            centre: Centre::Point,
            radius,
        } => (world(cast.point?), Footprint::Circle { radius_mm: radius }),
        Shape::Line { length, width, aim } => {
            let facing = Quat::from_rotation_y(crate::network::yaw(fighter.facing)) * Vec3::NEG_Z;
            let toward = match (aim, cast.target) {
                // A target hidden from this viewer is not aimed
                // at (its position may be withheld): the facing.
                (Aim::Target, Some(target)) if shows(target) => fighters
                    .get(target)
                    .map(|target| world(target.position) - from)
                    .filter(|step| step.length_squared() > 1e-6),
                _ => None,
            };
            let along = toward
                .unwrap_or(facing)
                .with_y(0.0)
                .normalize_or(Vec3::NEG_Z);
            (
                from,
                Footprint::Strip {
                    length_mm: length,
                    width_mm: width,
                    along,
                },
            )
        }
        _ => return None,
    };
    Some(Decal {
        at,
        footprint,
        hostile,
        phase: Phase::Telegraph,
        style: style(cast.spell),
    })
}

/// The way `caster`'s cast under way will go when it goes down a line
/// ([`casting`]'s strip), so that what runs down it runs where it is shown.
pub(crate) fn aim(arena: &Arena, caster: usize, shows: impl Fn(usize) -> bool) -> Option<Vec3> {
    match telegraph(arena, caster, shows)?.footprint {
        Footprint::Strip { along, .. } => Some(along),
        _ => None,
    }
}

/// Which part of a decal an entity draws, and which decal (by order).
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DecalPart {
    pub(crate) index: usize,
    pub(crate) ring: bool,
}

/// Materials by [ally, hostile] × [telegraph, warning, zone], for the ring
/// and the fill, and by side for an outline zone's soft line; rings by
/// (radius mm, zone), outline lines by radius mm, strips' frames by
/// (length mm, width mm), and the unit disc and strip for fills.
#[derive(Resource)]
pub(crate) struct DecalAssets {
    ring: [[Handle<StandardMaterial>; 3]; 2],
    fill: [[Handle<StandardMaterial>; 3]; 2],
    soft: [Handle<StandardMaterial>; 2],
    /// An enemy's tint, by phase.
    tints: [Handle<StandardMaterial>; 3],
    rings: HashMap<(u32, bool), Handle<Mesh>>,
    lines: HashMap<u32, Handle<Mesh>>,
    frames: HashMap<(u32, u32), Handle<Mesh>>,
    disc: Handle<Mesh>,
    /// The unit disc fading out at its edge, for a tint.
    faded: Handle<Mesh>,
    strip: Handle<Mesh>,
    /// Decals spawned so far (each a ring and a fill).
    spawned: usize,
}

const fn phase_index(phase: Phase) -> usize {
    match phase {
        Phase::Telegraph => 0,
        Phase::Warning => 1,
        Phase::Zone => 2,
    }
}

/// The ring's and the fill's swatch and opacity for a side and phase.
fn look(hostile: bool, phase: Phase) -> [(palette::Swatch, f32); 2] {
    use palette::{EMBER_2, EMBER_3, EMBER_4, EMBER_5, TEAL_2, TEAL_3, TEAL_4, TEAL_5};
    match (hostile, phase) {
        (true, Phase::Telegraph) => [(EMBER_4, 0.8), (EMBER_3, 0.08)],
        (true, Phase::Warning) => [(EMBER_5, 0.95), (EMBER_4, 0.3)],
        (true, Phase::Zone) => [(EMBER_3, 0.75), (EMBER_2, 0.22)],
        (false, Phase::Telegraph) => [(TEAL_4, 0.7), (TEAL_3, 0.06)],
        (false, Phase::Warning) => [(TEAL_5, 0.9), (TEAL_4, 0.22)],
        (false, Phase::Zone) => [(TEAL_3, 0.7), (TEAL_2, 0.2)],
    }
}

/// An outline zone's soft line (`decal = "outline"`): its side's swatch
/// and its opacity along the middle of the line.
fn outline_look(hostile: bool) -> (palette::Swatch, f32) {
    if hostile {
        (palette::EMBER_3, 0.7)
    } else {
        (palette::TEAL_4, 0.6)
    }
}

/// An enemy's red tint on the floor (`decal = "tint"`): slight while the area
/// lasts, a little stronger just before it strikes.
const fn tint_look(phase: Phase) -> (palette::Swatch, f32) {
    match phase {
        Phase::Telegraph => (palette::EMBER_3, 0.09),
        Phase::Warning => (palette::EMBER_3, 0.13),
        Phase::Zone => (palette::EMBER_3, 0.11),
    }
}

fn tint(swatch: palette::Swatch, alpha: f32) -> Color {
    let c = palette::color(swatch).to_linear();
    Color::LinearRgba(LinearRgba {
        red: c.red * GLOW,
        green: c.green * GLOW,
        blue: c.blue * GLOW,
        alpha,
    })
}

pub(crate) fn spawn(
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) -> DecalAssets {
    let mut material = |swatch, alpha| {
        materials.add(StandardMaterial {
            base_color: tint(swatch, alpha),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            double_sided: true,
            cull_mode: None,
            fog_enabled: false,
            ..default()
        })
    };
    let phases = [Phase::Telegraph, Phase::Warning, Phase::Zone];
    let mut set = |part: usize| {
        [false, true].map(|hostile| {
            phases.map(|phase| {
                let (swatch, alpha) = look(hostile, phase)[part];
                material(swatch, alpha)
            })
        })
    };
    let ring = set(0);
    let fill = set(1);
    let soft = [false, true].map(|hostile| {
        let (swatch, alpha) = outline_look(hostile);
        material(swatch, alpha)
    });
    let tints = phases.map(|phase| {
        let (swatch, alpha) = tint_look(phase);
        material(swatch, alpha)
    });
    DecalAssets {
        ring,
        fill,
        soft,
        tints,
        rings: HashMap::new(),
        lines: HashMap::new(),
        frames: HashMap::new(),
        disc: meshes.add(annulus(0.0, 1.0)),
        faded: meshes.add(bands(&[(0.0, 1.0), (TINT_FULL, 1.0), (1.0, 0.0)])),
        strip: meshes.add(frame(1.0, 1.0, 0.5)),
        spawned: 0,
    }
}

/// Lays every area of the arena on the floor, spawning decals as more are
/// needed and hiding those not in use.
#[allow(clippy::type_complexity)]
pub(crate) fn place(
    practice: Res<Practice>,
    ground: Option<Res<Ground>>,
    assets: Option<ResMut<DecalAssets>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
    mut parts: Query<(
        &DecalPart,
        &mut Transform,
        &mut Visibility,
        &mut Mesh3d,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    let Some(mut assets) = assets else {
        return;
    };
    let ground = ground::under(ground);
    let mut decals = decals(&practice.arena);
    decals.extend(flaring(&practice.arena));
    decals.extend(casting(&practice.arena, |actor| practice.shows(actor)));
    decals.retain(drawn);
    for (part, mut transform, mut visibility, mut mesh, mut material) in &mut parts {
        let Some(decal) = decals.get(part.index) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        // An outline draws no fill, in any phase, and a tint no ring.
        let tinted = decal.style == DecalStyle::Tint;
        let left_out = match decal.style {
            DecalStyle::Full => false,
            DecalStyle::Outline => !part.ring,
            DecalStyle::Tint => part.ring,
        };
        if left_out {
            *visibility = Visibility::Hidden;
            continue;
        }
        let zone = decal.phase == Phase::Zone;
        // An outline zone's ring is the soft line.
        let soft = zone && decal.style == DecalStyle::Outline;
        let band = match (zone, soft) {
            (_, true) => OUTLINE_BAND,
            (true, false) => ZONE_BAND,
            (false, _) => TELEGRAPH_BAND,
        };
        let (middle, reach) = decal.reach();
        let floor = ground.mark(middle, reach);
        let at = decal.at + Vec3::Y * (floor + LIFT + STACK * (part.index % STACK_LEVELS) as f32);
        let side = usize::from(decal.hostile);
        let phase = phase_index(decal.phase);
        let (wanted_material, rotation) = (
            if tinted {
                assets.tints[phase].clone()
            } else if soft {
                assets.soft[side].clone()
            } else if part.ring {
                assets.ring[side][phase].clone()
            } else {
                assets.fill[side][phase].clone()
            },
            match decal.footprint {
                Footprint::Circle { .. } => Quat::IDENTITY,
                Footprint::Strip { along, .. } => Quat::from_rotation_arc(Vec3::Z, along),
            },
        );
        // A strip's fill starts inside its frame's near end (never on the
        // frame's own plane, where the two would flicker).
        let mut inset = Vec3::ZERO;
        let (wanted_mesh, scale) = match (decal.footprint, part.ring) {
            (Footprint::Circle { radius_mm }, true) if soft => {
                let metres = radius_mm as f32 / 1000.0;
                let line = assets
                    .lines
                    .entry(radius_mm)
                    .or_insert_with(|| meshes.add(soft_line(metres, OUTLINE_BAND)))
                    .clone();
                (line, Vec3::ONE)
            }
            (Footprint::Circle { radius_mm }, true) => {
                let metres = radius_mm as f32 / 1000.0;
                let inner = (metres - band).max(0.0);
                let ring = assets
                    .rings
                    .entry((radius_mm, zone))
                    .or_insert_with(|| meshes.add(annulus(inner, metres)))
                    .clone();
                (ring, Vec3::ONE)
            }
            (Footprint::Circle { radius_mm }, false) if tinted => {
                let metres = radius_mm as f32 / 1000.0;
                (assets.faded.clone(), Vec3::new(metres, 1.0, metres))
            }
            (Footprint::Circle { radius_mm }, false) => {
                let inner = (radius_mm as f32 / 1000.0 - band).max(0.0);
                (assets.disc.clone(), Vec3::new(inner, 1.0, inner))
            }
            (
                Footprint::Strip {
                    length_mm,
                    width_mm,
                    ..
                },
                true,
            ) => {
                let (length, width) = (length_mm as f32 / 1000.0, width_mm as f32 / 1000.0);
                let outline = assets
                    .frames
                    .entry((length_mm, width_mm))
                    .or_insert_with(|| meshes.add(frame(length, width, band)))
                    .clone();
                (outline, Vec3::ONE)
            }
            (
                Footprint::Strip {
                    length_mm,
                    width_mm,
                    along,
                },
                false,
            ) => {
                let (length, width) = (length_mm as f32 / 1000.0, width_mm as f32 / 1000.0);
                inset = along * band;
                (
                    assets.strip.clone(),
                    Vec3::new(
                        (width - 2.0 * band).max(0.0),
                        1.0,
                        (length - 2.0 * band).max(0.0),
                    ),
                )
            }
        };
        *transform = Transform::from_translation(at + inset)
            .with_rotation(rotation)
            .with_scale(scale);
        if mesh.0 != wanted_mesh {
            mesh.0 = wanted_mesh;
        }
        if material.0 != wanted_material {
            material.0 = wanted_material;
        }
        *visibility = Visibility::Inherited;
    }
    // More areas than decals: spawn the rest, placed next frame.
    while assets.spawned < decals.len() {
        let index = assets.spawned;
        for ring in [true, false] {
            commands.spawn((
                Name::new("Ground area"),
                DecalPart { index, ring },
                Mesh3d(assets.disc.clone()),
                MeshMaterial3d(assets.fill[0][0].clone()),
                Transform::default(),
                NotShadowCaster,
                NotShadowReceiver,
                Visibility::Hidden,
            ));
        }
        assets.spawned += 1;
    }
}

/// A soft line round a circle of `radius` (m), `band` wide inward from it:
/// opaque along its middle, fading to nothing at both edges (vertex
/// alpha, which the material multiplies).
fn soft_line(radius: f32, band: f32) -> Mesh {
    let band = band.min(radius);
    bands(&[
        (radius - band, 0.0),
        (radius - band * 0.5, 1.0),
        (radius, 0.0),
    ])
}

/// A flat shape of circles round the origin, each a radius (m) and its vertex
/// alpha, which the material multiplies, blended from one to the next.
fn bands(loops: &[(f32, f32)]) -> Mesh {
    use bevy::{
        asset::RenderAssetUsages,
        mesh::{Indices, PrimitiveTopology},
    };
    const SEGMENTS: u32 = 128;
    let lanes = loops.len() as u32;
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for step in 0..SEGMENTS {
        let angle = step as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
        let (sin, cos) = angle.sin_cos();
        for &(r, alpha) in loops {
            positions.push([cos * r, 0.0, sin * r]);
            colors.push([1.0, 1.0, 1.0, alpha]);
        }
        let next = (step + 1) % SEGMENTS;
        for lane in 0..lanes.saturating_sub(1) {
            let (a, b) = (step * lanes + lane, step * lanes + lane + 1);
            let (c, d) = (next * lanes + lane, next * lanes + lane + 1);
            indices.extend([a, c, b, b, c, d]);
        }
    }
    let count = positions.len();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; count])
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0]; count])
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices))
}

/// A level rectangle's outline from the origin along +Z: `length` long,
/// `width` across (centred on the Z axis), its edges `band` wide inward.
/// A `band` of half the width or more fills it (the unit strip the fills
/// scale).
fn frame(length: f32, width: f32, band: f32) -> Mesh {
    use bevy::{
        asset::RenderAssetUsages,
        mesh::{Indices, PrimitiveTopology},
    };
    let half = width * 0.5;
    let band = band.min(half).min(length * 0.5);
    // Four bars: the near and far ends across, the two sides between.
    let bars = [
        (-half, half, 0.0, band),
        (-half, half, length - band, length),
        (-half, -half + band, band, length - band),
        (half - band, half, band, length - band),
    ];
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for (x0, x1, z0, z1) in bars {
        if x1 <= x0 || z1 <= z0 {
            continue;
        }
        let base = positions.len() as u32;
        positions.extend([[x0, 0.0, z0], [x1, 0.0, z0], [x0, 0.0, z1], [x1, 0.0, z1]]);
        indices.extend([base, base + 2, base + 1, base + 1, base + 2, base + 3]);
    }
    let count = positions.len();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; count])
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0]; count])
    .with_inserted_indices(Indices::U32(indices))
}

#[cfg(test)]
mod tests {
    use super::*;
    use arena_sim::arena::Position;
    use arena_sim::classes::Class;
    use arena_sim::spells::SpellId;
    use arena_sim::zones::Stage;

    fn area(name: &str, stage: Stage, remaining_ticks: u32, centre: Position) -> GroundArea {
        GroundArea {
            spell: SpellId::named(name),
            centre,
            aim: 0,
            stage,
            remaining_ticks,
            holders: 0,
            entered: 0,
            anchor: None,
        }
    }

    /// The player's flare telegraph and an enemy's font zone; the flare in
    /// its warning phase when `warned`.
    fn arena_with_areas(warned: bool) -> Arena {
        let seated = Arena::seated(
            arena_map::colosseum().layout,
            &[Class::TestMelee, Class::TestMelee],
        )
        .unwrap();
        let mut fighters = seated.fighters().to_vec();
        let flare_left = if warned { 5 } else { 25 };
        fighters[0].areas = vec![area(
            "test_ground_flare",
            Stage::Telegraph,
            flare_left,
            Position {
                x: 3_000,
                z: -2_000,
            },
        )];
        fighters[1].areas = vec![area(
            "test_ground_font",
            Stage::Zone,
            60,
            Position {
                x: -1_000,
                z: 4_000,
            },
        )];
        Arena::restore(seated.layout().clone(), 0, fighters, None).unwrap()
    }

    #[test]
    fn each_circle_area_is_a_decal_by_side_and_phase() {
        let drawn = decals(&arena_with_areas(false));
        assert_eq!(
            drawn,
            [
                Decal {
                    at: Vec3::new(3.0, 0.0, -2.0),
                    footprint: Footprint::Circle { radius_mm: 5_000 },
                    hostile: false,
                    phase: Phase::Telegraph,
                    style: DecalStyle::Full,
                },
                Decal {
                    at: Vec3::new(-1.0, 0.0, 4.0),
                    footprint: Footprint::Circle { radius_mm: 5_000 },
                    hostile: true,
                    phase: Phase::Zone,
                    style: DecalStyle::Full,
                },
            ]
        );
        assert_eq!(decals(&arena_with_areas(true))[0].phase, Phase::Warning);
    }

    #[test]
    fn the_looks_differ_and_come_from_the_palette() {
        let phases = [Phase::Telegraph, Phase::Warning, Phase::Zone];
        let mut seen = Vec::new();
        for hostile in [false, true] {
            for phase in phases {
                let look = look(hostile, phase);
                assert!(!seen.contains(&look), "{hostile} {phase:?}");
                seen.push(look);
                assert!(look.iter().all(|&(_, alpha)| (0.0..=1.0).contains(&alpha)));
            }
        }
    }

    #[test]
    fn decals_are_spawned_as_needed_placed_and_hidden_when_gone() {
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .insert_resource(Practice {
                arena: arena_with_areas(true),
                ..default()
            })
            .add_systems(Update, place);
        let world = app.world_mut();
        let assets = world.resource_scope(|world, mut meshes: Mut<Assets<Mesh>>| {
            world.resource_scope(|_, mut materials: Mut<Assets<StandardMaterial>>| {
                spawn(&mut meshes, &mut materials)
            })
        });
        let (ring, fill) = (assets.ring.clone(), assets.fill.clone());
        app.world_mut().insert_resource(assets);
        let parts = |app: &mut App| {
            let mut parts: Vec<_> = app
                .world_mut()
                .query::<(
                    &DecalPart,
                    &Transform,
                    &Visibility,
                    &MeshMaterial3d<StandardMaterial>,
                )>()
                .iter(app.world())
                .map(|(part, t, v, m)| (*part, *t, *v, m.0.clone()))
                .collect();
            parts.sort_by_key(|(part, ..)| (part.index, !part.ring));
            parts
        };
        // The first frame spawns two decals; the next places them.
        app.update();
        assert_eq!(parts(&mut app).len(), 4);
        app.update();
        let shown = parts(&mut app);
        assert!(shown.iter().all(|(_, _, v, _)| *v == Visibility::Inherited));
        // The player's warning telegraph, then the enemy's zone.
        assert_eq!(shown[0].3, ring[0][1]);
        assert_eq!(shown[1].3, fill[0][1]);
        assert_eq!(shown[2].3, ring[1][2]);
        assert_eq!(shown[3].3, fill[1][2]);
        assert_eq!(shown[0].1.translation.x, 3.0);
        assert!(shown[0].1.translation.y > 0.0 && shown[0].1.translation.y < 0.025);
        assert_ne!(shown[0].1.translation.y, shown[2].1.translation.y);
        assert!((shown[1].1.scale.x - (5.0 - TELEGRAPH_BAND)).abs() < 1e-5);
        assert!((shown[3].1.scale.x - (5.0 - ZONE_BAND)).abs() < 1e-5);
        // The areas end: hidden, not despawned.
        let mut fighters = app.world().resource::<Practice>().arena.fighters().to_vec();
        for fighter in &mut fighters {
            fighter.areas.clear();
        }
        let layout = app.world().resource::<Practice>().arena.layout().clone();
        app.world_mut().resource_mut::<Practice>().arena =
            Arena::restore(layout, 0, fighters, None).unwrap();
        app.update();
        let hidden = parts(&mut app);
        assert_eq!(hidden.len(), 4);
        assert!(hidden.iter().all(|(_, _, v, _)| *v == Visibility::Hidden));
    }

    #[test]
    fn a_flaring_anchor_shows_its_spells_true_circle_in_its_owners_side() {
        use arena_sim::anchors::{Anchor, AnchorKind, Flare};
        let collapse = SpellId::named("seam_collapse");
        let seated = Arena::seated(
            arena_map::colosseum().layout,
            &[Class::Riftcaller, Class::Riftcaller],
        )
        .unwrap();
        let with = |owner: usize, flare: bool| {
            let mut fighters = seated.fighters().to_vec();
            fighters[owner].anchors = vec![Anchor {
                kind: AnchorKind::named("tear").unwrap(),
                centre: Position { x: 2_000, z: 0 },
                remaining_ticks: 200,
                flare: flare.then_some(Flare {
                    spell: collapse,
                    remaining_ticks: 8,
                }),
            }];
            flaring(&Arena::restore(seated.layout().clone(), 0, fighters, None).unwrap())
        };
        assert!(with(0, false).is_empty(), "an idle Tear marks no floor");
        for owner in [0, 1] {
            let decals = with(owner, true);
            let [ring] = &decals[..] else {
                panic!("{decals:?}");
            };
            let Footprint::Circle { radius_mm } = ring.footprint else {
                panic!("{ring:?}");
            };
            assert_eq!(radius_mm, 5_000);
            assert_eq!(ring.hostile, owner == 1);
            assert_eq!(ring.at, Vec3::new(2.0, 0.0, 0.0));
            assert_eq!(ring.phase, Phase::Warning);
        }
    }

    #[test]
    fn an_outline_look_draws_no_fill_and_its_zone_as_a_soft_line() {
        let seated = Arena::seated(
            arena_map::colosseum().layout,
            &[Class::Bloodbinder, Class::Bloodbinder],
        )
        .unwrap();
        let mut fighters = seated.fighters().to_vec();
        // The player's healing pool, and the enemy's root pool in its
        // warning (its last 20 ticks of delay).
        fighters[0].areas = vec![area(
            "crimson_font",
            Stage::Zone,
            60,
            Position { x: 2_000, z: 0 },
        )];
        fighters[1].areas = vec![area(
            "congealing_pool",
            Stage::Telegraph,
            5,
            Position { x: -2_000, z: 0 },
        )];
        let arena = Arena::restore(seated.layout().clone(), 0, fighters, None).unwrap();
        let drawn = decals(&arena);
        assert!(
            drawn.iter().all(|decal| decal.style == DecalStyle::Outline),
            "{drawn:?}"
        );
        assert_eq!(drawn[1].phase, Phase::Warning);
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .insert_resource(Practice { arena, ..default() })
            .add_systems(Update, place);
        let world = app.world_mut();
        let assets = world.resource_scope(|world, mut meshes: Mut<Assets<Mesh>>| {
            world.resource_scope(|_, mut materials: Mut<Assets<StandardMaterial>>| {
                spawn(&mut meshes, &mut materials)
            })
        });
        let (ring, soft) = (assets.ring.clone(), assets.soft.clone());
        app.world_mut().insert_resource(assets);
        app.update();
        app.update();
        let world = app.world_mut();
        let mut parts: Vec<_> = world
            .query::<(
                &DecalPart,
                &Visibility,
                &Mesh3d,
                &MeshMaterial3d<StandardMaterial>,
            )>()
            .iter(world)
            .map(|(part, v, mesh, m)| (*part, *v, mesh.0.clone(), m.0.clone()))
            .collect();
        parts.sort_by_key(|(part, ..)| (part.index, !part.ring));
        let visible: Vec<_> = parts
            .iter()
            .map(|(part, v, ..)| (part.ring, *v == Visibility::Inherited))
            .collect();
        // Rings only: no fill in the zone or the warning.
        assert_eq!(
            visible,
            [(true, true), (false, false), (true, true), (false, false)]
        );
        // The zone's ring is the side's soft line; the warning's ring is
        // every area's, so the danger still reads.
        assert_eq!(parts[0].3, soft[0]);
        assert_eq!(parts[2].3, ring[1][1]);
        let meshes = app.world().resource::<Assets<Mesh>>();
        let line = meshes.get(&parts[0].2).unwrap();
        let Some(bevy::mesh::VertexAttributeValues::Float32x4(colors)) =
            line.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!("the soft line fades by vertex alpha");
        };
        assert!(colors.iter().any(|c| c[3] == 0.0) && colors.iter().any(|c| c[3] == 1.0));
        let radius = line
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap()
            .iter()
            .map(|p| Vec2::new(p[0], p[2]).length())
            .fold((f32::MAX, 0.0f32), |(a, b), r| (a.min(r), b.max(r)));
        assert!((radius.1 - 5.0).abs() < 1e-3 && (radius.1 - radius.0 - OUTLINE_BAND).abs() < 1e-3);
        // Softer than a zone's ring: no more opaque, and thinner.
        for hostile in [false, true] {
            assert!(outline_look(hostile).1 <= look(hostile, Phase::Zone)[0].1);
        }
        const { assert!(OUTLINE_BAND / 2.0 < ZONE_BAND) };
    }

    /// Gravemire (`decal = "tint"`): no circle for either side, the floor
    /// under an enemy's a little red and fading out at the edge, nothing
    /// under an ally's.
    #[test]
    fn a_tint_reddens_the_floor_under_an_enemys_area_alone() {
        let seated = Arena::seated(
            arena_map::colosseum().layout,
            &[Class::Necromancer, Class::Necromancer],
        )
        .unwrap();
        let mut fighters = seated.fighters().to_vec();
        for (owner, x) in [(0, 2_000), (1, -2_000)] {
            fighters[owner].areas = vec![area("gravemire", Stage::Zone, 60, Position { x, z: 0 })];
        }
        let arena = Arena::restore(seated.layout().clone(), 0, fighters, None).unwrap();
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .insert_resource(Practice { arena, ..default() })
            .add_systems(Update, place);
        let world = app.world_mut();
        let assets = world.resource_scope(|world, mut meshes: Mut<Assets<Mesh>>| {
            world.resource_scope(|_, mut materials: Mut<Assets<StandardMaterial>>| {
                spawn(&mut meshes, &mut materials)
            })
        });
        let (tints, faded) = (assets.tints.clone(), assets.faded.clone());
        app.world_mut().insert_resource(assets);
        app.update();
        app.update();
        let world = app.world_mut();
        let shown: Vec<_> = world
            .query::<(
                &DecalPart,
                &Transform,
                &Visibility,
                &Mesh3d,
                &MeshMaterial3d<StandardMaterial>,
            )>()
            .iter(world)
            .filter(|(_, _, visibility, ..)| **visibility == Visibility::Inherited)
            .map(|(part, at, _, mesh, m)| (part.ring, *at, mesh.0.clone(), m.0.clone()))
            .collect();
        let [(ring, at, mesh, material)] = &shown[..] else {
            panic!("one decal, the enemy's: {shown:?}");
        };
        assert!(!ring);
        assert_eq!(at.translation.x, -2.0);
        assert_eq!(at.scale, Vec3::new(7.0, 1.0, 7.0));
        assert_eq!((mesh, material), (&faded, &tints[2]));
    }
}
