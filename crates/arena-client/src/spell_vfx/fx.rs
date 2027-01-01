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
pub(crate) mod chain;
mod layers;
mod nacre;
mod sea;
#[cfg(test)]
mod sheet_tests;
#[cfg(test)]
mod slab_tests;
#[cfg(test)]
mod tests;
mod tongue;
mod torn;
mod wake;
mod write;

pub(crate) use tongue::{SPINE, Tongue};
pub(crate) use wake::Edge;

use std::collections::VecDeque;

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    material::{descriptor::RenderPipelineDescriptor, specialize::SpecializedMeshPipelineError},
    mesh::{MeshVertexAttribute, MeshVertexBufferLayoutRef, PrimitiveTopology, VertexFormat},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

use super::candles::Candle;
use super::fx_data::{Align, At, Blend, Direction, Emitter, Kind, Over, Paint, Space, Spawn};
use super::registry::{Body, ClipName, Registry};
pub(crate) use layers::{Layers, build_layers, fetch};
pub(crate) use write::{FxGeometry, Shapes, View, copy_shapes};
use write::{
    look, mesh_effect, noise_origin, particle_mesh, particle_quad, ribbon, sprite_quad, tiled,
    upright,
};

/// Whether `shape` is made by [`sea`] and not read from the file.
#[cfg(test)]
pub(crate) fn made(shape: super::fx_data::ShapeName) -> bool {
    sea::shape(shape).is_some()
}

/// No unit: a ground area's or an anchor's effect, seen by everyone.
const NONE: u16 = u16::MAX;
/// Most particles one emitter may start in one frame (a long frame never
/// floods the pool).
const MAX_SPAWN: u32 = 48;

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
    /// The candle it runs for ([`Fx::light`]).
    pub candle: Option<Candle>,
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
    /// The way its unit was dragged along the floor: what lies along the
    /// moment's line there (`align = "path"`) lies along this instead.
    pub drag: Option<(Vec3, Vec3)>,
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
    /// Radians it comes in from the side by, low over the floor (a lash).
    pub sweep: f32,
}

impl Flight {
    /// The point `t` of the way along it.
    pub(crate) fn point(&self, t: f32) -> Vec3 {
        if self.sweep != 0.0 {
            return self.swept(t, 1.0);
        }
        self.from.lerp(self.to, t) + Vec3::Y * self.arc * (t * std::f32::consts::PI).sin()
    }

    /// `share` of the way out to a lash's head, `t` of the way round.
    fn swept(&self, t: f32, share: f32) -> Vec3 {
        let reach = Vec3::new(self.to.x - self.from.x, 0.0, self.to.z - self.from.z);
        let out = (0.7 + 0.5 * t).min(1.0) * share;
        let left = 1.0 - t;
        let level = Quat::from_rotation_y(-self.sweep * left * (0.4 + 0.6 * left)) * reach * out;
        Vec3::new(self.from.x + level.x, self.to.y, self.from.z + level.z)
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
            candle: None,
            stature: 1.0,
            pin: None,
            flight: None,
            drag: None,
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
        match (at, self.candle) {
            (At::Candle, Some(candle)) => return candle.foot,
            (At::Wick, Some(candle)) => return candle.wick(),
            _ => {}
        }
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
        // Never asked: these run for a candle (`Ctx::point`).
        At::Candle | At::Wick => origin,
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

    /// Its body colour `t` of the way through its life.
    fn colour(&self, e: &Emitter, t: f32) -> Vec3 {
        let len = usize::from(e.colors.max(1));
        if len == 1 {
            return self.body[0];
        }
        let x = t * (len - 1) as f32;
        let i = (x.floor() as usize).min(len - 2);
        self.body[i].lerp(self.body[i + 1], x - i as f32)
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
    /// At a candle: how its mesh stands, and is stretched.
    stand: Option<(Quat, Vec3)>,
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
            let at_candle = matches!(e.at, At::Candle | At::Wick);
            if at_candle != ctx.candle.is_some() {
                continue;
            }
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
                Kind::Sprite | Kind::Mesh | Kind::Ribbon | Kind::Chain | Kind::Light => {
                    self.queue(registry, index, e, ctx, t1, run)
                }
            }
        }
    }

    /// Runs those of `list` that sit at a candle, once for each of
    /// `candles`, none in step with the next.
    pub(crate) fn light(
        &mut self,
        registry: &Registry,
        list: &[u16],
        ctx: &Ctx,
        candles: &[Candle],
        (t0, t1): (f32, f32),
        run: Run,
    ) {
        for (n, &candle) in candles.iter().enumerate() {
            let ctx = Ctx {
                candle: Some(candle),
                seed: hash(ctx.seed, 0xca9d ^ n as u32),
                ..*ctx
            };
            let ahead = match run {
                Run::Lasting => n as f32 * 0.37,
                Run::Once => 0.0,
            };
            self.run(registry, list, &ctx, (t0 + ahead, t1 + ahead), run);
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
        let at = ctx.point(e.at, &registry.body) + offset + moved(e, ctx, age);
        // A ribbon's or a scar's offset moves its whole line.
        let shift = if matches!(e.kind, Kind::Ribbon | Kind::Chain) || e.align == Align::Path {
            offset
        } else {
            Vec3::ZERO
        };
        let path = ctx
            .drag
            .filter(|_| e.align == Align::Path)
            .unwrap_or(ctx.path);
        let draw = Draw {
            emitter: index,
            at,
            middle: if e.along_line() {
                ctx.path.0.midpoint(ctx.path.1)
            } else {
                at
            },
            forward: ctx.forward,
            path: (path.0 + shift, path.1 + shift),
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
            stand: ctx.candle.map(|candle| {
                let tall = if e.fit { candle.tall } else { candle.thick };
                let turn = match e.at {
                    At::Wick => candle.flame,
                    _ => candle.turn,
                };
                (turn, Vec3::new(candle.thick, tall, candle.thick))
            }),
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
            Kind::Mesh | Kind::Ribbon | Kind::Chain => (&mut self.meshes, self.caps.1),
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
            let mut depth = at.distance_squared(view.eye);
            if e.kind == Kind::Mesh && e.nearer != 0.0 {
                depth = (depth.sqrt() - e.nearer).max(0.0).powi(2);
            }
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
            } else if e.kind == Kind::Chain {
                chain::draw(out, e, d, view, now);
            } else if let Some(shape) = e.mesh.and_then(|name| shapes.get(name)) {
                mesh_effect(out, e, d, shape, view, now);
            }
        } else if id >= SPRITES {
            let d = &self.sprites[(id - SPRITES) as usize];
            sprite_quad(out, emitter(d.emitter), d, view);
        } else {
            let p = &self.particles[id as usize];
            let e = emitter(p.emitter);
            match e.mesh {
                None => particle_quad(out, e, p, view),
                Some(name) => {
                    if let Some(shape) = shapes.get(name) {
                        particle_mesh(out, e, p, shape, view);
                    }
                }
            }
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

/// How far a mesh with a `speed` or a `gravity` has gone `age` seconds in.
fn moved(e: &Emitter, ctx: &Ctx, age: f32) -> Vec3 {
    if e.kind != Kind::Mesh || (e.speed[0] == 0.0 && e.gravity == 0.0) {
        return Vec3::ZERO;
    }
    let (_, up, forward) = ctx.frame();
    let way = match e.direction {
        Direction::Up => up,
        Direction::Down => -up,
        Direction::Forward => forward,
        Direction::Back => -forward,
        Direction::Path => (ctx.path.1 - ctx.path.0).normalize_or(forward),
        Direction::Out | Direction::In | Direction::Random => Vec3::ZERO,
    };
    let gone = if e.drag > 0.0 {
        (1.0 - (-e.drag * age).exp()) / e.drag
    } else {
        age
    };
    way * e.speed[0] * gone - Vec3::Y * 0.5 * e.gravity * age * age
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

pub(crate) struct FxPlugin;

impl Plugin for FxPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "fx.wesl");
        app.add_plugins(MaterialPlugin::<FxMaterial>::default())
            .init_resource::<Shapes>()
            .init_resource::<Layers>()
            .init_asset::<layers::Texels>()
            .init_asset_loader::<layers::TexelsLoader>()
            .add_systems(Startup, (spawn, spawn_lights))
            // Like the effects they go with: this frame's, before their
            // visibility is resolved.
            .add_systems(
                PostUpdate,
                light
                    .after(super::draw)
                    .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
            )
            .add_systems(Update, ((fetch, build_layers).chain(), copy_shapes));
    }
}

/// Spawns the effect mesh (hidden until drawn).
pub(crate) fn spawn(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    if Registry::embedded().fx_assets().is_none() {
        return;
    }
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
