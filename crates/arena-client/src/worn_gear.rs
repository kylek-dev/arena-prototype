//! Armor worn on a body: a development switch until armor is in the game
//! (`?gear=gladiator`, `nightblade`, `sunwarden` or `tidesinger`, natively `ARENA_GEAR`; ADR 0208).
//!
//! A piece is a GLB for one kit, `gear/<set>/<kit>/<slot>.glb`
//! (scripts/gear/export.py): skinned meshes whose joints are named
//! `gear:<joint>`. The joints the body has are taken from the wearer. The
//! others are the piece's own: a plate hangs from the parent of the bone it
//! follows and turns by that bone's swing from rest, by its own share round
//! each of the model's axes, without the bone's roll about its length; a
//! strip hangs before the legs, is pushed out by them and falls back.
//!
//! Any slot can be hidden, for looks only (ADR 0207). So a piece covers what
//! it covers only while it is seen: the body's parts its file names, and the
//! meshes of other pieces named `unless:<slot>`; one named `when:<slot>` is
//! there only with that slot. Weapons are not armor and have no slot.
//! Presentation only: no combat rules.
use std::collections::HashMap;

use bevy::{
    gltf::GltfExtras,
    mesh::{Indices, VertexAttributeValues, skinning::SkinnedMesh},
    prelude::*,
};
use serde::Deserialize;

use crate::appearance::{Desired, KitInstance};

mod drape;
pub(crate) use drape::sway;

/// Marks a piece's joints apart from the body's of the same name.
const PREFIX: &str = "gear:";

/// Where a piece of armor is worn. Both shoulders are one item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub(crate) enum Slot {
    Head,
    Shoulders,
    Chest,
    Shirt,
    Wrists,
    Hands,
    Waist,
    Legs,
    Feet,
}

impl Slot {
    pub(crate) const ALL: [Self; 9] = [
        Self::Head,
        Self::Shoulders,
        Self::Chest,
        Self::Shirt,
        Self::Wrists,
        Self::Hands,
        Self::Waist,
        Self::Legs,
        Self::Feet,
    ];

    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::Head => "head",
            Self::Shoulders => "shoulders",
            Self::Chest => "chest",
            Self::Shirt => "shirt",
            Self::Wrists => "wrists",
            Self::Hands => "hands",
            Self::Waist => "waist",
            Self::Legs => "legs",
            Self::Feet => "feet",
        }
    }

    pub(crate) fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|slot| slot.id() == id)
    }
}

/// Some of the armor slots.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Slots(u16);

impl Slots {
    pub(crate) fn has(self, slot: Slot) -> bool {
        self.0 & (1 << slot as u8) != 0
    }

    pub(crate) fn with(self, slot: Slot) -> Self {
        Self(self.0 | (1 << slot as u8))
    }

    fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    fn and(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl FromIterator<Slot> for Slots {
    fn from_iter<T: IntoIterator<Item = Slot>>(slots: T) -> Self {
        slots.into_iter().fold(Self::default(), Self::with)
    }
}

/// The sets there are, each with a piece for every slot, and the kits each
/// is made for.
const SETS: [(&str, &[&str]); 5] = [
    ("gladiator", &["meshy-human-female", "meshy-human-male"]),
    ("nightblade", &["meshy-human-female"]),
    ("sunwarden", &["meshy-human-female", "meshy-human-male"]),
    ("necromancer", &["meshy-human-female", "meshy-human-male"]),
    ("tidesinger", &["meshy-human-female", "meshy-human-male"]),
];

/// One piece of a set.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Piece {
    set: &'static str,
    slot: Slot,
}

/// The pieces fighters with a fitting body wear, and the slots hidden on all
/// of them beside those each one's own look hides.
#[derive(Resource, Default, Debug, PartialEq)]
pub(crate) struct Wearing {
    pieces: Vec<Piece>,
    hidden: Slots,
    /// Only this fighter wears them, to compare with one who does not.
    only: Option<usize>,
}

impl Wearing {
    /// `gladiator` is a whole set, `gladiator-chest` one piece of it, `-head`
    /// a hidden slot and `@1` the only fighter dressed.
    fn parse(text: &str) -> Self {
        let mut wearing = Self::default();
        for word in text.split(',').map(str::trim) {
            if let Some(slot) = word.strip_prefix('-').and_then(Slot::from_id) {
                wearing.hidden = wearing.hidden.with(slot);
            } else if let Some(actor) = word.strip_prefix('@') {
                wearing.only = actor.parse().ok();
            } else {
                let (id, slot) = match word.split_once('-') {
                    Some((id, slot)) => (id, Some(Slot::from_id(slot))),
                    None => (word, None),
                };
                if let Some((set, _)) = SETS.iter().find(|(set, _)| *set == id) {
                    let slots = Slot::ALL
                        .into_iter()
                        .filter(|own| slot.is_none_or(|slot| slot == Some(*own)));
                    wearing.pieces.extend(slots.map(|slot| Piece { set, slot }));
                }
            }
        }
        wearing
    }
}

/// What a piece's joint follows, as its node's extras tell it.
#[derive(Deserialize)]
struct Extras {
    follow: Option<Follow>,
    hang: Option<Hang>,
    /// Its column and row in the piece's [`drape::Drape`].
    sway: Option<[usize; 2]>,
}

/// What a piece's root tells: the body's parts it covers, by their nodes'
/// names (`Hair_*`: all that start so).
#[derive(Deserialize, Default, Debug)]
struct Covers {
    hides: Vec<String>,
    tuck: Option<Tuck>,
    bind: Option<Bind>,
    /// How far (m) what lies on the back stands off it over this piece.
    #[serde(default)]
    behind: f32,
    drape: Option<drape::Drape>,
}

/// Hair a lowered hood holds (`tucked` in scripts/gear/kitpose.py), measured
/// on the model at rest: behind `from` it reaches no deeper than `line`
/// allows at its height, less towards the sides (nothing at `wide`), and ends
/// at the line's foot.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct Tuck {
    /// As in [`Covers::hides`].
    what: String,
    from: f32,
    wide: f32,
    /// Heights and depths behind the model's middle, from the top down.
    line: Vec<[f32; 2]>,
}

/// Hair and a band round the head (`bound` in scripts/gear/kitpose.py),
/// measured on the model at rest. Hair keeps its shape and falls over the
/// band; only what is too thin to cover it is laid under it.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct Bind {
    /// As in [`Covers::hides`].
    what: String,
    /// The band's height, and how far ahead of the model's middle its own is.
    middle: [f32; 2],
    half: f32,
    /// How thick (m) the hair is that lies under the band already.
    room: f32,
    /// How far out its inner face is, at its lower and its upper edge, from
    /// behind round the model's right side.
    inner: [Vec<f32>; 2],
    /// As `inner`, the skin's outline under the band: from its lower edge down
    /// to `deep` (m) below it.
    skin: Vec<Vec<f32>>,
    deep: f32,
    /// By hairstyle, the hair that is laid under it.
    #[serde(default)]
    thin: Vec<Thin>,
}

/// A hairstyle too thin to cover a band: its name, how much of it goes under
/// the band, and how thick it is there, each as [`Bind::inner`] goes round.
#[derive(Deserialize, Clone, Debug, PartialEq)]
struct Thin(String, Vec<f32>, Vec<f32>);

/// What holds the hair of a fighter.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Hold {
    tuck: Option<Tuck>,
    bind: Option<Bind>,
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
struct Follow {
    bone: String,
    /// Its share of the bone's swing round the model's axes: three for turns
    /// the positive way, three for the other.
    gains: [f32; 6],
    /// From and to how many degrees of swing it comes to take all of it.
    whole: Option<[f32; 2]>,
    /// The bone's rotation at rest and its length's direction, in its space.
    rest: Quat,
    axis: Vec3,
    /// The model rotation at rest of the bone's parent, and where in that
    /// parent the joint sits.
    basis: Quat,
    at: Vec3,
}

/// A strip that hangs before the limbs and is pushed out by them.
#[derive(Deserialize, Clone, Debug, PartialEq)]
struct Hang {
    bones: [Pusher; 2],
    /// The second limb is the first's own child, a shin under its thigh: it
    /// pushes by where it stands, its thigh's swing and its own together, so a
    /// knee drawn up does not throw the strip out behind.
    #[serde(default)]
    chained: bool,
    /// Round the model's x axis, which way it swings out.
    way: f32,
    /// As a [`Follow`]'s.
    basis: Quat,
    at: Vec3,
}

/// A limb behind a strip: of its swing past `past` radians the strip takes
/// the share `gain`.
#[derive(Deserialize, Clone, Debug, PartialEq)]
struct Pusher {
    bone: String,
    rest: Quat,
    axis: Vec3,
    gain: f32,
    past: f32,
}

/// A piece on a fighter's body.
#[derive(Component)]
pub(crate) struct Worn {
    kit: Entity,
    piece: Piece,
    state: Fit,
    covers: Covers,
}

impl Worn {
    pub(crate) fn slot(&self) -> Slot {
        self.piece.slot
    }

    /// A piece already on `kit`.
    #[cfg(test)]
    pub(crate) fn on(kit: Entity, slot: Slot) -> Self {
        let set = SETS[0].0;
        Self {
            kit,
            piece: Piece { set, slot },
            state: Fit::On,
            covers: Covers::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Fit {
    Loading,
    /// Its joints are the wearer's.
    On,
    /// The body lacks a joint it needs: it stays unseen.
    Failed,
}

/// What a dressed kit shows: which slots, over which of its looks, and the
/// body's parts they cover.
#[derive(Component, Default, Debug, PartialEq)]
pub(crate) struct Dressed {
    shown: Slots,
    applied: Option<u64>,
    covered: Vec<Entity>,
    hold: Hold,
    behind: f32,
}

impl Dressed {
    /// How far (m) a weapon on the back stands off it for what is worn there.
    pub(crate) fn behind(&self) -> f32 {
        self.behind
    }
}

/// Hair drawn tucked in, and its mesh as the kit has it.
#[derive(Component)]
pub(crate) struct Tucked(Handle<Mesh>);

/// A joint of a piece that turns with a bone of its wearer.
#[derive(Component)]
pub(crate) struct Follower {
    bone: Entity,
    follow: Follow,
}

/// A hanging strip: how far it stands out now and how fast it swings.
#[derive(Component)]
pub(crate) struct Hanging {
    bones: [Entity; 2],
    hang: Hang,
    swing: Pendulum,
}

/// A strip's angle from straight down (rad) and its speed (rad/s).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Pendulum {
    angle: f32,
    speed: f32,
    pushed: f32,
}

impl Pendulum {
    /// How hard it falls back (a strip of 40 cm) and how fast that dies away.
    const PULL: f32 = 36.0;
    const DRAG: f32 = 5.0;
    /// The part of a limb's speed it is flung with, and how far past it.
    const FLUNG: f32 = 0.35;
    const PAST: f32 = 0.2;

    /// `seconds` on, with the limbs behind it holding it out to `pushed`: it
    /// never goes through them and falls back more slowly than they do.
    fn step(self, pushed: f32, seconds: f32) -> Self {
        if seconds <= 0.0 {
            return Self {
                angle: self.angle.max(pushed),
                pushed,
                ..self
            };
        }
        let step = seconds.min(1.0 / 20.0);
        let mut speed = self.speed - Self::PULL * self.angle.sin() * step;
        speed *= (-Self::DRAG * step).exp();
        let mut angle = self.angle + speed * step;
        if angle <= pushed {
            angle = pushed;
            speed = speed.max((pushed - self.pushed) / seconds * Self::FLUNG);
        } else if angle > self.angle && angle > pushed + Self::PAST {
            angle = self.angle.max(pushed + Self::PAST);
            speed = 0.0;
        }
        Self {
            angle,
            speed,
            pushed,
        }
    }
}

impl Hang {
    /// How far the limbs, at `now` in their parent, push it out.
    fn pushed(&self, now: [Quat; 2]) -> f32 {
        let swung = |i: usize| {
            let limb = &self.bones[i];
            self.way * (self.basis * swing(limb.rest, now[i], limb.axis)).x
        };
        let (first, second) = (swung(0), swung(1));
        let second = if self.chained { first + second } else { second };
        let push = |limb: &Pusher, swing: f32| limb.gain * (swing - limb.past);
        push(&self.bones[0], first)
            .max(push(&self.bones[1], second))
            .max(0.0)
    }

    fn rotation(&self, angle: f32) -> Quat {
        (self.basis.inverse() * Quat::from_rotation_x(self.way * angle)).normalize()
    }
}

impl Follow {
    /// Its share of a `swing` in the model's axes round each: a raised arm
    /// takes its plates along whole (`shared` in scripts/gear/kitpose.py).
    fn share(&self, swing: Vec3) -> Vec3 {
        let [x, y, z, nx, ny, nz] = self.gains;
        let gains = Vec3::select(
            swing.cmpge(Vec3::ZERO),
            Vec3::new(x, y, z),
            Vec3::new(nx, ny, nz),
        );
        let Some([from, to]) = self.whole else {
            return gains;
        };
        let x = ((swing.length().to_degrees() - from) / (to - from)).clamp(0.0, 1.0);
        gains.lerp(gains.max(Vec3::ONE), x * x * (3.0 - 2.0 * x))
    }

    /// The joint's rotation in the bone's parent when the bone stands at
    /// `now` there.
    fn rotation(&self, now: Quat) -> Quat {
        let swing = swing(self.rest, now, self.axis);
        let turn = Quat::from_scaled_axis(self.basis * swing * self.share(self.basis * swing));
        (self.basis.inverse() * turn).normalize()
    }
}

/// How far a bone has swung from `rest`, without its turn about its own
/// length: a rotation vector in its parent's space.
fn swing(rest: Quat, now: Quat, axis: Vec3) -> Vec3 {
    let turn = now * rest.inverse();
    let along = rest * axis;
    let part = along * turn.xyz().dot(along);
    let twist = Quat::from_xyzw(part.x, part.y, part.z, turn.w);
    let twist = if twist.length_squared() > 1e-12 {
        twist.normalize()
    } else {
        Quat::IDENTITY
    };
    let swing = turn * twist.inverse();
    let swing = if swing.w < 0.0 { -swing } else { swing };
    swing.to_scaled_axis()
}

pub(crate) fn ask(mut wearing: ResMut<Wearing>) {
    if let Some(text) = crate::platform::gear_request() {
        *wearing = Wearing::parse(&text);
    }
}

/// Puts the pieces on every ready body they are made for.
pub(crate) fn attach(
    mut commands: Commands,
    wearing: Res<Wearing>,
    server: Res<AssetServer>,
    kits: Query<(Entity, &KitInstance), Without<Dressed>>,
    mut scenes: Local<HashMap<String, Handle<WorldAsset>>>,
) {
    if wearing.pieces.is_empty() {
        return;
    }
    for (kit, instance) in &kits {
        if !instance.ready || wearing.only.is_some_and(|only| only != instance.actor) {
            continue;
        }
        let stem = instance.path.rsplit('/').next().unwrap_or_default();
        let stem = stem.strip_suffix(".glb").unwrap_or(stem);
        commands.entity(kit).insert(Dressed::default());
        for &piece in &wearing.pieces {
            let made = |(set, kits): &(&str, &[&str])| *set == piece.set && kits.contains(&stem);
            if !SETS.iter().any(made) {
                continue;
            }
            let path = format!("gear/{}/{stem}/{}.glb", piece.set, piece.slot.id());
            let scene = scenes
                .entry(path)
                .or_insert_with_key(|path| {
                    server.load(GltfAssetLabel::Scene(0).from_asset(path.clone()))
                })
                .clone();
            commands.spawn((
                WorldAssetRoot(scene),
                // Unseen until it is on the body.
                Visibility::Hidden,
                Transform::default(),
                Worn {
                    kit,
                    piece,
                    state: Fit::Loading,
                    covers: Covers::default(),
                },
                ChildOf(kit),
            ));
        }
    }
}

/// Joins a piece that has loaded to its wearer's joints.
pub(crate) fn fit(
    mut commands: Commands,
    mut worn: Query<(Entity, &mut Worn)>,
    children: Query<&Children>,
    names: Query<&Name>,
    parents: Query<&ChildOf>,
    extras: Query<&GltfExtras>,
    mut skins: Query<&mut SkinnedMesh>,
) {
    for (root, mut worn) in &mut worn {
        if worn.state != Fit::Loading {
            continue;
        }
        let meshes: Vec<Entity> = children
            .iter_descendants(root)
            .filter(|entity| skins.contains(*entity))
            .collect();
        if meshes.is_empty() {
            continue;
        }
        // The body's joints; a piece's all bear the prefix.
        let body: HashMap<&str, Entity> = children
            .iter_descendants(worn.kit)
            .filter_map(|entity| Some((names.get(entity).ok()?.as_str(), entity)))
            .collect();
        let mut state = Fit::On;
        // A piece's meshes share its joints.
        let mut own: HashMap<Entity, Entity> = HashMap::new();
        let mut skirt: HashMap<[usize; 2], Entity> = HashMap::new();
        for mesh in meshes {
            let Ok(mut skin) = skins.get_mut(mesh) else {
                continue;
            };
            for joint in &mut skin.joints {
                if let Some(&on) = own.get(joint) {
                    *joint = on;
                    continue;
                }
                let name = names.get(*joint).map_or("", |name| name.as_str());
                let told = extras
                    .get(*joint)
                    .ok()
                    .and_then(|extras| serde_json::from_str::<Extras>(&extras.value).ok());
                let on = match told {
                    // In the model's own space, as the piece's root stands.
                    Some(Extras {
                        sway: Some(place), ..
                    }) => {
                        commands.entity(*joint).insert(ChildOf(root));
                        skirt.insert(place, *joint);
                        Some(*joint)
                    }
                    None => name
                        .strip_prefix(PREFIX)
                        .and_then(|name| body.get(name).copied()),
                    Some(told) => hung(&mut commands, *joint, told, &body, &parents),
                };
                let Some(on) = on else {
                    warn!(
                        "worn gear {:?}: the body has no joint for {name}",
                        worn.piece
                    );
                    state = Fit::Failed;
                    continue;
                };
                own.insert(*joint, on);
                *joint = on;
            }
        }
        worn.covers = children
            .iter_descendants(root)
            .filter_map(|entity| extras.get(entity).ok())
            .find_map(|extras| serde_json::from_str::<Covers>(&extras.value).ok())
            .unwrap_or_default();
        if let Some(drape) = worn.covers.drape.take() {
            match drape.on(worn.kit, &body, &skirt, &parents) {
                Some(skirt) => _ = commands.entity(root).insert(skirt),
                None => state = Fit::Failed,
            }
        }
        worn.state = state;
    }
}

/// Hangs a piece's own joint from the parent of the bones it goes by.
fn hung(
    commands: &mut Commands,
    joint: Entity,
    told: Extras,
    body: &HashMap<&str, Entity>,
    parents: &Query<&ChildOf>,
) -> Option<Entity> {
    if let Some(follow) = told.follow {
        let bone = *body.get(follow.bone.as_str())?;
        let place =
            Transform::from_translation(follow.at).with_rotation(follow.rotation(follow.rest));
        commands.entity(joint).insert((
            place,
            ChildOf(parents.get(bone).ok()?.parent()),
            Follower { bone, follow },
        ));
    } else {
        let hang = told.hang?;
        let [a, b] = &hang.bones;
        let bones = [*body.get(a.bone.as_str())?, *body.get(b.bone.as_str())?];
        let place = Transform::from_translation(hang.at).with_rotation(hang.rotation(0.0));
        commands.entity(joint).insert((
            place,
            ChildOf(parents.get(bones[0]).ok()?.parent()),
            Hanging {
                bones,
                hang,
                swing: Pendulum::default(),
            },
        ));
    }
    Some(joint)
}

/// Whether a piece's mesh of this name is seen when `shown` are the slots
/// seen: `Gear unless:chest` is not under a chest, `Gear when:chest` only
/// with one.
fn seen(name: &str, shown: Slots) -> bool {
    let slot = |way: &str| name.split_once(way).and_then(|(_, id)| Slot::from_id(id));
    match (slot(" unless:"), slot(" when:")) {
        (Some(slot), _) => !shown.has(slot),
        (_, Some(slot)) => shown.has(slot),
        _ => true,
    }
}

fn shows(seen: bool) -> Visibility {
    if seen {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    }
}

/// What `hides` names while `shown` are the slots seen: `Body_Forearms
/// with:shirt,hands` counts only beside those pieces, since together they
/// leave none of it bare.
fn hidden_with(hides: &str, shown: Slots) -> Option<&str> {
    let Some((name, others)) = hides.split_once(" with:") else {
        return Some(hides);
    };
    let seen = |id: &str| Slot::from_id(id).is_some_and(|slot| shown.has(slot));
    others.split(',').all(seen).then_some(name)
}

fn covers(hides: &str, name: &str) -> bool {
    match hides.strip_suffix('*') {
        Some(start) => name.starts_with(start),
        None => hides == name,
    }
}

/// Shows each kit's pieces but those in hidden slots, and of the body and of
/// the pieces below only what the seen ones leave open.
#[allow(clippy::type_complexity)]
pub(crate) fn dress(
    wearing: Res<Wearing>,
    desired: Res<Desired>,
    mut kits: Query<(Entity, &KitInstance, &mut Dressed)>,
    worn: Query<(Entity, &Worn)>,
    children: Query<&Children>,
    mut nodes: Query<(Option<&Name>, &mut Visibility)>,
) {
    for (kit, instance, mut dressed) in &mut kits {
        let spec = desired.spec_for(instance.actor);
        let hidden = wearing
            .hidden
            .and(spec.map(|spec| spec.hidden_gear).unwrap_or_default());
        let on = |(_, worn): &(Entity, &Worn)| worn.kit == kit && worn.state == Fit::On;
        let shown = worn
            .iter()
            .filter(on)
            .map(|(_, worn)| worn.piece.slot)
            .collect::<Slots>()
            .without(hidden);
        if dressed.shown == shown && dressed.applied == instance.applied {
            continue;
        }
        // A part the look leaves out is not this one's to show again.
        let own = |name: &str| spec.and_then(|spec| spec.visible(name)) != Some(false);
        // What was covered is as the look has it, before the new covers.
        for entity in std::mem::take(&mut dressed.covered) {
            if let Ok((Some(name), mut visibility)) = nodes.get_mut(entity)
                && own(name.as_str())
            {
                visibility.set_if_neq(Visibility::Inherited);
            }
        }
        let mut hides: Vec<&str> = Vec::new();
        let mut parts = Vec::new();
        let (mut hold, mut behind) = (Hold::default(), 0.0_f32);
        for (root, worn) in worn.iter().filter(on) {
            let seen = shown.has(worn.piece.slot);
            if let Ok((_, mut visibility)) = nodes.get_mut(root) {
                visibility.set_if_neq(shows(seen));
            }
            if seen {
                hold.tuck = hold.tuck.or_else(|| worn.covers.tuck.clone());
                hold.bind = hold.bind.or_else(|| worn.covers.bind.clone());
                behind = behind.max(worn.covers.behind);
                hides.extend(
                    worn.covers
                        .hides
                        .iter()
                        .filter_map(|hides| hidden_with(hides, shown)),
                );
                parts.extend(children.iter_descendants(root));
            }
        }
        for entity in parts {
            if let Ok((Some(name), mut visibility)) = nodes.get_mut(entity) {
                visibility.set_if_neq(shows(seen(name.as_str(), shown)));
            }
        }
        let mut covered = Vec::new();
        for entity in children.iter_descendants(kit) {
            let Ok((Some(name), mut visibility)) = nodes.get_mut(entity) else {
                continue;
            };
            if own(name.as_str()) && hides.iter().any(|hides| covers(hides, name.as_str())) {
                visibility.set_if_neq(Visibility::Hidden);
                covered.push(entity);
            }
        }
        *dressed = Dressed {
            shown,
            applied: instance.applied,
            covered,
            hold,
            behind,
        };
    }
}

impl Tuck {
    /// Where a point of the hair goes; `None` below where it ends.
    fn place(&self, [x, y, z]: [f32; 3]) -> Option<[f32; 3]> {
        let depth = -z;
        if depth < self.from || y >= self.line[0][0] {
            return Some([x, y, z]);
        }
        let under = self.line.iter().position(|[height, _]| y >= *height)?;
        let ([top, above], [foot, below]) = (self.line[under - 1], self.line[under]);
        let most = below + (above - below) * (y - foot) / (top - foot);
        let most = most * (1.0 - (x / self.wide).powi(2)).max(0.0).sqrt();
        Some([x, y, -depth.min(most.max(self.from))])
    }
}

impl Bind {
    /// So far (m) over and under the band thin hair is laid down less and less.
    const REACH: f32 = 0.03;

    /// Where a point of the hair goes: it stays, or where the hair is thin it
    /// goes inside the band, in its own order.
    fn place(&self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        let smooth = |share: f32| {
            let share = share.clamp(0.0, 1.0);
            share * share * (3.0 - 2.0 * share)
        };
        let Some(Thin(_, share, thick)) = self.thin.first() else {
            return [x, y, z];
        };
        let ([height, ahead], [low, top]) = (self.middle, &self.inner);
        let (up, depth) = (y - height, z - ahead);
        let rows = [low, top, share, thick];
        let places = rows.iter().map(|row| row.len()).min().unwrap_or(0);
        let far = x.hypot(depth);
        if places == 0 || far < 1e-6 {
            return [x, y, z];
        }
        let turn = (x.atan2(depth) + std::f32::consts::PI) / std::f32::consts::TAU;
        let at = turn * places as f32;
        let (i, part) = (at as usize % places, at.fract());
        let round = |row: &[f32]| row[i].lerp(row[(i + 1) % places], part);
        let [low, top, share, thick] = rows.map(|row| round(row));
        let lift = ((up + self.half) / (2.0 * self.half)).clamp(0.0, 1.0);
        let mut foot = low.lerp(top, lift) - self.room;
        // Nor does it sink into the skull, which is wider under the band.
        let under = ((-up - self.half) / self.deep).clamp(0.0, 1.0);
        if under > 0.0 && self.skin.len() > 1 {
            let row = under * (self.skin.len() - 1) as f32;
            let above = (row as usize).min(self.skin.len() - 2);
            let [skin, below] = [above, above + 1].map(|row| round(&self.skin[row]));
            foot = foot.max(skin.lerp(below, row - above as f32));
        }
        let deep = far - foot;
        // A tail over thin hair stays out.
        let past = smooth((deep / thick.max(1e-4) - 1.25) / 0.75);
        let beside = smooth((up.abs() - self.half) / Self::REACH);
        let share = share * (1.0 - beside) * (1.0 - past);
        // What lies within the band already stays where it is.
        if deep <= self.room || share <= 0.0 {
            return [x, y, z];
        }
        let far = (foot + (deep * (1.0 - share)).max(self.room)) / far;
        [x * far, y, ahead + depth * far]
    }
}

impl Hold {
    /// What of it holds the hair named `name`.
    fn of(&self, name: &str) -> Self {
        Self {
            tuck: self.tuck.clone().filter(|by| covers(&by.what, name)),
            bind: self
                .bind
                .clone()
                .filter(|by| covers(&by.what, name))
                .map(|mut by| {
                    by.thin
                        .retain(|Thin(what, ..)| name.starts_with(what.as_str()));
                    by
                })
                .filter(|by| !by.thin.is_empty()),
        }
    }

    fn place(&self, point: [f32; 3]) -> Option<[f32; 3]> {
        let point = match &self.tuck {
            Some(tuck) => tuck.place(point)?,
            None => point,
        };
        Some(self.bind.as_ref().map_or(point, |bind| bind.place(point)))
    }

    /// A copy of `whole` with its hair held, if it can be read.
    fn mesh(&self, whole: &Mesh) -> Option<Mesh> {
        let Some(VertexAttributeValues::Float32x3(points)) =
            whole.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            return None;
        };
        let placed: Vec<_> = points.iter().map(|point| self.place(*point)).collect();
        let corners: Vec<u32> = whole.indices()?.iter().map(|i| i as u32).collect();
        let (corners, _) = corners.as_chunks::<3>();
        let kept = corners
            .iter()
            .filter(|corners| corners.iter().all(|i| placed[*i as usize].is_some()));
        let kept = kept.flatten().copied().collect();
        let points: Vec<_> = placed
            .iter()
            .zip(points)
            .map(|(placed, point)| placed.unwrap_or(*point))
            .collect();
        let mut mesh = whole.clone();
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, points);
        mesh.insert_indices(Indices::U32(kept));
        Some(mesh)
    }
}

/// A hair mesh, what holds it and its copy that is held.
type TuckedCopy = (AssetId<Mesh>, Hold, Handle<Mesh>);

/// Tucks the hair into a hood, and thin hair under a band, that are seen, and lets it out
/// again.
pub(crate) fn tuck(
    mut commands: Commands,
    kits: Query<(Entity, &Dressed), Changed<Dressed>>,
    children: Query<&Children>,
    names: Query<&Name>,
    mut drawn: Query<(&mut Mesh3d, Option<&Tucked>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut made: Local<Vec<TuckedCopy>>,
) {
    for (kit, dressed) in &kits {
        for node in children.iter_descendants(kit) {
            // A mesh's parts are named after it.
            let Ok((mut mesh, tucked)) = drawn.get_mut(node) else {
                continue;
            };
            let whole = tucked.map_or_else(|| mesh.0.clone(), |tucked| tucked.0.clone());
            let hold = names
                .get(node)
                .map(|name| dressed.hold.of(name.as_str()))
                .unwrap_or_default();
            if hold == Hold::default() {
                if tucked.is_some() {
                    mesh.0 = whole;
                    commands.entity(node).remove::<Tucked>();
                }
                continue;
            };
            let known = made
                .iter()
                .find(|(id, by, _)| *id == whole.id() && *by == hold)
                .map(|(.., mesh)| mesh.clone());
            let own = known.or_else(|| {
                let own = hold.mesh(meshes.get(&whole)?)?;
                let own = meshes.add(own);
                made.push((whole.id(), hold.clone(), own.clone()));
                Some(own)
            });
            let Some(own) = own else {
                warn!("worn gear: hair that cannot be held");
                continue;
            };
            if mesh.0 != own {
                mesh.0 = own;
                commands.entity(node).insert(Tucked(whole));
            }
        }
    }
}

/// Turns the plates with this frame's arm.
pub(crate) fn follow(
    mut followers: Query<(&Follower, &mut Transform)>,
    bones: Query<&Transform, Without<Follower>>,
) {
    for (follower, mut transform) in &mut followers {
        if let Ok(bone) = bones.get(follower.bone) {
            let rotation = follower.follow.rotation(bone.rotation);
            if transform.rotation != rotation {
                transform.rotation = rotation;
            }
        }
    }
}

/// Swings the strips before this frame's legs.
pub(crate) fn hang(
    time: Res<Time>,
    mut strips: Query<(&mut Hanging, &mut Transform)>,
    bones: Query<&Transform, Without<Hanging>>,
) {
    for (mut strip, mut transform) in &mut strips {
        let [Ok(a), Ok(b)] = strip.bones.map(|bone| bones.get(bone)) else {
            continue;
        };
        let pushed = strip.hang.pushed([a.rotation, b.rotation]);
        strip.swing = strip.swing.step(pushed, time.delta_secs());
        let rotation = strip.hang.rotation(strip.swing.angle);
        if transform.rotation != rotation {
            transform.rotation = rotation;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: Quat, b: Quat) -> bool {
        a.angle_between(b) < 1e-3
    }

    fn arm(there: Vec3, back: Vec3) -> Follow {
        Follow {
            bone: "upperarm_r".into(),
            gains: [there.x, there.y, there.z, back.x, back.y, back.z],
            whole: Some([95.0, 135.0]),
            rest: Quat::from_rotation_y(0.3) * Quat::from_rotation_x(0.8),
            axis: Vec3::Y,
            basis: Quat::from_rotation_z(-1.1),
            at: Vec3::ZERO,
        }
    }

    #[test]
    fn a_whole_set_or_one_piece_can_be_asked_for_and_slots_hidden() {
        let whole = Wearing::parse("gladiator, crown, -head, @1");
        assert_eq!(whole.pieces.len(), Slot::ALL.len());
        assert_eq!(whole.hidden, Slots::from_iter([Slot::Head]));
        assert_eq!(whole.only, Some(1));
        let one = Wearing::parse("gladiator-chest,gladiator-crown");
        assert_eq!(one.pieces.len(), 1);
        assert_eq!(one.pieces[0].slot, Slot::Chest);
        let hers = Wearing::parse("nightblade,-shoulders");
        assert_eq!(hers.pieces.len(), Slot::ALL.len());
        assert!(hers.pieces.iter().all(|piece| piece.set == "nightblade"));
        assert_eq!(hers.hidden, Slots::from_iter([Slot::Shoulders]));
        assert_eq!(Wearing::parse(""), Wearing::default());
    }

    #[test]
    fn a_covered_mesh_shows_again_when_what_covers_it_is_hidden() {
        let chest = Slots::from_iter([Slot::Chest]);
        assert!(!seen("Gear unless:chest", chest));
        assert!(seen("Gear unless:chest", Slots::default()));
        assert!(seen("Gear when:chest", chest));
        assert!(!seen("Gear when:chest", Slots::default()));
        assert!(seen("Gear", chest));
        assert!(covers("Hair_*", "Hair_Waves") && !covers("Body_Chest", "Body_Chest2"));
    }

    /// A fighter with a body, a shirt over its chest and a chest plate over
    /// that, as `fit` leaves them.
    #[test]
    fn a_hidden_slot_gives_back_what_it_covered() {
        let mut app = App::new();
        app.init_resource::<Desired>()
            .insert_resource(Wearing::default())
            .add_systems(Update, dress);
        let mut instance = KitInstance::new_for(0, "characters/kits/a.glb");
        instance.applied = Some(1);
        let world = app.world_mut();
        let kit = world
            .spawn((instance, Dressed::default(), Visibility::Inherited))
            .id();
        let part = |world: &mut World, on: Entity, name: &str| {
            world
                .spawn((
                    Name::new(name.to_owned()),
                    Visibility::Inherited,
                    ChildOf(on),
                ))
                .id()
        };
        let skin = part(world, kit, "Body_Chest");
        let hair = part(world, kit, "Hair_Waves");
        let wear = |world: &mut World, slot: Slot, hides: &[&str]| {
            let worn = Worn {
                kit,
                piece: Piece {
                    set: "gladiator",
                    slot,
                },
                state: Fit::On,
                covers: Covers {
                    hides: hides.iter().map(|&name| name.to_owned()).collect(),
                    ..default()
                },
            };
            world.spawn((worn, Visibility::Hidden, ChildOf(kit))).id()
        };
        let shirt = wear(world, Slot::Shirt, &["Body_Chest"]);
        let under = part(world, shirt, "Gear unless:chest");
        let chest = wear(world, Slot::Chest, &[]);
        let helmet = wear(world, Slot::Head, &["Hair_*"]);
        let mut look = |hidden: &[Slot], visible: &[Entity], unseen: &[Entity]| {
            app.world_mut().resource_mut::<Wearing>().hidden = hidden.iter().copied().collect();
            app.update();
            let is = |entity: &Entity| *app.world().get::<Visibility>(*entity).unwrap();
            assert!(
                visible.iter().all(|e| is(e) == Visibility::Inherited),
                "{hidden:?}"
            );
            assert!(
                unseen.iter().all(|e| is(e) == Visibility::Hidden),
                "{hidden:?}"
            );
        };
        look(&[], &[shirt, chest, helmet], &[skin, hair, under]);
        look(
            &[Slot::Chest],
            &[shirt, helmet, under],
            &[skin, hair, chest],
        );
        look(
            &[Slot::Shirt, Slot::Head],
            &[skin, hair, chest],
            &[shirt, helmet],
        );
        look(&[], &[shirt, chest, helmet], &[skin, hair, under]);
    }

    #[test]
    fn a_hood_holds_the_hair_and_keeps_weapons_off_the_back_while_it_is_seen() {
        let tuck = Tuck {
            what: "Hair_*".into(),
            from: 0.05,
            wide: 0.2,
            line: vec![[1.6, 0.3], [1.5, 0.1]],
        };
        // Above the line and in front the hair stays; behind it is pressed
        // in, more at the sides; below the line's foot it ends.
        assert_eq!(tuck.place([0.0, 1.7, -0.4]), Some([0.0, 1.7, -0.4]));
        assert_eq!(tuck.place([0.1, 1.2, 0.1]), Some([0.1, 1.2, 0.1]));
        assert!((tuck.place([0.0, 1.55, -0.4]).unwrap()[2] + 0.2).abs() < 1e-6);
        assert!(tuck.place([0.1, 1.55, -0.4]).unwrap()[2] > -0.2);
        assert_eq!(tuck.place([0.0, 1.4, -0.1]), None);

        let mut app = App::new();
        app.init_resource::<Desired>()
            .init_resource::<Wearing>()
            .init_resource::<Assets<Mesh>>()
            .add_systems(Update, (dress, super::tuck).chain());
        let points = vec![
            [0.0, 1.7, -0.1],
            [0.1, 1.7, -0.1],
            [0.0, 1.55, -0.4],
            [0.0, 1.4, -0.1],
        ];
        let mut mesh = Mesh::new(
            bevy::mesh::PrimitiveTopology::TriangleList,
            bevy::asset::RenderAssetUsages::default(),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, points);
        mesh.insert_indices(Indices::U32(vec![0, 1, 2, 1, 2, 3]));
        let world = app.world_mut();
        let whole = world.resource_mut::<Assets<Mesh>>().add(mesh);
        let mut instance = KitInstance::new_for(0, "characters/kits/a.glb");
        instance.applied = Some(1);
        let kit = world
            .spawn((instance, Dressed::default(), Visibility::Inherited))
            .id();
        let hair = world
            .spawn((
                Name::new("Hair_Waves.Hair"),
                Mesh3d(whole.clone()),
                Visibility::Inherited,
                ChildOf(kit),
            ))
            .id();
        let covers = Covers {
            tuck: Some(tuck),
            behind: 0.03,
            ..default()
        };
        let piece = Piece {
            set: "nightblade",
            slot: Slot::Chest,
        };
        let state = Fit::On;
        world.spawn((
            Worn {
                kit,
                piece,
                state,
                covers,
            },
            Visibility::Hidden,
            ChildOf(kit),
        ));
        app.update();
        let drawn = |app: &App| app.world().get::<Mesh3d>(hair).unwrap().0.clone();
        let own = drawn(&app);
        let meshes = app.world().resource::<Assets<Mesh>>();
        assert_ne!(own, whole);
        assert_eq!(meshes.get(&own).unwrap().indices().unwrap().len(), 3);
        assert_eq!(app.world().get::<Dressed>(kit).unwrap().behind(), 0.03);

        app.world_mut().resource_mut::<Wearing>().hidden = Slots::default().with(Slot::Chest);
        app.update();
        assert_eq!(drawn(&app), whole);
        assert_eq!(app.world().get::<Dressed>(kit).unwrap().behind(), 0.0);
    }

    /// The same points and places as in tests/unit/test_brow_band.py.
    #[test]
    fn hair_keeps_its_shape_over_a_brow_band_and_only_thin_hair_goes_under() {
        let bind = Bind {
            what: "Hair_*".into(),
            middle: [1.72, -0.01],
            half: 0.01,
            room: 0.004,
            inner: [vec![0.1; 8], vec![0.09; 8]],
            skin: vec![vec![0.095; 8], vec![0.1; 8]],
            deep: 0.05,
            thin: vec![Thin("Hair_CloseCrop".into(), vec![0.6; 8], vec![0.01; 8])],
        };
        let far = |[x, _, z]: [f32; 3]| x.hypot(z + 0.01);
        let hold = Hold {
            tuck: None,
            bind: Some(bind),
        };
        // Thick hair is not touched, so no copy of it is made.
        assert_eq!(hold.of("Hair_Waves.Hair"), Hold::default());
        assert_eq!(hold.of("Beard_Full"), Hold::default());
        let thin = hold.of("Hair_CloseCrop.Hair").bind.unwrap();
        for (point, out) in [
            // Under the band it goes inside, in its own order.
            ([0.093, 1.72, -0.01], 0.093),
            ([0.099, 1.72, -0.01], 0.095),
            ([0.103, 1.72, -0.01], 0.0958),
            ([0.0, 1.745, -0.107], 0.0937),
            // It never sinks into the skull, wider under the band.
            ([0.0, 1.7, -0.114], 0.1004),
            // Beside the band less and less, and a tail over it not at all.
            ([0.0, 1.765, -0.112], 0.102),
            ([0.0, 1.72, -0.131], 0.121),
        ] {
            let now = thin.place(point);
            assert_eq!(now[1], point[1]);
            assert!((far(now) - out).abs() < 1e-4, "{point:?}: {}", far(now));
        }
    }

    #[test]
    fn a_part_covered_by_several_pieces_is_hidden_only_beside_them_all() {
        let forearms = "Body_Forearms with:shirt,hands";
        let shown = |slots: &[Slot]| slots.iter().copied().collect::<Slots>();
        let both = shown(&[Slot::Shirt, Slot::Hands]);
        assert_eq!(hidden_with(forearms, both), Some("Body_Forearms"));
        assert_eq!(hidden_with(forearms, shown(&[Slot::Shirt])), None);
        assert_eq!(hidden_with("Hair_*", shown(&[])), Some("Hair_*"));
    }

    #[test]
    fn a_strip_stays_before_the_leg_and_falls_back_after_it() {
        let mut strip = Pendulum::default();
        let dt = 1.0 / 60.0;
        for i in 0..12 {
            let leg = i as f32 / 11.0;
            strip = strip.step(leg, dt);
            assert!(strip.angle >= leg && strip.angle <= leg + Pendulum::PAST);
        }
        // The leg drops away at once; the strip needs a moment.
        strip = strip.step(0.0, dt);
        assert!(strip.angle > 0.8);
        for _ in 0..120 {
            strip = strip.step(0.0, dt);
            assert!(strip.angle >= 0.0);
        }
        assert!(strip.angle < 0.02);
        assert_eq!(strip.step(0.5, 0.0).angle, 0.5);
    }

    #[test]
    fn the_farther_leg_pushes_a_strip_out_and_only_its_own_way() {
        let limb = |bone: &str, gain, past| Pusher {
            bone: bone.into(),
            rest: Quat::IDENTITY,
            axis: Vec3::NEG_Y,
            gain,
            past,
        };
        let strip = Hang {
            bones: [limb("thigh_l", 1.0, 0.1), limb("thigh_r", 0.5, 0.0)],
            chained: false,
            way: -1.0,
            basis: Quat::IDENTITY,
            at: Vec3::ZERO,
        };
        let turn = Quat::from_rotation_x;
        assert!((strip.pushed([turn(-0.9), turn(0.4)]) - 0.8).abs() < 1e-4);
        assert!((strip.pushed([turn(0.9), turn(-0.4)]) - 0.2).abs() < 1e-4);
        assert_eq!(strip.pushed([turn(0.9), turn(0.4)]), 0.0);
    }

    #[test]
    fn a_shin_pushes_a_chained_strip_by_where_it_stands() {
        let limb = |bone: &str| Pusher {
            bone: bone.into(),
            rest: Quat::IDENTITY,
            axis: Vec3::NEG_Y,
            gain: 1.0,
            past: 0.5,
        };
        let strip = Hang {
            bones: [limb("thigh_l"), limb("calf_l")],
            chained: true,
            way: 1.0,
            basis: Quat::IDENTITY,
            at: Vec3::ZERO,
        };
        let turn = Quat::from_rotation_x;
        // The heel comes up behind; then the knee is drawn up with the shin
        // hanging from it.
        assert!((strip.pushed([turn(0.2), turn(1.3)]) - 1.0).abs() < 1e-4);
        assert_eq!(strip.pushed([turn(-1.3), turn(1.3)]), 0.0);
        let apart = Hang {
            chained: false,
            ..strip
        };
        assert!((apart.pushed([turn(-1.3), turn(1.3)]) - 0.8).abs() < 1e-4);
    }

    #[test]
    fn a_plate_does_not_roll_with_the_arm() {
        let plate = arm(Vec3::ONE, Vec3::ONE);
        let rolled = plate.rest * Quat::from_axis_angle(plate.axis, 1.4);
        assert!(near(plate.rotation(rolled), plate.basis.inverse()));
        assert!(near(plate.rotation(-plate.rest), plate.basis.inverse()));
    }

    #[test]
    fn a_plate_takes_its_share_of_the_swing_round_each_axis_of_the_model() {
        let there = Vec3::new(0.5, 1.0, 0.0);
        let plate = arm(there, there);
        // The arm swings forward by 0.6 round the model's x axis, then sideways.
        for (axis, share) in [(Vec3::X, 0.5), (Vec3::Z, 0.0)] {
            // An axis square to the arm, so that all of it is swing.
            let along = plate.basis * (plate.rest * plate.axis);
            let square = axis.reject_from(along).normalize();
            let turn = plate.basis.inverse() * Quat::from_axis_angle(square, 0.6) * plate.basis;
            let model = plate.basis * plate.rotation(turn * plate.rest);
            let wanted = Quat::from_scaled_axis(square * 0.6 * there);
            assert!(near(model, wanted), "{axis} {share}: {model} {wanted}");
        }
    }

    #[test]
    fn a_raised_arm_takes_its_plate_along() {
        let plate = arm(Vec3::splat(0.5), Vec3::splat(0.2));
        assert_eq!(plate.share(Vec3::X), Vec3::splat(0.5));
        assert_eq!(plate.share(Vec3::NEG_X), Vec3::new(0.2, 0.5, 0.5));
        assert_eq!(plate.share(Vec3::X * 2.5), Vec3::ONE);
    }

    /// The shipped files hold what `fit` needs, for each kit named here.
    #[test]
    fn every_piece_is_there_for_its_kits_and_names_their_joints() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let read = |path: std::path::PathBuf| -> serde_json::Value {
            let data = std::fs::read(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
            let size = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
            serde_json::from_slice(&data[20..20 + size]).unwrap()
        };
        for (set, kits) in SETS {
            for kit in kits {
                let body = read(assets.join(format!("characters/kits/{kit}/{kit}.glb")));
                let names = |doc: &serde_json::Value| -> Vec<String> {
                    let nodes = doc["nodes"].as_array().unwrap();
                    let name = |node: &serde_json::Value| node["name"].as_str().map(str::to_owned);
                    nodes.iter().filter_map(name).collect()
                };
                let has = |name: &str| names(&body).iter().any(|own| covers(name, own));
                let mut own = 0;
                for slot in Slot::ALL {
                    let mut sways: Vec<(usize, usize)> = Vec::new();
                    let gear = read(assets.join(format!("gear/{set}/{kit}/{}.glb", slot.id())));
                    let nodes = gear["nodes"].as_array().unwrap();
                    for joint in gear["skins"][0]["joints"].as_array().unwrap() {
                        let node = &nodes[joint.as_u64().unwrap() as usize];
                        let name = node["name"].as_str().unwrap().strip_prefix(PREFIX).unwrap();
                        if node["extras"].is_null() {
                            assert!(has(name), "{kit} has no {name}");
                            continue;
                        }
                        let told: Extras = serde_json::from_value(node["extras"].clone()).unwrap();
                        match (told.follow, told.hang, told.sway) {
                            (Some(follow), None, None) => assert!(has(&follow.bone)),
                            (None, Some(hang), None) => {
                                assert!(hang.bones.iter().all(|b| has(&b.bone)));
                            }
                            (None, None, Some([column, row])) => sways.push((column, row)),
                            other => panic!("{name}: {other:?}"),
                        }
                        own += 1;
                    }
                    let root = nodes.iter().find(|node| node["name"] == "gear").unwrap();
                    let covers: Covers = serde_json::from_value(root["extras"].clone()).unwrap();
                    assert_eq!(covers.drape.is_some(), !sways.is_empty(), "{set} {slot:?}");
                    if let Some(drape) = &covers.drape {
                        assert!(drape.balls.iter().all(|ball| has(&ball.bone)));
                        for (column, row) in sways {
                            assert!(row + 1 < drape.points[column].len());
                        }
                    }
                    let full: Slots = Slot::ALL.into_iter().collect();
                    let all = |hides: &String| hidden_with(hides, full).is_some_and(has);
                    assert!(covers.hides.iter().all(all), "{covers:?}");
                    for name in names(&gear).iter().filter(|name| name.contains(':')) {
                        let slot = name.rsplit(':').next().unwrap();
                        assert!(
                            name.starts_with(PREFIX) || Slot::from_id(slot).is_some(),
                            "{name}"
                        );
                    }
                }
                // The Gladiator's seven plates and six strips; the Nightblade's
                // four plates, which the shirt and the jacket under them bring
                // too: cloth under a plate goes along with it. The Tidesinger's
                // six plates, again in the sleeves, and the coat's seven panels.
                let moving = match set {
                    "gladiator" => 13,
                    "nightblade" => 12,
                    "necromancer" => 64,
                    "tidesinger" => 19,
                    _ => 23,
                };
                assert_eq!(own, moving, "{set} on {kit}");
            }
        }
    }
}
