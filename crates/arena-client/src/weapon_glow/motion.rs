//! A glow in play: what it sheds, its trail behind a swing, the light it
//! throws and how it flickers.

use bevy::light::SpotLight;
use bevy::mesh::MeshTag;
use bevy::prelude::*;

use crate::character_animation::Controller;
use crate::held_weapon::HeldWeapon;
use crate::spell_vfx::blades::LONGEST;
use crate::spell_vfx::fx::{Ctx, Edge, Fx, LUMENS, Run, hash};
use crate::spell_vfx::glows::{AirForm, Glow, MAX_ORBS, MAX_STUDS, REFERENCE_LENGTH};
use crate::spell_vfx::registry::Registry;
use crate::weapon_glow::part::Part;
use crate::weapon_glow::{Drawn, GlowLamp, Glowing, TRAILS};
use crate::{FighterVisual, Practice};
const MAX_HELD: f32 = 1.25;
/// The least and most what a blade holds (studs, orbs) is scaled by its
/// length over [`REFERENCE_LENGTH`].
const MIN_HELD: f32 = 0.55;
/// How many times brighter than its data says a storm's light is at the flash
/// of a great bolt.
const STRUCK: f32 = 2.6;
/// How long one of a storm's great bolts lives (s).
const BOLT_LIFE: f32 = 0.55;
pub(super) const LAG_MOST: f32 = 0.25;
/// How long (s) matter takes to follow, and how far it can be left behind on
/// an axis (m, `weapon_glow.wesl`'s `LAG_MOST`).
const LAG_TIME: f32 = 0.045;

/// Edges a trail keeps, and the least time between two (s), as a swing's.
pub(super) const EDGES: usize = 24;
pub(super) const APART: f32 = 1.0 / 90.0;
/// The length (m) of the blade a trail's `speed` is written for.
pub(super) const DAGGER: f32 = 0.3;
/// How many times more a blade sheds while it swings.
const SWUNG: f32 = 6.0;
/// And how many times more fog, which is to be one smear along its way.
const SMEARED: f32 = 3.5;
/// How fast (m/s) a blade is carried at a run, when well over half as much
/// fog again comes off it.
const CARRIED: f32 = 6.0;

/// How far (m) loose matter on a blade lags behind it as it moves, eased, so
/// that it streams after a swing and settles.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Lag {
    pub(super) last: Option<Vec3>,
    pub(super) by: Vec3,
}

impl Lag {
    pub(super) fn step(&mut self, dt: f32, middle: Vec3) {
        let Some(last) = self.last.replace(middle) else {
            return;
        };
        if dt <= 0.0 {
            return;
        }
        let behind = (last - middle) / dt * LAG_TIME;
        let ease = 1.0 - (-dt / LAG_TIME).exp();
        self.by += (behind.clamp_length_max(LAG_MOST) - self.by) * ease;
    }

    /// Packed over a twin's seed: seven bits an axis.
    pub(super) fn pack(self, seed: u32) -> u32 {
        let axis = |x: f32| (x / LAG_MOST).clamp(-1.0, 1.0).mul_add(63.0, 63.0).round() as u32;
        (seed & 1023) | axis(self.by.x) << 10 | axis(self.by.y) << 17 | axis(self.by.z) << 24
    }
}

/// Whole numbers scattered, 0 to 1; `weapon_glow.wesl`'s `scatter`, to the
/// last bit.
fn scatter(a: u32, b: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77).wrapping_add(0x5bd1_e995);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h & 0xffff) as f32 / 65_535.0
}

/// How brightly the bolts of the blade `id` burn at `t`, 0 to 1: the shader's
/// `struck`, for the light they throw.
pub(super) fn struck(t: f32, id: u32) -> f32 {
    (0..2u32)
        .map(|k| {
            let every = 2.1 + 1.4 * k as f32;
            let clock = t / every + scatter(id, 40 + k);
            let n = clock.floor() as u32;
            let roll = id * 64 + k * 16 + 7;
            let starts = scatter(roll, n * 3) * (every - BOLT_LIFE);
            let age = (clock.fract() * every - starts) / BOLT_LIFE;
            if scatter(roll, n * 3 + 1) < 0.8 && (0.0..1.0).contains(&age) {
                flash(age)
            } else {
                0.0
            }
        })
        .fold(0.0, f32::max)
}

/// How bright a bolt is `age` through its life: a leader feeling its way,
/// the flash, dark, two strokes again.
pub(super) fn flash(age: f32) -> f32 {
    let after = |at: f32, fall: f32| {
        if age >= at {
            (-(age - at) * fall).exp()
        } else {
            0.0
        }
    };
    let lead = if age <= 0.2 { 0.12 } else { 0.0 };
    let hit = if age >= 0.2 {
        after(0.21, 26.0).max(f32::from(u8::from(age < 0.21)))
    } else {
        0.0
    };
    (lead + hit + 0.6 * after(0.4, 17.0) + 0.32 * after(0.55, 13.0)).min(1.0)
}

/// How fast (m/s) the tip of a blade `length` m long must move beside its
/// bearer to be swinging: `speed` for a dagger, more for a longer one,
/// whose tip is faster at a run too.
pub(super) fn swing_speed(speed: f32, length: f32) -> f32 {
    speed * (length / DAGGER).sqrt().max(1.0)
}

/// Where a glowing blade has been while it swung, the oldest first.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Trail {
    pub(super) edges: [Edge; EDGES],
    pub(super) len: usize,
    /// The blade's guard and tip last frame, and where its bearer stood.
    pub(super) last: Option<(Vec3, Vec3, Vec3)>,
    /// The guard and tip the frame before.
    pub(super) before: Option<(Vec3, Vec3)>,
}

impl Trail {
    pub(crate) fn edges(&self) -> &[Edge] {
        &self.edges[..self.len]
    }

    /// `dt` later, the blade's guard and tip being `at` (`None`: not
    /// shown) and its bearer standing at `feet`. A new edge is kept only
    /// while the tip moves at least `speed` m/s beside its bearer, so a
    /// blade held still, or carried at a run, leaves nothing (ADR 0196).
    pub(crate) fn step(&mut self, dt: f32, at: Option<(Vec3, Vec3)>, feet: Vec3, speed: f32) {
        for edge in &mut self.edges[..self.len] {
            edge.age += dt;
        }
        let gone = self.edges[..self.len]
            .iter()
            .take_while(|edge| edge.age > LONGEST)
            .count();
        if gone > 0 {
            self.edges.copy_within(gone..self.len, 0);
            self.len -= gone;
        }
        let Some((heel, tip)) = at else {
            *self = Self::default();
            return;
        };
        let last = self.last.replace((heel, tip, feet));
        self.before = last.map(|(heel, tip, _)| (heel, tip));
        let Some((last_heel, last_tip, last_feet)) = last else {
            return;
        };
        let swung = (tip - feet).distance(last_tip - last_feet);
        if dt <= 0.0 || swung < speed * dt {
            return;
        }
        // It starts moving: the trail begins where the blade was.
        let newest = self.len.checked_sub(1).map(|n| self.edges[n]);
        if newest.is_none_or(|edge| edge.age > dt * 1.5) {
            self.push(Edge {
                heel: last_heel,
                tip: last_tip,
                age: dt,
            });
        }
        // The newest edge is the blade itself; it stays when it is far
        // enough in time from the one before.
        let moves = self.len >= 2 && self.edges[self.len - 2].age < APART;
        if !moves {
            self.push(Edge::default());
        }
        self.edges[self.len - 1] = Edge {
            heel,
            tip,
            age: 0.0,
        };
    }

    pub(super) fn push(&mut self, edge: Edge) {
        if self.len == EDGES {
            self.edges.copy_within(1.., 0);
            self.len -= 1;
        }
        self.edges[self.len] = edge;
        self.len += 1;
    }
}

/// One glowing blade this frame, in the world, for the effects to draw
/// its trail and what it sheds, holds and strikes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GlowWake {
    pub actor: usize,
    pub glow: u16,
    pub seed: u32,
    /// The blade's length (m): the trail's emitters are sized in it.
    pub scale: f32,
    pub trail: Trail,
    /// Its part's heel and tip.
    pub heel: Vec3,
    pub tip: Vec3,
    /// The way off its bearer's back, while it lies on it.
    pub worn: Option<Vec3>,
    /// Half its width (m), for one whose glow is set into its carving.
    pub carved: Option<f32>,
    /// [`Part::vent`].
    pub vent: Option<[Vec3; 2]>,
    /// [`GlowShape::clear`].
    pub clear: f32,
    /// Across it, toward one edge, and through it (unit lengths).
    pub across: Vec3,
    pub through: Vec3,
    /// Points on its edges and the way out of each, for its studs.
    pub studs: [(Vec3, Vec3); MAX_STUDS],
    pub stud_count: usize,
}

/// A number from 0 to 1 for `n` of `seed`.
pub(super) fn unit(seed: u32, n: u32) -> f32 {
    (hash(seed, n) & 0xffff) as f32 / 65_535.0
}

/// A fire's unevenness at `t`, 0 to 1: a slow swell and a quick stutter,
/// each wandering from one chance height to the next, never a wave.
pub(super) fn gutter(t: f32, seed: u32) -> f32 {
    let wander = |t: f32, seed: u32| {
        let n = t.max(0.0).floor();
        let f = t.max(0.0) - n;
        let (a, b) = (unit(seed, n as u32), unit(seed, n as u32 + 1));
        a + (b - a) * f * f * (3.0 - 2.0 * f)
    };
    0.45 * wander(t * 0.4, seed) + 0.55 * wander(t * 1.7, seed ^ 0x6a77)
}

/// The studs of `glow` on `part`, in the weapon's space: along its edges
/// from the span's start to its end, sides in turn, unevenly apart, each
/// leaning toward the tip by the glow's `lean`.
pub(super) fn studs(glow: &Glow, part: &Part, seed: u32) -> ([(Vec3, Vec3); MAX_STUDS], usize) {
    let mut out = [(Vec3::ZERO, Vec3::Y); MAX_STUDS];
    let Some(studs) = &glow.studs else {
        return (out, 0);
    };
    let count = studs.count.min(MAX_STUDS);
    let [from, to] = studs.span;
    let up = (part.tip - part.heel).normalize_or(Vec3::Y);
    for (k, slot) in out.iter_mut().enumerate().take(count) {
        let jitter = unit(seed, k as u32) - 0.5;
        let along = from + (to - from) * ((k as f32 + 0.5 + 0.7 * jitter) / count as f32);
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let (at, out) = part.edge_point(along, side);
        *slot = (at, (out + up * studs.lean).normalize_or(out));
    }
    (out, count)
}

/// The colour of `glow`'s light, at its brightest.
pub(super) fn lamp_color(glow: &Glow) -> Color {
    let c = glow.colors[1] / glow.colors[1].max_element().max(1e-3);
    Color::linear_rgb(c.x, c.y, c.z)
}

/// Which way a glow light at `from` shines for a bearer standing at `feet`:
/// down and away from them. It casts no shadow, so whatever it reached of
/// its bearer it would light through the rest of them: the far arm and leg
/// through the body (ADR 0180). Close over their middle it shines down.
pub(super) fn lamp_way(from: Vec3, feet: Vec3) -> Vec3 {
    let out = (from - feet).with_y(0.0) / 0.3;
    (out.clamp_length_max(1.0) - 0.6 * Vec3::Y).normalize()
}

/// Follows each glowing blade as this frame draws it: its twins and light
/// hidden while its fighter is in shadow or hidden, its light breathing,
/// its trail stepped, and all of it handed to the effects.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn follow(
    time: Res<Time>,
    mut practice: ResMut<Practice>,
    mut weapons: Query<(&HeldWeapon, &mut Glowing, &GlobalTransform, &ChildOf), Without<GlowLamp>>,
    mut twins: Query<(&mut Visibility, Option<&mut MeshTag>), Drawn>,
    mut lamps: Query<(&mut SpotLight, &mut GlobalTransform), With<GlowLamp>>,
    bodies: Query<(&FighterVisual, &GlobalTransform), Without<GlowLamp>>,
    controllers: Query<&Controller>,
) {
    let registry = Registry::embedded();
    let practice = &mut *practice;
    let now = time.elapsed_secs_wrapped();
    practice.vfx.glow_wakes.clear();
    for (weapon, mut glowing, at, hung) in &mut weapons {
        let actor = weapon.actor();
        let shown = practice.shows(actor) && crate::shade::look(practice, actor).is_none();
        let wanted = if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        for &twin in glowing.twins.iter().chain(&glowing.light) {
            if let Ok((mut visibility, _)) = twins.get_mut(twin) {
                visibility.set_if_neq(wanted);
            }
        }
        let Some(glow) = registry.glows().get(usize::from(glowing.glow)) else {
            continue;
        };
        let feet = bodies
            .iter()
            .find(|(body, _)| body.0 == actor)
            .map(|(_, body)| body.translation());
        if let (Some(lamp), Some(light)) = (glowing.light, glow.light)
            && let Ok((mut lamp, mut placed)) = lamps.get_mut(lamp)
        {
            let mut flicker = 1.0 - light.flicker * gutter(now * light.flicker_rate, glowing.seed);
            if glow.air.form == AirForm::Arcs {
                // It is the bolts that throw it.
                flicker = 0.25 * flicker + STRUCK * struck(now, glowing.seed & 1023);
            }
            lamp.intensity = light.brightness * LUMENS * flicker;
            // As a reloaded file has them.
            lamp.color = lamp_color(glow);
            lamp.range = light.range;
            // Turned here, after the frame's transforms are settled: where
            // its bearer stands is known only now.
            let from = placed.translation();
            *placed = Transform::from_translation(from)
                .looking_to(lamp_way(from, feet.unwrap_or(from)), Vec3::X)
                .into();
        }
        let Some(part) = glowing.part else {
            continue;
        };
        let blade = shown.then(|| (at.transform_point(part.heel), at.transform_point(part.tip)));
        if glow.air.form.wears_skin()
            && let Some((heel, tip)) = blade
        {
            glowing.lag.step(time.delta_secs(), heel.lerp(tip, 0.6));
            if let Some(aura) = glowing.aura
                && let Ok((_, Some(mut tag))) = twins.get_mut(aura)
            {
                tag.set_if_neq(MeshTag::new(glowing.lag.pack(glowing.seed)));
            }
        }
        let has_trail = !glow.trail.is_empty();
        // Speed alone does not tell a swing: an arm carries a dagger at 11 m/s
        // in a run, a greatsword at 19.
        let speed = if controllers
            .iter()
            .find(|body| body.actor() == actor)
            .is_none_or(|body| body.strikes(weapon.side()))
        {
            swing_speed(glow.trail_speed, part.heel.distance(part.tip))
        } else {
            f32::INFINITY
        };
        glowing.trail.step(
            time.delta_secs(),
            blade.filter(|_| has_trail),
            feet.unwrap_or_default(),
            speed,
        );
        let Some((heel, tip)) = blade else {
            continue;
        };
        if practice.vfx.glow_wakes.len() >= TRAILS {
            continue;
        }
        let (local, count) = studs(glow, &part, glowing.seed);
        let mut placed = [(Vec3::ZERO, Vec3::Y); MAX_STUDS];
        for (slot, (point, out)) in placed.iter_mut().zip(local).take(count) {
            *slot = (
                at.transform_point(point),
                at.affine().transform_vector3(out).normalize_or(Vec3::Y),
            );
        }
        let mut across = Vec3::ZERO;
        across[part.wide] = 1.0;
        let across = at.affine().transform_vector3(across).normalize_or(Vec3::X);
        let along = (tip - heel).normalize_or(Vec3::Y);
        practice.vfx.glow_wakes.push(GlowWake {
            actor,
            glow: glowing.glow,
            seed: glowing.seed,
            scale: part.heel.distance(part.tip),
            trail: glowing.trail,
            heel,
            tip,
            worn: feet.filter(|_| weapon.is_worn(hung.parent())).map(|feet| {
                let away = heel.lerp(tip, 0.5) - feet;
                // Square to the blade, which may lean.
                away.with_y(0.0).reject_from(along).normalize_or_zero()
            }),
            carved: (glow.carved.is_some() && registry.is_carved(weapon.model()))
                .then(|| part.half_width()),
            vent: part.vent(),
            clear: part.shape.clear,
            across,
            through: along.cross(across).normalize_or(Vec3::Z),
            studs: placed,
            stud_count: count,
        });
    }
}

/// Runs what a glowing blade sheds, holds and strikes for the frame from
/// `now - dt` to `now`: its shed particles along its line (more on a longer
/// blade), its studs on its edges, its orbs and, now and then, a strike
/// from its tip to the ground its fighter stands on (`feet`).
pub(crate) fn shed(
    fx: &mut Fx,
    registry: &Registry,
    blade: &GlowWake,
    (dt, now): (f32, f32),
    feet: Vec3,
) {
    let Some(glow) = registry.glows().get(usize::from(blade.glow)) else {
        return;
    };
    let ages = (now - dt, now);
    let on = |origin: Vec3, seed: u32| {
        let mut ctx = Ctx::at(origin, glow.colors, seed);
        ctx.unit = Some(blade.actor);
        ctx.worn = blade.worn;
        ctx
    };
    let line = |t: f32| blade.heel.lerp(blade.tip, t);
    // What it holds is sized to the blade: smaller on a dagger than on a
    // greatsword, within reason.
    let size = (blade.scale / REFERENCE_LENGTH).clamp(MIN_HELD, MAX_HELD);
    let swinging = matches!(blade.trail.edges(), [_, .., now] if now.age == 0.0);
    let carved = blade.carved.zip(glow.carved.as_ref());
    let shed = carved.map_or(&glow.shed, |(_, carved)| &carved.shed);
    for (k, (list, span, fog)) in shed.iter().enumerate() {
        // Along the blade, or across a head at one height.
        let [from, to] = *span;
        let ends = |line: &dyn Fn(f32) -> Vec3| match carved {
            Some(_) if let Some(vent) = blade.vent => {
                let [a, b] = vent.map(|end| {
                    line(0.0)
                        + (line(1.0) - line(0.0)) * end.x
                        + blade.across * end.y
                        + blade.through * end.z
                });
                let (middle, half) = ((a + b) * 0.5, (b - a) * 0.5 * to);
                (middle - half, middle + half)
            }
            Some((half, _)) => {
                let side = blade.across * half * to;
                (line(from) - side, line(from) + side)
            }
            None => (line(from), line(to)),
        };
        let path = ends(&line);
        let mut ctx = on(path.0, hash(blade.seed, 0x5bed + k as u32));
        ctx.path = path;
        ctx.forward = blade.across;
        ctx.density = (path.0.distance(path.1).max(0.05 * blade.scale) / REFERENCE_LENGTH).sqrt();
        if *fog {
            ctx.scale = (blade.scale / DAGGER).clamp(1.0, 3.0);
            // Carried fast it is drawn out too, and there is more of it.
            let middle = |(heel, tip): (Vec3, Vec3)| (heel + tip) * 0.5;
            let speed = blade.trail.before.map_or(0.0, |before| {
                middle(before).distance(middle((blade.heel, blade.tip))) / dt.max(1e-4)
            });
            if !swinging {
                ctx.density *= 1.0 + 0.7 * (speed / CARRIED).min(1.0);
            }
            let swept = blade
                .trail
                .before
                .filter(|_| swinging || speed > CARRIED * 0.5)
                .map(|(heel, tip)| (ends(&|t: f32| heel.lerp(tip, t)), dt));
            ctx.fog = Some(crate::spell_vfx::fx::Fog {
                feet,
                swept,
                clear: blade.clear,
            });
        }
        // A swing tears more of it off: its trail breaks up into that.
        if swinging {
            ctx.density *= if *fog { SMEARED } else { SWUNG };
        }
        fx.run(registry, list, &ctx, ages, Run::Lasting);
    }
    if let Some(studs) = &glow.studs {
        for (k, (at, out)) in blade.studs.iter().take(blade.stud_count).enumerate() {
            let mut ctx = on(*at, hash(blade.seed, 0x57d + k as u32));
            ctx.path = (*at, *at + *out);
            ctx.forward = *out;
            ctx.scale = size;
            fx.run(registry, &studs.emit, &ctx, ages, Run::Lasting);
        }
    }
    if let Some(orbit) = &glow.orbit {
        let [from, to] = orbit.span;
        for k in 0..orbit.count.min(MAX_ORBS) {
            let seed = hash(blade.seed, 0x0b + k as u32);
            // Each its own pace and height, none evenly apart.
            let pace = orbit.speed * (0.75 + 0.5 * unit(seed, 1));
            let turn = (now * pace + k as f32 / orbit.count as f32 + 0.2 * unit(seed, 2))
                * std::f32::consts::TAU;
            let bob = 0.5
                + 0.45
                    * (now * (0.3 + 0.4 * unit(seed, 3)) * std::f32::consts::TAU
                        + unit(seed, 4) * 6.0)
                        .sin();
            let centre = line(from + (to - from) * bob);
            let at = centre
                + (blade.across * turn.cos() + blade.through * turn.sin()) * orbit.radius * size;
            let mut ctx = on(at, seed);
            ctx.scale = size;
            ctx.forward = blade.across;
            fx.run(registry, &orbit.emit, &ctx, ages, Run::Lasting);
        }
    }
    if let Some(strike) = &glow.strike {
        let clock = now + unit(blade.seed, 9) * strike.every;
        let n = (clock / strike.every).floor();
        let age = clock - n * strike.every;
        let seed = hash(blade.seed, n as i64 as u32);
        if unit(seed, 0) < strike.chance && age < 1.5 {
            let angle = unit(seed, 1) * std::f32::consts::TAU;
            let reach = strike.reach * (0.4 + 0.6 * unit(seed, 2));
            let ground = Vec3::new(
                blade.tip.x + angle.cos() * reach,
                feet.y + 0.02,
                blade.tip.z + angle.sin() * reach,
            );
            let mut ctx = on(blade.tip, seed);
            ctx.path = (blade.tip, ground);
            fx.run(registry, &strike.emit, &ctx, (age - dt, age), Run::Once);
        }
    }
}
