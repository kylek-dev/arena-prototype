//! What the panel can draw over the floor (ADR 0194): bodies, melee arcs,
//! the shape of a spell as it would land, sight, collision and movement.
//! Everything is worked out from the round this client holds, through the
//! rules' own functions ([`Arena::preview`], [`Layout::line_of_sight`],
//! [`Layout::walls`]). With every layer off nothing is spawned or computed.
use arena_sim::{
    area::{self, Shape},
    arena::{Arena, BODY_RADIUS, Position, Preview, Rules},
    data::CombatData,
    map::Layout,
    spells::SpellId,
};
use std::sync::OnceLock;

use bevy::prelude::*;
use serde::Deserialize;

use super::{
    drawing::Detail,
    marks::{self, Form, Mark, metres},
    scene::{Ink, ink_bundle},
};
use crate::{FighterVisual, Net, Orbit, Practice, aiming, palette, platform};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Layer {
    Bodies,
    Facing,
    Spell,
    Sight,
    Collision,
    Velocity,
    /// Each practice unit's front and back, in the zone.
    Backs,
}

impl Layer {
    pub(super) const ALL: [(Layer, &'static str); 7] = [
        (Layer::Bodies, "bodies"),
        (Layer::Facing, "facing"),
        (Layer::Spell, "spell"),
        (Layer::Sight, "sight"),
        (Layer::Collision, "collision"),
        (Layer::Velocity, "velocity"),
        (Layer::Backs, "backs"),
    ];
}

#[derive(Debug)]
pub(crate) struct Overlays {
    on: Vec<Layer>,
    /// How much of its drawing the zone's floor has.
    pub(super) floor: Detail,
    /// The spell drawn; none follows what the player aims, casts and cast
    /// last.
    pub(super) spell: Option<SpellId>,
}

impl Default for Overlays {
    /// Nothing but the zone's own drawing.
    fn default() -> Self {
        Self {
            on: Vec::new(),
            floor: Detail::default(),
            spell: None,
        }
    }
}

impl Overlays {
    pub(super) fn set(&mut self, layer: Layer, on: bool) {
        self.on.retain(|other| *other != layer);
        if on {
            self.on.push(layer);
        }
    }

    pub(super) fn shows(&self, layer: Layer) -> bool {
        self.on.contains(&layer)
    }

    /// Whether anything is drawn over the ground: the zone's own layers
    /// only `in_zone`.
    fn any(&self, in_zone: bool) -> bool {
        self.on.iter().any(|layer| match layer {
            Layer::Backs => in_zone,
            _ => true,
        })
    }
}

/// Whether overlays and readouts may show here: exact ranges and sight lines
/// would be an unfair advantage in a live match, for an admin too. The game
/// server does not say whether a match was queued or custom, so they are off
/// in every one; the hub, practice and the zone have them.
pub(super) fn allowed(practice: &Practice, networked: bool) -> bool {
    !networked || practice.arena.rules() == Rules::Hub
}

/// The half angle of a unit's back, as the rule for abilities used from
/// behind has it ([`area::behind`]): the widest turn from straight behind
/// that still counts.
pub(super) fn back_half_angle() -> f32 {
    static HALF_ANGLE: OnceLock<f32> = OnceLock::new();
    *HALF_ANGLE.get_or_init(|| {
        let behind = |turn: u16| {
            // Turning the unit away from a fixed point is the same turn.
            let point = Position { x: 0, z: 10_000 };
            area::behind(Position { x: 0, z: 0 }, turn, point)
        };
        let widest = (0..=arena_sim::arena::HALF_TURN)
            .take_while(|&turn| behind(turn))
            .last()
            .unwrap_or(0);
        marks::radians(widest)
    })
}

/// How far a unit's back is drawn, and the selected one's (m).
const BACK_METRES: f32 = 1.2;

/// A unit's back, filled in a colour nothing else on the floor has, and a
/// tick where it looks.
pub(super) fn back_marks(at: Vec2, facing: u16, radius: f32) -> [Option<Mark>; 2] {
    let ahead = marks::toward(facing);
    let form = Form::Cone {
        radius,
        half_angle: back_half_angle(),
    };
    [
        Some(Mark::shape(at, -ahead, form, tint(palette::ARCANE_5, 1.1, 0.9), 0.3).banded(0.04)),
        Mark::line(
            at + ahead * 0.6,
            at + ahead * radius,
            0.12,
            tint(palette::NIGHT_12, 1.1, 0.95),
        ),
    ]
}

/// Over the zone's markings and under spells' decals (m).
const LIFT: f32 = 0.012;
/// How long a landed spell's shape stays, fading (s).
const LANDED_SECONDS: f32 = 0.9;
/// How far ahead a movement line reaches (s).
const AHEAD_SECONDS: f32 = 0.5;

/// A palette colour for the floor, over-bright by `glow`.
pub(super) fn tint(swatch: palette::Swatch, glow: f32, alpha: f32) -> LinearRgba {
    let color = palette::color(swatch).to_linear() * glow;
    color.with_alpha(alpha)
}

/// The spell the overlay and the panel's readout are about.
pub(super) fn shown_spell(practice: &Practice, overlays: &Overlays) -> Option<SpellId> {
    let player = &practice.arena.fighters()[0];
    overlays
        .spell
        .or_else(|| practice.aim.spell())
        .or_else(|| player.active_cast.map(|cast| cast.spell))
        .or(practice.landed.map(|(spell, _)| spell))
        .filter(|spell| player.knows(*spell))
}

/// `spell` as the player's next press would send it: at the unit it would
/// go to, or at the point under the cursor.
pub(super) fn aimed(
    practice: &Practice,
    spell: SpellId,
    cursor: Option<Position>,
) -> (Option<usize>, Option<Position>) {
    let player = &practice.arena.fighters()[0];
    // A cast under way keeps its own.
    if let Some(cast) = player.active_cast.filter(|cast| cast.spell == spell) {
        return (cast.target, cast.point);
    }
    if spell.targets_ground() {
        return (None, cursor.or(Some(player.position)));
    }
    (
        crate::resolve_cast_target(&practice.arena, spell, practice.selected),
        None,
    )
}

/// A preview's marks: its range, its outline wherever it acts, and a ring
/// round everyone it would reach. `allowed` colours the range.
pub(super) fn preview_marks(
    arena: &Arena,
    preview: &Preview,
    target: Option<usize>,
    allowed: bool,
    strength: f32,
) -> Vec<Mark> {
    let mut marks = Vec::new();
    let from = metres(arena.fighters()[0].position);
    let reach = if allowed {
        tint(palette::SKY_6, 1.0, 0.75 * strength)
    } else {
        tint(palette::EMBER_4, 1.2, 0.9 * strength)
    };
    for range in [preview.range, preview.min_range] {
        if range > 0 {
            marks.push(Mark::ring(from, range as f32 / 1000.0, reach, 0.0));
        }
    }
    let shape = tint(palette::GOLD_5, 1.2, 0.95 * strength);
    for place in &preview.places {
        if let Some((at, along, form)) =
            preview.shape.and_then(|shape| marks::outline(shape, place))
        {
            marks.push(Mark::shape(at, along, form, shape, 0.1));
        }
    }
    let spot = |unit: usize| metres(arena.fighters()[unit].position);
    if let Some(Shape::Chain { .. }) = preview.shape {
        for pair in preview.units.windows(2) {
            marks.extend(Mark::line(spot(pair[0]), spot(pair[1]), 0.08, shape));
        }
    }
    let caught = tint(palette::GOLD_6, 1.5, strength);
    let units = preview.units.iter().copied();
    for unit in units.chain(target).filter(|&unit| unit != 0) {
        if preview.units.contains(&unit) {
            marks.push(
                Mark::ring(spot(unit), BODY_RADIUS as f32 / 1000.0, caught, 0.35).banded(0.1),
            );
        }
    }
    marks
}

/// Every edge the rules stop bodies or sight at.
pub(super) fn collision_marks(layout: &Layout) -> Vec<Mark> {
    let sight = tint(palette::EMBER_5, 1.1, 0.95);
    let body = tint(palette::SKY_6, 1.1, 0.95);
    let mut marks = Vec::new();
    let mut outline = |corners: &[Position], color| {
        for (index, &corner) in corners.iter().enumerate() {
            let next = corners[(index + 1) % corners.len()];
            marks.extend(Mark::line(metres(corner), metres(next), BAND, color));
        }
    };
    for pillar in &layout.pillars {
        outline(&pillar.corners(), sight);
    }
    for block in &layout.blocks {
        let (min, max) = (block.rect.min, block.rect.max);
        outline(
            &[
                min,
                Position { x: max.x, z: min.z },
                max,
                Position { x: min.x, z: max.z },
            ],
            body,
        );
    }
    for (from, to) in layout.walls() {
        marks.extend(Mark::line(metres(from), metres(to), BAND, sight));
    }
    for round in &layout.rounds {
        for radius in [round.radius, round.inner] {
            if radius > 0 {
                marks.push(Mark::ring(
                    metres(round.center),
                    radius as f32 / 1000.0,
                    body,
                    0.0,
                ));
            }
        }
    }
    marks
}

const BAND: f32 = 0.08;

/// Bodies and the points the rules measure to, the melee arcs, the line of
/// sight and the way everyone moves. `up` is the way letters stand.
fn unit_marks(practice: &Practice, overlays: &Overlays, up: Vec2) -> Vec<Mark> {
    let arena = &practice.arena;
    let fighters = arena.fighters();
    let mut marks = Vec::new();
    let present = |actor: &usize| practice.shows(*actor) && fighters[*actor].health > 0;
    let own = arena.team(0);
    for actor in (0..fighters.len()).filter(present) {
        let at = metres(fighters[actor].position);
        let side = if arena.team(actor) == own {
            palette::TEAL_4
        } else {
            palette::EMBER_4
        };
        if overlays.shows(Layer::Bodies) {
            let radius = BODY_RADIUS as f32 / 1000.0;
            marks.push(Mark::ring(at, radius, tint(side, 1.3, 0.95), 0.12).banded(0.05));
            marks.push(Mark::ring(at, 0.06, tint(palette::NIGHT_12, 1.2, 1.0), 1.0));
        }
        if overlays.shows(Layer::Backs)
            && practice
                .zone
                .as_ref()
                .is_some_and(|zone| zone.name(actor).is_some())
        {
            // The one chosen shows its back as far as a melee ability goes.
            let radius = if practice.selected == Some(actor) {
                CombatData::embedded().rules().melee_reach_mm as f32 / 1000.0
            } else {
                BACK_METRES
            };
            let facing = fighters[actor].facing;
            marks.extend(back_marks(at, facing, radius).into_iter().flatten());
        }
        let told = actor == 0 || practice.selected == Some(actor);
        if overlays.shows(Layer::Facing) && told {
            let rules = CombatData::embedded().rules();
            let half_angle = arena_sim::area::half_angle_from_degrees(rules.melee_arc_degrees);
            marks.push(
                Mark::shape(
                    at,
                    marks::toward(fighters[actor].facing),
                    Form::Cone {
                        radius: rules.melee_reach_mm as f32 / 1000.0,
                        half_angle: marks::radians(half_angle),
                    },
                    tint(side, 1.1, 0.8),
                    0.12,
                )
                .banded(0.05),
            );
            let nose = at + marks::toward(fighters[actor].facing) * 1.2;
            marks.extend(Mark::line(
                at,
                nose,
                0.07,
                tint(palette::NIGHT_12, 1.2, 0.95),
            ));
        }
        if overlays.shows(Layer::Velocity)
            && let Some(speed) = velocity(practice, actor)
        {
            let ahead = at + speed * AHEAD_SECONDS;
            let color = tint(palette::LEAF_5, 1.2, 0.95);
            marks.extend(Mark::line(at, ahead, 0.09, color));
            if told {
                let text = format!("{:.1} m/s", speed.length());
                marks.push(Mark::label(ahead + up * 0.5, up, text, 0.42, color));
            }
        }
    }
    if overlays.shows(Layer::Sight)
        && let Some(target) = practice.selected.filter(|&unit| unit != 0)
        && target < fighters.len()
        && present(&target)
    {
        let (from, to) = (fighters[0].position, fighters[target].position);
        let clear = arena.layout().line_of_sight(from, to);
        let color = if clear {
            tint(palette::LEAF_5, 1.2, 0.9)
        } else {
            tint(palette::EMBER_4, 1.3, 0.95)
        };
        marks.extend(Mark::line(metres(from), metres(to), 0.06, color));
        let middle = (metres(from) + metres(to)) / 2.0;
        marks.push(Mark::label(
            middle + up * 0.6,
            up,
            format!("{:.2} m", metres(from).distance(metres(to))),
            0.5,
            color,
        ));
    }
    marks
}

/// How `actor` moved on the last tick, in metres a second; none for one
/// that stood still, or on a server's round, whose ticks this client does
/// not run.
pub(super) fn velocity(practice: &Practice, actor: usize) -> Option<Vec2> {
    if practice.remote.is_some() {
        return None;
    }
    let before = practice.previous.get(actor)?;
    let now = metres(practice.arena.fighters()[actor].position);
    let moved = now - Vec2::new(before.x, before.z);
    // A teleport is not a speed.
    (moved.length() > 0.001 && moved.length() < 5.0)
        .then_some(moved * arena_sim::TICKS_PER_SECOND as f32)
}

/// Marks at a unit's rules position slide with its body between ticks.
fn follow(marks: &mut [Mark], drawn: &[(Vec2, Vec2)]) {
    for mark in marks {
        let (Mark::Shape { at, .. } | Mark::Label { at, .. }) = mark;
        if let Some((_, body)) = drawn.iter().find(|(rule, _)| rule == at) {
            *at = *body;
        }
    }
}

#[derive(Component)]
pub(super) struct OverlayInk;

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn draw(
    mut commands: Commands,
    panel: Res<super::Panel>,
    (practice, net): (Res<Practice>, Res<Net>),
    orbit: Res<Orbit>,
    time: Res<Time<Real>>,
    ink: Res<Ink>,
    mut meshes: ResMut<Assets<Mesh>>,
    cameras: Query<(&Camera, &GlobalTransform)>,
    visuals: Query<(&FighterVisual, &Transform)>,
    mut shown: Query<(Entity, &mut Mesh3d), With<OverlayInk>>,
    mut last: Local<Vec<Mark>>,
    mut landing: Local<(u32, f32, Vec<Mark>, Option<SpellId>)>,
) {
    let overlays = &panel.overlays;
    if !overlays.any(practice.zone.is_some()) || !allowed(&practice, net.session.is_some()) {
        for (entity, _) in &shown {
            commands.entity(entity).despawn();
        }
        last.clear();
        return;
    }
    let up = Vec2::new(-orbit.yaw.sin(), -orbit.yaw.cos());
    let mut marks = Vec::new();
    if overlays.shows(Layer::Collision) {
        marks.extend(collision_marks(practice.arena.layout()));
    }
    if overlays.shows(Layer::Spell) {
        let cursor = cameras.single().ok().and_then(|(camera, view)| {
            let hover = platform::read_hover()?;
            let ray = camera.viewport_to_world(view, hover).ok()?;
            aiming::floor_point(ray)
        });
        let mut drawn = Vec::new();
        if let Some(spell) = shown_spell(&practice, overlays) {
            let (target, point) = aimed(&practice, spell, cursor);
            if let Some(mut preview) = practice.arena.preview(0, spell, target, point) {
                // Never one the player is not shown (stealth).
                preview.units.retain(|&unit| practice.shows(unit));
                let allowed = !out_of_reach(&practice, spell, target, point);
                drawn = preview_marks(&practice.arena, &preview, target, allowed, 1.0);
            }
            // The cast that just landed: as it was drawn while it was
            // coming, held a moment and fading.
            if let Some((cast, count)) = practice.landed
                && count != landing.0
            {
                let held = if landing.3 == Some(cast) {
                    std::mem::take(&mut landing.2)
                } else {
                    drawn.clone()
                };
                *landing = (count, LANDED_SECONDS, held, Some(cast));
            }
        }
        if landing.1 > 0.0 {
            landing.1 -= time.delta_secs();
            let share = (landing.1 / LANDED_SECONDS).max(0.0);
            marks.extend(landing.2.iter().cloned().map(|mark| fade(mark, share)));
        } else if !drawn.is_empty() {
            landing.2.clone_from(&drawn);
            landing.3 = shown_spell(&practice, overlays);
            marks.extend(drawn);
        }
    }
    marks.extend(unit_marks(&practice, overlays, up));
    let bodies: Vec<(Vec2, Vec2)> = visuals
        .iter()
        .filter_map(|(unit, at)| {
            let fighter = practice.arena.fighters().get(unit.0)?;
            let body = Vec2::new(at.translation.x, at.translation.z);
            Some((metres(fighter.position), body))
        })
        .collect();
    follow(&mut marks, &bodies);
    if marks == *last && !shown.is_empty() {
        return;
    }
    if marks.is_empty() {
        for (entity, _) in &shown {
            commands.entity(entity).despawn();
        }
        return;
    }
    if let Ok((_, mut mesh)) = shown.single_mut() {
        mesh.0 = meshes.add(marks::mesh(&marks));
    } else {
        let bundle = ink_bundle(&ink, &mut meshes, &marks, LIFT, true);
        commands.spawn((Name::new("Overlays"), OverlayInk, bundle));
    }
    *last = marks;
}

fn fade(mut mark: Mark, share: f32) -> Mark {
    let (Mark::Shape { color, .. } | Mark::Label { color, .. }) = &mut mark;
    color.alpha *= share;
    mark
}

/// Whether the rules refuse the cast for where its target or point is.
fn out_of_reach(
    practice: &Practice,
    spell: SpellId,
    target: Option<usize>,
    point: Option<Position>,
) -> bool {
    use arena_sim::arena::Rejection;
    let checked = match point {
        Some(point) => {
            let turn = practice.aim.turn(spell);
            practice.arena.can_cast_turned(0, spell, point, turn)
        }
        None => practice.arena.can_cast(0, spell, target),
    };
    matches!(
        checked,
        Err(Rejection::OutOfRange
            | Rejection::TooClose
            | Rejection::LineOfSight
            | Rejection::NotFacing
            | Rejection::InvalidPoint)
    )
}
