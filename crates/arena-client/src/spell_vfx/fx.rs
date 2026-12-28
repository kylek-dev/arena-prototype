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
//!
//! ADR 0132 adds flipbook sheets (a second texture array), ribbons, marks
//! along a line, a pool of point lights ([`light`]) and warps, which bend
//! the scene behind them and so are a second mesh ([`Fx::write_warps`]).
//! [`torn`] is a second paint for ribbons and wakes.
mod tongue;
mod torn;
mod wake;

pub(crate) use tongue::{SPINE, Tongue};
pub(crate) use wake::Edge;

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
    Align, At, Blend, Direction, Emitter, Kind, Orient, Over, Paint, ShapeName, Space, Spawn,
};
use super::registry::{Body, ClipName, Registry};
use crate::{arena_scene::ground::Ground, loading::LayerQueue};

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
/// Layer (or sheet), dissolve threshold, noise distortion, and how it
/// blends: 0 to 1 adds, covering what is behind by that much; 2 to 3 paints
/// over, the part above 2 being how much of the hot colour falls on it as
/// light.
pub(crate) const ATTRIBUTE_PARAMS: MeshVertexAttribute =
    MeshVertexAttribute::new("FxParams", 0x5f0e_0002, VertexFormat::Float32x4);
/// A flipbook sheet's cells a side (0 for a painted layer, and [`TILED`]
/// added when the sprite repeats along its element), the cell shown, the
/// next one, and how far between the two, of 255.
pub(crate) const ATTRIBUTE_SHEET: MeshVertexAttribute =
    MeshVertexAttribute::new("FxSheet", 0x5f0e_0003, VertexFormat::Uint8x4);
/// Set on a sheet's `grid` in [`ATTRIBUTE_SHEET`]: its UVs wrap inside a
/// cell (a scrolling strip) rather than end at its edge. `fx.wesl` too.
const TILED: u8 = 0x80;

/// Which hand a caster's palm effects follow (`at = "palm"`): the one its
/// look's clip casts with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Side {
    /// The kits' Cast gesture raises the left hand.
    #[default]
    Left,
    /// A throw (and a weapon's strike) leaves from the right.
    Right,
    /// The heavy and the crushing performances hold both hands together:
    /// between the two palms.
    Both,
}

impl Side {
    /// The hand a caster playing `clip` casts with.
    pub(crate) fn of(clip: Option<ClipName>) -> Self {
        match clip {
            None | Some(ClipName::Cast) => Self::Left,
            Some(ClipName::CastThrow | ClipName::Attack | ClipName::DaggerSlash) => Self::Right,
            Some(ClipName::CastHeavy | ClipName::CastCrush) => Self::Both,
        }
    }
}

/// A caster's palm: the hand it is on, and where it is, right, up and
/// forward of its feet (m, as [`Ctx::hand`]); the body's hand point when
/// its model has no hand bones.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Palm {
    pub side: Side,
    pub at: [f32; 3],
    /// Whether what is there follows the hand as it moves (a charge), or
    /// stays where the hand let go, on the caster's body (a flash).
    pub live: bool,
}

/// Where a moment happens: its unit (for hiding and following), the unit's
/// feet and turn, its own point, its forward, its line, and what scales it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ctx {
    pub unit: Option<usize>,
    /// The unit its line runs to, for emitters there (`At::To`): they go
    /// when that unit is hidden too (ADR 0112).
    pub target: Option<usize>,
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
    /// Its unit's hand now: right, up and forward of its feet
    /// (`Body::hand`, or a performance's), as tall as the unit is drawn.
    pub hand: [f32; 3],
    /// Its caster's real palm now (`at = "palm"`); its `hand` where the
    /// model has no hand bones, or the moment is on no caster.
    pub palm: Palm,
    /// Its unit's height over the visuals file's `stature` (`Body::scale`):
    /// what the file's body points and an emitter's `offset` up from one
    /// are multiplied by. 1 on no unit.
    pub stature: f32,
    /// Where a one-off moment began, for emitters that stay there (`pin`);
    /// `None` for a lasting one, whose emitters all follow it.
    pub pin: Option<Place>,
    /// A flight under way, whose line bends; `path` runs straight from its
    /// start to its head.
    pub flight: Option<Flight>,
    /// What its particle emitters' rates are multiplied by: 1, but more
    /// along a longer glowing blade (ADR 0150).
    pub density: f32,
    /// Fog off a blade (ADR 0200).
    pub fog: Option<Fog>,
    /// The way off its bearer's back, for what a blade there sheds: it
    /// slides along the back, and none of it sinks in.
    pub worn: Option<Vec3>,
}

/// How fog leaves its blade and goes on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fog {
    /// Where its bearer stands, whom it is drawn after.
    pub feet: Vec3,
    /// Where `path` was a frame ago and how long that is (s), while the
    /// blade swings: the fog is laid over all the way between.
    pub swept: Option<((Vec3, Vec3), f32)>,
    /// How much farther than its emitter says it is drawn before or behind
    /// its blade (m).
    pub clear: f32,
}

/// How far toward the eye what comes off a worn blade is drawn at least (m). In a
/// hand it may lie behind the blade; on a back that is inside the body.
const ON_BACK: f32 = 0.01;

/// The share of its bearer's way that fog goes with them, and the longest
/// step (m) in one frame that is a run and not a leap through space.
const DRAWN_AFTER: f32 = 0.88;
const RUN_STEP: f32 = 1.0;
/// How far (radians) a cloud off a still blade is rolled; and for one a swing
/// tore off, how much larger it is and how far into its life at most.
const FOG_ROLL: f32 = 0.45;
const TORN_SIZE: f32 = 1.5;
const TORN_AGE: f32 = 0.35;

/// How far along its arc a flight is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Flight {
    pub from: Vec3,
    pub to: Vec3,
    /// Metres its middle rises above the straight line.
    pub arc: f32,
    /// Its head's share of the way, 0 to 1.
    pub at: f32,
}

impl Flight {
    /// The point `t` of the way along it.
    pub(crate) fn point(&self, t: f32) -> Vec3 {
        self.from.lerp(self.to, t) + Vec3::Y * self.arc * (t * std::f32::consts::PI).sin()
    }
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
            target: None,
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
            hand: [0.0; 3],
            palm: Palm::default(),
            stature: 1.0,
            pin: None,
            flight: None,
            density: 1.0,
            fog: None,
            worn: None,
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
    /// `origin_at` (or at `origin` itself when that is no body point);
    /// `body` is the unit's own, as tall as it is drawn.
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
        let palm = Palm {
            at: body.hand,
            ..Palm::default()
        };
        let origin = match origin_at {
            At::Hand | At::Palm | At::Chest | At::Head | At::Feet => point(
                origin_at,
                feet,
                rotation,
                (origin, (origin, origin)),
                (body, palm.at),
            ),
            _ => origin,
        };
        Self {
            unit: Some(unit),
            feet,
            rotation,
            forward: rotation * Vec3::NEG_Z,
            origin_at,
            hand: body.hand,
            palm,
            stature: body.scale,
            ..Self::at(origin, colors, seed)
        }
    }

    /// The point `at` names, `body` the visuals file's own points (scaled
    /// to its unit's height here).
    fn point(&self, at: At, body: &Body) -> Vec3 {
        let body = Body {
            hand: self.hand,
            ..body.scaled(self.stature)
        };
        point(
            at,
            self.feet,
            self.rotation,
            (self.origin, self.path),
            (&body, self.palm.at),
        )
    }

    /// Right, up and forward of the moment, level.
    fn frame(&self) -> (Vec3, Vec3, Vec3) {
        frame(self.forward)
    }
}

/// The point `at` names on a unit standing at `feet`, turned `rotation`,
/// its palm at `palm` (right, up, forward of its feet).
fn point(
    at: At,
    feet: Vec3,
    rotation: Quat,
    (origin, path): (Vec3, (Vec3, Vec3)),
    (body, palm): (&Body, [f32; 3]),
) -> Vec3 {
    // Models face their local −Z.
    let on = |[right, up, forward]: [f32; 3]| feet + rotation * Vec3::new(right, up, -forward);
    match at {
        At::Origin => origin,
        At::Hand => on(body.hand),
        At::Palm => on(palm),
        At::Chest => feet + Vec3::Y * body.chest,
        At::Head => feet + Vec3::Y * body.head,
        At::Feet => feet,
        At::From => path.0,
        At::To => path.1,
    }
}

/// Body point `at` (the hand, palm, chest, head or feet; anything else
/// the feet) of a unit standing at `transform`: where a following
/// particle's anchor is this frame, its unit's hand where it was born
/// (`Ctx::hand`) and its palm where it is now.
pub(crate) fn body_point(
    (at, hand, palm): (At, [f32; 3], [f32; 3]),
    transform: &GlobalTransform,
    body: &Body,
) -> Vec3 {
    let feet = transform.translation();
    let body = Body { hand, ..*body };
    point(
        at,
        feet,
        transform.rotation(),
        (feet, (feet, feet)),
        (&body, palm),
    )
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
    /// The unit it was born at the end of a line to, if another.
    target: u16,
    at: At,
    hand: [f32; 3],
    /// Its caster's palm as it was born, followed while it is drawn.
    palm: Palm,
    local: bool,
    body: [Vec3; 4],
    hot: Vec3,
    light: f32,
    /// Where its bearer stood, for fog, which is drawn after them.
    after: Option<Vec3>,
    /// Whether it came off a blade on a back ([`ON_BACK`]).
    worn: bool,
    /// [`Fog::clear`].
    clear: f32,
    /// Whether its picture is turned left for right.
    mirrored: bool,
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
    /// What it is sorted by: its point, or the middle of its line.
    middle: Vec3,
    forward: Vec3,
    path: (Vec3, Vec3),
    flight: Option<Flight>,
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

/// Lights a frame may have at once. Every lit pixel within a light's range
/// pays for it, so few; the brightest asked for win.
pub(crate) const LIGHTS: usize = 6;
/// Lumens of a light of `brightness` 1: some 2,000 lux at 4 m (before its
/// range fades it), beside the arena's sun at 3,200.
pub(crate) const LUMENS: f32 = 400_000.0;

/// A light asked for this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Glow {
    pub at: Vec3,
    /// Linear, its brightest channel 1.
    pub color: Vec3,
    /// 1 for [`LUMENS`].
    pub intensity: f32,
    /// Metres.
    pub range: f32,
}

/// The particle pool and this frame's sprites and meshes.
#[derive(Clone, Debug, Default)]
pub(crate) struct Fx {
    particles: VecDeque<Particle>,
    cap: usize,
    sprites: Vec<Draw>,
    meshes: Vec<Draw>,
    caps: (usize, usize),
    /// What runs now leaves room for the rest ([`Fx::spare`]).
    sparing: bool,
    wakes: wake::Wakes,
    tongues: tongue::Tongues,
    /// The brightest lights asked for this frame, at most [`LIGHTS`].
    lights: Vec<Glow>,
    /// Whether this renderer can read back what is behind a warp; without
    /// (WebGL2) it is drawn as faint added light.
    bends: bool,
    /// Reused for putting what covers back to front: how far each is, and
    /// which it is ([`Fx::write`]).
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
            sparing: false,
            wakes: wake::Wakes::default(),
            tongues: tongue::Tongues::default(),
            lights: Vec::with_capacity(LIGHTS),
            bends: !crate::graphics::webgl2(),
            order: Vec::with_capacity(particles + sprites + meshes + tongue::TONGUES),
        }
    }

    #[cfg(test)]
    pub(crate) fn particles(&self) -> impl Iterator<Item = &Particle> {
        self.particles.iter()
    }

    #[cfg(any(test, not(target_arch = "wasm32")))]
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

    /// The colours (core, glow, accent) of emitter `index`'s sprites and
    /// meshes queued this frame.
    #[cfg(test)]
    pub(crate) fn tints(&self, index: u16) -> Vec<[Vec3; 3]> {
        self.sprites
            .iter()
            .chain(&self.meshes)
            .filter(|draw| draw.emitter == index)
            .map(|draw| draw.colors)
            .collect()
    }

    /// Room reserved, which steady play never grows past.
    #[cfg(test)]
    pub(crate) fn capacity(&self) -> [usize; 5] {
        [
            self.particles.capacity(),
            self.sprites.capacity(),
            self.meshes.capacity(),
            self.lights.capacity(),
            self.order.capacity(),
        ]
    }

    /// This system on a renderer that cannot bend what is behind a warp.
    #[cfg(test)]
    pub(crate) fn without_bending(mut self) -> Self {
        self.bends = false;
        self
    }

    /// This frame's lights.
    pub(crate) fn lights(&self) -> &[Glow] {
        &self.lights
    }

    /// Asks for a light: when the pool is full the dimmest gives way.
    fn shine(&mut self, glow: Glow) {
        if glow.intensity <= 0.0 || glow.range <= 0.0 {
            return;
        }
        if self.lights.len() < LIGHTS {
            self.lights.push(glow);
        } else if let Some(dimmest) = self
            .lights
            .iter_mut()
            .min_by(|a, b| a.intensity.total_cmp(&b.intensity))
            && dimmest.intensity < glow.intensity
        {
            *dimmest = glow;
        }
    }

    /// Forgets everything (a new round or world).
    /// (The labs' reload, and the tests.)
    pub(crate) fn clear(&mut self) {
        self.particles.clear();
        self.sprites.clear();
        self.meshes.clear();
        self.lights.clear();
        self.wakes.clear();
        self.tongues.clear();
    }

    /// Ages and moves every particle by `dt`, before this frame's emitters
    /// run: one whose unit is no longer shown goes (ADR 0112), a local one
    /// follows its unit's point (`anchor`: the unit, the point, its hand
    /// and its palm as the particle was born), and the sprites and meshes
    /// of the last frame are forgotten.
    pub(crate) fn update(
        &mut self,
        dt: f32,
        emitters: &[Emitter],
        anchor: impl Fn(usize, At, [f32; 3], Palm) -> Option<Vec3>,
    ) {
        self.sprites.clear();
        self.meshes.clear();
        self.lights.clear();
        self.wakes.clear();
        self.tongues.clear();
        self.particles.retain_mut(|p| {
            p.age += dt;
            if p.age >= p.life {
                return false;
            }
            if p.unit != NONE {
                match anchor(usize::from(p.unit), p.at, p.hand, p.palm) {
                    Some(point) if p.local => p.origin = point,
                    Some(_) => {}
                    None => return false,
                }
            }
            if let Some(was) = p.after
                && let Some(feet) = anchor(usize::from(p.unit), At::Feet, p.hand, p.palm)
            {
                if feet.distance(was) < RUN_STEP {
                    p.origin += (feet - was) * DRAWN_AFTER;
                }
                p.after = Some(feet);
            }
            if p.target != NONE && anchor(usize::from(p.target), At::Feet, p.hand, p.palm).is_none()
            {
                return false;
            }
            let Some(e) = emitters.get(usize::from(p.emitter)) else {
                return false;
            };
            step(p, e, dt);
            true
        });
    }

    /// Drops every particle on `unit` or at the end of a line to it.
    pub(crate) fn forget(&mut self, unit: usize) {
        self.particles
            .retain(|p| usize::from(p.unit) != unit && usize::from(p.target) != unit);
    }

    /// Whether what runs from now on leaves a third of the frame's sprites
    /// and meshes for what follows. Ordinary auras do: they are queued
    /// first and stand for seconds, and a crowd of them must not take the
    /// controls, zones, flights and impacts off the screen.
    pub(super) fn spare(&mut self, sparing: bool) {
        self.sparing = sparing;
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
            // The end of a line that is not there: a cast whose target is
            // not shown to this player, or that has none.
            if e.at == At::To && ctx.path.0 == ctx.path.1 {
                continue;
            }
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
                Kind::Sprite | Kind::Mesh | Kind::Ribbon | Kind::Light => {
                    self.queue(registry, index, e, ctx, t1, run)
                }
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
        let rate = e.rate * ctx.density * if run == Run::Once { ctx.scale } else { 1.0 };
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
            + (right * e.offset.x + up * e.offset.y * ctx.stature + forward * e.offset.z) * fit;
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
                let (mut heel, mut tip) = ctx.path;
                if let Some(((was_heel, was_tip), dt)) = ctx.fog.and_then(|fog| fog.swept) {
                    let ago = (age / dt.max(1e-4)).clamp(0.0, 1.0);
                    (heel, tip) = (heel.lerp(was_heel, ago), tip.lerp(was_tip, ago));
                }
                let along = heel.lerp(tip, rng.unit());
                // Within `radius` of the line, out from it the way it lies
                // (none: on it, any way out, as before).
                if radius > 0.0 {
                    let out = rng.direction();
                    (along - base + out * radius * rng.unit().cbrt(), out)
                } else {
                    (along - base, rng.direction())
                }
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
            && matches!(
                on_body,
                At::Hand | At::Palm | At::Chest | At::Head | At::Feet
            );
        let anchor = ctx.point(e.at, &registry.body);
        let mut body = [Vec3::ZERO; 4];
        for (slot, hue) in body.iter_mut().zip(e.color) {
            *slot = hue.resolve(&ctx.colors);
        }
        let number =
            |unit: Option<usize>| unit.map_or(NONE, |unit| unit.min(usize::from(NONE) - 1) as u16);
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
                if upright(e) { e.tilt } else { turn }
            },
            spin: lerp(e.spin, rng.unit()),
            size: (1.0 + e.size_jitter * rng.signed()) * fit * ctx.scale.sqrt(),
            seed,
            emitter: index,
            unit: number(ctx.unit),
            target: number(ctx.target.filter(|_| e.at == At::To)),
            at: on_body,
            hand: ctx.hand,
            palm: ctx.palm,
            local,
            body,
            hot: e.hot.resolve(&ctx.colors),
            light: ctx.intensity,
            after: ctx.fog.map(|fog| fog.feet),
            worn: false,
            clear: ctx.fog.map_or(0.0, |fog| fog.clear),
            mirrored: false,
        };
        if let Some(out) = ctx.worn {
            particle.worn = true;
            for way in [&mut particle.rel, &mut particle.vel] {
                // `base` is on the blade: what is left of a way in is along it.
                *way -= out * way.dot(out).min(0.0);
            }
        }
        if let Some(fog) = ctx.fog {
            // No two clouds alike: rolled a little and every other one
            // mirrored; torn off by a swing, rolled any way, loose already.
            particle.mirrored = rng.unit() < 0.5;
            particle.rot = rng.signed() * FOG_ROLL;
            if fog.swept.is_some() {
                particle.rot = rng.signed() * std::f32::consts::PI;
                particle.size *= TORN_SIZE;
                particle.age = particle.life * TORN_AGE * rng.unit();
            }
        }
        if age > 0.0 {
            particle.age += age;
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
        let offset =
            (right * e.offset.x + up * e.offset.y * ctx.stature + forward * e.offset.z) * fit;
        let at = ctx.point(e.at, &registry.body) + offset;
        // A ribbon's or a scar's offset moves its whole line.
        let shift = if e.kind == Kind::Ribbon || e.align == Align::Path {
            offset
        } else {
            Vec3::ZERO
        };
        let draw = Draw {
            emitter: index,
            at,
            middle: if e.along_line() {
                ctx.path.0.midpoint(ctx.path.1)
            } else {
                at
            },
            forward: ctx.forward,
            path: (ctx.path.0 + shift, ctx.path.1 + shift),
            flight: ctx.flight.map(|flight| Flight {
                from: flight.from + shift,
                to: flight.to + shift,
                ..flight
            }),
            t,
            age,
            clock: t1,
            size: fit * ctx.scale,
            light: ctx.intensity,
            colors: ctx.colors,
            seed: hash(ctx.seed, u32::from(index)),
        };
        if e.kind == Kind::Light {
            let color = e.color_at(&draw.colors, t);
            let brightest = color.max_element().max(1e-3);
            self.shine(Glow {
                at,
                color: color / brightest,
                intensity: e.brightness.at(t) * e.alpha.at(t) * draw.light,
                range: e.size.at(t) * draw.size,
            });
            return;
        }
        let (list, cap) = match e.kind {
            Kind::Mesh | Kind::Ribbon => (&mut self.meshes, self.caps.1),
            _ => (&mut self.sprites, self.caps.0),
        };
        let cap = if self.sparing { cap * 2 / 3 } else { cap };
        if list.len() < cap {
            list.push(draw);
        }
    }

    /// Writes everything alive this frame into `out`, all of it one draw:
    /// first what lies on the floor, then everything that covers what is
    /// behind it (smoke, and added elements with some `cover`), back to
    /// front whatever its kind, then what only adds light, over it all.
    pub(crate) fn write(
        &mut self,
        registry: &Registry,
        shapes: &Shapes,
        view: &View,
        now: f32,
        out: &mut FxGeometry,
    ) {
        let emitters = registry.emitters();
        let mut order = std::mem::take(&mut self.order);
        order.clear();
        order.extend(self.elements().filter_map(|(id, emitter, at)| {
            let e = emitters.get(usize::from(emitter))?;
            if e.blend == Blend::Warp && self.bends {
                return None;
            }
            let depth = at.distance_squared(view.eye);
            match (e.on_floor(), e.covers()) {
                (true, true) => Some((FLOOR * 2.0 + depth, id)),
                (true, false) => Some((FLOOR + depth, id)),
                (false, true) => Some((depth, id)),
                (false, false) => None,
            }
        }));
        // Flames hide what is behind them, among the rest of what does.
        order.extend(
            self.tongues
                .elements()
                .map(|(n, at)| (at.distance_squared(view.eye), TONGUES + n)),
        );
        order.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        for &(_, id) in &order {
            self.element(registry, shapes, view, now, id, out);
        }
        self.order = order;
        for (id, emitter, _) in self.elements() {
            if emitters.get(usize::from(emitter)).is_some_and(|e| {
                !e.on_floor() && !e.covers() && !(e.blend == Blend::Warp && self.bends)
            }) {
                self.element(registry, shapes, view, now, id, out);
            }
        }
    }

    /// Writes this frame's warps into `out`, a mesh of their own: they read
    /// the scene behind them, so they are drawn before everything in
    /// [`Self::write`]. Nothing on a renderer that cannot bend.
    pub(crate) fn write_warps(
        &mut self,
        registry: &Registry,
        shapes: &Shapes,
        view: &View,
        now: f32,
        out: &mut FxGeometry,
    ) {
        if !self.bends {
            return;
        }
        let emitters = registry.emitters();
        let mut order = std::mem::take(&mut self.order);
        order.clear();
        order.extend(self.elements().filter_map(|(id, emitter, at)| {
            let e = emitters.get(usize::from(emitter))?;
            (e.blend == Blend::Warp).then(|| (at.distance_squared(view.eye), id))
        }));
        order.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        for &(_, id) in &order {
            self.element(registry, shapes, view, now, id, out);
        }
        self.order = order;
    }

    /// Everything alive this frame: its number for [`Self::element`], its
    /// emitter, and where it is (a line's middle).
    fn elements(&self) -> impl Iterator<Item = (u32, u16, Vec3)> + '_ {
        let number =
            |first: u32| move |(i, d): (usize, &Draw)| (first + i as u32, d.emitter, d.middle);
        self.particles
            .iter()
            .enumerate()
            .map(|(i, p)| (i as u32, p.emitter, p.position()))
            .chain(self.sprites.iter().enumerate().map(number(SPRITES)))
            .chain(self.meshes.iter().enumerate().map(number(MESHES)))
            .chain(self.wakes.elements().map(|(n, e, at)| (WAKES + n, e, at)))
    }

    /// Writes element `id` of [`Self::elements`] into `out`.
    fn element(
        &self,
        registry: &Registry,
        shapes: &Shapes,
        view: &View,
        now: f32,
        id: u32,
        out: &mut FxGeometry,
    ) {
        if id >= TONGUES {
            self.tongues.draw(id - TONGUES, view, out);
            return;
        }
        let first = out.params.len();
        let emitter = |index: u16| &registry.emitters()[usize::from(index)];
        if id >= WAKES {
            let n = id - WAKES;
            self.wakes
                .draw(n, emitter(self.wakes.emitter(n)), view.eye, out);
        } else if id >= MESHES {
            let d = &self.meshes[(id - MESHES) as usize];
            let e = emitter(d.emitter);
            if e.kind == Kind::Ribbon {
                ribbon(out, e, d, view, now);
            } else if let Some(shape) = e.mesh.and_then(|name| shapes.get(name)) {
                mesh_effect(out, e, d, shape, view, now);
            }
        } else if id >= SPRITES {
            let d = &self.sprites[(id - SPRITES) as usize];
            sprite_quad(out, emitter(d.emitter), d, view);
        } else {
            let p = &self.particles[id as usize];
            particle_quad(out, emitter(p.emitter), p, view);
        }
        if !self.bends {
            let warp = match id {
                WAKES.. => self.wakes.emitter(id - WAKES),
                MESHES.. => self.meshes[(id - MESHES) as usize].emitter,
                SPRITES.. => self.sprites[(id - SPRITES) as usize].emitter,
                _ => self.particles[id as usize].emitter,
            };
            if emitter(warp).blend == Blend::Warp {
                out.faint(first);
            }
        }
    }
}

/// Where sprites and meshes start in the numbering of a frame's elements,
/// after the particles.
const SPRITES: u32 = 1 << 20;
const MESHES: u32 = 1 << 21;
const WAKES: u32 = 1 << 22;
const TONGUES: u32 = 1 << 23;
/// Added to the squared distance of what lies on the floor, so it sorts
/// behind all that stands on it; twice for what covers the floor, so light
/// on the floor falls over it.
const FLOOR: f32 = 1.0e6;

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
    pub ground: Ground,
}

impl View {
    /// How high a level quad `size` metres across lies at `at`.
    fn floor(&self, at: Vec3, size: f32) -> f32 {
        self.ground.mark(at, size * 0.5) + GROUND_LIFT
    }
}

/// The flipbook cell `frame` of `frames`, as a UV offset and scale.
fn cell(frames: u32, frame: u32) -> (Vec2, Vec2) {
    let grid = match frames {
        4 => 2,
        16 => 4,
        _ => 1,
    };
    let frame = frame % (grid * grid);
    (
        Vec2::new((frame % grid) as f32, (frame / grid) as f32) / grid as f32,
        Vec2::splat(1.0 / grid as f32),
    )
}

/// A sheet's cells at `age` seconds into a life, `t` of the way through
/// it: the one shown, the next and how far between, as the shader takes
/// them. They cross-blend, so a sheet plays smoothly at any rate; at `fps`
/// it loops, otherwise it runs once from its first cell to its last.
fn sheet_cells(e: &Emitter, age: f32, t: f32) -> [u8; 4] {
    if e.grid == 0 {
        return [0; 4];
    }
    let count = u32::from(e.grid) * u32::from(e.grid);
    let (at, next): (f32, fn(u32, u32) -> u32) = if e.fps > 0.0 {
        (age.max(0.0) * e.fps, |i, count| (i + 1) % count)
    } else {
        (t.clamp(0.0, 1.0) * (count - 1) as f32, |i, count| {
            (i + 1).min(count - 1)
        })
    };
    let shown = at as u32 % count;
    let between = (at.fract() * 255.0).round() as u8;
    [e.grid, shown as u8, next(shown, count) as u8, between]
}

/// Whether a flipbook stays upright, as a flame must: a layer's always
/// does, a sheet's unless it is given a `spin` (a tumbling puff of smoke,
/// which then also starts turned at random).
fn upright(e: &Emitter) -> bool {
    e.align == Align::Upright || e.frames > 1 || (e.grid > 0 && e.spin == [0.0, 0.0])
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
#[derive(Clone, Copy)]
struct Look {
    body: [f32; 4],
    hot: [f32; 4],
    params: [f32; 4],
    sheet: [u8; 4],
}

fn look(e: &Emitter, body: Vec3, hot: Vec3, (age, t): (f32, f32), light: f32) -> Look {
    let brightness = e.brightness.at(t) * light;
    let alpha = e.alpha.at(t).clamp(0.0, 1.0);
    // A warp's colours are what it tints and lights its rim with; how much
    // is its own number.
    let shown = if e.blend == Blend::Warp {
        light
    } else {
        brightness
    };
    Look {
        body: (body * shown).extend(alpha).to_array(),
        hot: (hot * shown).extend(e.edge).to_array(),
        params: [
            // `fx.wesl` unpacks the two.
            f32::from(e.layer) + f32::from(e.bend) * 256.0,
            e.dissolve.at(t),
            e.distort,
            match e.blend {
                Blend::Alpha => 2.0 + e.wash,
                Blend::Add => e.cover,
                // How far it tints what it bends.
                Blend::Warp => brightness,
            },
        ],
        sheet: match e.paint {
            Paint::Sprite => sheet_cells(e, age, t),
            Paint::Torn => [0, torn::MODE, (e.lip * 255.0).round() as u8, 0],
        },
    }
}

/// A quad centred on `centre` spanning `±u` and `±v`.
#[allow(clippy::too_many_arguments)]
fn quad(
    out: &mut FxGeometry,
    centre: Vec3,
    (u, v): (Vec3, Vec3),
    (cell, span): (Vec2, Vec2),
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
        out.sheets.push(look.sheet);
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
        Align::Camera | Align::Upright => {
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
        // A scar's own axes are its line's (`scar`).
        Align::Ground | Align::Path => {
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

/// `at`, brought `by` metres toward the eye.
fn nearer(by: f32, at: Vec3, view: &View) -> Vec3 {
    at + (view.eye - at).normalize_or_zero() * by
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
    let look = look(e, body, p.hot, (p.age, t), p.light);
    if look.body[3] <= 0.0 {
        return;
    }
    let mut centre = nearer(
        if p.worn {
            e.nearer.max(ON_BACK)
        } else {
            e.nearer + p.clear.copysign(e.nearer)
        },
        p.position(),
        view,
    );
    if e.align == Align::Ground {
        centre.y = centre.y.max(view.floor(centre, size));
    }
    let (mut across, high) = axes(e.align, view, size, p.rot, p.vel, e.stretch);
    if p.mirrored {
        across = -across;
    }
    let noise = noise_origin(p.seed) + Vec2::from(e.scroll) * p.age;
    quad(
        out,
        centre,
        (across, high),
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
    let look = look(e, body, e.hot.resolve(&d.colors), (d.age, d.t), d.light);
    if look.body[3] <= 0.0 {
        return;
    }
    if e.align == Align::Path {
        scar(out, e, d, size, look, view);
        return;
    }
    let rot = if upright(e) {
        // Rolled on the screen by its tilt (a cut lies as its blade went).
        e.tilt
    } else {
        lerp(e.spin, 0.5) * d.clock + (d.seed % 628) as f32 / 100.0
    };
    let mut centre = nearer(e.nearer, d.at, view);
    if e.align == Align::Ground {
        // A mark left behind lies on the floor even
        // when its unit was in the air.
        let floor = view.floor(centre, size);
        centre.y = if e.pin { floor } else { centre.y.max(floor) };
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

/// A scar: a quad on the floor along its moment's line, `width` wide, the
/// sprite's U from the line's start to its end.
fn scar(out: &mut FxGeometry, e: &Emitter, d: &Draw, width: f32, mut look: Look, view: &View) {
    let long = d.path.0.xz().distance(d.path.1.xz());
    let level = view.floor(d.path.0.midpoint(d.path.1), long.max(width));
    let floor = |p: Vec3| Vec3::new(p.x, level, p.z);
    let (from, to) = (floor(d.path.0), floor(d.path.1));
    let along = (to - from) * 0.5;
    let Some(heading) = along.try_normalize() else {
        return;
    };
    let across = Vec3::Y.cross(heading) * width * 0.5;
    let mut tile = Vec2::from(e.uv_tile);
    if e.uv_metres > 0.0 {
        tile.x = along.length() * 2.0 / e.uv_metres;
    }
    let scroll = (Vec2::from(e.uv_scroll) * d.clock).fract_gl();
    if tile != Vec2::ONE || scroll != Vec2::ZERO {
        look.sheet = tiled(look.sheet);
    }
    let noise = noise_origin(d.seed) + (Vec2::from(e.scroll) * d.clock).fract_gl();
    quad(
        out,
        from + along,
        (along, across),
        (scroll, tile),
        (noise, e.noise_scale),
        &look,
    );
}

/// `sheet`'s cells with the UVs wrapping inside them.
fn tiled(mut sheet: [u8; 4]) -> [u8; 4] {
    if sheet[0] > 0 {
        sheet[0] |= TILED;
    }
    sheet
}

/// Towards the light the facets of broken glass catch: high, from the left
/// of a map's north. One fixed light, so a blade flashes as it turns.
const FACET_LIGHT: Vec3 = Vec3::new(-0.46, 0.74, 0.49);

/// What a face turned to `normal`, seen from `to_eye` (both unit), does to a
/// mesh's `look` by `facet`: its body lit or dark, and its hot colour lit,
/// flashing where the light bounces to the eye and gleaming seen edge-on.
/// Both sides of a face catch light alike: glass lets it through.
fn lit(look: &Look, facet: f32, normal: Vec3, to_eye: Vec3) -> ([f32; 4], [f32; 4]) {
    let light = normal.dot(FACET_LIGHT).abs();
    let half = (FACET_LIGHT + to_eye).normalize_or_zero();
    let flash = normal.dot(half).abs().powi(40);
    let gleam = (1.0 - normal.dot(to_eye).abs()).powi(3);
    let body = 1.0 + facet * (1.6 * light - 0.75);
    let hot = 1.0 + facet * (1.3 * light + 3.0 * flash + 0.9 * gleam - 0.85);
    let shine = facet * (0.30 * flash + 0.05 * gleam);
    let mut out = (look.body, look.hot);
    for channel in 0..3 {
        out.1[channel] *= hot;
        out.0[channel] = look.body[channel] * body + look.hot[channel] * shine;
    }
    out.0[3] = (look.body[3] * (1.0 + facet * (0.5 * flash + 0.3 * gleam - 0.1))).min(1.0);
    out
}

/// A mesh effect: `shape`'s vertices scaled, leaned, spun and turned per
/// `orient`, its texture scrolled along it.
fn mesh_effect(out: &mut FxGeometry, e: &Emitter, d: &Draw, shape: &Shape, view: &View, now: f32) {
    let size = e.size.at(d.t) * d.size;
    if size <= 0.0 {
        return;
    }
    let body = e.color_at(&d.colors, d.t);
    let look = look(e, body, e.hot.resolve(&d.colors), (d.age, d.t), d.light);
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
    let sheet = tiled(look.sheet);
    // Wrapped: the sampler repeats, and a long-lasting moment's clock
    // would otherwise lose precision.
    let scroll = (Vec2::from(e.uv_scroll) * d.clock).fract_gl();
    let tile = Vec2::from(e.uv_tile);
    let noise = noise_origin(d.seed) + (Vec2::from(e.scroll) * d.clock).fract_gl();
    let facing = scale.max(Vec3::splat(1e-3)).recip();
    let vertex = |out: &mut FxGeometry, index: usize, look: &Look| {
        let uv = shape.uvs[index];
        let local = spin * (shape.positions[index] * scale);
        let at = origin + basis * local;
        out.positions.push(at.to_array());
        out.uvs.push((uv * tile + scroll).to_array());
        out.noise_uvs.push((noise + uv * e.noise_scale).to_array());
        let (body, hot) = match shape.normals.get(index) {
            Some(normal) if e.facet > 0.0 => {
                let normal = (basis * (spin * (*normal * facing))).normalize_or(Vec3::Y);
                lit(look, e.facet, normal, (view.eye - at).normalize_or(Vec3::Y))
            }
            _ => (look.body, look.hot),
        };
        out.bodies.push(body);
        out.hots.push(hot);
        out.params.push(look.params);
        out.sheets.push(sheet);
    };
    let gone = look.params[1];
    if e.crumble && gone > 0.0 {
        // Broken, not eroded: the faces left are whole, each on its own.
        let mut next = base;
        shape.broken(d.seed, gone, |corners, near| {
            let mut look = look;
            look.params[1] = 0.0;
            for channel in 0..3 {
                let glow = look.hot[channel] * e.edge * near;
                look.hot[channel] += glow;
                look.body[channel] += glow * 0.15;
            }
            for corner in corners {
                vertex(out, corner, &look);
            }
            out.indices.extend([next, next + 1, next + 2]);
            next += 3;
        });
        return;
    }
    for index in 0..shape.positions.len() {
        vertex(out, index, &look);
    }
    if e.solid {
        // What is painted keeps no depth: its far side would lie over it.
        for face in shape.indices.as_chunks::<3>().0 {
            let [a, b, c] = [0, 1, 2].map(|k| {
                let local = spin * (shape.positions[face[k] as usize] * scale);
                origin + basis * local
            });
            if (b - a).cross(c - a).dot(view.eye - a) > 0.0 {
                out.indices.extend(face.iter().map(|index| base + index));
            }
        }
        return;
    }
    out.indices
        .extend(shape.indices.iter().map(|index| base + index));
}

/// Segments a ribbon is drawn in.
const RIBBON_SEGMENTS: usize = 32;
/// Share of a swept ribbon's life its head takes to cross the arc, and the
/// share after which its tail sets off.
const SWEEP_HEAD: f32 = 0.6;
const SWEEP_TAIL: f32 = 0.35;

/// The point `s` of the way from a ribbon's tail end to its head, on the
/// line it lies along, at `share` (tail, head) of that line.
fn on_line(e: &Emitter, d: &Draw, (tail, head): (f32, f32), s: f32, now: f32) -> Vec3 {
    let along = tail + (head - tail) * s;
    if e.arc != 0.0 {
        let (right, up, forward) = frame(d.forward);
        let (sin, cos) = e.tilt.sin_cos();
        let side = right * cos + up * sin;
        let angle =
            e.arc * (0.5 - along) - (e.turn * now + e.phase).fract() * std::f32::consts::TAU;
        return d.at + (forward * angle.cos() + side * angle.sin()) * e.radius * d.size;
    }
    match d.flight {
        Some(flight) => flight.point(flight.at * along),
        None => d.path.0.lerp(d.path.1, along),
    }
}

/// A smooth wander in -1 to 1 at `x` metres along a line.
fn wander(x: f32, seed: f32) -> f32 {
    0.6 * (x * 1.9 + seed).sin()
        + 0.3 * (x * 4.3 - seed * 1.7).sin()
        + 0.1 * (x * 9.1 + seed * 2.3).sin()
}

/// A ribbon: a strip facing the camera from its head back along its line,
/// as wide and as coloured as its curves say from head to tail, faded over
/// its life by the others.
fn ribbon(out: &mut FxGeometry, e: &Emitter, d: &Draw, view: &View, now: f32) {
    let look = look(
        e,
        Vec3::ONE,
        e.hot.resolve(&d.colors),
        (d.age, d.t),
        d.light,
    );
    if look.body[3] <= 0.0 {
        return;
    }
    // The line's ends and length; a swept one's head leads its tail.
    let (head, chased) = if e.arc == 0.0 {
        (1.0, 0.0)
    } else {
        (
            (d.t / SWEEP_HEAD).min(1.0),
            ((d.t - SWEEP_TAIL) / (1.0 - SWEEP_TAIL)).max(0.0),
        )
    };
    let whole = if e.arc == 0.0 {
        d.path.0.distance(d.path.1)
    } else {
        e.arc.abs() * e.radius * d.size
    };
    let reach = if e.length > 0.0 {
        (e.length / whole.max(1e-3)).min(head)
    } else {
        head
    };
    let tail = chased.max(head - reach).min(head);
    let long = whole * (head - tail);
    if long < 0.02 {
        return;
    }
    // Its points, closer together toward the head, where its shape is.
    const POINTS: usize = RIBBON_SEGMENTS + 1;
    let share = |k: usize| (k as f32 / RIBBON_SEGMENTS as f32).powf(1.4);
    let mut points: [Vec3; POINTS] =
        std::array::from_fn(|k| on_line(e, d, (tail, head), 1.0 - share(k), now));
    if e.wobble > 0.0 {
        // Set by the place along the line, not the distance from the head,
        // so a flight's trail hangs where the head left it.
        let axis = (points[0] - points[POINTS - 1]).normalize_or(Vec3::Z);
        let (a, b) = axis.any_orthonormal_pair();
        let seed = (d.seed % 628) as f32 / 100.0;
        let drift = d.clock * e.wobble_speed;
        for (k, point) in points.iter_mut().enumerate() {
            let back = share(k);
            let x = (tail + (head - tail) * (1.0 - back)) * whole;
            *point +=
                (a * wander(x + drift, seed) + b * wander(x - drift, seed + 2.1)) * e.wobble * back;
        }
    }
    // Tiles of the sprite along it: by the metre, or spread over the
    // longest it gets, so a growing flight does not squeeze them.
    let tiles = if e.uv_metres > 0.0 {
        1.0 / e.uv_metres
    } else {
        let full = if e.length > 0.0 { e.length } else { long };
        e.uv_tile[0] / full
    };
    let scroll = (Vec2::from(e.uv_scroll) * d.clock).fract_gl();
    let noise = noise_origin(d.seed) + (Vec2::from(e.scroll) * d.clock).fract_gl();
    let sheet = tiled(look.sheet);
    let base = out.positions.len() as u32;
    let mut side = Vec3::ZERO;
    let mut gone = 0.0;
    let torn = e.paint == Paint::Torn;
    let thin = torn::slender(e, long);
    for k in 0..POINTS {
        let back = share(k);
        if k > 0 {
            gone += points[k].distance(points[k - 1]);
        }
        let ahead = points[k.saturating_sub(1)];
        let behind = points[(k + 1).min(POINTS - 1)];
        let across = (ahead - behind).cross(view.eye - points[k]);
        // Seen end on it has no side of its own: it keeps the last one,
        // and never flips over between two points.
        let turned =
            across
                .try_normalize()
                .unwrap_or(if side == Vec3::ZERO { view.right } else { side });
        side = if turned.dot(side) < 0.0 {
            -turned
        } else {
            turned
        };
        let taper = if e.tip > 0.0 {
            (gone / e.tip).min(1.0).sqrt()
        } else {
            1.0
        };
        let mut half = side * e.size.at(back) * d.size * taper * 0.5;
        if torn {
            half *= torn::width(e, 1.0 - back, thin);
        }
        let colour = e.color_at(&d.colors, back);
        let [r, g, b, alpha] = look.body;
        let mut params = look.params;
        params[1] = 1.0 - (1.0 - params[1]) * (1.0 - e.tail_dissolve * back);
        for (edge, v) in [(half, 0.0), (-half, 1.0)] {
            let (uv, streaked) = if torn {
                torn::uvs(e, 1.0 - back, gone, v)
            } else {
                (
                    Vec2::new(gone * tiles, v * e.uv_tile[1]) + scroll,
                    Vec2::new(gone * 0.5, v) * e.noise_scale,
                )
            };
            out.positions.push((points[k] + edge).to_array());
            out.uvs.push(uv.to_array());
            out.noise_uvs.push((noise + streaked).to_array());
            out.bodies
                .push([r * colour.x, g * colour.y, b * colour.z, alpha]);
            out.hots.push(look.hot);
            out.params.push(params);
            out.sheets.push(sheet);
        }
        if k > 0 {
            let at = base + 2 * k as u32;
            out.indices
                .extend_from_slice(&[at - 2, at - 1, at + 1, at - 2, at + 1, at]);
        }
    }
}

/// One effect shape, copied out of the GLB once it loads.
#[derive(Clone, Debug, Default)]
pub(crate) struct Shape {
    pub positions: Vec<Vec3>,
    pub uvs: Vec<Vec2>,
    /// What `facet` lights it by; empty for a mesh without any.
    pub normals: Vec<Vec3>,
    pub indices: Vec<u32>,
}

/// Pieces a crumbling mesh breaks into.
const PIECES: u32 = 24;
/// How long before it goes a face begins to glow, as a share of `dissolve`.
const GOING: f32 = 0.14;

impl Shape {
    /// The faces still there with `gone` of the shape (0 to 1) broken away:
    /// `face` gets each one's corners and how near it is to going (0 to 1).
    /// They go in uneven pieces, ragged by a face here and there, in an
    /// order `seed` gives; what is gone at one share stays gone at more.
    fn broken(&self, seed: u32, gone: f32, mut face: impl FnMut([usize; 3], f32)) {
        let faces = self.indices.len() as u32 / 3;
        if faces == 0 {
            return;
        }
        let corners = |k: u32| {
            let at = 3 * k as usize;
            [0, 1, 2].map(|c| self.indices[at + c] as usize)
        };
        let middle = |k: u32| corners(k).iter().map(|c| self.positions[*c]).sum::<Vec3>() / 3.0;
        let share = |n: u32| (hash(seed, n) >> 8) as f32 / (1 << 24) as f32;
        let hearts: [Vec3; PIECES as usize] =
            std::array::from_fn(|n| middle(hash(seed ^ 0x51, n as u32) % faces));
        for k in 0..faces {
            let at = middle(k);
            let piece = (0..PIECES)
                .min_by(|a, b| {
                    let far = |n: u32| hearts[n as usize].distance_squared(at);
                    far(*a).total_cmp(&far(*b))
                })
                .unwrap_or(0);
            let goes = 0.8 * share(piece) + 0.2 * share(PIECES + k);
            if goes >= gone {
                face(corners(k), (1.0 - (goes - gone) / GOING).max(0.0));
            }
        }
    }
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

    /// Copies a loaded mesh's positions, UVs, normals and indices.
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
        let normals = match mesh.attribute(Mesh::ATTRIBUTE_NORMAL) {
            Some(VertexAttributeValues::Float32x3(values)) => {
                values.iter().map(|n| Vec3::from(*n)).collect()
            }
            _ => Vec::new(),
        };
        let indices = match mesh.indices()? {
            Indices::U16(values) => values.iter().map(|i| u32::from(*i)).collect(),
            Indices::U32(values) => values.clone(),
        };
        Some(Shape {
            positions,
            uvs,
            normals,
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

/// How bright a warp with no tint is drawn where it cannot bend anything.
const FAINT: f32 = 0.15;

/// The vertex buffers of the effect mesh, kept between frames.
#[derive(Default)]
pub(crate) struct FxGeometry {
    pub(crate) positions: Vec<[f32; 3]>,
    pub(crate) uvs: Vec<[f32; 2]>,
    noise_uvs: Vec<[f32; 2]>,
    pub(crate) bodies: Vec<[f32; 4]>,
    hots: Vec<[f32; 4]>,
    pub(crate) params: Vec<[f32; 4]>,
    sheets: Vec<[u8; 4]>,
    pub(crate) indices: Vec<u32>,
}

macro_rules! write_attribute {
    ($mesh:expr, $attribute:expr, $variant:ident, $values:expr) => {
        match $mesh.try_attribute_mut_option($attribute) {
            Ok(Some(VertexAttributeValues::$variant(values))) => {
                values.clear();
                values.extend_from_slice(&$values);
            }
            _ => {
                $mesh.insert_attribute($attribute, VertexAttributeValues::$variant($values.clone()))
            }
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
        self.sheets.clear();
        self.indices.clear();
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// Turns the warps written from vertex `first` on into faint added
    /// light, for a renderer that cannot bend what is behind them.
    fn faint(&mut self, first: usize) {
        for (body, params) in self.bodies[first..]
            .iter_mut()
            .zip(&mut self.params[first..])
        {
            let strength = FAINT + (1.0 - FAINT) * params[3].min(1.0);
            for channel in &mut body[..3] {
                *channel *= strength;
            }
            params[3] = 0.0;
            params[0] %= 256.0;
        }
        for hot in &mut self.hots[first..] {
            for channel in &mut hot[..3] {
                *channel *= FAINT;
            }
        }
    }

    /// Into `mesh`, reusing its buffers.
    pub(crate) fn write(&self, mesh: &mut Mesh) {
        write_attribute!(mesh, Mesh::ATTRIBUTE_POSITION, Float32x3, self.positions);
        write_attribute!(mesh, Mesh::ATTRIBUTE_UV_0, Float32x2, self.uvs);
        write_attribute!(mesh, Mesh::ATTRIBUTE_UV_1, Float32x2, self.noise_uvs);
        write_attribute!(mesh, Mesh::ATTRIBUTE_COLOR, Float32x4, self.bodies);
        write_attribute!(mesh, ATTRIBUTE_HOT, Float32x4, self.hots);
        write_attribute!(mesh, ATTRIBUTE_PARAMS, Float32x4, self.params);
        write_attribute!(mesh, ATTRIBUTE_SHEET, Uint8x4, self.sheets);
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
            sheet: [0; 4],
        };
        quad(
            self,
            at,
            (Vec3::X * 0.01, Vec3::Y * 0.01),
            (Vec2::ZERO, Vec2::ONE),
            (Vec2::ZERO, 1.0),
            &look,
        );
    }
}

/// The effect material: the painted layers, sampled by `fx.wesl`.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
#[bind_group_data(FxKey)]
pub(crate) struct FxMaterial {
    #[texture(0, dimension = "2d_array")]
    #[sampler(1)]
    pub layers: Handle<Image>,
    /// The flipbook sheets, or an empty array until there are any.
    #[texture(2, dimension = "2d_array")]
    #[sampler(3)]
    pub sheets: Handle<Image>,
    /// Draws the warps: reads the scene behind them (never on WebGL2).
    pub warp: bool,
}

/// What an [`FxMaterial`]'s pipeline depends on.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct FxKey {
    warp: bool,
}

impl From<&FxMaterial> for FxKey {
    fn from(material: &FxMaterial) -> Self {
        Self {
            warp: material.warp,
        }
    }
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

    fn reads_view_transmission_texture(&self) -> bool {
        self.warp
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
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if key.bind_group_data.warp
            && let Some(fragment) = descriptor.fragment.as_mut()
        {
            fragment.shader_defs.push("WARP".into());
        }
        let vertex = layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(1),
            Mesh::ATTRIBUTE_UV_1.at_shader_location(2),
            Mesh::ATTRIBUTE_COLOR.at_shader_location(3),
            ATTRIBUTE_HOT.at_shader_location(4),
            ATTRIBUTE_PARAMS.at_shader_location(5),
            ATTRIBUTE_SHEET.at_shader_location(6),
        ])?;
        descriptor.vertex.buffers = vec![vertex];
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// The effect mesh, its material and the loads they wait on.
#[derive(Component)]
pub(crate) struct FxBatch(pub(crate) Handle<Mesh>);

/// The warps' mesh, drawn with [`FxMaterial::warp`]. Hidden whenever it is
/// empty: while it shows, the renderer copies the scene for it.
#[derive(Component)]
pub(crate) struct WarpBatch(pub(crate) Handle<Mesh>);

/// A copy of the effect mesh as spawned, never changed or drawn. The effect
/// mesh's vertex layout is its own, so it would sit alone in its GPU slab:
/// rewritten every frame an effect plays, it would empty that slab, and
/// Bevy 0.20 would free the slab and make a new one (a buffer and a 128k
/// entry allocator) each frame. This copy keeps the slab alive.
#[derive(Resource)]
pub(crate) struct SlabKeeper(#[allow(dead_code)] pub(crate) Handle<Mesh>);

/// The painted layers and the flipbook sheets: the stacked PNGs as
/// served, and the mipmapped arrays built from them once they load.
#[derive(Resource, Default)]
pub(crate) struct Layers {
    layers: Stack,
    sheets: Stack,
    /// Made once the layers' array exists: a material bound to a
    /// placeholder would bind a 2D image where the shader wants an array.
    pub materials: Option<[Handle<FxMaterial>; 2]>,
    /// The sheets' array, once it is whole.
    flipbooks: Option<Handle<Image>>,
}

#[cfg(not(target_arch = "wasm32"))]
impl Layers {
    /// Whether both arrays are in use.
    pub(crate) fn whole(&self) -> bool {
        self.materials.is_some() && self.flipbooks.is_some()
    }
}

/// One stacked PNG on its way to a texture array.
#[derive(Default)]
struct Stack {
    /// `None` when the file names none, or once built in a browser, where
    /// nothing reloads it and its pixels are better freed.
    source: Option<Handle<Image>>,
    work: Option<MipWork>,
    /// The array being filled: handed over once every layer is on the GPU.
    array: Option<Handle<Image>>,
    built: bool,
}

impl Stack {
    /// Builds on the array's layers within `over`'s budget, anew whenever
    /// its PNG loads or changes (the lab's reload), and queues each for the
    /// GPU as it is made, resting while enough of them wait; the array, once
    /// all of it is there.
    fn advance(
        &mut self,
        changed: &[AssetId<Image>],
        images: &mut Assets<Image>,
        queue: &LayerQueue,
        levels: Option<u32>,
        over: &dyn Fn() -> bool,
    ) -> Option<Handle<Image>> {
        if let Some(source) = self.source.as_ref().map(Handle::id) {
            if changed.contains(&source) {
                self.work = None;
                self.array = None;
                self.built = false;
            }
            if !self.built && self.make(source, images, queue, levels, over) {
                self.built = true;
                self.work = None;
                if cfg!(target_arch = "wasm32") {
                    self.source = None;
                }
            }
        }
        if !self.built || queue.waiting(self.array.as_ref()?) {
            return None;
        }
        self.array.take()
    }

    /// Makes and queues layers; true once there are none left to make.
    fn make(
        &mut self,
        source: AssetId<Image>,
        images: &mut Assets<Image>,
        queue: &LayerQueue,
        levels: Option<u32>,
        over: &dyn Fn() -> bool,
    ) -> bool {
        if self.work.is_none() {
            let Some(image) = images.get(source) else {
                return false;
            };
            let Some(work) = MipWork::new(image, levels) else {
                warn!("spell effects: a stacked image could not be made an array");
                return true;
            };
            // Empty: its layers follow, each written as it is made.
            self.array = Some(images.add(work.array(None)));
            self.work = Some(work);
        }
        let data = images.get(source).and_then(|image| image.data.as_ref());
        let (Some(work), Some(array), Some(data)) = (&mut self.work, &self.array, data) else {
            return false;
        };
        while !queue.full() {
            if let Some((layer, texels)) = work.step(data) {
                queue.push(array, layer, (work.side as u32, work.levels), texels);
            }
            if work.done() {
                return true;
            }
            if over() {
                break;
            }
        }
        false
    }

    /// Whether nothing is left to do, nor can be.
    fn idle(&self) -> bool {
        self.source.is_none() && self.array.is_none()
    }
}

pub(crate) struct FxPlugin;

impl Plugin for FxPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "fx.wesl");
        app.add_plugins(MaterialPlugin::<FxMaterial>::default())
            .init_resource::<Shapes>()
            .init_resource::<Layers>()
            .add_systems(Startup, (spawn, spawn_lights))
            // Like the effects they go with: this frame's, before their
            // visibility is resolved.
            .add_systems(
                PostUpdate,
                light
                    .after(super::draw)
                    .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
            )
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
    let stack = |path: &String, size: u32| Stack {
        source: Some(
            server
                .load_builder()
                .with_settings(move |settings: &mut ImageLoaderSettings| {
                    // Data, not colour: heat, erosion and coverage as authored.
                    settings.is_srgb = false;
                    settings.asset_usage = RenderAssetUsages::MAIN_WORLD;
                    settings.array_layout = Some(ImageArrayLayout::RowHeight { pixels: size });
                })
                .load(path.clone()),
        ),
        ..default()
    };
    layers.layers = stack(&assets.texture, assets.layer_size);
    if let Some(sheets) = &assets.sheets {
        layers.sheets = stack(sheets, assets.sheet_size);
    }
    shapes.gltf = server.load(assets.shapes.clone());
    let mut geometry = FxGeometry::default();
    geometry.sample(Vec3::ZERO);
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    geometry.write(&mut mesh);
    commands.insert_resource(SlabKeeper(meshes.add(mesh.clone())));
    let unlit = || {
        (
            Transform::default(),
            NoFrustumCulling,
            NotShadowCaster,
            NotShadowReceiver,
            Visibility::Hidden,
        )
    };
    if !crate::graphics::webgl2() {
        let mesh = meshes.add(mesh.clone());
        commands.spawn((
            Name::new("Spell warps"),
            WarpBatch(mesh.clone()),
            Mesh3d(mesh),
            unlit(),
        ));
    }
    let mesh = meshes.add(mesh);
    commands.spawn((
        Name::new("Spell effects"),
        FxBatch(mesh.clone()),
        Mesh3d(mesh),
        unlit(),
    ));
}

/// One of the pooled lights, by its number.
#[derive(Component)]
pub(crate) struct FxLight(usize);

/// Spawns the pool of lights, hidden until an effect asks for one. (On
/// WebGL2 Bevy keeps one directional light but up to 204 clustered point
/// lights, so these work there too.)
pub(crate) fn spawn_lights(mut commands: Commands) {
    for i in 0..LIGHTS {
        commands.spawn((
            Name::new("Spell light"),
            FxLight(i),
            PointLight {
                intensity: 0.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::default(),
            Visibility::Hidden,
        ));
    }
}

/// Moves the pooled lights to what this frame's effects asked for.
pub(crate) fn light(
    practice: Res<crate::Practice>,
    mut lights: Query<(
        &FxLight,
        &mut PointLight,
        &mut Transform,
        &mut GlobalTransform,
        &mut Visibility,
    )>,
) {
    let wanted = practice.vfx.fx.lights();
    for (slot, mut light, mut transform, mut global, mut visibility) in &mut lights {
        let Some(glow) = wanted.get(slot.0) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        light.color = Color::linear_rgb(glow.color.x, glow.color.y, glow.color.z);
        light.intensity = glow.intensity * LUMENS;
        light.range = glow.range;
        // Transforms have been propagated by now, so both are set.
        *transform = Transform::from_translation(glow.at);
        *global = GlobalTransform::from(*transform);
        visibility.set_if_neq(Visibility::Inherited);
    }
}

/// The effect mesh or the warps'.
type EitherBatch = Or<(With<FxBatch>, With<WarpBatch>)>;

/// Builds the mipmapped arrays from the stacked PNGs once they have loaded
/// (and again whenever they change: the lab's reload), a few rows at a
/// time within the frame's mip budget: a browser has one thread for it.
/// Their layers reach the GPU through [`LayerQueue`], a few a frame, and the
/// effects draw with an array only once all of it is there.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_layers(
    mut commands: Commands,
    mut events: MessageReader<AssetEvent<Image>>,
    mut layers: ResMut<Layers>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<FxMaterial>>,
    queue: Res<LayerQueue>,
    batches: Query<(Entity, Has<WarpBatch>), EitherBatch>,
    mut changed: Local<Vec<AssetId<Image>>>,
) {
    changed.clear();
    changed.extend(events.read().filter_map(|event| match event {
        AssetEvent::LoadedWithDependencies { id } | AssetEvent::Modified { id } => Some(*id),
        _ => None,
    }));
    if layers.layers.idle() && layers.sheets.idle() {
        return;
    }
    let start = bevy::platform::time::Instant::now();
    let budget = crate::loading::Settings::get().mip_budget();
    let over = || start.elapsed() > budget;
    let state = &mut *layers;
    let painted = state
        .layers
        .advance(&changed, &mut images, &queue, None, &over);
    let sheets = state
        .sheets
        .advance(&changed, &mut images, &queue, Some(SHEET_LEVELS), &over);
    if sheets.is_some() {
        state.flipbooks.clone_from(&sheets);
    }
    match &state.materials {
        Some(made) if painted.is_some() || sheets.is_some() => {
            for material in made {
                if let Some(mut material) = materials.get_mut(material) {
                    if let Some(painted) = &painted {
                        material.layers = painted.clone();
                    }
                    if let Some(sheets) = &sheets {
                        material.sheets = sheets.clone();
                    }
                }
            }
        }
        Some(_) => {}
        None => {
            let Some(painted) = painted else {
                return;
            };
            // Until the sheets are whole, what draws them draws nothing.
            let sheets = state
                .flipbooks
                .clone()
                .unwrap_or_else(|| images.add(empty_array()));
            let made = [false, true].map(|warp| {
                materials.add(FxMaterial {
                    layers: painted.clone(),
                    sheets: sheets.clone(),
                    warp,
                })
            });
            for (batch, warp) in &batches {
                commands
                    .entity(batch)
                    .insert(MeshMaterial3d(made[usize::from(warp)].clone()));
            }
            state.materials = Some(made);
        }
    }
}

/// Mip levels of a flipbook sheet: an 8 × 8 sheet's 256 px cells go down
/// to 8 px, small enough for the farthest puff; on past that its cells
/// would be single pixels that bleed into each other. `fx.wesl` too.
const SHEET_LEVELS: u32 = 6;
/// Rows of a mip level made between looks at the frame's budget.
const MIP_ROWS: usize = 64;

/// Layers an array of `layers` is made with: on WebGL2 wgpu tells a
/// texture's kind by its shape (wgpu-hal 30's gles `get_info_from_desc`),
/// taking a single layer for a plain image and square layers by the six for
/// a cube map, so there such an array gets an empty layer more.
fn padded(layers: u32, webgl2: bool) -> u32 {
    if webgl2 && (layers == 1 || layers.is_multiple_of(6)) {
        layers + 1
    } else {
        layers
    }
}

/// Where an array's sheets would be, while there are none: clear, so
/// nothing shows.
fn empty_array() -> Image {
    array_of(1, 2, 1, Some(vec![0; 8]))
}

/// A mipmapped array in the making, a layer at a time, from a stack of
/// square layers: each level box filtered from the one above, which keeps a
/// power-of-two flipbook cell's pixels its own.
struct MipWork {
    side: usize,
    /// Layers of the stack, and of the array ([`padded`]).
    layers: usize,
    made: usize,
    levels: u32,
    /// Bytes of one layer, every level.
    layer_bytes: usize,
    /// The layer being made.
    data: Vec<u8>,
    /// The layer, level and row next to make.
    at: (usize, u32, usize),
}

impl MipWork {
    /// The work `image` needs, `levels` levels deep or all the way down;
    /// `None` for an image that is not square eight-bit RGBA layers.
    fn new(image: &Image, levels: Option<u32>) -> Option<Self> {
        use bevy::render::render_resource::TextureFormat;
        let size = image.texture_descriptor.size;
        let (side, layers) = (size.width, size.depth_or_array_layers.max(1));
        let bytes = side as usize * side as usize * 4 * layers as usize;
        if image.texture_descriptor.format != TextureFormat::Rgba8Unorm
            || side != size.height
            || !side.is_power_of_two()
            || image.data.as_ref().is_none_or(|data| data.len() < bytes)
        {
            return None;
        }
        let full = side.ilog2() + 1;
        let levels = levels.map_or(full, |levels| levels.min(full));
        let layer_bytes = (0..levels)
            .map(|level| level_bytes(side as usize, level))
            .sum();
        // The native lab may draw through GL too (Mesa under WSL), with the
        // same guess; an empty layer costs it nothing that matters.
        let by_shape = crate::graphics::webgl2() || cfg!(not(target_arch = "wasm32"));
        let made = padded(layers, by_shape) as usize;
        Some(Self {
            side: side as usize,
            layers: layers as usize,
            made,
            levels,
            layer_bytes,
            data: Vec::new(),
            at: (0, 0, 0),
        })
    }

    /// Whether every layer has been made.
    fn done(&self) -> bool {
        self.at.0 == self.made
    }

    /// Makes the next few rows, and gives a layer when they were its last;
    /// the layers past the stack's are clear.
    fn step(&mut self, source: &[u8]) -> Option<(u32, Vec<u8>)> {
        let (layer, level, row) = self.at;
        if self.done() {
            return None;
        }
        if (level, row) == (0, 0) {
            self.data = vec![0; self.layer_bytes];
        }
        if layer >= self.layers {
            self.at = (layer + 1, 0, 0);
            return Some((layer as u32, std::mem::take(&mut self.data)));
        }
        let side = self.side >> level;
        let to = (row + MIP_ROWS).min(side);
        let out = &mut self.data[..];
        let stride = side * 4;
        if level == 0 {
            let from = &source[layer * stride * side..][row * stride..to * stride];
            out[row * stride..to * stride].copy_from_slice(from);
        } else {
            let start: usize = (0..level).map(|l| level_bytes(self.side, l)).sum();
            let (above, here) = out.split_at_mut(start);
            let above = &above[start - level_bytes(self.side, level - 1)..];
            let rows = here[row * stride..to * stride].chunks_exact_mut(stride);
            for (pair, row) in above[row * stride * 4..].chunks_exact(stride * 4).zip(rows) {
                let (top, bottom) = pair.split_at(stride * 2);
                let (above, below) = (top.as_chunks::<8>().0, bottom.as_chunks::<8>().0);
                let texels = above.iter().zip(below);
                for (texel, (a, b)) in row.as_chunks_mut::<4>().0.iter_mut().zip(texels) {
                    for c in 0..4 {
                        let sum = [a[c], a[c + 4], b[c], b[c + 4]].map(u32::from);
                        texel[c] = ((sum.iter().sum::<u32>() + 2) / 4) as u8;
                    }
                }
            }
        }
        self.at = if to < side {
            (layer, level, to)
        } else if level + 1 < self.levels {
            (layer, level + 1, 0)
        } else {
            (layer + 1, 0, 0)
        };
        (self.at.0 > layer).then(|| (layer as u32, std::mem::take(&mut self.data)))
    }

    /// The whole array, of `data` or for its layers to be written into.
    fn array(&self, data: Option<Vec<u8>>) -> Image {
        array_of(self.side as u32, self.made as u32, self.levels, data)
    }
}

/// Bytes of `level` of a layer `side` texels across.
fn level_bytes(side: usize, level: u32) -> usize {
    (side >> level).pow(2) * 4
}

/// A linear RGBA array texture, sampled with repeat and trilinear
/// filtering.
fn array_of(side: u32, layers: u32, levels: u32, data: Option<Vec<u8>>) -> Image {
    use bevy::render::render_resource::{
        Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
    };
    let mut array = Image::new_uninit(
        Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: layers,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    array.data = data;
    array.texture_descriptor.mip_level_count = levels;
    array.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2Array),
        ..default()
    });
    array.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: bevy::image::ImageAddressMode::Repeat,
        address_mode_v: bevy::image::ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    array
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
            ground: Default::default(),
            eye: Vec3::new(0.0, 5.0, 10.0),
            right: Vec3::X,
            up: Vec3::Y,
        }
    }

    /// `seconds` of a lasting moment running `list` at frames of `dt`.
    fn stream(fx: &mut Fx, list: &[u16], seconds: f32, dt: f32) {
        let mut now = 0.0;
        while now < seconds - 1e-4 {
            fx.update(dt, registry().emitters(), |_, _, _, _| None);
            fx.run(registry(), list, &ctx(7), (now, now + dt), Run::Lasting);
            now += dt;
        }
    }

    #[test]
    fn the_same_moments_make_the_same_particles_and_geometry() {
        let list = [
            emitter("rb-wake"),
            emitter("rb-gather-sparks"),
            emitter("rb-head"),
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
        let list = [emitter("sl-gather-sparks")];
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
        let list = [emitter("sc-hit-sparks")];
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
        let list = [emitter("rb-hit-sparks")];
        let mut first = Vec::new();
        for moment in 0..20 {
            fx.update(0.001, registry().emitters(), |_, _, _, _| None);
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
        let sprites = [emitter("rb-palm-core")];
        let meshes = [emitter("sr-seams")];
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
            emitter("sr-fire"),
            emitter("sr-embers"),
            emitter("sr-seams"),
            emitter("rb-palm-core"),
        ];
        let shapes = Shapes::with(
            ShapeName::Beam,
            Shape {
                positions: vec![Vec3::ZERO, Vec3::X, Vec3::Y],
                uvs: vec![Vec2::ZERO, Vec2::X, Vec2::Y],
                normals: Vec::new(),
                indices: vec![0, 1, 2],
            },
        );
        let mut fx = Fx::new(1200, 192, 48);
        let mut out = FxGeometry::default();
        let frame = |fx: &mut Fx, out: &mut FxGeometry, now: f32| {
            fx.update(1.0 / 60.0, registry().emitters(), |_, _, _, _| None);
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

    /// A mesh half through its life at the origin.
    fn still() -> Draw {
        Draw {
            emitter: 0,
            at: Vec3::ZERO,
            middle: Vec3::ZERO,
            forward: Vec3::NEG_Z,
            path: (Vec3::ZERO, Vec3::ZERO),
            flight: None,
            t: 0.5,
            age: 0.1,
            clock: 0.1,
            size: 1.0,
            light: 1.0,
            colors: [Vec3::ONE; 3],
            seed: 3,
        }
    }

    #[test]
    fn faces_catch_the_light_each_their_own_way_and_only_when_asked() {
        // Two faces of one mesh, one to the light and one across it.
        let across = FACET_LIGHT.normalize().any_orthonormal_vector();
        let shape = Shape {
            positions: vec![Vec3::ZERO; 2],
            uvs: vec![Vec2::ZERO; 2],
            normals: vec![FACET_LIGHT.normalize(), across],
            indices: vec![0, 1, 1],
        };
        let shown = |facet: f32| {
            let mut e = registry().emitters()[usize::from(emitter("fs-cage"))];
            (e.facet, e.orient, e.tilt, e.turn, e.phase) = (facet, Orient::Up, 0.0, 0.0, 0.0);
            let d = still();
            let mut out = FxGeometry::default();
            mesh_effect(&mut out, &e, &d, &shape, &view(), 0.0);
            (out.bodies, out.hots)
        };
        let (bodies, hots) = shown(0.0);
        assert!(bodies[0] == bodies[1] && hots[0] == hots[1]);
        let (bodies, hots) = shown(1.0);
        assert!(hots[0][0] > 2.0 * hots[1][0] && bodies[0][0] > bodies[1][0]);
    }

    /// What crumbles breaks along its faces: those left are whole and
    /// stand exactly where they stood, and one that is gone stays gone.
    #[test]
    fn a_crumbling_mesh_breaks_along_its_faces() {
        // A strip of forty faces.
        let positions: Vec<Vec3> = (0..42)
            .map(|i| Vec3::new((i / 2) as f32 * 0.1, (i % 2) as f32, 0.0))
            .collect();
        let shape = Shape {
            uvs: positions.iter().map(|p| p.truncate()).collect(),
            positions,
            normals: Vec::new(),
            indices: (0..40).flat_map(|i| [i, i + 1, i + 2]).collect(),
        };
        let shown = |crumble: bool, dissolve: f32| {
            let mut e = registry().emitters()[usize::from(emitter("is-snap-one"))];
            (e.crumble, e.dissolve) = (crumble, crate::spell_vfx::fx_data::Curve::new(&[dissolve]));
            let mut out = FxGeometry::default();
            mesh_effect(&mut out, &e, &still(), &shape, &view(), 0.0);
            assert_eq!(out.positions.len(), out.hots.len());
            let face = |k: &[u32]| [0, 1, 2].map(|c| out.positions[k[c] as usize]);
            let faces: Vec<_> = out.indices.chunks(3).map(face).collect();
            (faces, out.params)
        };
        let (whole, _) = shown(false, 0.5);
        assert_eq!(whole.len(), 40);
        let mut left = whole;
        for gone in [0.0, 0.2, 0.5, 0.8, 1.0] {
            let (faces, params) = shown(true, gone);
            assert!(faces.iter().all(|face| left.contains(face)), "{gone}");
            // No hole is eaten in one that is left.
            assert!(params.iter().all(|p| p[1] == 0.0), "{gone}");
            left = faces;
            match gone {
                0.0 => assert_eq!(left.len(), 40),
                0.5 => assert!((8..=32).contains(&left.len()), "{}", left.len()),
                1.0 => assert!(left.is_empty()),
                _ => {}
            }
        }
    }

    #[test]
    fn particles_on_a_unit_go_when_it_is_no_longer_shown() {
        let list = [emitter("is-slivers")];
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
        fx.update(0.01, registry().emitters(), |_, _, _, _| {
            Some(Vec3::new(5.0, 0.0, 2.0))
        });
        assert!(fx.particles().all(|p| (p.position().x - 5.0).abs() < 1.0));
        // ...and go with it.
        fx.update(0.01, registry().emitters(), |_, _, _, _| None);
        assert_eq!(fx.particle_count(), 0);
    }
    /// The CPU cost of a frame with six fighters who each bear every lasting
    /// Nightblade look and are struck by every blow of the class once a
    /// second: `cargo test -p arena-client --lib cost_of_six_fighters --
    /// --ignored --nocapture`.
    #[test]
    #[ignore = "a timing to read, not a check"]
    fn cost_of_six_fighters() {
        let file: File = toml::from_str(EMBEDDED).unwrap();
        let looks = [
            "hiltfall",
            "hollow-rend",
            "twinfang-cut",
            "quiet-severance",
            "dusk-verdict",
            "twilight-reel",
            "severed-word",
            "crescent-toss",
            "pinned-shadows",
            "gloomscar",
            "crossed-blades",
            "moonrun",
        ];
        let (mut auras, mut blows) = (Vec::new(), Vec::new());
        for look in looks.map(|id| &file.fx[id]) {
            let ids = |names: &[String]| names.iter().map(|n| emitter(n)).collect::<Vec<_>>();
            auras.extend(look.aura.iter().flat_map(|a| ids(&a.emit)));
            blows.extend(look.impact.iter().flat_map(|a| ids(&a.emit)));
        }
        let limits = registry().limits;
        let mut fx = Fx::new(limits.particles, limits.fx_sprites, limits.fx_meshes);
        // The pour's size, the largest of the shapes these draw.
        let shapes = Shapes {
            shapes: std::array::from_fn(|_| {
                Some(Shape {
                    positions: vec![Vec3::ZERO; 135],
                    uvs: vec![Vec2::ZERO; 135],
                    normals: Vec::new(),
                    indices: (0..672).map(|i| i % 135).collect(),
                })
            }),
            ..Shapes::default()
        };
        let mut out = FxGeometry::default();
        let (dt, frames) = (1.0 / 60.0, 600);
        let (mut spent, mut longest, mut most) = (0.0_f64, 0.0_f64, 0);
        for i in 0..180 + frames {
            let now = i as f32 * dt;
            let start = std::time::Instant::now();
            fx.update(dt, registry().emitters(), |_, _, _, _| None);
            for unit in 0..6 {
                let window = (now - dt, now);
                fx.run(registry(), &auras, &ctx(unit), window, Run::Lasting);
                let age = (now + unit as f32 / 6.0) % 1.0;
                let window = (age - dt, age);
                fx.run(registry(), &blows, &ctx(unit), window, Run::Once);
            }
            out.clear();
            fx.write(registry(), &shapes, &view(), now, &mut out);
            if i >= 180 {
                let took = start.elapsed().as_secs_f64() * 1000.0;
                spent += took;
                longest = longest.max(took);
                most = most.max(out.indices.len() / 3);
            }
        }
        println!(
            "six fighters: {} particles, {:?} sprites and meshes, at most {most} triangles: {:.3} ms a frame, {longest:.3} the longest",
            fx.particle_count(),
            fx.draws(),
            spent / f64::from(frames)
        );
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
            emitter("rb-wake"),
            emitter("sr-fire"),
            emitter("ab-rain"),
            emitter("ab-pall"),
            emitter("fl-wake"),
        ];
        let sprites = [emitter("rb-palm-core"), emitter("te-bend")];
        let meshes = [emitter("sr-seams")];
        let shape = Shape {
            // The beam's size: 256 triangles.
            positions: vec![Vec3::ZERO; 153],
            uvs: vec![Vec2::ZERO; 153],
            normals: Vec::new(),
            indices: (0..768).map(|i| i % 153).collect(),
        };
        let shapes = Shapes::with(ShapeName::Beam, shape);
        let mut out = FxGeometry::default();
        let dt = 1.0 / 60.0;
        let frame = |fx: &mut Fx, out: &mut FxGeometry, now: f32| {
            fx.update(dt, registry().emitters(), |_, _, _, _| None);
            for unit in 0..(limits.particles as u32 / 100) {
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
mod sheet_tests {
    use super::*;

    /// An emitter of a sheet `grid` cells a side.
    fn book(grid: u8, fps: f32) -> Emitter {
        Emitter {
            grid,
            fps,
            frames: 1,
            ..Registry::embedded().emitters()[0]
        }
    }

    #[test]
    fn a_sheet_plays_every_cell_once_or_loops_blending_into_the_next() {
        // Once over its life: the first cell at its start, the last at its
        // end, and halfway between two cells an even mix of them.
        let once = book(4, 0.0);
        assert_eq!(sheet_cells(&once, 0.0, 0.0), [4, 0, 1, 0]);
        assert_eq!(sheet_cells(&once, 9.0, 0.5 / 15.0), [4, 0, 1, 128]);
        assert_eq!(sheet_cells(&once, 9.0, 1.0), [4, 15, 15, 0]);
        // The blend never jumps: cell and mix advance evenly.
        let at = |t: f32| {
            let [_, shown, next, mix] = sheet_cells(&once, 0.0, t);
            assert!(next == shown + 1 || (next == 15 && shown == 15));
            f32::from(shown) + f32::from(mix) / 255.0
        };
        for i in 0..1000 {
            let t = i as f32 / 1000.0;
            assert!((at(t) - t * 15.0).abs() < 0.01, "{t}");
        }
        // At its own rate it loops, the last cell blending into the first.
        let loops = book(8, 10.0);
        assert_eq!(sheet_cells(&loops, 0.25, 0.9), [8, 2, 3, 128]);
        assert_eq!(sheet_cells(&loops, 6.35, 0.9)[1..3], [63, 0]);
        assert_eq!(sheet_cells(&loops, 6.45, 0.9)[1..3], [0, 1]);
        // A painted layer has none, and a strip's cells wrap.
        assert_eq!(sheet_cells(&book(0, 10.0), 0.5, 0.5), [0; 4]);
        assert_eq!(tiled([8, 2, 3, 0]), [0x88, 2, 3, 0]);
        assert_eq!(tiled([0; 4]), [0; 4]);
        // The shader reads the same flag and the same last mip level.
        let shader = include_str!("fx.wesl");
        assert!(shader.contains(&format!("const TILED: u32 = {TILED}u;")));
        assert!(shader.contains(&format!("const SHEET_TOP: f32 = {}.0;", SHEET_LEVELS - 1)));
    }

    /// A stack of `layers` squares of `side`, texel (x, y) of layer `l`
    /// painted by `paint`.
    fn stack(side: u32, layers: u32, paint: impl Fn(u32, u32, u32) -> [u8; 4]) -> Image {
        let mut data = Vec::new();
        for l in 0..layers {
            for y in 0..side {
                for x in 0..side {
                    data.extend(paint(x, y, l));
                }
            }
        }
        array_of(side, layers, 1, Some(data))
    }

    fn mipped(image: &Image, levels: Option<u32>) -> Image {
        let mut work = MipWork::new(image, levels).unwrap();
        let (mut data, mut steps, mut made) = (Vec::new(), 0, 0);
        while !work.done() {
            if let Some((layer, texels)) = work.step(image.data.as_ref().unwrap()) {
                assert_eq!(layer, made, "in order, each once");
                made += 1;
                data.extend(texels);
            }
            steps += 1;
            assert!(steps < 10_000);
        }
        assert_eq!(made as usize, work.made);
        work.array(Some(data))
    }

    #[test]
    fn a_sheets_mips_stop_before_its_cells_bleed_into_each_other() {
        // Every other 64 px cell solid: in every level each cell stays all
        // one or all the other.
        let image = stack(512, 2, |x, y, l| {
            [((x / 64 + y / 64 + l) % 2) as u8 * 255; 4]
        });
        let array = mipped(&image, Some(SHEET_LEVELS));
        assert_eq!(array.texture_descriptor.mip_level_count, SHEET_LEVELS);
        let data = array.data.unwrap();
        let mut at = 0;
        for l in 0..2 {
            for level in 0..SHEET_LEVELS {
                let (side, cell) = (512 >> level, 64 >> level);
                for y in 0..side {
                    for x in 0..side {
                        let expected = ((x / cell + y / cell + l) % 2) as u8 * 255;
                        assert_eq!(data[at], expected, "{l} {level} {x} {y}");
                        at += 4;
                    }
                }
            }
        }
        assert_eq!(at, data.len());
    }

    #[test]
    fn layers_keep_their_whole_chain_at_either_size() {
        for side in [256, 512] {
            let image = stack(side, 3, |x, _, l| [(x * 255 / side) as u8, l as u8, 0, 255]);
            let array = mipped(&image, None);
            assert_eq!(
                array.texture_descriptor.mip_level_count,
                side.ilog2() + 1,
                "down to one texel"
            );
            let data = array.data.unwrap();
            // The last texel of each layer is its average.
            let layer = data.len() / 3;
            for l in 0..3 {
                let [r, g, b, a] = data[(l + 1) * layer - 4..][..4] else {
                    unreachable!()
                };
                assert!((125..=131).contains(&r), "{r}");
                assert_eq!((g, b, a), (l as u8, 0, 255));
            }
        }
        // Anything but square power-of-two layers is refused.
        assert!(MipWork::new(&stack(6, 1, |_, _, _| [0; 4]), None).is_none());
    }

    #[test]
    fn webgl2_arrays_are_never_mistaken_for_an_image_or_a_cube_map() {
        for layers in 1..=24 {
            assert_eq!(padded(layers, false), layers);
            let made = padded(layers, true);
            assert!(made == layers || made == layers + 1);
            assert!(made > 1 && !made.is_multiple_of(6), "{layers}");
        }
        let empty = empty_array();
        assert_eq!(empty.texture_descriptor.size.depth_or_array_layers, 2);
    }

    /// The five sheets' own shape, at their own size: never more than one
    /// layer's largest level in a frame, and never drawn half there.
    #[test]
    fn an_array_is_handed_over_once_every_layer_is_on_the_gpu() {
        let (side, layers) = (2048, 2);
        let mut images = Assets::<Image>::default();
        let source = images.add(stack(side, layers, |_, _, l| [l as u8; 4]));
        let mut sheets = Stack {
            source: Some(source.clone()),
            ..default()
        };
        let queue = LayerQueue::default();
        let (mut sent, mut frames) = (0, 0);
        let array = loop {
            let made = sheets.advance(&[], &mut images, &queue, Some(SHEET_LEVELS), &(|| false));
            if let Some(array) = made {
                break array;
            }
            let frame = queue.send_a_frame();
            assert!((1..=level_bytes(side as usize, 0)).contains(&frame));
            sent += frame;
            frames += 1;
            assert!(frames < 100);
        };
        let layer: usize = (0..SHEET_LEVELS)
            .map(|level| level_bytes(side as usize, level))
            .sum();
        let empty = images.get(&array).unwrap();
        let made = empty.texture_descriptor.size.depth_or_array_layers;
        assert!(empty.data.is_none(), "made empty, then filled");
        assert_eq!(sent, layer * made as usize);
        assert!(frames >= layers);
        // Nothing more until its PNG changes; then a new one, the same way.
        let mut next = |changed: &[AssetId<Image>]| {
            sheets.advance(changed, &mut images, &queue, Some(SHEET_LEVELS), &|| false)
        };
        assert_eq!(next(&[]), None);
        assert_eq!(next(&[source.id()]), None);
        assert!(queue.full());
    }

    /// What building one 2048 px sheet costs: `cargo test -p arena-client
    /// --lib cost_of_a_sheets_mips -- --ignored --nocapture`.
    #[test]
    #[ignore = "a timing to read, not a check"]
    fn cost_of_a_sheets_mips() {
        let image = stack(2048, 1, |x, y, _| [x as u8, y as u8, 7, 255]);
        let start = std::time::Instant::now();
        let mut work = MipWork::new(&image, Some(SHEET_LEVELS)).unwrap();
        let (mut longest, mut bytes) = (0.0_f64, 0);
        while !work.done() {
            let step = std::time::Instant::now();
            let made = work.step(image.data.as_ref().unwrap());
            longest = longest.max(step.elapsed().as_secs_f64() * 1000.0);
            bytes += made.map_or(0, |(_, texels)| texels.len());
        }
        println!(
            "a 2048 px sheet: {:.1} ms in all, {longest:.2} ms in its longest step, {bytes} bytes",
            start.elapsed().as_secs_f64() * 1000.0
        );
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
