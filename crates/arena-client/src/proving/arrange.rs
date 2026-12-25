//! Keeps the floor's words off its lines (ADR 0194): each label looks for
//! clear floor near where it was put, and what still runs under one is
//! broken there. A shape's outline is never broken; its words must find
//! room.
use std::f32::consts::PI;

use bevy::prelude::*;

use super::marks::{Form, Mark, Near, right_of};

/// The clear floor round a label (m).
pub(super) const PAD: f32 = 0.12;
/// How far apart the places are that a label tries (m).
const STEP: f32 = 0.1;

/// The corners (min, max) of an upright part of the floor.
pub(super) type Area = (Vec2, Vec2);

pub(super) fn grown((min, max): Area, by: f32) -> Area {
    (min - by, max + by)
}

pub(super) fn meet(a: Area, b: Area) -> bool {
    a.0.cmplt(b.1).all() && a.1.cmpgt(b.0).all()
}

/// The part of the way from `from` to `to` inside `area`, in metres along it.
pub(super) fn inside(from: Vec2, to: Vec2, area: Area) -> Option<(f32, f32)> {
    let way = to - from;
    let long = way.length();
    let (mut enter, mut leave) = (0.0_f32, 1.0_f32);
    for axis in 0..2 {
        if way[axis].abs() < 1e-6 {
            if from[axis] <= area.0[axis] || from[axis] >= area.1[axis] {
                return None;
            }
            continue;
        }
        let a = (area.0[axis] - from[axis]) / way[axis];
        let b = (area.1[axis] - from[axis]) / way[axis];
        enter = enter.max(a.min(b));
        leave = leave.min(a.max(b));
    }
    (enter < leave).then_some((enter * long, leave * long))
}

/// The turns from `along` at which a circle's line within `half` of it lies
/// inside `area`.
fn turns(at: Vec2, along: Vec2, radius: f32, half: f32, area: Area) -> Vec<(f32, f32)> {
    let nearest = at.clamp(area.0, area.1).distance(at);
    let farthest = (area.0 - at).abs().max((area.1 - at).abs()).length();
    if radius <= nearest || radius >= farthest {
        return Vec::new();
    }
    let across = right_of(along);
    let mut ends = vec![-half, half];
    for axis in 0..2 {
        for side in [area.0[axis], area.1[axis]] {
            let off = side - at[axis];
            let rest = radius * radius - off * off;
            if rest <= 0.0 {
                continue;
            }
            for other in [rest.sqrt(), -rest.sqrt()] {
                let mut point = Vec2::ZERO;
                point[axis] = off;
                point[1 - axis] = other;
                let turn = point.dot(across).atan2(point.dot(along));
                if turn.abs() < half {
                    ends.push(turn);
                }
            }
        }
    }
    ends.sort_by(f32::total_cmp);
    let mut found: Vec<(f32, f32)> = Vec::new();
    for pair in ends.windows(2) {
        let (sin, cos) = ((pair[0] + pair[1]) / 2.0).sin_cos();
        let point = at + (across * sin + along * cos) * radius;
        if pair[0] < pair[1] && point.cmpgt(area.0).all() && point.cmplt(area.1).all() {
            match found.last_mut() {
                Some(last) if last.1 == pair[0] => last.1 = pair[1],
                _ => found.push((pair[0], pair[1])),
            }
        }
    }
    found
}

/// A filled lane is a line; any other is a shape with an outline.
fn is_line(form: Form, fill: f32) -> bool {
    matches!(form, Form::Lane { .. }) && fill == 1.0
}

/// How much of a line or curve lies inside `area` (m): the grid's 5 m
/// lines, and for a shape its outline.
pub(super) fn crossed(mark: &Mark, area: Area) -> f32 {
    let Mark::Shape {
        at,
        along,
        form,
        fill,
        ..
    } = mark
    else {
        return 0.0;
    };
    let (at, along) = (*at, *along);
    let across = right_of(along);
    let spot = |x: f32, y: f32| at + across * x + along * y;
    let run = |from: Vec2, to: Vec2, area| inside(from, to, area).map_or(0.0, |(a, b)| b - a);
    let round = |radius: f32, half: f32| -> f32 {
        let turns = turns(at, along, radius, half, area);
        turns.iter().map(|(a, b)| (b - a) * radius).sum()
    };
    match *form {
        Form::Grid { min, max, .. } => {
            // Its frame is the floor's own, with z turned about.
            let part = (Vec2::new(min.x, -max.y), Vec2::new(max.x, -min.y));
            let shared = (area.0.max(part.0), area.1.min(part.1));
            if shared.0.cmpge(shared.1).any() {
                return 0.0;
            }
            let size = shared.1 - shared.0;
            let lines = |axis: usize| {
                let first = (shared.0[axis] / 5.0).ceil();
                ((shared.1[axis] / 5.0).floor() - first + 1.0).max(0.0)
            };
            lines(0) * size.y + lines(1) * size.x
        }
        Form::Ring { radius } => round(radius, PI),
        Form::Arc { radius, half_angle } => round(radius, half_angle),
        Form::Lane { length, width } if is_line(*form, *fill) => {
            run(at, spot(0.0, length), grown(area, width / 2.0))
        }
        Form::Lane { length, width } => {
            let half = width / 2.0;
            let corners = [
                spot(-half, 0.0),
                spot(half, 0.0),
                spot(half, length),
                spot(-half, length),
            ];
            (0..4)
                .map(|side| run(corners[side], corners[(side + 1) % 4], area))
                .sum()
        }
        Form::Cone { radius, half_angle } => {
            let (sin, cos) = half_angle.sin_cos();
            let sides = [-sin, sin].map(|sin| run(at, spot(sin * radius, cos * radius), area));
            sides[0] + sides[1] + round(radius, half_angle)
        }
    }
}

/// Whether a line under a label may be broken for it.
fn breaks(mark: &Mark) -> bool {
    match mark {
        Mark::Shape { form, fill, .. } => match form {
            Form::Grid { .. } | Form::Ring { .. } | Form::Arc { .. } => true,
            Form::Lane { .. } => is_line(*form, *fill),
            Form::Cone { .. } => false,
        },
        Mark::Label { .. } => false,
    }
}

/// `mark` without what lies inside `area`, and that part; none if nothing
/// does.
fn broken(mark: &Mark, area: Area) -> Option<(Vec<Mark>, Vec<Mark>)> {
    let Mark::Shape {
        at, along, form, ..
    } = mark
    else {
        return None;
    };
    let with = |new_at: Vec2, new_along: Vec2, new_form: Form| {
        let mut part = mark.clone();
        if let Mark::Shape {
            at, along, form, ..
        } = &mut part
        {
            (*at, *along, *form) = (new_at, new_along, new_form);
        }
        part
    };
    let (mut kept, mut gone) = (Vec::new(), Vec::new());
    match *form {
        Form::Grid { fine, min, max } => {
            let hole = (
                Vec2::new(area.0.x, -area.1.y).max(min),
                Vec2::new(area.1.x, -area.0.y).min(max),
            );
            if hole.0.cmpge(hole.1).any() {
                return None;
            }
            let part = |min: Vec2, max: Vec2| with(*at, *along, Form::Grid { fine, min, max });
            for (from, to) in [
                (min, Vec2::new(max.x, hole.0.y)),
                (Vec2::new(min.x, hole.1.y), max),
                (Vec2::new(min.x, hole.0.y), Vec2::new(hole.0.x, hole.1.y)),
                (Vec2::new(hole.1.x, hole.0.y), Vec2::new(max.x, hole.1.y)),
            ] {
                if from.cmplt(to).all() {
                    kept.push(part(from, to));
                }
            }
            gone.push(part(hole.0, hole.1));
        }
        Form::Lane { length, width } => {
            let (from, to) = inside(*at, *at + *along * length, grown(area, width / 2.0))?;
            let part = |from: f32, to: f32| {
                let length = to - from;
                with(*at + *along * from, *along, Form::Lane { length, width })
            };
            for (from, to) in [(0.0, from), (to, length)] {
                if to - from > 0.01 {
                    kept.push(part(from, to));
                }
            }
            gone.push(part(from, to));
        }
        Form::Ring { radius } | Form::Arc { radius, .. } => {
            let half = match *form {
                Form::Arc { half_angle, .. } => half_angle,
                _ => PI,
            };
            let cuts = turns(*at, *along, radius, half, area);
            if cuts.is_empty() {
                return None;
            }
            let part = |from: f32, to: f32| {
                let (sin, cos) = ((from + to) / 2.0).sin_cos();
                let way = right_of(*along) * sin + *along * cos;
                let half_angle = (to - from) / 2.0;
                with(*at, way.normalize(), Form::Arc { radius, half_angle })
            };
            let mut start = -half;
            for &(from, to) in &cuts {
                if (from - start) * radius > 0.01 {
                    kept.push(part(start, from));
                }
                gone.push(part(from, to));
                start = to;
            }
            if (half - start) * radius > 0.01 {
                kept.push(part(start, half));
            }
        }
        Form::Cone { .. } => return None,
    }
    Some((kept, gone))
}

/// What no label may lie on: blocks and bodies for all of them, and for the
/// ones that go with a dummy the floor behind each dummy too.
pub(super) struct Taken {
    pub(super) solid: Vec<Area>,
    /// From each dummy to where it stops hiding the floor.
    pub(super) hidden: Vec<(Vec2, Vec2)>,
    /// Half the floor's side (m).
    pub(super) half: f32,
}

/// Half a dummy's width with its arms (m).
pub(super) const DUMMY: f32 = 0.45;

/// Moves labels to clear floor, breaks what still runs under them, and puts
/// the words over the lines.
pub(super) fn arrange(marks: Vec<Mark>, taken: &Taken) -> Vec<Mark> {
    let (mut labels, mut lines): (Vec<_>, Vec<_>) = marks
        .into_iter()
        .partition(|mark| matches!(mark, Mark::Label { .. }));
    // The ones that may go far choose last, so nothing is put on them after.
    let mut order: Vec<usize> = (0..labels.len()).collect();
    order.sort_by(|&a, &b| labels[a].roams().total_cmp(&labels[b].roams()));
    for index in order {
        let place = clear_place(index, &labels, &lines, taken);
        if let Mark::Label { at, .. } = &mut labels[index] {
            *at = place;
        }
    }
    for label in &labels {
        let Some(words) = label.words() else { continue };
        let area = grown(words, PAD);
        let mut left = Vec::with_capacity(lines.len());
        for line in lines {
            // Already the part that shows only while this label does not.
            let own = label.shows_near().zip(line.shows_near());
            if own.is_some_and(|(near, line)| line == Near { away: true, ..near }) {
                left.push(line);
                continue;
            }
            let parts = breaks(&line).then(|| broken(&line, area)).flatten();
            let Some((kept, gone)) = parts else {
                left.push(line);
                continue;
            };
            left.extend(kept);
            // Whole again while the label does not show.
            if let (Some(near), None) = (label.shows_near(), line.shows_near()) {
                let away = Near { away: true, ..near };
                left.extend(gone.into_iter().map(|part| part.shown(away)));
            }
        }
        lines = left;
    }
    lines.append(&mut labels);
    lines
}

/// Where label `index` lies best: on nothing solid and no other label, over
/// as little of any line as can be, and then as near as can be.
fn clear_place(index: usize, labels: &[Mark], lines: &[Mark], taken: &Taken) -> Vec2 {
    let label = &labels[index];
    let (Mark::Label { at, .. }, Some(words)) = (label, label.words()) else {
        return Vec2::ZERO;
    };
    let roam = label.roams();
    if roam == 0.0 {
        return *at;
    }
    let of_dummy = label.of_dummy();
    let reach = grown(words, roam + PAD);
    let close: Vec<_> = lines
        .iter()
        .filter(|line| crossed_box(line, reach))
        .collect();
    let others: Vec<Area> = labels
        .iter()
        .enumerate()
        .filter(|&(other, _)| other != index)
        // One that has yet to choose a place far off holds none.
        .filter(|(other, mark)| !mark.of_dummy() || (of_dummy && *other < index))
        .filter_map(|(_, mark)| mark.words())
        .map(|words| grown(words, PAD))
        .chain(taken.solid.iter().copied())
        .filter(|area| meet(*area, reach))
        .collect();
    let hidden: Vec<_> = taken
        .hidden
        .iter()
        .filter(|(from, to)| of_dummy && inside(*from, *to, grown(reach, DUMMY)).is_some())
        .collect();

    let steps = (roam / STEP).round() as i32;
    let mut places: Vec<Vec2> = (-steps..=steps)
        .flat_map(|x| (-steps..=steps).map(move |z| Vec2::new(x as f32, z as f32) * STEP))
        .filter(|offset| offset.length() <= roam + 0.001)
        .collect();
    places.sort_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
    let mut best = (f32::INFINITY, *at);
    for offset in places {
        let words = (words.0 + offset, words.1 + offset);
        if words.0.min_element() < -taken.half
            || words.1.max_element() > taken.half
            || others.iter().any(|area| meet(*area, words))
            || hidden
                .iter()
                .any(|(from, to)| inside(*from, *to, grown(words, DUMMY)).is_some())
        {
            continue;
        }
        let area = grown(words, PAD);
        let under: f32 = close
            .iter()
            .map(|line| crossed(line, area) * if breaks(line) { 1.0 } else { 1000.0 })
            .sum();
        let cost = under * 100.0 + offset.length();
        if cost < best.0 {
            best = (cost, *at + offset);
        }
        if under == 0.0 {
            break;
        }
    }
    best.1
}

/// Whether a line comes anywhere near `area`.
fn crossed_box(mark: &Mark, area: Area) -> bool {
    match mark {
        Mark::Shape {
            form: Form::Cone { radius, .. },
            at,
            ..
        } => at.clamp(area.0, area.1).distance(*at) < *radius,
        Mark::Shape { .. } => crossed(mark, area) > 0.0,
        Mark::Label { .. } => false,
    }
}
