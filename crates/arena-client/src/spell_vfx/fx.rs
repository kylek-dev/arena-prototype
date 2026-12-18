//! The second-generation effect renderer (ADR 0130): a CPU particle pool,
//! per-frame sprites and mesh effects, all written into one dynamic mesh
//! drawn by one custom material ([`FxMaterial`], `fx.wesl`) over a texture
//! array of painted sprite layers. Presentation only.
//!
//! [`Fx`] holds the state; [`super::build`] runs each look's emitters at
//! its moments through [`Fx::run`], and [`Fx::write`] turns what lives this
//! frame into vertices. Spawning is a pure function of the moment's seed
//! and its age before and after the frame, so the same frames give the
//! same particles; the pool is a capped ring (the oldest go first), and
//! every buffer is reserved once, so steady play allocates nothing.
use std::collections::VecDeque;

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    image::{ImageArrayLayout, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor},
    light::{NotShadowCaster, NotShadowReceiver},
    material::{descriptor::RenderPipelineDescriptor, specialize::SpecializedMeshPipelineError},
    mesh::{
        Indices, MeshVertexAttribute, MeshVertexBufferLayoutRef, PrimitiveTopology,
        VertexAttributeValues, VertexFormat,
    },
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

use super::fx_data::{
    Align, At, Blend, Direction, Emitter, Kind, Orient, Over, ShapeName, Space, Spawn,
};
use super::registry::{Body, Registry};

/// No unit: a ground area's or an anchor's effect, seen by everyone.
const NONE: u16 = u16::MAX;
/// Most particles one emitter may start in one frame (a long frame never
/// floods the pool).
const MAX_SPAWN: u32 = 48;
/// Ground-lying quads sit this far above the floor, over the ground
/// areas' decals.
const GROUND_LIFT: f32 = 0.03;

/// The hot colour's alpha carries the dissolve edge's glow; the body
/// colour is RGBA.
pub(crate) const ATTRIBUTE_HOT: MeshVertexAttribute =
    MeshVertexAttribute::new("FxHot", 0x5f0e_0001, VertexFormat::Float32x4);
/// Layer, dissolve threshold, noise distortion, alpha blend (0 adds).
pub(crate) const ATTRIBUTE_PARAMS: MeshVertexAttribute =
    MeshVertexAttribute::new("FxParams", 0x5f0e_0002, VertexFormat::Float32x4);

/// Where a moment happens: its unit (for hiding and following), the unit's
/// feet and turn, its own point, its forward, its line, and what scales it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ctx {
    pub unit: Option<usize>,
    pub feet: Vec3,
    pub rotation: Quat,
    pub origin: Vec3,
    pub forward: Vec3,
    pub path: (Vec3, Vec3),
    /// A ground area's radius (m) for `fit` emitters; 1 elsewhere.
    pub radius: f32,
    /// A cast's progress, 0 to 1.
    pub progress: f32,
    /// Sizes, reaches and counts (an impact's pulse scale).
    pub scale: f32,
    /// Brightness (a ground area's phase).
    pub intensity: f32,
    /// The look's core, glow and accent, linear.
    pub colors: [Vec3; 3],
    pub seed: u32,
    /// The body point `origin` is on its unit (a cast's hand, an impact's
    /// chest, an aura's feet), so particles there may follow it; `Origin`
    /// for a point that is no part of a body (a flight's head).
    pub origin_at: At,
    /// Where a one-off moment began, for emitters that stay there (`pin`);
    /// `None` for a lasting one, whose emitters all follow it.
    pub pin: Option<Place>,
}

/// Where a moment stood at some time: its unit's feet and turn, its point
/// and its forward.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Place {
    feet: Vec3,
    rotation: Quat,
    origin: Vec3,
    forward: Vec3,
}

impl Ctx {
    /// A moment at `origin` on no unit.
    pub(crate) fn at(origin: Vec3, colors: [Vec3; 3], seed: u32) -> Self {
        Self {
            unit: None,
            feet: origin,
            rotation: Quat::IDENTITY,
            origin,
            forward: Vec3::NEG_Z,
            path: (origin, origin),
            radius: 1.0,
            progress: 1.0,
            scale: 1.0,
            intensity: 1.0,
            colors,
            seed,
            origin_at: At::Origin,
            pin: None,
        }
    }

    /// Where it stands now.
    pub(crate) fn place(&self) -> Place {
        Place {
            feet: self.feet,
            rotation: self.rotation,
            origin: self.origin,
            forward: self.forward,
        }
    }

    /// This moment, standing at `place`.
    fn at_place(&self, place: Place) -> Self {
        Self {
            feet: place.feet,
            rotation: place.rotation,
            origin: place.origin,
            forward: place.forward,
            ..*self
        }
    }

    /// Makes it a blow along the line from `from` (the caster's hand) to
    /// `to` (the struck chest): its path, and its forward, level, away from
    /// the caster (the unit's own facing when struck from right above).
    pub(crate) fn strike_from(&mut self, from: Vec3, to: Vec3) {
        self.path = (from, to);
        let away = Vec3::new(to.x - from.x, 0.0, to.z - from.z);
        self.forward = away.normalize_or(self.forward);
    }

    /// A moment on `unit`, standing at `transform`, at its body point
    /// `origin_at` (or at `origin` itself when that is no body point).
    pub(crate) fn on(
        unit: usize,
        transform: &GlobalTransform,
        (origin_at, origin): (At, Vec3),
        body: &Body,
        colors: [Vec3; 3],
        seed: u32,
    ) -> Self {
        let rotation = transform.rotation();
        let feet = transform.translation();
        let origin = match origin_at {
            At::Hand | At::Chest | At::Head | At::Feet => {
                point(origin_at, feet, rotation, (origin, (origin, origin)), body)
            }
            _ => origin,
        };
        Self {
            unit: Some(unit),
            feet,
            rotation,
            forward: rotation * Vec3::NEG_Z,
            origin_at,
            ..Self::at(origin, colors, seed)
        }
    }

    /// The point `at` names.
    fn point(&self, at: At, body: &Body) -> Vec3 {
        point(at, self.feet, self.rotation, (self.origin, self.path), body)
    }

    /// Right, up and forward of the moment, level.
    fn frame(&self) -> (Vec3, Vec3, Vec3) {
        frame(self.forward)
    }
}

/// The point `at` names on a unit standing at `feet`, turned `rotation`.
fn point(
    at: At,
    feet: Vec3,
    rotation: Quat,
    (origin, path): (Vec3, (Vec3, Vec3)),
    body: &Body,
) -> Vec3 {
    match at {
        At::Origin => origin,
        At::Hand => {
            let [right, up, forward] = body.hand;
            feet + rotation * Vec3::new(right, up, -forward)
        }
        At::Chest => feet + Vec3::Y * body.chest,
        At::Head => feet + Vec3::Y * body.head,
        At::Feet => feet,
        At::From => path.0,
        At::To => path.1,
    }
}

/// Body point `at` (the hand, chest, head or feet; anything else the
/// feet) of a unit standing at `transform`: where a following particle's
/// anchor is this frame.
pub(crate) fn body_point(at: At, transform: &GlobalTransform, body: &Body) -> Vec3 {
    let feet = transform.translation();
    point(at, feet, transform.rotation(), (feet, (feet, feet)), body)
}

/// Right, up and forward of a level frame facing `forward`.
fn frame(forward: Vec3) -> (Vec3, Vec3, Vec3) {
    let level = Vec3::new(forward.x, 0.0, forward.z).normalize_or(Vec3::NEG_Z);
    let right = level.cross(Vec3::Y).normalize_or(Vec3::X);
    (right, Vec3::Y, level)
}

/// How a moment runs: lasting (a cast, an aura, a flight; its emitters
/// stream and its sprites loop) or once (a burst, a flash, a swing).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Run {
    Lasting,
    Once,
}

/// One live particle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Particle {
    rel: Vec3,
    vel: Vec3,
    origin: Vec3,
    age: f32,
    life: f32,
    rot: f32,
    spin: f32,
    size: f32,
    seed: u32,
    emitter: u16,
    unit: u16,
    at: At,
    local: bool,
    body: [Vec3; 4],
    hot: Vec3,
    light: f32,
}

impl Particle {
    /// Where it is drawn.
    pub(crate) fn position(&self) -> Vec3 {
        self.origin + self.rel
    }

    /// The emitter it came from, by its number in the registry.
    #[cfg(test)]
    pub(crate) fn emitter(&self) -> u16 {
        self.emitter
    }

    /// The unit it was born on, if any.
    #[cfg(test)]
    pub(crate) fn unit(&self) -> Option<usize> {
        (self.unit != NONE).then_some(usize::from(self.unit))
    }
}

/// A sprite or a mesh effect to draw this frame.
#[derive(Clone, Copy, Debug)]
struct Draw {
    emitter: u16,
    at: Vec3,
    forward: Vec3,
    path: (Vec3, Vec3),
    /// Along its curves, 0 to 1, and seconds into its life (a looping
    /// one's wraps).
    t: f32,
    age: f32,
    /// Seconds its moment has run, unwrapped: what spins and scrolls by,
    /// so a looping sprite turns on without a jump.
    clock: f32,
    size: f32,
    light: f32,
    colors: [Vec3; 3],
    seed: u32,
}

/// The particle pool and this frame's sprites and meshes.
#[derive(Clone, Debug, Default)]
pub(crate) struct Fx {
    particles: VecDeque<Particle>,
    cap: usize,
    sprites: Vec<Draw>,
    meshes: Vec<Draw>,
    caps: (usize, usize),
    /// Reused for sorting alpha-blended particles back to front.
    order: Vec<(f32, u32)>,
}

impl Fx {
    /// An empty system with room for `particles`, and `sprites` and
    /// `meshes` a frame.
    pub(crate) fn new(particles: usize, sprites: usize, meshes: usize) -> Self {
        Self {
            particles: VecDeque::with_capacity(particles),
            cap: particles,
            sprites: Vec::with_capacity(sprites),
            meshes: Vec::with_capacity(meshes),
            caps: (sprites, meshes),
            order: Vec::with_capacity(particles),
        }
    }

    #[cfg(test)]
    pub(crate) fn particles(&self) -> impl Iterator<Item = &Particle> {
        self.particles.iter()
    }

    #[cfg(test)]
    pub(crate) fn particle_count(&self) -> usize {
        self.particles.len()
    }

    /// Sprites and meshes queued this frame.
    #[cfg(test)]
    pub(crate) fn draws(&self) -> (usize, usize) {
        (self.sprites.len(), self.meshes.len())
    }

    /// The emitters of the sprites and meshes queued this frame.
    #[cfg(test)]
    pub(crate) fn drawn_emitters(&self) -> impl Iterator<Item = u16> + '_ {
        self.sprites
            .iter()
            .chain(&self.meshes)
            .map(|draw| draw.emitter)
    }

    /// Emitter `index`'s sprites and meshes queued this frame: where each
    /// is, its forward and its line.
    #[cfg(test)]
    pub(crate) fn queued(&self, index: u16) -> Vec<(Vec3, Vec3, (Vec3, Vec3))> {
        self.sprites
            .iter()
            .chain(&self.meshes)
            .filter(|draw| draw.emitter == index)
            .map(|draw| (draw.at, draw.forward, draw.path))
            .collect()
    }

    /// Room reserved, which steady play never grows past.
    #[cfg(test)]
    pub(crate) fn capacity(&self) -> (usize, usize, usize) {
        (
            self.particles.capacity(),
            self.sprites.capacity(),
            self.meshes.capacity(),
        )
    }

    /// Forgets everything (a new round or world).
    /// (The lab's reload, natively, and the tests.)
    #[cfg(any(test, not(target_arch = "wasm32")))]
    pub(crate) fn clear(&mut self) {
        self.particles.clear();
        self.sprites.clear();
        self.meshes.clear();
    }

    /// Ages and moves every particle by `dt`, before this frame's emitters
    /// run: one whose unit is no longer shown goes (ADR 0112), a local one
    /// follows its unit's point (`anchor`), and the sprites and meshes of
    /// the last frame are forgotten.
    pub(crate) fn update(
        &mut self,
        dt: f32,
        emitters: &[Emitter],
        anchor: impl Fn(usize, At) -> Option<Vec3>,
    ) {
        self.sprites.clear();
        self.meshes.clear();
        self.particles.retain_mut(|p| {
            p.age += dt;
            if p.age >= p.life {
                return false;
            }
            if p.unit != NONE {
                match anchor(usize::from(p.unit), p.at) {
                    Some(point) if p.local => p.origin = point,
                    Some(_) => {}
                    None => return false,
                }
            }
            let Some(e) = emitters.get(usize::from(p.emitter)) else {
                return false;
            };
            step(p, e, dt);
            true
        });
    }

    /// Runs `list`'s emitters for a moment at `ctx` between its ages `t0`
    /// and `t1` (seconds; a one-off moment bursts on the frame its age
    /// leaves 0). Lasting moments stream their particles and
    /// loop their sprites; one-off ones burst, stream for `emit_ms` and
    /// play their sprites once.
    pub(crate) fn run(
        &mut self,
        registry: &Registry,
        list: &[u16],
        ctx: &Ctx,
        (t0, t1): (f32, f32),
        run: Run,
    ) {
        for &index in list {
            let Some(e) = registry.emitters().get(usize::from(index)) else {
                continue;
            };
            let pinned;
            let ctx = match ctx.pin {
                Some(place) if e.pin => {
                    pinned = ctx.at_place(place);
                    &pinned
                }
                _ => ctx,
            };
            // A delayed emitter's ages count from its own start; a lasting
            // moment has no start to count from.
            let (t0, t1) = match run {
                Run::Once => (t0 - e.delay, t1 - e.delay),
                Run::Lasting => (t0, t1),
            };
            match e.kind {
                Kind::Particles => self.emit(registry, index, e, ctx, (t0, t1), run),
                Kind::Sprite | Kind::Mesh => self.queue(registry, index, e, ctx, t1, run),
            }
        }
    }

    fn emit(
        &mut self,
        registry: &Registry,
        index: u16,
        e: &Emitter,
        ctx: &Ctx,
        (t0, t1): (f32, f32),
        run: Run,
    ) {
        let seed = hash(ctx.seed, u32::from(index).wrapping_mul(0x9e37_79b9));
        // Bursts as a one-off moment starts (its first frame that moves
        // time on: age 0 before it, above 0 after), scaled with it.
        let burst = if run == Run::Once && t0 <= 0.0 && t1 > 0.0 {
            ((e.burst as f32) * ctx.scale).ceil() as u32
        } else {
            0
        };
        for k in 0..burst.min(MAX_SPAWN) {
            self.spawn(registry, index, e, ctx, hash(seed, k), t1.max(0.0));
        }
        if e.rate <= 0.0 {
            return;
        }
        // The stream: particle number k is born at k / rate, so a frame
        // starts those born between its two ages.
        let (from, to) = match run {
            Run::Lasting => (t0, t1),
            Run::Once => (t0.max(0.0).min(e.emit_s), t1.max(0.0).min(e.emit_s)),
        };
        let rate = e.rate * if run == Run::Once { ctx.scale } else { 1.0 };
        let first = (from * rate).floor() as i64 + 1;
        let last = (to * rate).floor() as i64;
        // A long frame starts its youngest MAX_SPAWN only: the older ones
        // would mostly be gone already.
        let first = first.max(last - i64::from(MAX_SPAWN) + 1);
        for k in first..=last {
            let born = k as f32 / rate;
            self.spawn(
                registry,
                index,
                e,
                ctx,
                hash(seed, (k as u32).wrapping_add(0x8000_0000)),
                (t1 - born).max(0.0),
            );
        }
    }

    /// One particle of emitter `index` from `ctx`, `seed` its own, already
    /// `age` seconds old (born inside this frame).
    fn spawn(
        &mut self,
        registry: &Registry,
        index: u16,
        e: &Emitter,
        ctx: &Ctx,
        seed: u32,
        age: f32,
    ) {
        let mut rng = Rng::new(seed);
        let fit = if e.fit { ctx.radius } else { 1.0 };
        let (right, up, forward) = ctx.frame();
        let base = ctx.point(e.at, &registry.body)
            + (right * e.offset.x + up * e.offset.y + forward * e.offset.z) * fit;
        let radius = e.radius * fit * ctx.scale;
        let around = rng.unit() * std::f32::consts::TAU;
        let level = Vec3::new(around.cos(), 0.0, around.sin());
        let (offset, outward) = match e.shape {
            Spawn::Point => (Vec3::ZERO, rng.direction()),
            Spawn::Sphere => {
                let direction = rng.direction();
                (direction * radius * rng.unit().cbrt(), direction)
            }
            Spawn::Ring => (level * radius, level),
            Spawn::Disc => (level * radius * rng.unit().sqrt(), level),
            Spawn::Cone => (Vec3::ZERO, forward),
            Spawn::Line => {
                let along = ctx.path.0.lerp(ctx.path.1, rng.unit());
                (along - base, rng.direction())
            }
        };
        let path = (ctx.path.1 - ctx.path.0).normalize_or(forward);
        // What the emitter's point is on the unit, so a following particle
        // finds it again each frame.
        let on_body = if e.at == At::Origin {
            ctx.origin_at
        } else {
            e.at
        };
        let mut direction = match e.direction {
            Direction::Out => outward,
            Direction::In => -outward,
            Direction::Up => up,
            Direction::Down => -up,
            Direction::Forward => forward,
            Direction::Back => -forward,
            Direction::Path => path,
            Direction::Random => rng.direction(),
        };
        // A cone spreads its particles; any other shape heading a fixed
        // way (up, forward, along the line) spreads them by `cone` too.
        if e.shape == Spawn::Cone
            || !matches!(
                e.direction,
                Direction::Out | Direction::In | Direction::Random
            )
        {
            direction = within(direction, e.cone, &mut rng);
        }
        let speed = lerp(e.speed, rng.unit()) * ctx.scale.sqrt();
        let local = e.space == Space::Local
            && ctx.unit.is_some()
            && matches!(on_body, At::Hand | At::Chest | At::Head | At::Feet);
        let anchor = ctx.point(e.at, &registry.body);
        let mut body = [Vec3::ZERO; 4];
        for (slot, hue) in body.iter_mut().zip(e.color) {
            *slot = hue.resolve(&ctx.colors);
        }
        let mut particle = Particle {
            rel: if local {
                base - anchor + offset
            } else {
                offset
            },
            vel: direction * speed,
            origin: if local { anchor } else { base },
            age: 0.0,
            life: lerp(e.life, rng.unit()).max(0.02),
            // A flipbook (a flame) stays upright; anything else starts
            // turned at random.
            rot: {
                let turn = rng.unit() * std::f32::consts::TAU;
                if e.frames > 1 { 0.0 } else { turn }
            },
            spin: lerp(e.spin, rng.unit()),
            size: (1.0 + e.size_jitter * rng.signed()) * fit * ctx.scale.sqrt(),
            seed,
            emitter: index,
            unit: ctx
                .unit
                .map_or(NONE, |unit| unit.min(usize::from(NONE) - 1) as u16),
            at: on_body,
            local,
            body,
            hot: e.hot.resolve(&ctx.colors),
            light: ctx.intensity,
        };
        if age > 0.0 {
            particle.age = age;
            step(&mut particle, e, age);
        }
        if particle.age >= particle.life {
            return;
        }
        if self.particles.len() >= self.cap {
            self.particles.pop_front();
        }
        if self.cap > 0 {
            self.particles.push_back(particle);
        }
    }

    fn queue(
        &mut self,
        registry: &Registry,
        index: u16,
        e: &Emitter,
        ctx: &Ctx,
        t1: f32,
        run: Run,
    ) {
        let life = e.life[0].max(0.02);
        let age = match run {
            Run::Lasting => t1.rem_euclid(life),
            Run::Once => {
                if !(0.0..life).contains(&t1) {
                    return;
                }
                t1
            }
        };
        let t = match e.over {
            Over::Progress => ctx.progress,
            Over::Life => age / life,
        };
        let fit = if e.fit { ctx.radius } else { 1.0 };
        let (right, up, forward) = ctx.frame();
        let at = ctx.point(e.at, &registry.body)
            + (right * e.offset.x + up * e.offset.y + forward * e.offset.z) * fit;
        let draw = Draw {
            emitter: index,
            at,
            forward: ctx.forward,
            path: ctx.path,
            t,
            age,
            clock: t1,
            size: fit * ctx.scale,
            light: ctx.intensity,
            colors: ctx.colors,
            seed: hash(ctx.seed, u32::from(index)),
        };
        let (list, cap) = match e.kind {
            Kind::Mesh => (&mut self.meshes, self.caps.1),
            _ => (&mut self.sprites, self.caps.0),
        };
        if list.len() < cap {
            list.push(draw);
        }
    }

    /// Writes everything alive this frame into `out`: alpha-blended
    /// particles back to front, then the added ones, then sprites and
    /// meshes (each blend in that order too).
    pub(crate) fn write(
        &mut self,
        registry: &Registry,
        shapes: &Shapes,
        view: &View,
        now: f32,
        out: &mut FxGeometry,
    ) {
        let emitters = registry.emitters();
        self.order.clear();
        for (i, p) in self.particles.iter().enumerate() {
            if emitters
                .get(usize::from(p.emitter))
                .is_some_and(|e| e.blend == Blend::Alpha)
            {
                let depth = (p.position() - view.eye).length_squared();
                self.order.push((depth, i as u32));
            }
        }
        self.order.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        for &(_, i) in &self.order {
            let p = self.particles[i as usize];
            particle_quad(out, &emitters[usize::from(p.emitter)], &p, view);
        }
        for p in &self.particles {
            let e = &emitters[usize::from(p.emitter)];
            if e.blend == Blend::Add {
                particle_quad(out, e, p, view);
            }
        }
        for blend in [Blend::Alpha, Blend::Add] {
            for d in &self.sprites {
                let e = &emitters[usize::from(d.emitter)];
                if e.blend == blend {
                    sprite_quad(out, e, d, view);
                }
            }
            for d in &self.meshes {
                let e = &emitters[usize::from(d.emitter)];
                if e.blend == blend
                    && let Some(shape) = e.mesh.and_then(|name| shapes.get(name))
                {
                    mesh_effect(out, e, d, shape, view, now);
                }
            }
        }
    }
}

/// Moves `p` on by `dt`: gravity, drag, swirl about its origin's vertical.
fn step(p: &mut Particle, e: &Emitter, dt: f32) {
    p.vel.y -= e.gravity * dt;
    p.vel *= (1.0 - e.drag * dt).max(0.0);
    if e.swirl != 0.0 {
        let turn = Quat::from_rotation_y(-e.swirl * std::f32::consts::TAU * dt);
        p.rel = turn * p.rel;
        p.vel = turn * p.vel;
    }
    p.rel += p.vel * dt;
    p.rot += p.spin * dt;
}

/// A direction within `angle` radians of `axis`.
fn within(axis: Vec3, angle: f32, rng: &mut Rng) -> Vec3 {
    if angle <= 0.0 {
        return axis;
    }
    let cos = 1.0 - rng.unit() * (1.0 - angle.min(std::f32::consts::PI).cos());
    let sin = (1.0 - cos * cos).max(0.0).sqrt();
    let turn = rng.unit() * std::f32::consts::TAU;
    let (a, b) = axis.any_orthonormal_pair();
    (axis * cos + (a * turn.cos() + b * turn.sin()) * sin).normalize_or(axis)
}

fn lerp(range: [f32; 2], t: f32) -> f32 {
    range[0] + (range[1] - range[0]) * t
}

/// The camera, for quads that face it and for sorting.
#[derive(Clone, Copy, Debug)]
pub(crate) struct View {
    pub eye: Vec3,
    pub right: Vec3,
    pub up: Vec3,
}

/// The flipbook cell `frame` of `frames`, as a UV offset and scale.
fn cell(frames: u32, frame: u32) -> (Vec2, f32) {
    let grid = match frames {
        4 => 2,
        16 => 4,
        _ => 1,
    };
    let frame = frame % (grid * grid);
    (
        Vec2::new((frame % grid) as f32, (frame / grid) as f32) / grid as f32,
        1.0 / grid as f32,
    )
}

fn frame_of(e: &Emitter, age: f32, t: f32) -> u32 {
    if e.frames <= 1 {
        return 0;
    }
    if e.fps > 0.0 {
        (age * e.fps) as u32 % e.frames
    } else {
        ((t * e.frames as f32) as u32).min(e.frames - 1)
    }
}

/// What a quad's vertices share.
struct Look {
    body: [f32; 4],
    hot: [f32; 4],
    params: [f32; 4],
}

fn look(e: &Emitter, body: Vec3, hot: Vec3, t: f32, light: f32) -> Look {
    let brightness = e.brightness.at(t) * light;
    let alpha = e.alpha.at(t).clamp(0.0, 1.0);
    Look {
        body: (body * brightness).extend(alpha).to_array(),
        hot: (hot * brightness).extend(e.edge).to_array(),
        params: [
            f32::from(e.layer),
            e.dissolve.at(t),
            e.distort,
            if e.blend == Blend::Alpha { 1.0 } else { 0.0 },
        ],
    }
}

/// A quad centred on `centre` spanning `±u` and `±v`.
#[allow(clippy::too_many_arguments)]
fn quad(
    out: &mut FxGeometry,
    centre: Vec3,
    (u, v): (Vec3, Vec3),
    (cell, span): (Vec2, f32),
    noise: (Vec2, f32),
    look: &Look,
) {
    let base = out.positions.len() as u32;
    for (corner, uv) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .into_iter()
        .zip([[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]])
    {
        out.positions
            .push((centre + u * corner.0 + v * corner.1).to_array());
        let uv = Vec2::from(uv);
        out.uvs.push((cell + uv * span).to_array());
        out.noise_uvs.push((noise.0 + uv * noise.1).to_array());
        out.bodies.push(look.body);
        out.hots.push(look.hot);
        out.params.push(look.params);
    }
    out.indices
        .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

/// The half-axes of a quad of `size` facing per `align`, turned `rot`.
fn axes(
    align: Align,
    view: &View,
    size: f32,
    rot: f32,
    motion: Vec3,
    stretch: f32,
) -> (Vec3, Vec3) {
    let half = size * 0.5;
    match align {
        Align::Camera => {
            let (sin, cos) = rot.sin_cos();
            (
                (view.right * cos + view.up * sin) * half,
                (view.up * cos - view.right * sin) * half,
            )
        }
        Align::Velocity => {
            let toward = view.right.cross(view.up);
            let flat = motion - toward * motion.dot(toward);
            let along = flat.normalize_or(view.right);
            let across = toward.cross(along).normalize_or(view.up);
            (
                along * (half + motion.length() * stretch * 0.5),
                across * half,
            )
        }
        Align::Ground => {
            let (sin, cos) = rot.sin_cos();
            (
                Vec3::new(cos, 0.0, sin) * half,
                Vec3::new(-sin, 0.0, cos) * half,
            )
        }
    }
}

fn noise_origin(seed: u32) -> Vec2 {
    Vec2::new(
        (seed & 0xff) as f32 / 255.0,
        ((seed >> 8) & 0xff) as f32 / 255.0,
    )
}

fn particle_quad(out: &mut FxGeometry, e: &Emitter, p: &Particle, view: &View) {
    let t = p.age / p.life;
    let size = e.size.at(t) * p.size;
    if size <= 0.0 {
        return;
    }
    let len = usize::from(e.colors.max(1));
    let body = if len == 1 {
        p.body[0]
    } else {
        let x = t * (len - 1) as f32;
        let i = (x.floor() as usize).min(len - 2);
        p.body[i].lerp(p.body[i + 1], x - i as f32)
    };
    let look = look(e, body, p.hot, t, p.light);
    if look.body[3] <= 0.0 {
        return;
    }
    let mut centre = p.position();
    if e.align == Align::Ground {
        centre.y = centre.y.max(GROUND_LIFT);
    }
    let axes = axes(e.align, view, size, p.rot, p.vel, e.stretch);
    let noise = noise_origin(p.seed) + Vec2::from(e.scroll) * p.age;
    quad(
        out,
        centre,
        axes,
        cell(e.frames, frame_of(e, p.age, t)),
        (noise, e.noise_scale),
        &look,
    );
}

fn sprite_quad(out: &mut FxGeometry, e: &Emitter, d: &Draw, view: &View) {
    let size = e.size.at(d.t) * d.size;
    if size <= 0.0 {
        return;
    }
    let body = e.color_at(&d.colors, d.t);
    let look = look(e, body, e.hot.resolve(&d.colors), d.t, d.light);
    if look.body[3] <= 0.0 {
        return;
    }
    let rot = if e.frames > 1 {
        0.0
    } else {
        lerp(e.spin, 0.5) * d.clock + (d.seed % 628) as f32 / 100.0
    };
    let mut centre = d.at;
    if e.align == Align::Ground {
        centre.y = centre.y.max(GROUND_LIFT);
    }
    let axes = axes(e.align, view, size, rot, d.forward, e.stretch.max(0.0));
    let noise = noise_origin(d.seed) + (Vec2::from(e.scroll) * d.clock).fract_gl();
    quad(
        out,
        centre,
        axes,
        cell(e.frames, frame_of(e, d.age, d.t)),
        (noise, e.noise_scale),
        &look,
    );
}

/// A mesh effect: `shape`'s vertices scaled, leaned, spun and turned per
/// `orient`, its texture scrolled along it.
fn mesh_effect(out: &mut FxGeometry, e: &Emitter, d: &Draw, shape: &Shape, view: &View, now: f32) {
    let size = e.size.at(d.t) * d.size;
    if size <= 0.0 {
        return;
    }
    let body = e.color_at(&d.colors, d.t);
    let look = look(e, body, e.hot.resolve(&d.colors), d.t, d.light);
    if look.body[3] <= 0.0 {
        return;
    }
    let spin = Quat::from_rotation_y(-(e.turn * now + e.phase) * std::f32::consts::TAU)
        * Quat::from_rotation_z(e.tilt);
    let mut scale = e.scale * size;
    let (origin, basis) = match e.orient {
        Orient::Up => {
            let (right, up, forward) = frame(d.forward);
            (d.at, Mat3::from_cols(right, up, -forward))
        }
        Orient::Camera => {
            let back = view.right.cross(view.up);
            (d.at, Mat3::from_cols(view.right, view.up, back))
        }
        Orient::Path => {
            let (from, to) = d.path;
            let along = to - from;
            let up = along.normalize_or(Vec3::Y);
            scale.y *= along.length();
            let toward = (view.eye - (from + to) * 0.5).normalize_or(Vec3::Z);
            let right = up.cross(toward).normalize_or(Vec3::X);
            (from, Mat3::from_cols(right, up, right.cross(up)))
        }
    };
    let base = out.positions.len() as u32;
    // Wrapped: the sampler repeats, and a long-lasting moment's clock
    // would otherwise lose precision.
    let scroll = (Vec2::from(e.uv_scroll) * d.clock).fract_gl();
    let tile = Vec2::from(e.uv_tile);
    let noise = noise_origin(d.seed) + (Vec2::from(e.scroll) * d.clock).fract_gl();
    for (position, uv) in shape.positions.iter().zip(&shape.uvs) {
        let local = spin * (*position * scale);
        out.positions.push((origin + basis * local).to_array());
        out.uvs.push((*uv * tile + scroll).to_array());
        out.noise_uvs.push((noise + *uv * e.noise_scale).to_array());
        out.bodies.push(look.body);
        out.hots.push(look.hot);
        out.params.push(look.params);
    }
    out.indices
        .extend(shape.indices.iter().map(|index| base + index));
}

/// One effect shape, copied out of the GLB once it loads.
#[derive(Clone, Debug, Default)]
pub(crate) struct Shape {
    pub positions: Vec<Vec3>,
    pub uvs: Vec<Vec2>,
    pub indices: Vec<u32>,
}

/// The effect shapes by [`ShapeName`], as they arrive.
#[derive(Resource, Clone, Debug, Default)]
pub(crate) struct Shapes {
    shapes: [Option<Shape>; ShapeName::ALL.len()],
    gltf: Handle<bevy::gltf::Gltf>,
}

impl Shapes {
    pub(crate) fn get(&self, name: ShapeName) -> Option<&Shape> {
        self.shapes[name.index()].as_ref()
    }

    /// Copies a loaded mesh's positions, UVs and indices.
    pub(crate) fn copy(mesh: &Mesh) -> Option<Shape> {
        let positions = match mesh.attribute(Mesh::ATTRIBUTE_POSITION)? {
            VertexAttributeValues::Float32x3(values) => {
                values.iter().map(|p| Vec3::from(*p)).collect()
            }
            _ => return None,
        };
        let uvs = match mesh.attribute(Mesh::ATTRIBUTE_UV_0)? {
            VertexAttributeValues::Float32x2(values) => {
                values.iter().map(|p| Vec2::from(*p)).collect()
            }
            _ => return None,
        };
        let indices = match mesh.indices()? {
            Indices::U16(values) => values.iter().map(|i| u32::from(*i)).collect(),
            Indices::U32(values) => values.clone(),
        };
        Some(Shape {
            positions,
            uvs,
            indices,
        })
    }

    #[cfg(test)]
    #[cfg(test)]
    pub(crate) fn with(name: ShapeName, shape: Shape) -> Self {
        let mut shapes = Self::default();
        shapes.shapes[name.index()] = Some(shape);
        shapes
    }
}

/// The vertex buffers of the effect mesh, kept between frames.
#[derive(Default)]
pub(crate) struct FxGeometry {
    pub(crate) positions: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    noise_uvs: Vec<[f32; 2]>,
    bodies: Vec<[f32; 4]>,
    hots: Vec<[f32; 4]>,
    params: Vec<[f32; 4]>,
    pub(crate) indices: Vec<u32>,
}

macro_rules! write_attribute {
    ($mesh:expr, $attribute:expr, $variant:ident, $values:expr) => {
        match $mesh.try_attribute_mut_option($attribute) {
            Ok(Some(VertexAttributeValues::$variant(values))) => {
                values.clear();
                values.extend_from_slice(&$values);
            }
            _ => $mesh.insert_attribute($attribute, $values.clone()),
        }
    };
}

impl FxGeometry {
    pub(crate) fn clear(&mut self) {
        self.positions.clear();
        self.uvs.clear();
        self.noise_uvs.clear();
        self.bodies.clear();
        self.hots.clear();
        self.params.clear();
        self.indices.clear();
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// Into `mesh`, reusing its buffers.
    pub(crate) fn write(&self, mesh: &mut Mesh) {
        write_attribute!(mesh, Mesh::ATTRIBUTE_POSITION, Float32x3, self.positions);
        write_attribute!(mesh, Mesh::ATTRIBUTE_UV_0, Float32x2, self.uvs);
        write_attribute!(mesh, Mesh::ATTRIBUTE_UV_1, Float32x2, self.noise_uvs);
        write_attribute!(mesh, Mesh::ATTRIBUTE_COLOR, Float32x4, self.bodies);
        write_attribute!(mesh, ATTRIBUTE_HOT, Float32x4, self.hots);
        write_attribute!(mesh, ATTRIBUTE_PARAMS, Float32x4, self.params);
        match mesh.try_indices_mut_option() {
            Ok(Some(Indices::U32(values))) => {
                values.clear();
                values.extend_from_slice(&self.indices);
            }
            _ => mesh.insert_indices(Indices::U32(self.indices.clone())),
        }
    }

    /// A tiny invisible quad, so the mesh is never empty and the pipeline
    /// compiles before the first spell.
    pub(crate) fn sample(&mut self, at: Vec3) {
        let look = Look {
            body: [0.0; 4],
            hot: [0.0; 4],
            params: [1.0, 0.0, 0.0, 0.0],
        };
        quad(
            self,
            at,
            (Vec3::X * 0.01, Vec3::Y * 0.01),
            (Vec2::ZERO, 1.0),
            (Vec2::ZERO, 1.0),
            &look,
        );
    }
}

/// The effect material: the painted layers, sampled by `fx.wesl`.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub(crate) struct FxMaterial {
    #[texture(0, dimension = "2d_array")]
    #[sampler(1)]
    pub layers: Handle<Image>,
}

const SHADER: &str = "embedded://arena_client/spell_vfx/fx.wesl";

impl Material for FxMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        // Premultiplied: an added element writes no alpha, a painted one
        // its coverage, so both blend in one draw.
        AlphaMode::Premultiplied
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let vertex = layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(1),
            Mesh::ATTRIBUTE_UV_1.at_shader_location(2),
            Mesh::ATTRIBUTE_COLOR.at_shader_location(3),
            ATTRIBUTE_HOT.at_shader_location(4),
            ATTRIBUTE_PARAMS.at_shader_location(5),
        ])?;
        descriptor.vertex.buffers = vec![vertex];
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// The effect mesh, its material and the loads they wait on.
#[derive(Component)]
pub(crate) struct FxBatch(pub(crate) Handle<Mesh>);

/// A copy of the effect mesh as spawned, never changed or drawn. The effect
/// mesh's vertex layout is its own, so it would sit alone in its GPU slab:
/// rewritten every frame an effect plays, it would empty that slab, and
/// Bevy 0.20 would free the slab and make a new one (a buffer and a 128k
/// entry allocator) each frame. This copy keeps the slab alive.
#[derive(Resource)]
pub(crate) struct SlabKeeper(#[allow(dead_code)] pub(crate) Handle<Mesh>);

/// The painted layers: the stacked PNG as served, and the mipmapped array
/// built from it once it loads.
#[derive(Resource, Clone, Debug, Default)]
pub(crate) struct Layers {
    pub source: Handle<Image>,
    pub array: Handle<Image>,
    /// Made once the array exists: a material bound to a placeholder
    /// would bind a 2D image where the shader wants an array.
    pub material: Option<Handle<FxMaterial>>,
    built: bool,
}

pub(crate) struct FxPlugin;

impl Plugin for FxPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "fx.wesl");
        app.add_plugins(MaterialPlugin::<FxMaterial>::default())
            .init_resource::<Shapes>()
            .init_resource::<Layers>()
            .add_systems(Startup, spawn)
            .add_systems(Update, (build_layers, copy_shapes));
    }
}

/// Starts the loads and spawns the effect mesh (hidden until drawn).
pub(crate) fn spawn(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut layers: ResMut<Layers>,
    mut shapes: ResMut<Shapes>,
) {
    let registry = Registry::embedded();
    let Some(assets) = registry.fx_assets() else {
        return;
    };
    let size = assets.layer_size;
    layers.source = server
        .load_builder()
        .with_settings(move |settings: &mut ImageLoaderSettings| {
            // Data, not colour: heat, erosion and coverage as authored.
            settings.is_srgb = false;
            settings.asset_usage = RenderAssetUsages::MAIN_WORLD;
            settings.array_layout = Some(ImageArrayLayout::RowHeight { pixels: size });
        })
        .load(assets.texture.clone());
    shapes.gltf = server.load(assets.shapes.clone());
    let mut geometry = FxGeometry::default();
    geometry.sample(Vec3::ZERO);
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    geometry.write(&mut mesh);
    commands.insert_resource(SlabKeeper(meshes.add(mesh.clone())));
    let mesh = meshes.add(mesh);
    commands.spawn((
        Name::new("Spell effects"),
        FxBatch(mesh.clone()),
        Mesh3d(mesh),
        Transform::default(),
        NoFrustumCulling,
        NotShadowCaster,
        NotShadowReceiver,
        Visibility::Hidden,
    ));
}

/// Builds the mipmapped array from the stacked PNG once it has loaded (and
/// again whenever it changes: the lab's reload).
pub(crate) fn build_layers(
    mut commands: Commands,
    mut events: MessageReader<AssetEvent<Image>>,
    mut layers: ResMut<Layers>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<FxMaterial>>,
    batches: Query<Entity, With<FxBatch>>,
) {
    let source = layers.source.id();
    let changed = events.read().any(|event| match event {
        AssetEvent::LoadedWithDependencies { id } | AssetEvent::Modified { id } => *id == source,
        _ => false,
    });
    if !changed && layers.built {
        return;
    }
    let Some(image) = images.get(source) else {
        return;
    };
    let Some(array) = mipmapped(image) else {
        warn!("spell effect layers: the stacked image could not be made an array");
        layers.built = true;
        return;
    };
    let handle = images.add(array);
    layers.array = handle.clone();
    match &layers.material {
        Some(material) => {
            if let Some(mut material) = materials.get_mut(material) {
                material.layers = handle;
            }
        }
        None => {
            let material = materials.add(FxMaterial { layers: handle });
            for batch in &batches {
                commands
                    .entity(batch)
                    .insert(MeshMaterial3d(material.clone()));
            }
            layers.material = Some(material);
        }
    }
    layers.built = true;
}

/// The stacked layers with a full mip chain each (box filtered), sampled
/// with repeat and trilinear filtering; `None` for an image that is not
/// eight-bit RGBA.
pub(crate) fn mipmapped(image: &Image) -> Option<Image> {
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    let size = image.texture_descriptor.size;
    let layers = size.depth_or_array_layers.max(1);
    let (width, height) = (size.width, size.height);
    if image.texture_descriptor.format != TextureFormat::Rgba8Unorm || width != height {
        return None;
    }
    let data = image.data.as_ref()?;
    let levels = 32 - width.leading_zeros();
    let layer_bytes = (width * height * 4) as usize;
    let mut out = Vec::with_capacity(layer_bytes * layers as usize * 4 / 3 + 64);
    for layer in 0..layers as usize {
        let mut level = data
            .get(layer * layer_bytes..(layer + 1) * layer_bytes)?
            .to_vec();
        let mut side = width as usize;
        out.extend_from_slice(&level);
        for _ in 1..levels {
            let half = (side / 2).max(1);
            let mut next = vec![0u8; half * half * 4];
            for y in 0..half {
                for x in 0..half {
                    for c in 0..4 {
                        let at = |dx: usize, dy: usize| {
                            u32::from(
                                level[(((y * 2 + dy).min(side - 1)) * side
                                    + (x * 2 + dx).min(side - 1))
                                    * 4
                                    + c],
                            )
                        };
                        next[(y * half + x) * 4 + c] =
                            ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8;
                    }
                }
            }
            out.extend_from_slice(&next);
            level = next;
            side = half;
        }
    }
    let mut array = Image::new_uninit(
        Extent3d {
            width,
            height,
            depth_or_array_layers: layers,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    array.data = Some(out);
    array.texture_descriptor.mip_level_count = levels;
    array.texture_view_descriptor = Some(bevy::render::render_resource::TextureViewDescriptor {
        dimension: Some(bevy::render::render_resource::TextureViewDimension::D2Array),
        ..default()
    });
    array.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: bevy::image::ImageAddressMode::Repeat,
        address_mode_v: bevy::image::ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    Some(array)
}

/// Copies each effect shape out of the GLB once it has loaded.
pub(crate) fn copy_shapes(
    mut shapes: ResMut<Shapes>,
    gltfs: Res<Assets<bevy::gltf::Gltf>>,
    gltf_meshes: Res<Assets<bevy::gltf::GltfMesh>>,
    meshes: Res<Assets<Mesh>>,
    mut events: MessageReader<AssetEvent<bevy::gltf::Gltf>>,
) {
    let wanted = shapes.gltf.id();
    let changed = events.read().any(|event| match event {
        AssetEvent::LoadedWithDependencies { id } | AssetEvent::Modified { id } => *id == wanted,
        _ => false,
    });
    if !changed && shapes.shapes.iter().all(Option::is_some) {
        return;
    }
    let Some(gltf) = gltfs.get(wanted) else {
        return;
    };
    for name in ShapeName::ALL {
        if !changed && shapes.shapes[name.index()].is_some() {
            continue;
        }
        let shape = gltf
            .named_meshes
            .get(name.name())
            .and_then(|handle| gltf_meshes.get(handle))
            .and_then(|mesh| mesh.primitives.first())
            .and_then(|primitive| meshes.get(&primitive.mesh))
            .and_then(Shapes::copy);
        if shape.is_some() {
            shapes.shapes[name.index()] = shape;
        }
    }
}

/// A small xorshift generator: decoration only.
struct Rng(u32);

impl Rng {
    fn new(seed: u32) -> Self {
        Self(hash(seed, 0x2545_f491) | 1)
    }
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    /// In [0, 1).
    fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / (1u32 << 24) as f32
    }
    /// In [-1, 1).
    fn signed(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }
    /// A unit vector, evenly spread.
    fn direction(&mut self) -> Vec3 {
        let z = self.signed();
        let turn = self.unit() * std::f32::consts::TAU;
        let r = (1.0 - z * z).max(0.0).sqrt();
        Vec3::new(r * turn.cos(), z, r * turn.sin())
    }
}

pub(crate) fn hash(a: u32, b: u32) -> u32 {
    let mut x = a.wrapping_mul(0x85eb_ca6b) ^ b.wrapping_mul(0xc2b2_ae35).rotate_left(16);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spell_vfx::registry::{EMBEDDED, File};

    fn registry() -> &'static Registry {
        Registry::embedded()
    }

    /// Emitter `id`'s number (they resolve in id order).
    fn emitter(id: &str) -> u16 {
        let file: File = toml::from_str(EMBEDDED).unwrap();
        file.emitters.keys().position(|key| key == id).unwrap() as u16
    }

    fn ctx(seed: u32) -> Ctx {
        let colors = [
            Vec3::ONE,
            Vec3::new(0.2, 0.4, 1.0),
            Vec3::new(0.5, 0.6, 1.0),
        ];
        let mut ctx = Ctx::at(Vec3::new(0.0, 1.2, 0.0), colors, seed);
        ctx.path = (Vec3::new(0.0, 1.0, 6.0), Vec3::new(0.0, 1.0, 0.0));
        ctx
    }

    fn view() -> View {
        View {
            eye: Vec3::new(0.0, 5.0, 10.0),
            right: Vec3::X,
            up: Vec3::Y,
        }
    }

    /// `seconds` of a lasting moment running `list` at frames of `dt`.
    fn stream(fx: &mut Fx, list: &[u16], seconds: f32, dt: f32) {
        let mut now = 0.0;
        while now < seconds - 1e-4 {
            fx.update(dt, registry().emitters(), |_, _| None);
            fx.run(registry(), list, &ctx(7), (now, now + dt), Run::Lasting);
            now += dt;
        }
    }

    #[test]
    fn the_same_moments_make_the_same_particles_and_geometry() {
        let list = [
            emitter("rc-bolt-flame"),
            emitter("rc-bolt-sparks"),
            emitter("rc-bolt-core"),
        ];
        let run = || {
            let mut fx = Fx::new(1200, 192, 48);
            stream(&mut fx, &list, 0.5, 1.0 / 60.0);
            let mut out = FxGeometry::default();
            fx.write(registry(), &Shapes::default(), &view(), 0.5, &mut out);
            (
                fx.particles().copied().collect::<Vec<_>>(),
                out.positions.clone(),
                out.indices.clone(),
            )
        };
        let (a, b) = (run(), run());
        assert!(!a.0.is_empty());
        assert_eq!(a, b);
        // A different seed scatters them differently.
        let mut fx = Fx::new(1200, 192, 48);
        fx.run(registry(), &list, &ctx(8), (0.0, 0.1), Run::Lasting);
        let other: Vec<Particle> = fx.particles().copied().collect();
        assert_ne!(other.first().map(|p| p.seed), a.0.first().map(|p| p.seed));
    }

    #[test]
    fn a_stream_births_the_same_particles_at_any_frame_rate() {
        // Particle k of a stream is born at k / rate: the frame rate does
        // not change which are alive, only how finely they move.
        let list = [emitter("rc-gather-embers")];
        let alive = |dt: f32| {
            let mut fx = Fx::new(1200, 192, 48);
            stream(&mut fx, &list, 1.0, dt);
            let mut seeds: Vec<u32> = fx.particles().map(|p| p.seed).collect();
            seeds.sort_unstable();
            seeds
        };
        let (fine, coarse) = (alive(1.0 / 120.0), alive(1.0 / 30.0));
        assert!(fine.len() > 5, "{}", fine.len());
        // At most the one at the frame's edge differs.
        let common = fine.iter().filter(|s| coarse.contains(s)).count();
        assert!(
            common + 1 >= fine.len().max(coarse.len()),
            "{fine:?} {coarse:?}"
        );
    }

    #[test]
    fn a_burst_fires_once_as_its_moment_starts() {
        let list = [emitter("rc-hit-sparks")];
        let burst = registry().emitters()[usize::from(list[0])].burst as usize;
        let mut fx = Fx::new(1200, 192, 48);
        // Before it starts, nothing; its first frame, the burst; then none.
        fx.run(registry(), &list, &ctx(1), (-0.016, 0.0), Run::Once);
        assert_eq!(fx.particle_count(), 0);
        fx.run(registry(), &list, &ctx(1), (0.0, 0.016), Run::Once);
        assert_eq!(fx.particle_count(), burst);
        fx.run(registry(), &list, &ctx(1), (0.016, 0.032), Run::Once);
        assert_eq!(fx.particle_count(), burst);
    }

    #[test]
    fn the_pool_never_grows_and_drops_its_oldest_when_full() {
        let cap = 64;
        let mut fx = Fx::new(cap, 4, 2);
        let before = fx.capacity();
        let list = [emitter("rc-fold-sparks")];
        let mut first = Vec::new();
        for moment in 0..20 {
            fx.update(0.001, registry().emitters(), |_, _| None);
            fx.run(registry(), &list, &ctx(moment), (0.0, 0.001), Run::Once);
            if moment == 0 {
                first = fx.particles().map(|p| p.seed).collect();
            }
            assert!(fx.particle_count() <= cap);
        }
        assert_eq!(fx.particle_count(), cap);
        // The first burst's particles went first.
        assert!(fx.particles().all(|p| !first.contains(&p.seed)));
        assert_eq!(fx.capacity(), before);
        // Sprites and meshes past their caps a frame are skipped.
        let sprites = [emitter("rc-hand-glow")];
        let meshes = [emitter("rc-gather-seam")];
        for unit in 0..10 {
            fx.run(registry(), &sprites, &ctx(unit), (0.0, 0.1), Run::Lasting);
            fx.run(registry(), &meshes, &ctx(unit), (0.0, 0.1), Run::Lasting);
        }
        assert_eq!(fx.draws(), (4, 2));
        assert_eq!(fx.capacity(), before);
    }

    #[test]
    fn steady_play_reuses_its_buffers() {
        // Once the pool and the geometry have grown to a scene's size, the
        // same scene again allocates nothing more.
        let list = [
            emitter("rc-rend-embers"),
            emitter("rc-rend-seams"),
            emitter("rc-rend-swirl"),
            emitter("rc-hand-glow"),
        ];
        let shapes = Shapes::with(
            ShapeName::Swirl,
            Shape {
                positions: vec![Vec3::ZERO, Vec3::X, Vec3::Y],
                uvs: vec![Vec2::ZERO, Vec2::X, Vec2::Y],
                indices: vec![0, 1, 2],
            },
        );
        let mut fx = Fx::new(1200, 192, 48);
        let mut out = FxGeometry::default();
        let frame = |fx: &mut Fx, out: &mut FxGeometry, now: f32| {
            fx.update(1.0 / 60.0, registry().emitters(), |_, _| None);
            fx.run(
                registry(),
                &list,
                &ctx(3),
                (now - 1.0 / 60.0, now),
                Run::Lasting,
            );
            out.clear();
            fx.write(registry(), &shapes, &view(), now, out);
        };
        for i in 1..=120 {
            frame(&mut fx, &mut out, i as f32 / 60.0);
        }
        let grown = (
            out.positions.capacity(),
            out.indices.capacity(),
            fx.capacity(),
        );
        assert!(!out.is_empty());
        for i in 121..=240 {
            frame(&mut fx, &mut out, i as f32 / 60.0);
        }
        // Allow one doubling: the scene's count wavers a little.
        assert!(out.positions.capacity() <= grown.0 * 2);
        assert_eq!(fx.capacity(), grown.2);
    }

    #[test]
    fn particles_on_a_unit_go_when_it_is_no_longer_shown() {
        let list = [emitter("rc-skate-motes")];
        let mut fx = Fx::new(1200, 192, 48);
        let transform = GlobalTransform::from_xyz(1.0, 0.0, 2.0);
        let ctx = Ctx::on(
            3,
            &transform,
            (At::Feet, Vec3::ZERO),
            &registry().body,
            ctx(1).colors,
            1,
        );
        fx.run(registry(), &list, &ctx, (0.0, 0.2), Run::Lasting);
        assert!(fx.particle_count() > 0);
        assert!(fx.particles().all(|p| p.unit() == Some(3)));
        // Local particles follow it...
        fx.update(0.01, registry().emitters(), |_, _| {
            Some(Vec3::new(5.0, 0.0, 2.0))
        });
        assert!(fx.particles().all(|p| (p.position().x - 5.0).abs() < 1.0));
        // ...and go with it.
        fx.update(0.01, registry().emitters(), |_, _| None);
        assert_eq!(fx.particle_count(), 0);
    }
    /// The CPU cost of a frame at every cap: run with `cargo test -p
    /// arena-client --lib cost_at_the_caps -- --ignored --nocapture`.
    /// Ignored by default: a timing, not a check.
    #[test]
    #[ignore = "a timing to read, not a check"]
    fn cost_at_the_caps() {
        let limits = registry().limits;
        let mut fx = Fx::new(limits.particles, limits.fx_sprites, limits.fx_meshes);
        let streams = [
            emitter("rc-bolt-flame"),
            emitter("rc-rend-embers"),
            emitter("rc-ash-rain"),
            emitter("rc-ash-smoke"),
            emitter("rc-skate-motes"),
        ];
        let sprites = [emitter("rc-hand-glow"), emitter("rc-tear-glow")];
        let meshes = [emitter("rc-rend-swirl")];
        let shape = Shape {
            // The swirl's size: 240 triangles.
            positions: vec![Vec3::ZERO; 183],
            uvs: vec![Vec2::ZERO; 183],
            indices: (0..720).map(|i| i % 183).collect(),
        };
        let shapes = Shapes::with(ShapeName::Swirl, shape);
        let mut out = FxGeometry::default();
        let dt = 1.0 / 60.0;
        let frame = |fx: &mut Fx, out: &mut FxGeometry, now: f32| {
            fx.update(dt, registry().emitters(), |_, _| None);
            for unit in 0..12 {
                fx.run(
                    registry(),
                    &streams,
                    &ctx(unit),
                    (now - dt, now),
                    Run::Lasting,
                );
            }
            for unit in 0..(limits.fx_sprites as u32 / 2) {
                fx.run(
                    registry(),
                    &sprites,
                    &ctx(unit),
                    (now - dt, now),
                    Run::Lasting,
                );
            }
            for unit in 0..limits.fx_meshes as u32 {
                fx.run(
                    registry(),
                    &meshes,
                    &ctx(unit),
                    (now - dt, now),
                    Run::Lasting,
                );
            }
            out.clear();
            fx.write(registry(), &shapes, &view(), now, out);
        };
        for i in 1..=180 {
            frame(&mut fx, &mut out, i as f32 * dt);
        }
        let frames = 600;
        let start = std::time::Instant::now();
        for i in 181..181 + frames {
            frame(&mut fx, &mut out, i as f32 * dt);
        }
        let per_frame = start.elapsed().as_secs_f64() * 1000.0 / f64::from(frames);
        println!(
            "at the caps: {} particles, {:?} sprites and meshes, {} vertices, {} triangles: {per_frame:.3} ms a frame (update, emit and write)",
            fx.particle_count(),
            fx.draws(),
            out.positions.len(),
            out.indices.len() / 3
        );
        assert_eq!(fx.particle_count(), limits.particles);
    }
}

#[cfg(test)]
mod slab_tests {
    use super::*;

    /// The slab keeper shares the effect mesh's vertex layout and index
    /// format, so the two always land in one GPU slab, and the keeper is
    /// never the mesh the frame rewrites.
    #[test]
    fn the_slab_keeper_matches_the_effect_mesh_and_is_left_alone() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<Image>()
            .init_asset::<bevy::gltf::Gltf>()
            .init_resource::<Layers>()
            .init_resource::<Shapes>()
            .add_systems(Startup, spawn);
        app.update();
        let world = app.world_mut();
        let batch = world
            .query::<&FxBatch>()
            .single(world)
            .expect("the effect mesh is spawned")
            .0
            .clone();
        let keeper = world.resource::<SlabKeeper>().0.clone();
        assert_ne!(batch.id(), keeper.id());
        let meshes = world.resource::<Assets<Mesh>>();
        let (batch_mesh, keeper_mesh) = (meshes.get(&batch).unwrap(), meshes.get(&keeper).unwrap());
        assert_eq!(batch_mesh.get_vertex_size(), keeper_mesh.get_vertex_size());
        assert_eq!(
            batch_mesh
                .attributes()
                .map(|(attribute, _)| attribute.id)
                .collect::<Vec<_>>(),
            keeper_mesh
                .attributes()
                .map(|(attribute, _)| attribute.id)
                .collect::<Vec<_>>()
        );
        assert!(matches!(keeper_mesh.indices(), Some(Indices::U32(_))));
        assert!(matches!(batch_mesh.indices(), Some(Indices::U32(_))));
    }
}
