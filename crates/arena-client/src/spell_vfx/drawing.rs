//! The frame's systems: where each unit is drawn, which of them show, and the
//! meshes the effects are written into.

use arena_sim::spells::SummonId;
use arena_sim::summons::Order;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;

use crate::arena_scene::ground;
use crate::arena_scene::ground::Ground;
use crate::character_animation::Controller;
use crate::spell_vfx::effects::{Cue, Of};
use crate::spell_vfx::frame_build::{build, hash};
use crate::spell_vfx::geometry::Geometry;
use crate::spell_vfx::registry::{Body, Look, Registry};
use crate::spell_vfx::{GLYPH_LIFT, candles, fx, palms};
use crate::{FighterVisual, Practice};

/// The one mesh every spell visual is drawn into.
#[derive(Component)]
pub(crate) struct Batch(pub(super) Handle<Mesh>);

pub(crate) fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    // Start from a real star so the mesh is never empty and its vertex
    // layout matches every later frame.
    let mut sample = Geometry::default();
    sample.star(
        Vec3::Y,
        (Vec3::X, Vec3::Y),
        0.1,
        Vec3::ONE,
        Vec3::ONE,
        1.0,
        0.0,
    );
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    sample.write(&mut mesh);
    let mesh = meshes.add(mesh);
    commands.spawn((
        Name::new("Spell visuals"),
        Batch(mesh.clone()),
        Mesh3d(mesh),
        MeshMaterial3d(materials.add(StandardMaterial {
            // Vertex colours carry the school's HDR tint; additive blending
            // scales them by their alpha. Unlit: no light is involved.
            base_color: Color::WHITE,
            alpha_mode: AlphaMode::Add,
            unlit: true,
            double_sided: true,
            cull_mode: None,
            fog_enabled: false,
            ..default()
        })),
        // Vertices are written in world space every frame.
        Transform::default(),
        NoFrustumCulling,
        NotShadowCaster,
        NotShadowReceiver,
        Visibility::Hidden,
    ));
}

/// Where each unit is drawn this frame, by actor, whether its model has
/// the spell performances (ADR 0134), its height over the visuals file's
/// `stature` (`Statures::factor`; 1 when not given), and its left and
/// right palm (world) when its model has hand bones ([`palms::Palms`]), and
/// the candles on its shoulders ([`candles::Candles`]).
#[derive(Default)]
pub(crate) struct Drawn(
    pub(super) Vec<Option<GlobalTransform>>,
    pub(super) Vec<bool>,
    pub(super) Vec<f32>,
    pub(super) Vec<Option<[Vec3; 2]>>,
    pub(super) Vec<Vec<candles::Candle>>,
);

/// Whose hands an effect is at: a caster's while its charge is held, or as
/// its release strikes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pose {
    Hold,
    Strike,
}

impl Drawn {
    /// The body points of `actor` casting a spell whose look is `look`: its
    /// hand where that look's performance has it in `pose`, if its model
    /// has the performances ([`Controller::performs`]).
    pub(super) fn casting(
        &self,
        registry: &Registry,
        actor: usize,
        look: &Look,
        pose: Pose,
    ) -> Body {
        let mut body = self.body(registry, actor);
        if self.1.get(actor) == Some(&true)
            && let Some(grip) = body.grip(look.parts.clip)
        {
            body.hand = match pose {
                Pose::Hold => grip.hold,
                Pose::Strike => grip.strike,
            };
        }
        body
    }

    pub(super) fn at(&self, actor: usize) -> Option<&GlobalTransform> {
        self.0.get(actor).and_then(Option::as_ref)
    }

    /// `actor`'s palm on `side` now, right, up and forward of its feet
    /// standing at `unit` (as [`Body::hand`]), if its model has hand bones.
    pub(super) fn palm(
        &self,
        actor: usize,
        side: fx::Side,
        unit: &GlobalTransform,
    ) -> Option<[f32; 3]> {
        let [left, right] = (*self.3.get(actor)?)?;
        let world = match side {
            fx::Side::Left => left,
            fx::Side::Right => right,
            fx::Side::Both => left.midpoint(right),
        };
        let local = unit.rotation().inverse() * (world - unit.translation());
        // Models face their local −Z.
        Some([local.x, local.y, -local.z])
    }

    /// The candles on `actor`'s shoulders now.
    pub(super) fn candles(&self, actor: usize) -> &[candles::Candle] {
        self.4.get(actor).map_or(&[], Vec::as_slice)
    }

    /// The palm of `actor` casting a spell whose look is `look`, its body
    /// as [`Self::casting`] has it: the hand its clip casts with, or that
    /// body's hand point on a model without hand bones.
    pub(super) fn palm_of(
        &self,
        actor: usize,
        look: &Look,
        body: &Body,
        unit: &GlobalTransform,
    ) -> fx::Palm {
        let side = fx::Side::of(look.parts.clip);
        fx::Palm {
            side,
            at: self.palm(actor, side, unit).unwrap_or(body.hand),
            live: true,
        }
    }

    /// `actor`'s height over the visuals file's `stature`.
    pub(crate) fn stature(&self, actor: usize) -> f32 {
        self.2.get(actor).copied().unwrap_or(1.0)
    }

    /// The body points of `actor`, as tall as it is drawn.
    pub(crate) fn body(&self, registry: &Registry, actor: usize) -> Body {
        registry.body.scaled(self.stature(actor))
    }
}

/// The camera's eye and its right and up directions, for billboards.
#[derive(Clone, Copy, Debug)]
pub(crate) struct View {
    pub eye: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    /// The floor as drawn: what lies on it goes by this.
    pub ground: Ground,
}

impl View {
    /// Where a level glyph `reach` metres about `at` lies.
    pub(super) fn on_floor(&self, at: Vec3, reach: f32) -> Vec3 {
        at + Vec3::Y * (self.ground.mark(at, reach) + GLYPH_LIFT)
    }

    /// `at` on the drawn floor, or on the water over it: where what rises
    /// from a place begins.
    pub(super) fn rising(&self, at: Vec3) -> Vec3 {
        at + Vec3::Y * self.ground.mark(at, 0.3)
    }

    pub(super) fn axes(&self) -> (Vec3, Vec3) {
        (self.right, self.up)
    }
}

/// Builds this frame's spell visuals into one mesh. Runs after transform
/// propagation so effects follow this frame's drawn units.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn draw(
    mut practice: ResMut<Practice>,
    (startup, statures, palms, lit): (
        Res<crate::startup::State>,
        Res<crate::stature::Statures>,
        Res<palms::Palms>,
        Res<candles::Candles>,
    ),
    (time, real, ground): (Res<Time>, Res<Time<Real>>, Option<Res<Ground>>),
    mut batches: Query<(&Batch, &mut Visibility), Without<fx::FxBatch>>,
    mut fx_batches: Query<(&fx::FxBatch, &mut Visibility), Without<Batch>>,
    mut warps: Query<(&fx::WarpBatch, &mut Visibility), (Without<Batch>, Without<fx::FxBatch>)>,
    (shapes, layers): (Option<Res<fx::Shapes>>, Option<Res<fx::Layers>>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut shake: Option<ResMut<crate::camera_shake::CameraShake>>,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    fighters: Query<(&FighterVisual, &GlobalTransform)>,
    characters: Query<&Controller>,
    mut geometry: Local<Geometry>,
    (mut fx_geometry, mut warp_geometry): (Local<fx::FxGeometry>, Local<fx::FxGeometry>),
    mut drawn: Local<Drawn>,
) {
    let Ok((batch, mut visibility)) = batches.single_mut() else {
        return;
    };
    let Ok(camera) = cameras.single() else {
        return;
    };
    let view = View {
        eye: camera.translation(),
        right: camera.right().into(),
        up: camera.up().into(),
        ground: ground::under(ground),
    };
    drawn.0.clear();
    for (visual, transform) in &fighters {
        if drawn.0.len() <= visual.0 {
            drawn.0.resize(visual.0 + 1, None);
        }
        drawn.0[visual.0] = Some(*transform);
    }
    let count = drawn.0.len();
    drawn.2.clear();
    drawn
        .2
        .extend((0..count).map(|actor| statures.factor(actor)));
    drawn.1.clear();
    for character in &characters {
        let actor = character.actor();
        if drawn.1.len() <= actor {
            drawn.1.resize(actor + 1, false);
        }
        drawn.1[actor] |= character.performs();
    }
    drawn.3.clear();
    drawn.3.extend_from_slice(&palms.0);
    drawn.4.resize(lit.actors(), Vec::new());
    for (actor, candles) in drawn.4.iter_mut().enumerate() {
        candles.clear();
        candles.extend_from_slice(lit.of(actor));
    }
    geometry.clear();
    // The tab was away: a flight started meanwhile is past, and would land
    // late on a later frame, with its sound and shake.
    if real.delta_secs() > crate::audio::AWAY {
        practice.vfx.projectiles.clear();
        practice.vfx.edges.rebase();
    }
    build(
        &mut practice,
        Registry::embedded(),
        &mut drawn,
        view,
        (time.delta_secs(), time.elapsed_secs()),
        &mut geometry,
    );
    for (amount, at) in practice.vfx.shakes.drain(..) {
        if let Some(shake) = &mut shake {
            shake.add(amount, at);
        }
    }
    // Behind the loading overlay a sample star is drawn so the pipeline is
    // compiled before the first real spell.
    if geometry.is_empty() && startup.sweep().is_some() {
        geometry.star(
            view.eye + Vec3::from(camera.forward()) * 4.0,
            view.axes(),
            0.05,
            Vec3::ONE,
            Vec3::ONE,
            0.01,
            0.0,
        );
    }
    let next = if geometry.is_empty() {
        Visibility::Hidden
    } else {
        if let Some(mut mesh) = meshes.get_mut(&batch.0) {
            geometry.write(&mut mesh);
        }
        Visibility::Visible
    };
    if *visibility != next {
        *visibility = next;
    }
    // The second generation (ADR 0130): its own mesh and material.
    let Ok((fx_batch, mut fx_visibility)) = fx_batches.single_mut() else {
        return;
    };
    fx_geometry.clear();
    warp_geometry.clear();
    // Without all of their art they would be drawn wrong: not at all, then
    // (ADR 0222). A match and practice start with it.
    let whole = |shapes: &Res<fx::Shapes>| {
        shapes.loaded() && layers.as_ref().is_none_or(|layers| layers.whole())
    };
    if let Some(shapes) = shapes.filter(whole) {
        let fx_view = fx::View {
            eye: view.eye,
            right: view.right,
            up: view.up,
            ground: view.ground,
        };
        let (registry, now) = (Registry::embedded(), time.elapsed_secs());
        let fx = &mut practice.vfx.fx;
        fx.write(registry, &shapes, &fx_view, now, &mut fx_geometry);
        fx.write_warps(registry, &shapes, &fx_view, now, &mut warp_geometry);
    }
    let sample = view.eye + Vec3::from(camera.forward()) * 4.0;
    let sweeping = startup.sweep().is_some();
    if fx_geometry.is_empty() && sweeping {
        fx_geometry.sample(sample);
    }
    show(&fx_geometry, &fx_batch.0, &mut fx_visibility, &mut meshes);
    // None of these on WebGL2.
    if let Ok((batch, mut visibility)) = warps.single_mut() {
        if warp_geometry.is_empty() && sweeping {
            warp_geometry.sample(sample);
        }
        show(&warp_geometry, &batch.0, &mut visibility, &mut meshes);
    }
}

/// Puts `geometry` into the effect mesh at `handle`, hidden while there is
/// none.
pub(super) fn show(
    geometry: &fx::FxGeometry,
    handle: &Handle<Mesh>,
    visibility: &mut Mut<Visibility>,
    meshes: &mut Assets<Mesh>,
) {
    let next = if geometry.is_empty() {
        Visibility::Hidden
    } else {
        if let Some(mut mesh) = meshes.get_mut(handle) {
            geometry.write(&mut mesh);
        }
        Visibility::Visible
    };
    visibility.set_if_neq(next);
}

/// The companion at `actor`, while it stands, if its kind has order looks
/// (ADR 0111): its kind, its owner, its order now and the tick that order
/// holds until.
pub(super) fn companion_order(
    practice: &Practice,
    registry: &Registry,
    actor: usize,
) -> Option<(SummonId, usize, Order, u64)> {
    let fighter = practice.arena.fighters().get(actor)?;
    let unit = fighter.unit?;
    if fighter.health == 0 {
        return None;
    }
    let looks = registry.unit(unit.kind)?;
    let ordered = [
        &looks.guard,
        &looks.harry,
        &looks.heel,
        &looks.guard_sign,
        &looks.harry_sign,
    ];
    if ordered.iter().all(|look| look.is_none()) {
        return None;
    }
    let order = unit.order_at(practice.arena.tick());
    Some((unit.kind, unit.owner, order, unit.order_until))
}

/// The look of `order` on a companion of `kind`, and the unit it marks:
/// the ally guarded, the enemy harried, or the companion called to heel.
pub(super) fn order_mark(kind: SummonId, order: Order, companion: usize) -> Option<(Of, usize)> {
    match order {
        Order::Guard { ally } => Some((Of::Order(kind, Cue::Guard), ally)),
        Order::Attack { target } => Some((Of::Order(kind, Cue::Harry), target)),
        Order::Free => Some((Of::Order(kind, Cue::Heel), companion)),
        Order::Hold { .. } => None,
    }
}

/// The sign above a companion of `kind` holding `order`, for everyone:
/// Guard's or Harry's; at heel or holding an enemy, none.
pub(super) const fn order_sign(kind: SummonId, order: Order) -> Option<Of> {
    match order {
        Order::Guard { .. } => Some(Of::Order(kind, Cue::GuardSign)),
        Order::Attack { .. } => Some(Of::Order(kind, Cue::HarrySign)),
        Order::Free | Order::Hold { .. } => None,
    }
}

/// Whether `order`, held until `until` by a companion of `kind` owned by
/// `owner`, has run out by itself now, the way the rules end it (ADR
/// 0111): its time up, its unit fallen, gone or hidden, or a harried unit
/// beyond the companion's leash from its owner. A companion back at heel
/// after such an order was not called back.
fn lapsed(
    practice: &Practice,
    kind: SummonId,
    owner: usize,
    (order, until): (Order, u64),
    shows: &impl Fn(usize) -> bool,
) -> bool {
    let aim = match order {
        Order::Attack { target } | Order::Hold { target } => target,
        Order::Guard { ally } => ally,
        Order::Free => return true,
    };
    let fighters = practice.arena.fighters();
    let (Some(aimed), Some(owner)) = (fighters.get(aim), fighters.get(owner)) else {
        return true;
    };
    let leash = u64::from(kind.unit().leash_mm);
    practice.arena.tick() >= until
        || aimed.health == 0
        || !shows(aim)
        || (matches!(order, Order::Attack { .. })
            && owner
                .position
                .distance_squared(aimed.position)
                .unsigned_abs()
                > leash.pow(2))
}

/// Bursts the look of each new order this player gives its companions
/// (ADR 0111) on the unit it marks, when the viewer sees it: Guard on the
/// ally, Harry on the enemy, Heel on the companion. A companion back at
/// heel because its order ran out ([`lapsed`]) was not called and does not
/// burst. A companion first seen, one regrown or one in a place another
/// unit held starts afresh, unburst.
pub(super) fn note_orders(
    practice: &mut Practice,
    registry: &Registry,
    shows: &impl Fn(usize) -> bool,
) {
    let count = practice
        .arena
        .fighters()
        .len()
        .min(practice.vfx.orders.len());
    for actor in 0..count {
        let now = companion_order(practice, registry, actor).filter(|held| held.1 == 0);
        let before = practice.vfx.orders[actor];
        practice.vfx.orders[actor] = now;
        let (Some((kind, owner, order, _)), Some((was, was_owner, was_order, was_until))) =
            (now, before)
        else {
            continue;
        };
        if was != kind || was_owner != owner || was_order == order {
            continue;
        }
        if order == Order::Free && lapsed(practice, kind, owner, (was_order, was_until), shows) {
            continue;
        }
        let Some((of, unit)) = order_mark(kind, order, actor) else {
            continue;
        };
        if registry
            .look_of(of)
            .and_then(|look| look.parts.impact)
            .is_none()
            || !shows(unit)
        {
            continue;
        }
        let tick = practice.arena.tick();
        let seed = hash(
            tick as u32,
            (actor as u32) ^ ((unit as u32) << 8) ^ 0x0d_0000,
        );
        practice.vfx.impact(unit, of, 1.0, seed);
    }
}

/// A frame of `dt` seconds with the units standing at `places`, for tests
/// of what follows the visuals (the sounds).
#[cfg(test)]
pub(crate) fn step_for_tests(practice: &mut Practice, places: &[Vec3], dt: f32) {
    let mut drawn = Drawn(
        places
            .iter()
            .map(|&at| Some(GlobalTransform::from_translation(at)))
            .collect(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    );
    let view = View {
        eye: Vec3::new(0.0, 5.0, 10.0),
        right: Vec3::X,
        up: Vec3::Y,
        ground: Ground::default(),
    };
    let mut out = Geometry::default();
    build(
        practice,
        Registry::embedded(),
        &mut drawn,
        view,
        (dt, 0.0),
        &mut out,
    );
}
