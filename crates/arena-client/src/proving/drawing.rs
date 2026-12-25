//! The technical drawing on the zone's floor (ADR 0194): the grid and its
//! coordinates, a protractor, the abilities' ranges and shapes with their
//! names, every station with its rule, and dimension lines. All of it is
//! worked out from `proving.toml` and the class files, and drawn as one
//! mesh ([`marks::mesh`]).
use arena_sim::{
    area::Shape,
    map::{Block, Pillar},
};
use bevy::prelude::*;
use serde::Deserialize;

use super::{
    Does, Ground, STRAFE_MM, UnitSpec, facing, glyphs, length_text,
    marks::{self, Form, Mark, right_of},
    offered_spells,
    overlays::{collision_marks, tint},
    place, ranges, shapes, size,
};
use crate::palette;

/// How much of the drawing there is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Detail {
    /// A bare floor.
    Off,
    /// The 5 m grid, the ranges, every shape's outline and one name for each
    /// station; the rest where the player stands.
    #[default]
    Basic,
    /// Every mark at once, wherever the player is.
    Full,
}

impl Detail {
    pub(super) fn id(self) -> &'static str {
        match self {
            Detail::Off => "off",
            Detail::Basic => "basic",
            Detail::Full => "full",
        }
    }
}

/// The heights of the drawing's lettering (m).
const TITLE: f32 = 0.6;
const NOTE: f32 = 0.5;
const SMALL: f32 = 0.44;
/// How far a dimension line stands off what it measures, and how long the
/// ticks at its ends are (m).
const CLEAR: f32 = 0.6;
const TICK: f32 = 0.4;
/// The protractor's circle: between the 10 and the 18 m ring (m).
const PROTRACTOR: f32 = 11.0;
/// Where the names of the near ranges' abilities start, clear of the
/// protractor and its numbers (m to either side of the origin).
const NAMES: f32 = 13.6;

/// How near a station its measures and rule show, and how far the 1 m lines
/// reach from the player (m).
const NEAR: f32 = 12.0;
const FINE: f32 = 8.0;
/// How near a dummy on a ring the names of the ring's abilities show (m).
const AT_DUMMY: f32 = 3.0;

/// The drawing's inks.
struct Inks {
    pale: LinearRgba,
    faint: LinearRgba,
    range: LinearRgba,
    shape: LinearRgba,
    station: LinearRgba,
}

/// Everything marked on the floor, to scale.
pub(super) fn floor_marks(detail: Detail) -> Vec<Mark> {
    if detail == Detail::Off {
        return Vec::new();
    }
    let ground = Ground::get();
    let half = metres(ground.half_mm);
    let full = detail == Detail::Full;
    let inks = if full {
        Inks {
            pale: tint(palette::NIGHT_12, 1.0, 0.9),
            faint: tint(palette::NIGHT_12, 0.9, 0.5),
            range: tint(palette::SKY_6, 1.0, 0.95),
            shape: tint(palette::GOLD_5, 1.0, 0.95),
            station: tint(palette::LEAF_6, 1.0, 0.95),
        }
    } else {
        // Neutral lines, and one accent for the shapes.
        let pale = tint(palette::NIGHT_12, 1.0, 0.75);
        Inks {
            pale,
            faint: tint(palette::NIGHT_12, 0.9, 0.4),
            range: pale,
            shape: tint(palette::GOLD_5, 0.9, 0.85),
            station: pale,
        }
    };
    let (fine, strengths) = if full {
        (0.0, [0.2, 0.75])
    } else {
        (FINE, [0.14, 0.2])
    };
    let grid = Form::Grid { half, fine };
    let ink = tint(palette::NIGHT_11, 0.85, 0.85);
    let grid = Mark::shape(Vec2::ZERO, Vec2::NEG_Y, grid, ink, strengths[0]);
    let mut marks = vec![grid.banded(strengths[1])];
    axes(&mut marks, half, &inks, full);
    protractor(&mut marks, &inks, full);
    range_rings(&mut marks, ground, &inks, full);
    circles(&mut marks, ground, &inks, full);
    cones(&mut marks, ground, &inks, full);
    lanes(&mut marks, ground, &inks, full);
    if full {
        marks.extend(collision_marks(&ground.layout()));
    }
    for spec in &ground.units {
        station(&mut marks, ground, spec, &inks, full);
    }
    cover(&mut marks, ground, &inks, full);
    spots(&mut marks, ground, &inks, full);
    if full {
        crossings(&mut marks, ground, half, inks.faint);
    }
    marks
}

fn metres(mm: i32) -> f32 {
    mm as f32 / 1000.0
}

fn length(mm: i32) -> String {
    length_text(mm.unsigned_abs())
}

/// A distance in metres as the drawing writes it.
fn far(metres: f32) -> String {
    length_text((metres * 10.0).round() as u32 * 100)
}

/// Shows what was drawn after the first `kept` marks only near `of`.
fn only_near(marks: &mut [Mark], kept: usize, of: Vec2, reach: f32) {
    for mark in &mut marks[kept..] {
        *mark = mark.clone().near(of, reach);
    }
}

/// How near a station its measures show: from the spot one comes to it from
/// they are whole.
fn station_reach(ground: &Ground, id: &str, at: Vec2) -> f32 {
    let spot = ground.spots.iter().find(|spot| spot.id == id);
    let away = spot.map_or(0.0, |spot| marks::metres(place(spot.at)).distance(at));
    NEAR.max(away / 0.75 + 0.5)
}

/// The first two of `names` and how many more there are.
fn first_two(names: impl Iterator<Item = &'static str>) -> Vec<String> {
    let names: Vec<_> = names.map(str::to_uppercase).collect();
    let mut first = names[..names.len().min(2)].to_vec();
    if names.len() > 2 {
        first[1] += &format!(" +{}", names.len() - 2);
    }
    first
}

/// The abilities whose area is `shape`.
fn shape_names(shape: Shape) -> String {
    first_two(
        offered_spells()
            .map(|spell| spell.spell())
            .filter_map(|def| {
                let area = def.area.as_ref()?;
                (size(area.shape) == size(shape)).then_some(def.name)
            }),
    )
    .join(", ")
}

/// A line that measures from `from` to `to`, a tick at either end and its
/// length lying `beside` it.
fn dimension(
    marks: &mut Vec<Mark>,
    (from, to): (Vec2, Vec2),
    beside: Vec2,
    up: Vec2,
    text: String,
    ink: LinearRgba,
) {
    marks.extend(Mark::line(from, to, 0.05, ink));
    let across = right_of((to - from).normalize_or_zero()) * TICK / 2.0;
    for end in [from, to] {
        marks.extend(Mark::line(end - across, end + across, 0.05, ink));
    }
    // Clear of the line by the half of the text that lies toward it.
    let half = Vec2::new(glyphs::width(&text) * NOTE / 2.0, NOTE / 2.0);
    let clear = (beside.dot(right_of(up)) * half.x).abs() + (beside.dot(up) * half.y).abs();
    let at = (from + to) / 2.0 + beside * (clear + 0.22);
    marks.push(Mark::label(at, up, text, NOTE, ink));
}

/// The two axes with their metres (every other number only near it), in full
/// the floor's edges too, and the compass.
fn axes(marks: &mut Vec<Mark>, half: f32, inks: &Inks, full: bool) {
    let axis = tint(palette::NIGHT_12, 0.9, if full { 0.7 } else { 0.42 });
    for along in [Vec2::X, Vec2::Y] {
        marks.extend(Mark::line(-along * half, along * half, 0.1, axis));
    }
    let up = Vec2::NEG_Y;
    let steps = (half / 5.0) as i32;
    for step in (-steps + 1..steps).filter(|&step| step != 0) {
        let there = step as f32 * 5.0;
        let text = format!("{}", step * 5);
        let size = if step % 2 == 0 { 0.55 } else { NOTE };
        for (at, clear) in [
            (Vec2::new(there, 0.55), Vec2::X),
            (Vec2::new(0.85, there), Vec2::NEG_Y),
        ] {
            if full {
                marks.push(Mark::label(at, up, text.clone(), size, inks.pale));
                continue;
            }
            // Beside the grid's line, not on it.
            let half = Vec2::new(glyphs::width(&text), 1.0) * size / 2.0 + Vec2::splat(0.15);
            let number = Mark::label(at + clear * half, up, text.clone(), size, inks.pale);
            marks.push(if step % 2 == 0 {
                number
            } else {
                number.near(at, NEAR)
            });
        }
        if full {
            let edge = half - 0.9;
            for at in [
                Vec2::new(there, -edge),
                Vec2::new(there, edge),
                Vec2::new(-edge, there),
                Vec2::new(edge, there),
            ] {
                marks.push(Mark::label(at, up, text.clone(), TITLE, inks.pale));
            }
        }
    }
    let origin = if full { inks.shape } else { inks.pale };
    marks.push(Mark::ring(Vec2::ZERO, 0.5, origin, 0.0).banded(0.08));
    for (letter, way) in [
        ("N", Vec2::NEG_Y),
        ("E", Vec2::X),
        ("S", Vec2::Y),
        ("W", Vec2::NEG_X),
    ] {
        for (reach, size) in [(1.35, 0.6), (half - 2.9, 2.2)] {
            // Once, at the floor's edge, but north at the origin too.
            if !full && reach < 2.0 && letter != "N" {
                continue;
            }
            let ink = if letter == "N" { origin } else { inks.pale };
            marks.push(Mark::label(way * reach, up, letter, size, ink));
        }
    }
}

/// The place of every ten-metre crossing, where nothing else is written and
/// nothing stands.
fn crossings(marks: &mut Vec<Mark>, ground: &Ground, half: f32, ink: LinearRgba) {
    let layout = ground.layout();
    let mut taken: Vec<(Vec2, Vec2)> = marks.iter().filter_map(Mark::words).collect();
    taken.extend(cover_sides(&layout.blocks, &layout.pillars));
    let steps = (half / 10.0) as i32;
    for x in (-steps + 1..steps).filter(|&x| x != 0) {
        for z in (-steps + 1..steps).filter(|&z| z != 0) {
            let at = Vec2::new(x as f32 * 10.0 + 0.15, z as f32 * 10.0 - 0.32);
            let text = format!("{}, {}", x * 10, z * 10);
            let mark = Mark::text(at, Vec2::NEG_Y, text, SMALL, ink);
            let clear = mark.words().is_some_and(|(min, max)| {
                !taken
                    .iter()
                    .any(|(from, to)| min.cmplt(*to).all() && max.cmpgt(*from).all())
            });
            if clear {
                marks.push(mark);
            }
        }
    }
}

/// The corners (min, max) of all that stands on the floor.
pub(super) fn cover_sides(
    blocks: &[Block],
    pillars: &[Pillar],
) -> impl Iterator<Item = (Vec2, Vec2)> {
    let blocks = blocks
        .iter()
        .map(|block| (marks::metres(block.rect.min), marks::metres(block.rect.max)));
    let pillars = pillars.iter().map(|pillar| {
        let half = Vec2::new(metres(pillar.half_x), metres(pillar.half_z));
        let at = marks::metres(pillar.center);
        (at - half, at + half)
    });
    blocks.chain(pillars)
}

/// Bearings about the origin: a tick every five degrees, a number every
/// thirty; short of full a short tick every thirty on the origin's ring.
fn protractor(marks: &mut Vec<Mark>, inks: &Inks, full: bool) {
    if !full {
        for bearing in (0..360).step_by(30) {
            let way = marks::toward(facing(f64::from(bearing)));
            let ends = (way * 0.5, way * 0.85);
            marks.extend(Mark::line(ends.0, ends.1, 0.05, inks.pale));
        }
        return;
    }
    marks.push(Mark::ring(Vec2::ZERO, PROTRACTOR, inks.faint, 0.0).banded(0.04));
    for bearing in (0..360).step_by(5) {
        let way = marks::toward(facing(f64::from(bearing)));
        let (long, width) = match bearing {
            _ if bearing % 30 == 0 => (0.9, 0.06),
            _ if bearing % 15 == 0 => (0.6, 0.05),
            _ => (0.35, 0.04),
        };
        marks.extend(Mark::line(
            way * PROTRACTOR,
            way * (PROTRACTOR + long),
            width,
            inks.pale,
        ));
        if bearing % 30 == 0 {
            // Off the axes, which would run through the number.
            let aside = if bearing % 90 == 0 { 0.75 } else { 0.0 };
            let at = way * (PROTRACTOR + 1.4) - right_of(way) * aside;
            let text = format!("{bearing}°");
            marks.push(Mark::label(at, Vec2::NEG_Y, text, NOTE, inks.pale));
        }
    }
}

/// How far past the fan's ends the rings run (degrees).
const FAN_MARGIN: f64 = 6.0;

/// The rings at the abilities' ranges about the origin, over the fan their
/// dummies stand in: each dummy's distance beside it, and at the ring's end,
/// left and right by turns, its range and whose it is; short of full whose
/// it is only while the player stands at its dummy, behind it.
fn range_rings(marks: &mut Vec<Mark>, ground: &Ground, inks: &Inks, full: bool) {
    let fan = &ground.fan;
    let ranges = ranges();
    let (from, to) = (fan.from_degrees - FAN_MARGIN, fan.to_degrees + FAN_MARGIN);
    let middle = marks::toward(facing((from + to) / 2.0));
    let half_angle = ((to - from) / 2.0).to_radians() as f32;
    let on = |bearing: f64, reach: f32| marks::toward(facing(bearing)) * reach;
    let up = Vec2::NEG_Y;
    let thin = tint(palette::SKY_6, 0.9, 0.45);
    let most = ranges.last().map_or(0.0, |&range| range as f32 / 1000.0);
    if full {
        for bearing in [from, to] {
            marks.extend(Mark::line(Vec2::ZERO, on(bearing, most), 0.04, thin));
        }
    }
    for (index, &range) in ranges.iter().enumerate() {
        let radius = range as f32 / 1000.0;
        let form = Form::Arc { radius, half_angle };
        marks.push(Mark::shape(Vec2::ZERO, middle, form, inks.range, 0.0));

        // Its dummy, measured from the origin.
        let bearing = fan.bearing(index, ranges.len());
        let way = on(bearing, 1.0);
        if full {
            marks.extend(Mark::line(Vec2::ZERO, way * radius, 0.03, thin));
            let across = right_of(way) * TICK / 2.0;
            let end = way * radius;
            marks.extend(Mark::line(end - across, end + across, 0.05, inks.range));
        }
        let inward = if bearing > -1.0 { -1.0 } else { 1.0 };
        let text = length_text(range);
        let clear = 0.75 + glyphs::width(&text) * TITLE / 2.0;
        let beside = way * radius + Vec2::new(inward * clear, 0.0);
        marks.push(Mark::label(beside, up, text.clone(), TITLE, inks.range));

        let names = first_two(
            offered_spells()
                .map(|spell| spell.spell())
                .filter(|def| u32::from(def.range) == range)
                .map(|def| def.name),
        );
        if !full {
            let dummy = way * radius;
            for (row, name) in names.iter().rev().enumerate() {
                let at = dummy + up * (1.05 + row as f32 * 0.6);
                let name = Mark::label(at, up, name, SMALL, inks.range);
                marks.push(name.near(dummy, AT_DUMMY));
            }
            continue;
        }

        // Its end, on the side its dummy is not.
        let (side, last) = if index.is_multiple_of(2) {
            (-1.0, from)
        } else {
            (1.0, to)
        };
        let end = on(last, radius);
        let wide = glyphs::width(&text) * TITLE;
        let at = end + Vec2::new(side * (0.35 + wide / 2.0), 0.0);
        marks.push(Mark::label(at, up, text, TITLE, inks.range));
        let names = names.join(", ");
        let past = end.x.abs() + 0.35 + wide + 0.4;
        let start = past.max(NAMES);
        if start > past + 0.5 {
            let line = [past, start - 0.3].map(|x| Vec2::new(side * x, end.y));
            marks.extend(Mark::line(line[0], line[1], 0.03, thin));
        }
        let long = glyphs::width(&names) * SMALL;
        let at = Vec2::new(side * (start + long / 2.0), end.y);
        marks.push(Mark::label(at, up, names, SMALL, inks.range));
    }
}

/// Circles by radius about one spot, their radii along the spoke ahead and
/// their abilities in a column to the left.
fn circles(marks: &mut Vec<Mark>, ground: &Ground, inks: &Inks, full: bool) {
    let station = &ground.shapes.circles;
    let at = marks::metres(place(station.at));
    let mut radii: Vec<(f32, Shape)> = shapes()
        .into_iter()
        .filter_map(|shape| match shape {
            Shape::Circle { radius, .. } if radius <= station.room_mm => {
                Some((radius as f32 / 1000.0, shape))
            }
            _ => None,
        })
        .collect();
    radii.sort_by(|a, b| a.0.total_cmp(&b.0));
    let most = radii.last().map_or(0.0, |(radius, _)| *radius);
    let up = Vec2::NEG_Y;
    for &(radius, _) in &radii {
        marks.push(Mark::ring(at, radius, inks.shape, 0.0));
    }
    let kept = marks.len();
    marks.extend(Mark::line(at, at + up * most, 0.04, inks.shape));
    for (row, &(radius, shape)) in radii.iter().enumerate() {
        let text = far(radius);
        let from = at + up * (radius - 0.4) + Vec2::X * 0.2;
        marks.push(Mark::text(from, up, text.clone(), NOTE, inks.shape));
        // Its line in the column, between the grid's lines.
        let height = row as f32 + 0.5;
        let end = at + Vec2::new(-most - 0.7, -height);
        if full {
            // A leader from the circle.
            let on = (radius * radius - height * height).max(0.0).sqrt();
            let start = at + Vec2::new(-on, -height);
            let thin = inks.shape.with_alpha(0.4);
            marks.extend(Mark::line(start, end, 0.03, thin));
        }
        let names = format!("{text}: {}", shape_names(shape));
        let long = glyphs::width(&names) * SMALL;
        let middle = end - Vec2::X * (0.25 + long / 2.0);
        marks.push(Mark::label(middle, up, names, SMALL, inks.shape));
    }
    if !full {
        only_near(marks, kept, at, NEAR);
    }
}

/// How much of its colour fills a shape.
fn fill(full: bool) -> f32 {
    if full { 0.05 } else { 0.025 }
}

/// Cones side by side, each with its radius, its angle and its abilities.
fn cones(marks: &mut Vec<Mark>, ground: &Ground, inks: &Inks, full: bool) {
    let station = &ground.shapes.cones;
    let along = marks::toward(facing(station.faces));
    let mut cones: Vec<(u32, u16, Shape)> = shapes()
        .into_iter()
        .filter_map(|shape| match shape {
            Shape::Cone {
                radius, half_angle, ..
            } if radius <= station.room_mm => Some((radius, half_angle, shape)),
            _ => None,
        })
        .collect();
    cones.sort_by_key(|&(radius, half_angle, _)| (radius, half_angle));
    let middle = (cones.len().max(1) - 1) as f32 / 2.0;
    for (index, &(radius, half_angle, shape)) in cones.iter().enumerate() {
        let apart = station.apart_mm as f32 / 1000.0;
        let centre = marks::metres(place(station.at));
        let at = centre + right_of(along) * (index as f32 - middle) * apart;
        let reach = radius as f32 / 1000.0;
        let half_angle = marks::radians(half_angle);
        let form = Form::Cone {
            radius: reach,
            half_angle,
        };
        marks.push(Mark::shape(at, along, form, inks.shape, fill(full)));
        let kept = marks.len();
        let angle = format!("{}°", (half_angle.to_degrees() * 2.0).round());
        let past = at + along * (reach + 0.7);
        dimension(
            marks,
            (at, at + along * reach),
            right_of(along),
            along,
            length_text(radius),
            inks.shape,
        );
        let arc = Form::Arc {
            radius: 1.6,
            half_angle,
        };
        marks.push(Mark::shape(at, along, arc, inks.shape, 0.0).banded(0.04));
        let beside = at + along * 2.4 - right_of(along) * 0.75;
        marks.push(Mark::label(beside, along, angle, NOTE, inks.shape));
        marks.push(Mark::label(
            past,
            along,
            shape_names(shape),
            SMALL,
            inks.shape,
        ));
        if !full {
            // All of them from any one's start.
            only_near(marks, kept, centre, NEAR.max(middle * apart / 0.75 + 0.5));
        }
    }
}

/// Lanes from one spot, each with its length, its width and its abilities.
fn lanes(marks: &mut Vec<Mark>, ground: &Ground, inks: &Inks, full: bool) {
    let station = &ground.shapes.lanes;
    let at = marks::metres(place(station.at));
    let along = marks::toward(facing(station.faces));
    let right = right_of(along);
    for shape in shapes() {
        let Shape::Line {
            length: long,
            width: wide,
            ..
        } = shape
        else {
            continue;
        };
        if long > station.room_mm {
            continue;
        }
        let (reach, half) = (long as f32 / 1000.0, wide as f32 / 2000.0);
        let form = Form::Lane {
            length: reach,
            width: half * 2.0,
        };
        marks.push(Mark::shape(at, along, form, inks.shape, fill(full)));
        let kept = marks.len();
        let end = at + along * reach;
        let side = right * (half + CLEAR);
        dimension(
            marks,
            (at + side, end + side),
            right,
            along,
            length_text(long),
            inks.shape,
        );
        let over = end + along * CLEAR;
        dimension(
            marks,
            (over - right * half, over + right * half),
            along,
            along,
            length_text(wide),
            inks.shape,
        );
        let names = shape_names(shape);
        marks.push(Mark::label(
            over + along * 1.4,
            along,
            names,
            SMALL,
            inks.shape,
        ));
        if !full {
            // From anywhere along it.
            let middle = at + along * (reach / 2.0);
            only_near(marks, kept, middle, NEAR.max(reach / 1.5 + 0.5));
        }
    }
}

/// A unit's name on the floor before it and its rule, with its path, its
/// watch circle and the distances between it and its like.
fn station(marks: &mut Vec<Mark>, ground: &Ground, spec: &UnitSpec, inks: &Inks, full: bool) {
    let at = marks::metres(place(spec.at));
    // Read the way one comes to it from its spot.
    let up = ground
        .spots
        .iter()
        .find(|spot| spot.id == spec.id)
        .map_or(Vec2::NEG_Y, |spot| marks::toward(facing(spot.faces)));
    let right = right_of(up);
    let mut before = 1.9;
    // What shows from afar goes first, its measures after.
    let mut measures = Vec::new();
    let rule = if let Some(round) = &spec.round {
        let radius = metres(round.radius_mm);
        before += radius;
        let ring = Mark::ring(at, radius, inks.station, 0.0).banded(0.04);
        marks.push(ring.dashed(0.3));
        dimension(
            &mut measures,
            (at, at + right * radius),
            -up,
            up,
            length(round.radius_mm),
            inks.station,
        );
        Some(format!(
            "{} WITHIN {}",
            round.count + 1,
            length(round.radius_mm)
        ))
    } else if let Some(row) = &spec.row {
        let step = marks::metres(place(row.step));
        let apart = far(step.length());
        for index in 0..row.count - 1 {
            let from = at + step * index as f32 + right * 1.2;
            let ends = (from, from + step);
            dimension(&mut measures, ends, right, up, apart.clone(), inks.station);
        }
        Some(format!("{}, {apart} APART", row.count))
    } else {
        match spec.does {
            Does::Strafe => {
                let across = right_of(marks::toward(facing(spec.faces))) * metres(STRAFE_MM);
                let path = Mark::line(at - across, at + across, 0.07, inks.station);
                marks.extend(path.map(|path| path.dashed(0.5)));
                let tick = across.perp().normalize_or_zero() * TICK;
                for end in [at - across, at + across] {
                    measures.extend(Mark::line(end - tick, end + tick, 0.06, inks.station));
                }
                Some(format!("±{}", length(STRAFE_MM)))
            }
            Does::Attack | Does::Cast => {
                let watch = metres(spec.watch_mm as i32);
                let ink = if full {
                    inks.station.with_alpha(0.6)
                } else {
                    inks.faint
                };
                marks.push(Mark::ring(at, watch, ink, 0.0).dashed(0.6));
                let acts = if spec.does == Does::Cast {
                    "CASTS"
                } else {
                    "ATTACKS"
                };
                Some(format!("{acts} WITHIN {}", far(watch)))
            }
            Does::Stand => (spec.rest_percent < 100).then(|| format!("{}%", spec.rest_percent)),
        }
    };
    let note = spec
        .note
        .map_or(at - up * before, |note| at + marks::metres(place(note)));
    let name = spec.name.to_uppercase();
    let (title, under) = if full {
        let title = rule.map_or(name.clone(), |rule| format!("{name}: {rule}"));
        (title, Some(format!("{} FROM ORIGIN", far(at.length()))))
    } else {
        (name, rule)
    };
    marks.push(Mark::label(note, up, title, TITLE, inks.station));
    if let Some(under) = under {
        let size = if full { SMALL } else { NOTE };
        let line = Mark::label(note - up * 0.75, up, under, size, inks.station);
        measures.push(line);
    }
    if !full {
        only_near(&mut measures, 0, at, station_reach(ground, &spec.id, at));
    }
    marks.append(&mut measures);
}

/// The pillars and blocks: what each is, its height, and its sides.
fn cover(marks: &mut Vec<Mark>, ground: &Ground, inks: &Inks, full: bool) {
    let layout = ground.layout();
    let names = ground
        .blocks
        .iter()
        .map(|spec| {
            let high = format!("{} HIGH", length(spec.top_mm));
            (spec.name.to_uppercase(), high)
        })
        .chain(
            ground
                .pillars
                .iter()
                .map(|_| ("PILLAR".to_owned(), "BLOCKS SIGHT".to_owned())),
        );
    let up = Vec2::NEG_Y;
    for ((name, rule), (min, max)) in names.zip(cover_sides(&layout.blocks, &layout.pillars)) {
        let middle = (min.x + max.x) / 2.0;
        let title = if full {
            format!("{name}: {rule}")
        } else {
            name
        };
        let at = Vec2::new(middle, max.y + 2.1);
        marks.push(Mark::label(at, up, title, TITLE, inks.pale));
        let kept = marks.len();
        let near = max.y + CLEAR;
        dimension(
            marks,
            (Vec2::new(min.x, near), Vec2::new(max.x, near)),
            Vec2::Y,
            up,
            far(max.x - min.x),
            inks.pale,
        );
        let side = max.x + CLEAR;
        dimension(
            marks,
            (Vec2::new(side, max.y), Vec2::new(side, min.y)),
            Vec2::X,
            up,
            far(max.y - min.y),
            inks.pale,
        );
        if !full {
            let under = at - up * 0.75;
            marks.push(Mark::label(under, up, rule, NOTE, inks.pale));
            only_near(marks, kept, (min + max) / 2.0, NEAR);
        }
    }
}

/// The places the panel goes to: a diamond, the way one arrives facing, and
/// the name; short of full only the names of the shapes' places, which no
/// unit or block names, and the diamonds near the player.
fn spots(marks: &mut Vec<Mark>, ground: &Ground, inks: &Inks, full: bool) {
    let ink = if full {
        tint(palette::TEAL_4, 1.3, 0.95)
    } else {
        inks.faint
    };
    for spot in &ground.spots {
        let at = marks::metres(place(spot.at));
        // The origin has the compass about it.
        let origin = at == Vec2::ZERO;
        if origin && !full {
            continue;
        }
        let up = marks::toward(facing(spot.faces));
        let right = right_of(up);
        let kept = marks.len();
        let corners = [up, right, -up, -right].map(|way| at + way * 0.75);
        for (index, &corner) in corners.iter().enumerate() {
            marks.extend(Mark::line(corner, corners[(index + 1) % 4], 0.06, ink));
        }
        marks.extend(Mark::line(at + up * 0.75, at + up * 1.3, 0.08, ink));
        if !full {
            only_near(marks, kept, at, NEAR);
        }
        let shapes = &ground.shapes;
        let shapes = [shapes.circles.at, shapes.cones.at, shapes.lanes.at];
        if !origin && (full || shapes.contains(&spot.at)) {
            let name = spot.name.to_uppercase();
            let (size, ink) = if full {
                (NOTE, ink)
            } else {
                (TITLE, inks.shape)
            };
            marks.push(Mark::label(at - up * 1.25, up, name, size, ink));
        }
    }
}
