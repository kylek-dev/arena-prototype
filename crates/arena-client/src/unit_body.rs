//! The bodies of summoned units (ADR 0230): a unit whose kind names a
//! `model` (`units.<kind>.model` in assets/data/visuals/) is drawn with that
//! file instead of the plain figure, in every world the client draws. The
//! file is one skinned body with its clips by name ([`CLIPS`]); all units of
//! a kind share the file and its animation graph.
//!
//! The clips are played by the rules' own times and never change them: it
//! rises for as long as it has stood (where it rose, even if its unit runs off
//! at once: all that is drawn of it stays there with it, and has caught up
//! within a second), walks and runs by the ground it
//! is seen to cover, and winds up so that a blow lands on the tick the rules swing. A
//! blow struck on the run leaves the legs to the gait.
//!
//! A unit that falls or whose time is over is gone from the rules at once.
//! Its body stays where it was ([`Fallen`]), out of the roster, so nothing
//! can pick it: it falls, sinks into the ground and goes. One its owner's
//! spell ate goes quickly, and of one that burst nothing is left. Presentation only.
use std::collections::HashMap;

use arena_sim::{TICKS_PER_SECOND, arena::Combatant, spells::SummonId};
use bevy::{animation::AnimationTargetId, prelude::*, world_serialization::WorldInstanceReady};

use crate::{
    FighterVisual, MAX_ACTORS, Practice,
    animation_lod::AnimationLod,
    appearance::{FighterBody, KitInstance},
    character::FallbackActor,
    spell_vfx::registry::{Registry, UnitModel},
};

pub(crate) mod brought;

/// The clips a model may have, by their names in the file.
const CLIPS: [&str; 11] = [
    "Idle", "Walk", "Run", "Strike", "Strike_2", "Strike_3", "Strike_4", "Hit", "Rise", "Rise_2",
    "Death",
];
const IDLE: usize = 0;
const WALK: usize = 1;
const RUN: usize = 2;
const STRIKE: usize = 3;
/// Two ways to strike, each with one hand and then the other.
const STRIKES: usize = 4;
const HIT: usize = STRIKE + STRIKES;
const RISE: usize = HIT + 1;
const DEATH: usize = RISE + 2;
/// The strikes and the hit once more, without the legs.
const UPPER: usize = CLIPS.len();
const NODES: usize = UPPER + STRIKES + 1;
/// The mask group of a model's `legs`.
const LEGS: u32 = 0;

/// Slower than this it stands (m/s), and how fast its gait follows (1/s).
const STANDS: f32 = 0.2;
const FOLLOWS: f32 = 12.0;
/// The slowest and fastest a gait is played: past it the feet slide.
const RATES: (f32, f32) = (0.6, 1.35);
/// Seconds a move takes to come in and to go.
const COMES: f32 = 0.09;
const GOES: f32 = 0.16;
/// How far bodies of a kind differ from each other, each way: their size (and
/// so their stride), how fast they stand about and rise, and how fast a blow
/// is wound up; and the longest one waits before it rises (s).
const SIZES: f32 = 0.04;
const IDLES: f32 = 0.15;
const RISES: f32 = 0.08;
const WINDS: f32 = 0.16;
const WAITS: f32 = 0.12;
/// How much of a hit shows, and the least time between two (s).
const FLINCH: f32 = 0.75;
const FLINCHES: f32 = 0.7;
/// One that runs off as it rises climbs out where it rose until the first of
/// these seconds, and has caught up with its unit by the second.
const CLIMBS: (f32, f32) = (0.42, 0.95);
/// Seconds a fallen body lies, then sinks, and how deep (m). One that was
/// eaten falls this much faster and does not lie.
const LIES: f32 = 0.5;
const SINKS: f32 = 1.1;
const DEPTH: f32 = 0.7;
const EATEN: f32 = 3.0;
/// A gap in the ticks longer than this is another round, not a death.
const SAME_ROUND: u64 = 2 * TICKS_PER_SECOND;

/// The model `fighter` is drawn with, if it is a unit with one of its own.
pub(crate) fn model_of(fighter: &Combatant) -> Option<&'static UnitModel> {
    Registry::embedded().unit_model(fighter.unit?.kind)
}

/// Which unit a body is of: a place is taken by another once it is gone.
type Who = (SummonId, usize, u64);

fn who(fighter: &Combatant) -> Option<Who> {
    model_of(fighter)?;
    let unit = fighter.unit.filter(|_| fighter.health > 0)?;
    Some((unit.kind, unit.owner, unit.born))
}

/// A number of `actor`'s own from −1 to 1, another for each `of`.
fn own(actor: usize, of: usize) -> f32 {
    (actor as f32 * 0.618_034 + of as f32 * 0.414_214).fract() * 2.0 - 1.0
}

/// How long `body`'s unit has stood (s).
fn stood(body: &UnitBody, practice: &Practice, overstep: f32) -> f32 {
    let ticks = practice.arena.tick().saturating_sub(body.who.2);
    (ticks as f32 + overstep) / TICKS_PER_SECOND as f32
}

/// One kind's file.
struct Model {
    asset: Handle<Gltf>,
    /// Its scene, once the whole file is in.
    scene: Option<Handle<WorldAsset>>,
    graph: Handle<AnimationGraph>,
    nodes: [Option<AnimationNodeIndex>; NODES],
    /// Each clip's length (s).
    lengths: [f32; CLIPS.len()],
    failed: bool,
}

#[derive(Resource, Default)]
pub(crate) struct UnitModels {
    kinds: HashMap<SummonId, Model>,
    /// The places whose plain figure is put away for a unit's own body.
    hides: Vec<bool>,
}

impl UnitModels {
    fn failed(&self, kind: SummonId) -> bool {
        self.kinds.get(&kind).is_some_and(|model| model.failed)
    }
}

/// A unit's body, under its fighter's.
#[derive(Component)]
pub(crate) struct UnitBody {
    actor: usize,
    who: Who,
    /// Its animation player, once it has spawned.
    player: Option<Entity>,
    moves: Moves,
    /// Where it was seen last, its health then, its last blow and the tick.
    at: Option<Vec3>,
    /// Where it rose, while it still climbs out of there.
    rose: Option<Vec3>,
    health: u32,
    swung: Option<u64>,
    tick: u64,
}

/// A body whose unit is gone.
#[derive(Component)]
pub(crate) struct Fallen {
    age: f32,
    haste: f32,
}

/// Loads the model of every kind the fighters here have or may summon, so
/// that the first one to rise is there. Its scene and clips are taken from
/// the loaded file (`character::CharacterModel::load` says why).
pub(crate) fn load(
    practice: Res<Practice>,
    server: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    clips: Res<Assets<AnimationClip>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut models: ResMut<UnitModels>,
) {
    let data = arena_sim::data::CombatData::embedded();
    for fighter in practice.arena.fighters() {
        let own = fighter.unit.map(|unit| unit.kind);
        let raised = data
            .class_of(fighter.class)
            .into_iter()
            .flat_map(|class| &class.units)
            .filter_map(|unit| SummonId::named(&unit.id));
        // And those its auras bring along, which are no units.
        let brought = Registry::embedded().brought_by(fighter.class);
        for kind in own.into_iter().chain(raised).chain(brought) {
            if models.kinds.contains_key(&kind) {
                continue;
            }
            let Some(look) = Registry::embedded().unit_model(kind) else {
                continue;
            };
            let model = Model {
                asset: server.load(look.file.clone()),
                scene: None,
                graph: graphs.add(AnimationGraph::new()),
                nodes: [None; NODES],
                lengths: [0.0; CLIPS.len()],
                failed: false,
            };
            models.kinds.insert(kind, model);
        }
    }
    for model in models.kinds.values_mut() {
        if model.scene.is_some() || model.failed {
            continue;
        }
        if (server.get_load_state(model.asset.id())).is_some_and(|state| state.is_failed()) {
            model.failed = true;
            warn!("A summon's model failed to load; it keeps the plain figure");
            continue;
        }
        let Some(gltf) = gltfs.get(&model.asset) else {
            continue;
        };
        let handles = CLIPS.map(|name| gltf.named_animations.get(name).cloned());
        let Some(scene) = gltf.scenes.first() else {
            model.failed = true;
            continue;
        };
        if [IDLE, RUN, STRIKE]
            .iter()
            .any(|&clip| handles[clip].is_none())
        {
            model.failed = true;
            warn!("A summon's model lacks Idle, Run or Strike; it keeps the plain figure");
            continue;
        }
        let mut graph = AnimationGraph::new();
        let root = graph.root;
        for (i, handle) in handles.iter().enumerate() {
            let Some(handle) = handle else { continue };
            model.lengths[i] = clips.get(handle).map_or(0.0, AnimationClip::duration);
            model.nodes[i] = Some(graph.add_clip(handle.clone(), 1.0, root));
            if (STRIKE..=HIT).contains(&i) {
                let upper = graph.add_clip_with_mask(handle.clone(), 1 << LEGS, 1.0, root);
                model.nodes[UPPER + i - STRIKE] = Some(upper);
            }
        }
        let _ = graphs.insert(model.graph.id(), graph);
        model.scene = Some(scene.clone());
    }
}

/// Brings back the plain figure of a place whose unit with a body of its own
/// is gone and whose next holder has none, before the kits are given out.
pub(crate) fn clear(
    practice: Res<Practice>,
    mut models: ResMut<UnitModels>,
    kits: Query<&KitInstance>,
    mut plain: Query<(&FallbackActor, &mut Visibility)>,
    mut carriers: Query<&mut crate::animation::Animator>,
) {
    if !models.hides.contains(&true) {
        return;
    }
    for actor in 0..models.hides.len() {
        let next = practice.arena.fighters().get(actor);
        // A gone unit's place shows nobody: it waits for its next holder.
        let taken = next.is_some_and(|next| {
            let own = model_of(next).is_some_and(|_| {
                let kind = next.unit.map(|unit| unit.kind);
                !kind.is_some_and(|kind| models.failed(kind))
            });
            !own && (next.unit.is_none() || next.health > 0)
        });
        if !models.hides[actor] || !taken {
            continue;
        }
        models.hides[actor] = false;
        let dressed = kits
            .iter()
            .any(|kit| kit.actor == actor && kit.applied.is_some());
        if dressed {
            continue;
        }
        for (part, mut visibility) in &mut plain {
            if part.0 == actor {
                *visibility = Visibility::Inherited;
            }
        }
        for mut carrier in &mut carriers {
            if carrier.actor == actor {
                carrier.authored = false;
            }
        }
    }
}

/// Gives every standing unit its body, and lets the bodies of those gone fall.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn dress(
    mut commands: Commands,
    practice: Res<Practice>,
    mut models: ResMut<UnitModels>,
    kits: Query<(Entity, &KitInstance)>,
    places: Query<(Entity, &FighterBody)>,
    mut bodies: Query<
        (
            Entity,
            &UnitBody,
            &GlobalTransform,
            &InheritedVisibility,
            &mut Transform,
        ),
        Without<Fallen>,
    >,
    mut plain: Query<(&FallbackActor, &mut Visibility)>,
    mut carriers: Query<&mut crate::animation::Animator>,
) {
    let fighters = practice.arena.fighters();
    let tick = practice.arena.tick();
    // What the place's last holder wore; a next one is dressed anew.
    for (entity, kit) in &kits {
        if fighters.get(kit.actor).and_then(model_of).is_some() {
            commands.entity(entity).despawn();
        }
    }
    let mut worn = [false; MAX_ACTORS];
    for (entity, body, place, seen, mut transform) in &mut bodies {
        if fighters.get(body.actor).and_then(who) == Some(body.who) {
            if let Some(worn) = worn.get_mut(body.actor) {
                *worn = true;
            }
            continue;
        }
        let same_round = tick
            .checked_sub(body.tick)
            .is_some_and(|gap| gap <= SAME_ROUND);
        let eaten = practice.vfx.eaten(body.actor);
        let eaten = eaten.filter(|&(at, _)| at >= body.tick);
        let burst = eaten.is_some_and(|(_, burst)| burst);
        if !same_round || !seen.get() || body.player.is_none() || burst {
            commands.entity(entity).despawn();
            continue;
        }
        *transform = place.compute_transform();
        commands.entity(entity).remove::<ChildOf>().insert(Fallen {
            age: 0.0,
            haste: if eaten.is_some() { EATEN } else { 1.0 },
        });
    }
    for (place, &FighterBody(actor)) in &places {
        let Some(fighter) = fighters.get(actor) else {
            continue;
        };
        let (Some(who), Some(look)) = (who(fighter), model_of(fighter)) else {
            continue;
        };
        if models.failed(who.0) {
            continue;
        }
        // Nothing stands in for it while its file is on its way.
        if models.hides.len() <= actor {
            models.hides.resize(actor + 1, false);
        }
        models.hides[actor] = true;
        for (part, mut visibility) in &mut plain {
            if part.0 == actor {
                visibility.set_if_neq(Visibility::Hidden);
            }
        }
        for mut carrier in &mut carriers {
            if carrier.actor == actor && !carrier.authored {
                carrier.authored = true;
            }
        }
        let scene = models
            .kinds
            .get(&who.0)
            .and_then(|model| model.scene.clone());
        let (Some(scene), false) = (scene, worn.get(actor).copied().unwrap_or(true)) else {
            continue;
        };
        commands.entity(place).with_children(|parent| {
            parent
                .spawn((
                    WorldAssetRoot(scene),
                    // glTF's front is +Z, a fighter's −Z.
                    Transform::from_rotation(Quat::from_rotation_y(std::f32::consts::PI))
                        .with_scale(Vec3::splat(look.scale * (1.0 + SIZES * own(actor, 0)))),
                    Visibility::Hidden,
                    UnitBody {
                        actor,
                        who,
                        player: None,
                        moves: Moves::new(actor),
                        at: None,
                        rose: None,
                        health: fighter.health,
                        swung: practice.vfx.swung(actor),
                        tick,
                    },
                ))
                .observe(on_ready);
        });
    }
}

/// Keeps what is drawn of a unit where it rose while its body climbs out of
/// there: its name plate, its mark and where it is clicked go with the body.
/// Right after `present` has put it where the rules have it.
pub(crate) fn climb(
    practice: Res<Practice>,
    fixed: Res<Time<Fixed>>,
    mut bodies: Query<&mut UnitBody, Without<Fallen>>,
    mut visuals: Query<(&FighterVisual, &mut Transform)>,
) {
    for mut body in &mut bodies {
        let stood = stood(&body, &practice, fixed.overstep_fraction());
        if stood >= CLIMBS.1 {
            continue;
        }
        let place = visuals
            .iter_mut()
            .find(|(visual, _)| visual.0 == body.actor);
        let Some((_, mut place)) = place else {
            continue;
        };
        if stood < CLIMBS.0 {
            body.rose = body.rose.or(Some(place.translation));
        }
        if let Some(rose) = body.rose {
            let caught_up = smooth(stood, CLIMBS.0, CLIMBS.1);
            place.translation = rose.lerp(place.translation, caught_up);
        }
    }
}

/// Wires a spawned body's animation player to its kind's graph.
#[allow(clippy::too_many_arguments)]
fn on_ready(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    children: Query<&Children>,
    players: Query<(), With<AnimationPlayer>>,
    bones: Query<(&AnimationTargetId, &Name)>,
    models: Res<UnitModels>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut bodies: Query<&mut UnitBody>,
) {
    let Ok(mut body) = bodies.get_mut(ready.entity) else {
        return;
    };
    let all = (&children, &players, &bones);
    let Some((player, graph)) = wire(ready.entity, body.who.0, all, &models, &mut graphs) else {
        return;
    };
    commands
        .entity(player)
        .insert((graph, AnimationLod::of(body.actor)));
    body.player = Some(player);
}

/// The animation player of `kind`'s file spawned at `root`, and the graph
/// it plays.
#[allow(clippy::type_complexity)]
fn wire(
    root: Entity,
    kind: SummonId,
    (children, players, bones): (
        &Query<&Children>,
        &Query<(), With<AnimationPlayer>>,
        &Query<(&AnimationTargetId, &Name)>,
    ),
    models: &UnitModels,
    graphs: &mut Assets<AnimationGraph>,
) -> Option<(Entity, AnimationGraphHandle)> {
    let model = models.kinds.get(&kind)?;
    let Some(player) = children
        .iter_descendants(root)
        .find(|entity| players.contains(*entity))
    else {
        warn!("A summon's model has no animation player");
        return None;
    };
    let legs = Registry::embedded()
        .unit_model(kind)
        .map_or(&[][..], |look| &look.legs);
    let grouped = (graphs.get(&model.graph)).is_some_and(|graph| !graph.mask_groups.is_empty());
    if !grouped
        && !legs.is_empty()
        && let Some(mut graph) = graphs.get_mut(&model.graph)
    {
        for entity in children.iter_descendants(player) {
            if let Ok((target, name)) = bones.get(entity)
                && legs.iter().any(|leg| leg == name.as_str())
            {
                graph.add_target_to_mask_group(*target, LEGS);
            }
        }
    }
    Some((player, AnimationGraphHandle(model.graph.clone())))
}

/// Poses a body: each of its graph's clips as far in and as much as `pose`
/// says.
fn play(player: &mut AnimationPlayer, nodes: &[Option<AnimationNodeIndex>; NODES], pose: Pose) {
    for (node, (at, share)) in nodes.iter().zip(pose) {
        let Some(node) = *node else { continue };
        if share <= 0.001 {
            if player.is_playing_animation(node) {
                player.stop(node);
            }
            continue;
        }
        player
            .play(node)
            .pause()
            .set_seek_time(at)
            .set_weight(share);
    }
}

/// The seconds until the next blow of the unit `actor` lands, if it would as
/// things stand (`Arena::advance`), and those between its blows.
fn next_blow(
    roster: &[Combatant],
    actor: usize,
    last: Option<u64>,
    (tick, overstep): (u64, f32),
) -> Option<(f32, f32)> {
    let fighter = roster.get(actor)?;
    let unit = fighter.unit?;
    let rules = unit.kind.unit();
    let target = roster.get(fighter.engaged?.actor)?;
    let reach = i64::from(rules.reach_mm);
    let swings = unit.swings(tick)
        && !fighter.auras.controls().blocks_swings()
        && !fighter.auras.immunity().stops_swings()
        && target.health > 0
        && !target.auras.under_breakable_control()
        && !arena_sim::summons::held_by(target, unit.owner)
        && fighter.position.distance_squared(target.position) <= reach * reach;
    let since = tick.checked_sub(last?)? as f32 + overstep.clamp(0.0, 1.0);
    let every = unit.swing_ticks(tick) as f32;
    let second = TICKS_PER_SECOND as f32;
    (swings && since < every + 0.2 * second).then(|| ((every - since) / second, every / second))
}

/// What a frame tells a body.
#[derive(Clone, Copy, Debug, Default)]
struct Frame {
    dt: f32,
    /// How fast it is seen to go (m/s).
    speed: f32,
    /// How long it has stood (s).
    stood: f32,
    /// A blow of its own landed.
    blow: bool,
    /// The next one ([`next_blow`]).
    due: Option<(f32, f32)>,
    /// It was hurt.
    hurt: bool,
    /// It has fallen, this long ago (s).
    fallen: Option<f32>,
}

/// A blow as it is struck.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Blow {
    time: f32,
    /// Which of the strikes: every other one is the other hand's.
    strike: usize,
    /// How fast it is wound up.
    winds: f32,
    landed: bool,
}

/// What a body is doing.
#[derive(Clone, Debug)]
struct Moves {
    speed: f32,
    /// How far into each gait it is, in rounds of the clip.
    rounds: [f32; 3],
    /// From standing to going, and from walking to running (0 to 1).
    goes: f32,
    runs: f32,
    blow: Option<Blow>,
    /// Whose they are, how many blows it has begun, and how much of each
    /// strike shows, where.
    actor: usize,
    blows: usize,
    struck: [(f32, f32); STRIKES],
    hit: f32,
    rested: f32,
    /// How much of the fall shows.
    falls: f32,
}

/// The clips of a frame: how far into each (s) and its share.
type Pose = [(f32, f32); NODES];

fn smooth(x: f32, from: f32, to: f32) -> f32 {
    let x = ((x - from) / (to - from)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// `value` moved toward `to` by at most `by`.
fn toward(value: f32, to: f32, by: f32) -> f32 {
    value + (to - value).clamp(-by, by)
}

impl Moves {
    /// Several beside each other are never in step.
    fn new(actor: usize) -> Self {
        let phase = |of| own(actor, of) * 0.5 + 0.5;
        Self {
            speed: 0.0,
            rounds: [phase(1), phase(2), phase(3)],
            goes: 0.0,
            runs: 1.0,
            blow: None,
            actor,
            // The hand and the way of its first.
            blows: actor + actor / 2,
            struck: [(0.0, 0.0); STRIKES],
            hit: f32::MAX,
            rested: f32::MAX,
            falls: 0.0,
        }
    }

    fn step(&mut self, look: &UnitModel, lengths: &[f32; CLIPS.len()], frame: Frame) -> Pose {
        let dt = frame.dt;
        let mut pose: Pose = [(0.0, 0.0); NODES];
        // The gait, by the ground it covers.
        self.speed += (frame.speed - self.speed) * (1.0 - (-FOLLOWS * dt).exp());
        let going = smooth(self.speed, STANDS, STANDS * 3.0);
        self.goes = toward(self.goes, going, dt / 0.15);
        let walks = lengths[WALK] > 0.0;
        // Halfway between the two paces, by their ratio, it goes over.
        let over = (look.walk * look.run).sqrt();
        let running = if !walks || self.speed > over {
            1.0
        } else {
            0.0
        };
        self.runs = toward(self.runs, running, dt / 0.25);
        let paces = [0.0, look.walk, look.run];
        let size = look.scale * (1.0 + SIZES * own(self.actor, 0));
        for (clip, pace) in paces.into_iter().enumerate() {
            let rate = if pace > 0.0 {
                (self.speed / (pace * size)).clamp(RATES.0, RATES.1)
            } else {
                1.0 + IDLES * own(self.actor, 4)
            };
            if lengths[clip] > 0.0 {
                self.rounds[clip] = (self.rounds[clip] + dt * rate / lengths[clip]).fract();
            }
            pose[clip].0 = self.rounds[clip] * lengths[clip];
        }
        // Its blow: wound up so that it lands when the rules swing.
        let every = frame.due.map_or(f32::MAX, |(_, every)| every);
        let pace = (lengths[STRIKE] / every.max(0.1)).max(1.0);
        if let Some(blow) = &mut self.blow {
            match frame.due {
                // On the rules' time until it lands.
                Some((left, _)) if !blow.landed && !frame.blow => {
                    blow.time =
                        (look.strike - left * pace * blow.winds).clamp(blow.time, look.strike);
                }
                // The enemy is out of reach: it comes to nothing.
                None if !blow.landed && !frame.blow => self.blow = None,
                _ => blow.time += dt * pace,
            }
        }
        if let Some(blow) = &mut self.blow {
            if frame.blow {
                blow.time = blow.time.max(look.strike);
                blow.landed = true;
            }
            if blow.time >= lengths[STRIKE + blow.strike] {
                self.blow = None;
            }
        }
        // The next: the hands take turns, and so, more slowly, do the ways.
        let next = self.blows + 1;
        let winds = 1.0 + WINDS * own(self.actor, 5 + next);
        let winds_up = frame
            .due
            .is_some_and(|(left, _)| left * pace * winds <= look.strike && left > 0.0);
        let free = self.blow.is_none_or(|blow| blow.landed && winds_up);
        if frame.fallen.is_none() && ((frame.blow && self.blow.is_none()) || (free && winds_up)) {
            self.blows = next;
            let other = (next / 2 % 2) * 2;
            let strike = [other + next % 2, next % 2, 0]
                .into_iter()
                .find(|strike| lengths[STRIKE + strike] > 0.0)
                .unwrap_or(0);
            let left = frame.due.map_or(0.0, |(left, _)| left);
            self.blow = Some(Blow {
                time: if frame.blow {
                    look.strike
                } else {
                    look.strike - left * pace * winds
                },
                strike,
                winds,
                landed: frame.blow,
            });
        }
        let now = self.blow.map(|blow| (blow.strike, blow.time));
        for (strike, struck) in self.struck.iter_mut().enumerate() {
            match now {
                Some((of, time)) if of == strike => {
                    *struck = (time, toward(struck.1, 1.0, dt / COMES));
                }
                _ => struck.1 = toward(struck.1, 0.0, dt / GOES),
            }
        }
        // A flinch, unless it is striking.
        self.rested += dt;
        self.hit += dt;
        if frame.hurt && self.blow.is_none() && self.rested > FLINCHES {
            (self.hit, self.rested) = (0.0, 0.0);
        }
        let flinch = if lengths[HIT] > 0.0 && self.hit < lengths[HIT] {
            FLINCH
                * (1.0
                    - self
                        .struck
                        .iter()
                        .fold(0.0, |most, struck| struck.1.max(most)))
        } else {
            0.0
        };
        // It rises for as long as the clip lasts, sooner if it runs off.
        let mirrored = self.actor % 2 == 1 && lengths[RISE + 1] > 0.0;
        let from = RISE + usize::from(mirrored);
        let rise = lengths[from];
        let waits = WAITS * (own(self.actor, 6) * 0.5 + 0.5);
        let risen = (frame.stood - waits).max(0.0) * (1.0 + RISES * own(self.actor, 7));
        let rises = if rise > 0.0 && risen < rise {
            let up = smooth(risen, rise - 0.2, rise);
            let off = self.goes * smooth(frame.stood, CLIMBS.0, CLIMBS.0 + 0.3);
            1.0 - up.max(off)
        } else {
            0.0
        };
        if let Some(age) = frame.fallen {
            self.falls = toward(self.falls, 1.0, dt / 0.1);
            pose[DEATH].0 = age.min(lengths[DEATH]);
        }
        // Each lies over what is under it.
        let mut left = 1.0;
        let falls = if lengths[DEATH] > 0.0 {
            self.falls
        } else {
            0.0
        };
        pose[DEATH].1 = falls;
        left *= 1.0 - falls;
        pose[from] = (risen.min(rise), rises * left);
        left *= 1.0 - rises;
        let struck: f32 = self.struck.iter().map(|struck| struck.1).sum();
        let part = struck.max(1.0);
        for (strike, (time, share)) in self.struck.into_iter().enumerate() {
            let share = left * share / part;
            pose[STRIKE + strike] = (time, share * (1.0 - self.goes));
            pose[UPPER + strike] = (time, share * self.goes);
        }
        left *= 1.0 - struck.min(1.0);
        pose[UPPER + HIT - STRIKE] = (self.hit.min(lengths[HIT]), left * flinch);
        left *= 1.0 - flinch;
        // With the legs masked out only the gait is left for them.
        let gait = left.max(1e-3);
        pose[IDLE].1 = gait * (1.0 - self.goes);
        let runs = if walks { self.runs } else { 1.0 };
        pose[WALK].1 = gait * self.goes * (1.0 - runs);
        pose[RUN].1 = gait * self.goes * runs;
        pose
    }
}

/// Plays every unit's body, and takes the fallen ones away.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn animate(
    mut commands: Commands,
    practice: Res<Practice>,
    models: Res<UnitModels>,
    (time, fixed): (Res<Time>, Res<Time<Fixed>>),
    visuals: Query<(&FighterVisual, &Transform), Without<UnitBody>>,
    mut bodies: Query<(
        Entity,
        &mut UnitBody,
        &mut Transform,
        &mut Visibility,
        Option<&mut Fallen>,
    )>,
    mut players: Query<&mut AnimationPlayer>,
) {
    if bodies.is_empty() {
        return;
    }
    let mut places = [None; MAX_ACTORS];
    for (visual, transform) in &visuals {
        if let Some(place) = places.get_mut(visual.0) {
            *place = Some(transform.translation);
        }
    }
    let roster = practice.arena.fighters();
    let tick = practice.arena.tick();
    let overstep = fixed.overstep_fraction();
    for (entity, mut body, mut transform, mut visibility, fallen) in &mut bodies {
        let body = &mut *body;
        let actor = body.actor;
        let (Some(model), Some(look)) = (
            models.kinds.get(&body.who.0),
            Registry::embedded().unit_model(body.who.0),
        ) else {
            continue;
        };
        let mut frame = Frame {
            dt: time.delta_secs(),
            stood: f32::MAX,
            ..default()
        };
        if let Some(mut fallen) = fallen {
            fallen.age += frame.dt * fallen.haste;
            let down = model.lengths[DEATH];
            let lies = if fallen.haste > 1.0 { 0.0 } else { LIES };
            let sunk = ((fallen.age - down - lies) / SINKS).max(0.0);
            if sunk >= 1.0 {
                commands.entity(entity).despawn();
                continue;
            }
            // From where it lay, faster and faster.
            let before = ((fallen.age - frame.dt * fallen.haste - down - lies) / SINKS).max(0.0);
            transform.translation.y -= DEPTH * (sunk * sunk - before * before);
            frame.fallen = Some(fallen.age);
        } else {
            let Some(fighter) = roster.get(actor) else {
                continue;
            };
            if practice.vfx.holds(actor) {
                frame.dt = 0.0;
            }
            frame.stood = stood(body, &practice, overstep);
            let at = places.get(actor).copied().flatten();
            if let (Some(at), Some(before)) = (at, body.at)
                && time.delta_secs() > 0.0
            {
                let speed = (at - before).xz().length() / time.delta_secs();
                // Faster than anyone runs it was put there.
                frame.speed = if speed < 25.0 { speed } else { 0.0 };
            }
            body.at = at;
            let swung = practice.vfx.swung(actor);
            frame.blow = swung.is_some() && swung != body.swung;
            frame.due = next_blow(roster, actor, swung, (tick, overstep));
            frame.hurt = fighter.health < body.health;
            (body.swung, body.health, body.tick) = (swung, fighter.health, tick);
        }
        let Some(mut player) = body.player.and_then(|player| players.get_mut(player).ok()) else {
            continue;
        };
        let pose = body.moves.step(look, &model.lengths, frame);
        play(&mut player, &model.nodes, pose);
        visibility.set_if_neq(Visibility::Inherited);
    }
}

#[cfg(test)]
mod tests;
