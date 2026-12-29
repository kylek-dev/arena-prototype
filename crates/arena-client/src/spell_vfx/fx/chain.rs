//! A chain of iron links (`kind = "chain"`, ADR 0220): each link a bent
//! rod of its own, every other one turned a quarter round, lit by the
//! effects' one fixed light and hot near its hook. It hangs along its
//! moment's line, lashes along the floor with a swept flight, or lies
//! wrapped round its point (`arc`, `radius`, `tilt`). Painted like all of
//! [`Fx`](super::Fx), into the same mesh; it allocates nothing.
use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use serde::Deserialize;

use super::write::{FACET_LIGHT, FxGeometry, View, wander};
use super::{Draw, Flight, frame, hash};
use crate::spell_vfx::fx_data::{Curve, Emitter, EmitterFile, Kind, curve, range};
use crate::spell_vfx::registry::PATH;

/// Links one chain draws at most: past it the end in the hand is bare.
const LINKS: usize = 200;
/// A link's width, its rod's radius and the way to the next, of its length.
const WIDE: f32 = 0.6;
const ROD: f32 = 0.105;
const PITCH: f32 = 0.6;
/// Corners round a link and round its rod.
const ROUND: usize = 10;
const SIDES: usize = 5;
/// Points its line is measured by.
const POINTS: usize = 49;

/// `chain = { .. }` of a `kind = "chain"` emitter.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub(crate) struct ChainFile {
    /// How far its middle hangs below the straight line (m), over its life;
    /// it never hangs through the floor.
    pub sag: Vec<f32>,
    /// How hot it is, 0 (iron, `color`) to 1 (`hot`, white at its hottest),
    /// over its life.
    pub heat: Vec<f32>,
    /// Metres from its head the heat dies away over; 0: hot all along.
    pub heated: f32,
    /// How long its head takes to fly out from the hand.
    pub throw_ms: u32,
    /// Whether it ends in a hook.
    pub hook: bool,
}

/// [`ChainFile`] resolved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Chain {
    sag: Curve,
    heat: Curve,
    heated: f32,
    throw: f32,
    hook: bool,
}

impl ChainFile {
    pub(crate) fn resolve(&self) -> Chain {
        let keys = |keys: &[f32]| Curve::new(if keys.is_empty() { &[0.0] } else { keys });
        Chain {
            sag: keys(&self.sag),
            heat: keys(&self.heat),
            heated: self.heated,
            throw: self.throw_ms as f32 / 1000.0,
            hook: self.hook,
        }
    }
}

/// Checks what only a chain takes, and what a chain needs.
pub(crate) fn check(at: &str, e: &EmitterFile, errors: &mut Vec<String>) {
    let Some(chain) = &e.chain else {
        if e.kind == Kind::Chain {
            errors.push(format!(
                "{PATH}: `{at}`: a chain says how it hangs: `chain = {{ .. }}`"
            ));
        }
        return;
    };
    if e.kind != Kind::Chain {
        errors.push(format!(
            "{PATH}: `{at}`: only `kind = \"chain\"` takes `chain`"
        ));
    }
    if e.blend != super::Blend::Alpha {
        errors.push(format!(
            "{PATH}: `{at}`: a chain is iron: `blend = \"alpha\"`"
        ));
    }
    for (name, keys, most) in [("sag", &chain.sag, 6.0), ("heat", &chain.heat, 1.0)] {
        if !keys.is_empty() {
            curve(errors, &format!("{at}.chain.{name}"), keys, 0.0, most);
        }
    }
    range(
        errors,
        &format!("{at}.chain.heated"),
        chain.heated,
        0.0,
        20.0,
    );
    range(
        errors,
        &format!("{at}.chain.throw_ms"),
        chain.throw_ms as f32,
        0.0,
        500.0,
    );
}

/// The way a swept flight's chain lies, `s` of the way from the hand to its
/// head: down to the floor near the hand, and bent back where it lags.
fn lash(flight: &Flight, s: f32) -> Vec3 {
    let head = flight.at;
    let bend = flight.sweep * (1.0 - head) * 0.55 * (1.0 - s * s);
    let at = flight.swept(head, s) - flight.from;
    let level = Quat::from_rotation_y(-bend) * Vec3::new(at.x, 0.0, at.z);
    let drop = (1.0 - s / 0.4).clamp(0.0, 1.0).powi(2);
    Vec3::new(
        flight.from.x + level.x,
        flight.to.y + (flight.from.y - flight.to.y) * drop,
        flight.from.z + level.z,
    )
}

/// Its line from the hand (or, wrapped, from its start) to its head.
fn line(e: &Emitter, chain: &Chain, d: &Draw, view: &View, now: f32, rod: f32) -> [Vec3; POINTS] {
    let share = |k: usize| k as f32 / (POINTS - 1) as f32;
    if e.arc != 0.0 {
        let (right, up, forward) = frame(d.forward);
        let (sin, cos) = e.tilt.sin_cos();
        let side = right * cos + up * sin;
        let start = (e.turn * now + e.phase).fract() * TAU;
        let seed = (d.seed % 628) as f32 / 100.0;
        let over = side.cross(forward).normalize_or(Vec3::Y);
        let over = if over.y < 0.0 { -over } else { over };
        return std::array::from_fn(|k| {
            let angle = start + e.arc * share(k);
            // A body is wider than it is deep, and no turn lies as the last.
            let round = side * angle.sin() * 1.12 + forward * angle.cos() * 0.92;
            let stray = wander(angle * 1.7, seed) * e.wobble;
            let climb = (share(k) - 0.5) * e.arc / TAU * e.size.at(0.0) * WIDE * 1.15
                + wander(angle * 1.1, seed + 9.0) * e.wobble * 0.5;
            let scale = e.size.at(d.t) / e.size.at(0.0).max(1e-3) * d.size;
            let mut at = d.at + (round * (e.radius + stray) + over * climb) * scale;
            at.y = at.y.max(view.floor(at, 0.1) + rod);
            at
        });
    }
    if let Some(flight) = d.flight.filter(|flight| flight.sweep != 0.0) {
        return std::array::from_fn(|k| {
            let mut at = lash(&flight, share(k));
            at.y = at.y.max(view.floor(at, 0.1) + rod);
            at
        });
    }
    let (from, to) = d.path;
    let out = if chain.throw > 0.0 {
        (d.age / chain.throw).clamp(0.05, 1.0)
    } else {
        1.0
    };
    let head = from.lerp(to, out);
    let across = (head - from).cross(Vec3::Y).normalize_or(Vec3::X);
    let sag = chain.sag.at(d.t);
    let seed = (d.seed % 628) as f32 / 100.0;
    let long = from.distance(head);
    std::array::from_fn(|k| {
        let s = share(k);
        let free = (s * PI).sin();
        let stray = wander(s * long * 0.6 + d.clock * e.wobble_speed, seed) * e.wobble * free;
        let mut at = from.lerp(head, s) + across * stray * (0.3 + sag);
        at.y += stray * 0.3 - sag * 4.0 * s * (1.0 - s);
        at.y = at.y.max(view.floor(at, 0.1) + rod);
        at
    })
}

/// One bent rod: its ring of corners at each of `count` places along it,
/// each place its middle, two axes across it and its radius there.
fn rod(
    out: &mut FxGeometry,
    (count, closed): (usize, bool),
    view: &View,
    (layer, seed, alpha): (f32, u32, f32),
    paint: impl Fn(f32) -> Vec3,
    place: impl Fn(usize) -> (Vec3, Vec3, Vec3, f32),
) {
    let base = out.positions.len() as u32;
    let grain = Vec2::new((seed & 0xff) as f32, (seed >> 8 & 0xff) as f32) / 255.0;
    let mut facing = [0.0f32; 16 * SIDES];
    for i in 0..count {
        let (middle, a, b, radius) = place(i);
        for j in 0..SIDES {
            let (sin, cos) = (j as f32 / SIDES as f32 * TAU).sin_cos();
            let normal = a * cos + b * sin;
            let at = middle + normal * radius;
            let eye = (view.eye - at).normalize_or(Vec3::Y);
            facing[i * SIDES + j] = normal.dot(eye);
            let shine = normal.dot((FACET_LIGHT + eye).normalize_or(Vec3::Y));
            let light = 0.22
                + 1.0 * normal.dot(FACET_LIGHT).max(0.0)
                + 2.6 * shine.max(0.0).powi(18)
                + 0.35 * (1.0 - normal.dot(eye).abs()).powi(3);
            let colour = paint(light);
            let uv = grain + Vec2::new(i as f32 * 0.05, j as f32 * 0.09);
            out.positions.push(at.to_array());
            out.uvs.push(uv.to_array());
            out.noise_uvs.push(uv.to_array());
            out.bodies.push((colour * 0.75).extend(alpha).to_array());
            out.hots.push((colour * 2.2).extend(0.0).to_array());
            out.params.push([layer, 0.0, 0.0, 2.0]);
            out.sheets.push([0; 4]);
        }
    }
    let spans = if closed { count } else { count - 1 };
    for i in 0..spans {
        let next = (i + 1) % count;
        for j in 0..SIDES {
            let k = (j + 1) % SIDES;
            let corners = [
                i * SIDES + j,
                next * SIDES + j,
                next * SIDES + k,
                i * SIDES + k,
            ];
            // Painted, it keeps no depth: its far side is left out.
            if corners.iter().map(|&at| facing[at]).sum::<f32>() <= 0.0 {
                continue;
            }
            let [a, b, c, d] = corners.map(|at| base + at as u32);
            out.indices.extend_from_slice(&[a, b, c, a, c, d]);
        }
    }
}

/// Draws the chain of `e`, its farthest link first.
pub(super) fn draw(out: &mut FxGeometry, e: &Emitter, d: &Draw, view: &View, now: f32) {
    let Some(chain) = &e.chain else {
        return;
    };
    let (long, alpha) = (e.size.at(0.0), e.alpha.at(d.t).clamp(0.0, 1.0));
    if long <= 0.0 || alpha <= 0.0 || (e.arc == 0.0 && d.path.0.distance(d.path.1) < 0.1) {
        return;
    }
    let thick = long * ROD;
    let points = line(e, chain, d, view, now, thick);
    // Counted from the head, so a chain hauled in runs into the hand.
    let mut links = [(0.0f32, Vec3::ZERO, Vec3::Y, 0u16); LINKS];
    let (mut count, mut gone, mut due) = (0, 0.0, long * 0.5);
    let pitch = long * PITCH;
    for k in (1..POINTS).rev() {
        let (a, b) = (points[k], points[k - 1]);
        let span = a.distance(b);
        while count < LINKS && due <= gone + span {
            let at = a.lerp(b, (due - gone) / span.max(1e-5));
            let way = (a - b).normalize_or(Vec3::Y);
            links[count] = (at.distance_squared(view.eye), at, way, count as u16);
            count += 1;
            due += pitch;
        }
        gone += span;
    }
    let links = &mut links[..count];
    links.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
    let iron = e.color_at(&d.colors, 0.0);
    let (hot, dull) = (e.hot.resolve(&d.colors), d.colors[2]);
    let heat = chain.heat.at(d.t);
    let bright = e.brightness.at(d.t) * d.light;
    let broken = e.dissolve.at(d.t);
    // It cools from white through `hot` to the look's accent, then black.
    let glow = |heat: f32| {
        let colour = dull
            .lerp(hot, (heat * 1.8).min(1.0))
            .lerp(Vec3::ONE, ((heat - 0.7) / 0.3).clamp(0.0, 1.0));
        colour * heat * heat * bright
    };
    let warm = |metres: f32, n: u32| {
        let near = if chain.heated > 0.0 {
            (-metres / chain.heated).exp()
        } else {
            1.0
        };
        let own = 0.7 + 0.5 * (hash(d.seed ^ 0xc4a1, n) & 0xff) as f32 / 255.0;
        (heat * near * own).min(1.0)
    };
    for &(_, at, way, n) in links.iter() {
        let own = hash(d.seed, u32::from(n));
        let share = (own >> 8 & 0xffff) as f32 / 65535.0;
        // One that lets go falls out whole.
        if share < broken {
            continue;
        }
        let shine = glow(warm(f32::from(n) * pitch, u32::from(n)));
        let paint = |light: f32| iron * light + shine;
        let flat = way.cross(Vec3::Y).normalize_or(Vec3::X);
        let roll = f32::from(n % 2) * PI * 0.5 + PI * 0.25 + (share - 0.5) * 0.5;
        let side = Quat::from_axis_angle(way, roll) * flat;
        let normal = way.cross(side);
        let bow = long * WIDE * 0.5 - thick;
        let straight = long * 0.5 - long * WIDE * 0.5;
        let place = |i: usize| {
            let (sin, cos) = ((i as f32 + 0.5) / ROUND as f32 * TAU).sin_cos();
            let away = way * cos + side * sin;
            let middle = at + away * bow + way * straight * cos.signum();
            (middle, away, normal, thick)
        };
        rod(
            out,
            (ROUND, true),
            view,
            (f32::from(e.layer), own, alpha),
            paint,
            place,
        );
    }
    if chain.hook && broken < 0.5 {
        hook(
            out,
            e,
            (points[POINTS - 1], points[POINTS - 2]),
            long,
            view,
            alpha,
            d.seed,
            |light| iron * light + glow(warm(0.0, 0)),
        );
    }
}

/// The hook at its head: a rod bent back on itself, to a point.
#[allow(clippy::too_many_arguments)]
fn hook(
    out: &mut FxGeometry,
    e: &Emitter,
    (head, before): (Vec3, Vec3),
    long: f32,
    view: &View,
    alpha: f32,
    seed: u32,
    paint: impl Fn(f32) -> Vec3,
) {
    const TURNS: usize = 12;
    let way = (head - before).normalize_or(Vec3::Y);
    // Open upward, or it could not be told from a link.
    let side = (Vec3::Y - way * way.y).normalize_or(way.any_orthonormal_vector());
    let normal = way.cross(side);
    let wide = long * 0.62;
    let place = |i: usize| {
        let s = i as f32 / (TURNS - 1) as f32;
        // A shank, then three quarters of a circle.
        let (at, out_way) = if s < 0.25 {
            (way * (s * 4.0 - 1.0) * wide * 0.9, -side)
        } else {
            let turn = (s - 0.25) / 0.75 * PI * 1.35;
            let away = -side * turn.cos() + way * turn.sin();
            (side * wide + away * wide, away)
        };
        let thick = long * 0.17 * (1.0 - 0.93 * ((s - 0.45) / 0.55).max(0.0));
        (head + at, out_way, normal, thick)
    };
    rod(
        out,
        (TURNS, false),
        view,
        (f32::from(e.layer), seed, alpha),
        paint,
        place,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lash_ends_on_its_target_and_starts_in_the_hand() {
        let mut flight = Flight {
            from: Vec3::new(0.0, 1.2, 0.0),
            to: Vec3::new(0.0, 0.1, -4.0),
            arc: 0.0,
            at: 0.3,
            sweep: 1.8,
        };
        assert!(lash(&flight, 0.0).distance(flight.from) < 1e-4);
        // On its way it is to the side, on the floor.
        let head = lash(&flight, 1.0);
        assert!(head.x.abs() > 1.0 && (head.y - 0.1).abs() < 1e-4, "{head}");
        assert!(head.distance(flight.point(0.3)) < 1e-3);
        flight.at = 1.0;
        assert!(lash(&flight, 1.0).distance(flight.to) < 1e-3);
    }
}
