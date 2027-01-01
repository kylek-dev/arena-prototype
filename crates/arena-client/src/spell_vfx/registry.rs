//! The spell visuals registry (ADR 0122): `assets/data/visuals/` parsed,
//! checked and resolved into one [`Look`] per spell. Presentation only; the
//! file is the client's, never part of the hashed combat data.
use std::collections::BTreeMap;
use std::sync::Arc;

use arena_sim::{
    anchors::AnchorKind,
    classes::Class,
    data::{CombatData, Weapon},
    spells::{SpellId, SummonId},
};
use bevy::math::Vec3;
use serde::Deserialize;

use super::fx_data::{self, Emitter, EmitterFile, FxAssets, FxLook, FxTint, Moments};
use super::glows::{self, Glow, GlowFile};
use super::visual_files;
pub(crate) use super::weapon_tint::WeaponLook;
use super::weapon_tint::{self, GlowShape, WeaponTints};
use crate::{held_weapon::BackPose, palette, staff_carry::Carried, stances::Stance};

/// The registry the client ships, embedded at build time: the files of
/// [`PATH`] put together by `build.rs` (ADR 0213, [`visual_files`]).
pub(crate) const EMBEDDED: &str = include_str!(concat!(env!("OUT_DIR"), "/visuals.toml"));
/// The folder they live in. An error of [`Registry::parse`] that starts
/// with it gets the file and the line it is about.
pub(crate) const PATH: &str = "assets/data/visuals";
/// The key the schools table gives schoolless abilities (combat data's
/// `school = "None"`).
pub(crate) const NO_SCHOOL: &str = arena_sim::data::NO_SCHOOL;

/// The race whose heights a race without its own is drawn at.
const HUMAN: &str = "human";

/// Bounds every number of the file is checked against.
const MAX_LIMIT: usize = 1024;
/// The particle pool's largest cap (ADR 0130).
const MAX_PARTICLES: usize = 4096;
const MAX_SIZE: f32 = 10.0;
const MAX_SPEED: f32 = 200.0;
const MAX_MS: u32 = 5_000;
const MAX_SHARDS: u32 = 16;
const MAX_MOTES: u32 = 12;
const MAX_POINTS: u32 = 12;
const MAX_BRIGHTNESS: f32 = 8.0;
const MAX_RATE: f32 = 10.0;
const MAX_DEGREES: f32 = 360.0;
/// Where weapon models live in the served assets (ADR 0053).
const WEAPON_DIR: &str = "weapons/";

/// The file as written.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct File {
    pub limits: Limits,
    pub body: BodyFile,
    pub schools: BTreeMap<String, SchoolLook>,
    pub held: Held,
    /// By weapon name (`weapons/<name>.glb`): what its swings are drawn in.
    #[serde(default)]
    pub weapons: BTreeMap<String, WeaponLook>,
    /// By class id of the combat data.
    #[serde(default)]
    pub classes: BTreeMap<String, ClassLook>,
    /// By unit id of the combat data (ADR 0110): a summon's own looks.
    #[serde(default)]
    pub units: BTreeMap<String, UnitLook>,
    /// By anchor id of the combat data (ADR 0117): a ground anchor's look.
    #[serde(default)]
    pub anchors: BTreeMap<String, AnchorLook>,
    /// By ability id of the combat data (ADR 0127): the look of the auras
    /// its proc lays on the unit that set it off (`to = "Other"`), drawn
    /// on that unit instead of the ability's own (Quarantine Shroud's
    /// Contaminated).
    #[serde(default)]
    pub procs: BTreeMap<String, String>,
    /// How links show their side (ADR 0113).
    pub links: Links,
    /// Looks drawn for what a cast costs (ADR 0108), for every class.
    #[serde(default)]
    pub costs: Costs,
    /// Looks drawn for a fighter's tempo (ADR 0108), for every class.
    #[serde(default)]
    pub tempo: Tempo,
    pub vfx: BTreeMap<String, Parts>,
    /// Looks in the second-generation form (ADR 0130), by id; an id is a
    /// look of `vfx` or of `fx`, never both.
    #[serde(default)]
    pub fx: BTreeMap<String, FxLook>,
    /// The emitters `fx` looks run (ADR 0130).
    #[serde(default)]
    pub emitters: BTreeMap<String, EmitterFile>,
    /// The painted layers and shapes `emitters` draw with (ADR 0130).
    #[serde(default)]
    pub fx_assets: Option<FxAssets>,
    /// Weapon glows (ADR 0150), by id: the economy's catalogue names the
    /// same ids.
    #[serde(default)]
    pub glows: BTreeMap<String, GlowFile>,
    /// Each emitter's index once resolved (not in the file).
    #[serde(skip)]
    pub emitter_index: BTreeMap<String, u16>,
}

/// How links show their side: `side_edge`, the opacity (0 to 1) of the faint
/// edge in the side's colour on a bond with a look of its own.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Links {
    pub side_edge: f32,
}

/// Looks drawn for what a cast costs: `health`, the burst on a caster as
/// it pays a spell's health cost (the Bloodbinder's Lifeprice), in the
/// look's own tint, else the schoolless swatches.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Costs {
    #[serde(default)]
    pub health: Option<String>,
}

/// Looks drawn for a fighter's tempo: `beat`, the motes under a fighter
/// while its beat is open (ADR 0108: the Tidesinger's Call and Response,
/// the next spell of its other school is on the beat), in the look's own
/// tint, else the schoolless swatches.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Tempo {
    #[serde(default)]
    pub beat: Option<String>,
}

/// The weapon model a fighter holds when its class names none: none
/// unless `default` names one (the user's decision 2026-12-13, ADR 0127:
/// a class without a weapon of its own goes empty-handed).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Held {
    #[serde(default)]
    pub default: Option<String>,
    /// Plain steel: what a weapon that names no colours swings in.
    pub swing: FxTint,
}

/// A class's weapon in hand and the look its weapon swings draw (ADR 0127).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct ClassLook {
    /// The model held in the right-hand socket, under the served assets.
    #[serde(default)]
    pub weapon: Option<String>,
    /// The model held in the left-hand socket beside `weapon` (the second
    /// of a pair: both grip sockets share their axes, so one model fits
    /// either hand).
    #[serde(default)]
    pub weapon_left: Option<String>,
    /// How it stands with them, drawn or on the back (ADR 0143).
    #[serde(default)]
    pub stance: Option<Stance>,
    /// The look of each weapon swing (its auto attack, ADR 0099).
    #[serde(default)]
    pub swing: Option<String>,
}

/// A summoned unit's own looks (ADR 0110, 0127): each optional, each a
/// look of `vfx` tinted by its own `tint` or else the unit's school.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct UnitLook {
    /// The body it is drawn with, instead of the plain figure (ADR 0230).
    #[serde(default)]
    pub model: Option<UnitModel>,
    /// The look of each of its swings (a Ghoul's claw).
    #[serde(default)]
    pub swing: Option<String>,
    /// The burst drawn on it as it rises (its `impact`).
    #[serde(default)]
    pub rise: Option<String>,
    /// What it wears or sheds for as long as it stands (its `aura`).
    #[serde(default)]
    pub body: Option<String>,
    /// A companion's orders (ADR 0111) on the units they mark, drawn for
    /// its owner alone: the motes on the ally it guards (`aura`), bursting
    /// on that ally as the order is given (`impact`, optional).
    #[serde(default)]
    pub guard: Option<String>,
    /// The same on the enemy it harries (an `Attack` order).
    #[serde(default)]
    pub harry: Option<String>,
    /// The burst on the companion as its owner calls it back to heel
    /// (`impact`).
    #[serde(default)]
    pub heel: Option<String>,
    /// The sign above the companion while it guards (`aura`), drawn for
    /// everyone: anyone may read its order.
    #[serde(default)]
    pub guard_sign: Option<String>,
    /// The same while it harries.
    #[serde(default)]
    pub harry_sign: Option<String>,
}

/// The body of a summoned unit (`units.<kind>.model`, ADR 0230):
/// `unit_body.rs` loads the file and plays its clips by name. `Idle`, `Run`
/// and `Strike` must be there; the others play when they are: `Walk`,
/// `Strike_2` (the other hand's), `Strike_3` and `Strike_4` (another way, with
/// each hand), `Hit`, `Rise`, `Rise_2` (every other one's) and `Death`.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct UnitModel {
    /// The model under the served assets, its front toward glTF's +Z.
    pub file: String,
    /// How large it is drawn: 1 is as it was made, in metres.
    #[serde(default = "one")]
    pub scale: f32,
    /// How tall it stands as drawn (m): where its nameplate, its hover box
    /// and the effects on it are.
    pub height: f32,
    /// The ground its walk and its run cover (m/s) at their own speed.
    #[serde(default = "one")]
    pub walk: f32,
    pub run: f32,
    /// Seconds into every strike at which the blow lands.
    pub strike: f32,
    /// The bones its gait needs: a blow struck on the run leaves them alone.
    #[serde(default)]
    pub legs: Vec<String>,
}

const fn one() -> f32 {
    1.0
}

impl UnitModel {
    /// What is wrong with it, if anything.
    fn fault(&self) -> Option<&'static str> {
        let within = |x: f32, low: f32, high: f32| x.is_finite() && x >= low && x <= high;
        if !self.file.ends_with(".glb") {
            Some("`file` is no .glb")
        } else if !within(self.scale, 0.1, 10.0) || !within(self.height, 0.2, 6.0) {
            Some("`scale` is 0.1 to 10 and `height` 0.2 to 6")
        } else if !within(self.walk, 0.05, 20.0) || !within(self.run, 0.05, 20.0) {
            Some("`walk` and `run` are 0.05 to 20")
        } else if !within(self.strike, 0.0, 5.0) {
            Some("`strike` is 0 to 5")
        } else {
            None
        }
    }
}

/// A ground anchor kind's look (ADR 0117, 0127): `look`, a look of `vfx`
/// whose tint colours the anchor's core (its edge keeps its owner's side's
/// colour) and whose motes drift about it while it stands. The others are
/// looks whose `impact` bursts at its place: `open` as it opens, `close`
/// as it goes, `crush` instead when it goes while flaring.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct AnchorLook {
    pub look: String,
    #[serde(default)]
    pub open: Option<String>,
    #[serde(default)]
    pub close: Option<String>,
    #[serde(default)]
    pub crush: Option<String>,
}

impl AnchorLook {
    fn bursts(&self) -> [(&'static str, &Option<String>); 3] {
        [
            ("open", &self.open),
            ("close", &self.close),
            ("crush", &self.crush),
        ]
    }
}

/// Which burst of an anchor's ([`AnchorLook`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AnchorBurst {
    Open,
    Close,
    Crush,
}

/// An anchor kind's resolved looks, its bursts in [`AnchorBurst`]'s order.
#[derive(Clone, Debug)]
struct AnchorLooks {
    look: Look,
    bursts: [Option<Look>; 3],
}

/// A class's resolved looks.
#[derive(Clone, Debug, Default, PartialEq)]
struct ClassLooks {
    /// The models in its right and its left hand.
    weapons: [Option<String>; 2],
    swing: Option<Look>,
    stance: Option<Stance>,
}

/// A unit's resolved looks.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct UnitLooks {
    pub model: Option<UnitModel>,
    pub swing: Option<Look>,
    pub rise: Option<Look>,
    pub body: Option<Look>,
    pub guard: Option<Look>,
    pub harry: Option<Look>,
    pub heel: Option<Look>,
    pub guard_sign: Option<Look>,
    pub harry_sign: Option<Look>,
}

/// Caps on effects drawn at once.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Limits {
    pub projectiles: usize,
    pub impacts: usize,
    pub trails: usize,
    pub lightning: usize,
    pub flashes: usize,
    pub swings: usize,
    pub casts: usize,
    pub auras: usize,
    pub auras_per_unit: usize,
    pub ground: usize,
    /// Live particles at once (ADR 0130); past it the oldest goes.
    pub particles: usize,
    /// Sprites and mesh effects drawn a frame (ADR 0130); past them the
    /// rest of the frame's are skipped.
    pub fx_sprites: usize,
    pub fx_meshes: usize,
}

/// `[body]` as written: where effects sit on a body `stature` metres tall,
/// and how tall each race and sex is drawn.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct BodyFile {
    /// The height (m) every height on a unit in the file is written for.
    pub stature: f32,
    pub chest: f32,
    pub hand: [f32; 3],
    pub hands: Hands,
    #[serde(default = "head")]
    pub head: f32,
    /// Sole to crown (m), by race, then sex.
    pub heights: BTreeMap<String, Heights>,
}

/// How tall a race's men and women are drawn (m).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Heights {
    pub male: f32,
    pub female: f32,
}

impl BodyFile {
    /// Its points, for a body of the file's own `stature`.
    fn points(&self) -> Body {
        Body {
            stature: self.stature,
            chest: self.chest,
            hand: self.hand,
            hands: self.hands,
            head: self.head,
            scale: 1.0,
        }
    }
}

/// Where effects sit on a body (m), from its feet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Body {
    /// How tall the body these points are on is drawn (m).
    pub stature: f32,
    pub chest: f32,
    /// Right, up, forward of the unit's facing.
    pub hand: [f32; 3],
    /// The same for a caster playing a performance (ADR 0134).
    pub hands: Hands,
    /// The head, above the feet (m): where a silence or a crown sits.
    pub head: f32,
    /// Its size against the file's body: its stature over the file's.
    pub scale: f32,
}

/// Where each performance's hands are (m, as `Body::hand`).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Hands {
    pub cast_throw: Grip,
    pub cast_heavy: Grip,
    pub cast_crush: Grip,
}

/// A performance's hands while its charge is held, and as its release
/// strikes.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Grip {
    pub hold: [f32; 3],
    pub strike: [f32; 3],
}

impl Body {
    /// The same points on a body `factor` times as tall (a unit drawn
    /// shorter or taller than the file's `stature`).
    pub fn scaled(&self, factor: f32) -> Self {
        let at = |point: [f32; 3]| point.map(|value| value * factor);
        let grip = |grip: Grip| Grip {
            hold: at(grip.hold),
            strike: at(grip.strike),
        };
        Self {
            stature: self.stature * factor,
            chest: self.chest * factor,
            hand: at(self.hand),
            hands: Hands {
                cast_throw: grip(self.hands.cast_throw),
                cast_heavy: grip(self.hands.cast_heavy),
                cast_crush: grip(self.hands.cast_crush),
            },
            head: self.head * factor,
            scale: self.scale * factor,
        }
    }

    /// The hands of a caster performing `clip`; `None` for the shared
    /// gestures, whose hand is [`Body::hand`].
    pub fn grip(&self, clip: Option<ClipName>) -> Option<Grip> {
        match clip? {
            ClipName::Attack | ClipName::Cast | ClipName::DaggerSlash => None,
            ClipName::CastThrow => Some(self.hands.cast_throw),
            ClipName::CastHeavy => Some(self.hands.cast_heavy),
            ClipName::CastCrush => Some(self.hands.cast_crush),
        }
    }
}

const fn head() -> f32 {
    1.7
}

/// A school's two swatches and its default look.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct SchoolLook {
    pub core: String,
    pub glow: String,
    pub fallback: String,
}

/// One look: its parts, each optional, its own colours if it has them,
/// and the clip its caster plays.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Parts {
    /// Two palette swatches replacing the school's (ADR 0127).
    #[serde(default)]
    pub tint: Option<Tint>,
    /// The caster's character clip on an instant cast or a weapon swing
    /// (ADR 0127). Timed casts and channels play the cast clip anyway, or
    /// the charge and release of a performance the look names (ADR 0134).
    #[serde(default)]
    pub clip: Option<ClipName>,
    #[serde(default)]
    pub cast: Option<CastPart>,
    #[serde(default)]
    pub swing: Option<SwingPart>,
    #[serde(default)]
    pub projectile: Option<ProjectilePart>,
    #[serde(default)]
    pub beam: Option<BeamPart>,
    #[serde(default)]
    pub impact: Option<ImpactPart>,
    #[serde(default)]
    pub aura: Option<AuraPart>,
    #[serde(default)]
    pub ground: Option<GroundPart>,
    #[serde(default)]
    pub trail: Option<TrailPart>,
}

impl Parts {
    /// Whether it draws nothing: no part (a tint or a clip alone is no look).
    fn draws_nothing(&self) -> bool {
        self.cast.is_none()
            && self.swing.is_none()
            && self.projectile.is_none()
            && self.beam.is_none()
            && self.impact.is_none()
            && self.aura.is_none()
            && self.ground.is_none()
            && self.trail.is_none()
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Tint {
    pub core: String,
    pub glow: String,
}

/// A clip of the character kits (`character_animation::Clip`) a look may
/// ask for.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ClipName {
    /// The strike (the kits' Attack clip).
    Attack,
    /// The cast gesture (the kits' Cast clip).
    Cast,
    /// A spell's own performance (`spell_clips`, ADR 0134): its charge is
    /// held while the cast lasts, its release strikes as it completes. One
    /// hand gathers low, then throws.
    CastThrow,
    /// Both hands pull a rip open, then drive forward.
    CastHeavy,
    /// Both hooked hands slam shut.
    CastCrush,
    /// A weapon swing's own move (`swing_clip`, ADR 0139): the right dagger
    /// across, both held low between swings.
    DaggerSlash,
}

/// A weapon's arc around its wielder: swept once on an instant cast or a
/// swing, or turning for as long as a channel lasts when `spin` is set.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct SwingPart {
    /// The arc's span (degrees), centred on the wielder's facing.
    pub arc: f32,
    /// From the wielder's centre to the arc (m).
    pub radius: f32,
    pub width: f32,
    /// Of the arc's centre above the feet (m).
    pub height: f32,
    /// The arc's plane, turned about the facing (degrees): 0 sweeps level
    /// from the right to the left, 90 chops from overhead down, 180 sweeps
    /// level back from the left.
    pub tilt: f32,
    pub duration_ms: u32,
    /// Turns a second while the spell is channelled; 0 for one sweep.
    #[serde(default)]
    pub spin: f32,
    pub brightness: f32,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct CastPart {
    pub size: f32,
    pub pulse_hz: f32,
    /// How long an instant cast's flash lasts.
    pub flash_ms: u32,
    pub brightness: f32,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ProjectileShape {
    Orb,
    Shard,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProjectilePart {
    pub shape: ProjectileShape,
    pub size: f32,
    /// Metres per second.
    pub speed: f32,
    pub max_flight_ms: u32,
    /// Height of the flight's arc at its middle (m).
    pub arc: f32,
    /// Length of the fading tail (m).
    pub tail: f32,
    pub brightness: f32,
    /// Flies back to the caster's hand after it lands (a thrown blade
    /// returning); the way back bursts nothing.
    #[serde(default)]
    pub returns: bool,
    /// Where it leaves the caster from; a second-generation look's own
    /// (`[fx.<id>].projectile.from`), the hand for an older one.
    #[serde(skip)]
    pub from: Launch,
    /// Radians a second-generation look's flight comes in from the side by
    /// (`[fx.<id>].projectile.sweep`).
    #[serde(skip)]
    pub sweep: f32,
}

/// Where a projectile leaves its caster from (and a returning one comes
/// back to).
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Launch {
    /// The body's fixed point as the cast strikes (`[body].hand`, or the
    /// clip's `strike`).
    #[default]
    Hand,
    /// The caster's real palm as it lets go (`at = "palm"`), kept on its
    /// body for the flight: it moves with the caster, not with the hand.
    Palm,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum BeamShape {
    Lightning,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct BeamPart {
    pub shape: BeamShape,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct ImpactPart {
    pub shards: u32,
    pub size: f32,
    pub duration_ms: u32,
    /// The burst's scale on each pulse of a damage or heal over time; 0
    /// (the default) draws none.
    #[serde(default)]
    pub periodic: f32,
    pub brightness: f32,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct AuraPart {
    pub motes: u32,
    pub radius: f32,
    pub height: f32,
    pub size: f32,
    /// Turns a second; negative turns the other way.
    pub spin: f32,
    pub bob: f32,
    pub brightness: f32,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct GroundPart {
    pub points: u32,
    /// Of the area's radius.
    pub size: f32,
    pub width: f32,
    pub spin: f32,
    /// Brightness factor by phase: telegraph, warning, zone.
    pub phases: [f32; 3],
    pub brightness: f32,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct TrailPart {
    pub width: f32,
    pub duration_ms: u32,
    pub height: f32,
    pub brightness: f32,
}

/// A spell's resolved look: its parts and its school's two colours as
/// linear RGB.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Look {
    /// The registry key it draws.
    pub id: String,
    /// Drawn because the spell names no `vfx_id`: its school's default.
    pub fallback: bool,
    pub parts: Parts,
    pub core: Vec3,
    pub glow: Vec3,
    /// A look in the new form (ADR 0130): its moments' emitters and its
    /// three colours. `parts` then only times it.
    pub fx: Option<Box<Moments>>,
    /// How the ground decal of an area the spell lays is drawn (a
    /// new-form look's `decal`; the full ring and fill otherwise).
    pub decal: fx_data::DecalStyle,
    /// How a link the spell lays is drawn (a new-form look's `tether`; the
    /// plain line otherwise).
    pub tether: fx_data::TetherStyle,
    /// The look not drawn beside this one (a new-form look's `covers`).
    pub covers: Option<String>,
    /// The body its aura brings along (a new-form look's `brings`).
    pub brings: Option<SummonId>,
}

impl Look {
    pub(crate) fn covers(&self, other: &Self) -> bool {
        self.covers.as_ref() == Some(&other.id)
    }
}

/// A reloaded registry (the VFX lab), when there is one.
static CURRENT: std::sync::RwLock<Option<&'static Registry>> = std::sync::RwLock::new(None);

/// The checked registry, resolved for every spell of the combat data.
#[derive(Clone, Debug)]
pub(crate) struct Registry {
    pub limits: Limits,
    /// The opacity of a bond's faint edge in its side's colour.
    pub side_edge: f32,
    /// The file's body points, for a body of its own `stature`: a unit's
    /// own are these [`Body::scaled`] by its height over that.
    pub body: Body,
    /// How tall each race's men and women are drawn (`[body.heights]`).
    heights: BTreeMap<String, Heights>,
    looks: Arc<[Look]>,
    /// By class index: its weapon models (right hand, left hand) and its
    /// swings' look.
    classes: Vec<ClassLooks>,
    /// By unit index (`SummonId`): its own looks.
    units: Vec<UnitLooks>,
    /// By anchor kind index (`AnchorKind`): its looks, if it has any.
    anchors: Vec<Option<AnchorLooks>>,
    /// By spell index: the look of the auras its proc lays on another
    /// unit, if the file names one.
    procs: Arc<[Option<Look>]>,
    /// The stances whose class wears a look while they are off: that class,
    /// the spell and the look.
    stances: Vec<(Class, SpellId, Look)>,
    /// The bodies each class's auras bring along.
    brought: Vec<(Class, SummonId)>,
    /// The burst on a caster paying a health cost, if the file names one.
    health_cost: Option<Look>,
    /// The motes under a fighter whose beat is open, if the file names one.
    beat: Option<Look>,
    held: Option<String>,
    weapons: Weapons,
    /// Every emitter of the file, resolved, in id order (ADR 0130).
    emitters: Arc<[Emitter]>,
    /// Where the new form's textures and shapes are served from.
    fx_assets: Option<FxAssets>,
    /// Every weapon glow, in id order (ADR 0150).
    glows: Vec<Glow>,
}

/// What the file says of weapon models. All of it comes from
/// [`Weapons::resolve`], so one edited alone is as the whole file has it.
#[derive(Clone, Debug)]
struct Weapons {
    steel: FxTint,
    looks: BTreeMap<String, WeaponLook>,
    tints: WeaponTints,
    /// The models with a map of their carving.
    carved: Vec<String>,
    /// How the models that say so lie on a back.
    backs: Vec<(String, BackPose)>,
    /// How the models that say so are carried in the hand.
    carries: Vec<(String, Carried)>,
    /// How an infusion finds its place on the models that say so.
    glow_shapes: Vec<(String, GlowShape)>,
}

impl Weapons {
    /// Of a checked file.
    fn resolve(steel: FxTint, looks: BTreeMap<String, WeaponLook>) -> Self {
        Self {
            tints: WeaponTints::resolve(&steel, &looks),
            carved: (looks.iter().filter(|(_, look)| look.carved))
                .map(|(name, _)| format!("weapons/{name}.glb"))
                .collect(),
            backs: (looks.iter())
                .filter_map(|(name, look)| Some((format!("weapons/{name}.glb"), look.back?)))
                .collect(),
            carries: (looks.iter())
                .filter_map(|(name, look)| Some((format!("weapons/{name}.glb"), look.carry?)))
                .collect(),
            glow_shapes: (looks.iter())
                .filter(|(_, look)| look.glow != GlowShape::default())
                .map(|(name, look)| (format!("weapons/{name}.glb"), look.glow))
                .collect(),
            steel,
            looks,
        }
    }
}

impl Registry {
    /// The visuals with the infusions of `tests/infusions.toml` in place
    /// of its own.
    #[cfg(test)]
    pub(crate) fn with_old_infusions() -> &'static (String, Self) {
        static OLD: std::sync::LazyLock<(String, Registry)> = std::sync::LazyLock::new(|| {
            let mut text = include_str!("tests/infusions.toml").to_owned();
            for part in visual_files::parts(EMBEDDED) {
                if !part.path.contains("/infusions/") {
                    text += part.text;
                }
            }
            let registry = Registry::parse(&text, CombatData::embedded()).unwrap();
            (text, registry)
        });
        &OLD
    }

    /// The shipped registry against the shipped combat data. A bad file
    /// fails the client's tests, so this never panics in a build that
    /// passed them.
    /// The VFX lab may [`Self::replace`] it with a reloaded file.
    pub(crate) fn embedded() -> &'static Self {
        if let Some(current) = *CURRENT
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
        {
            return current;
        }
        &Self::first().0
    }

    /// The registry started with, and its text where that is not
    /// [`EMBEDDED`] (`live`).
    fn first() -> &'static (Self, Option<String>) {
        static REGISTRY: std::sync::OnceLock<(Registry, Option<String>)> =
            std::sync::OnceLock::new();
        REGISTRY.get_or_init(|| {
            crate::live::first(PATH, EMBEDDED, |text| {
                Self::parse(text, CombatData::embedded()).map_err(|errors| errors.join("\n"))
            })
        })
    }

    /// The text of the registry started with.
    pub(crate) fn first_text() -> &'static str {
        Self::first().1.as_deref().unwrap_or(EMBEDDED)
    }

    /// Makes `registry` the one [`Self::embedded`] returns from now on:
    /// the VFX lab's reload of an edited file (ADR 0130), and the infusion
    /// lab's in the browser (ADR 0206). The
    /// one it replaces is leaked, as a reference to it may still be held;
    /// a reload costs a few kilobytes, in a development tool (one of an
    /// emitter about half a megabyte: all of them lie in one piece).
    pub(crate) fn replace(registry: Self) {
        let leaked: &'static Self = Box::leak(Box::new(registry));
        *CURRENT
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(leaked);
    }

    /// How tall a body of `race` (a kit's `ancestry`) and `sex` (its
    /// `body`: "female", else male) is drawn, sole to crown (m): its
    /// `[body.heights]` entry, or a human's when its race has none.
    pub(crate) fn height(&self, race: &str, sex: &str) -> f32 {
        let heights = self
            .heights
            .get(race)
            .or_else(|| self.heights.get(HUMAN))
            .copied()
            .unwrap_or(Heights {
                male: self.body.stature,
                female: self.body.stature,
            });
        if sex == "female" {
            heights.female
        } else {
            heights.male
        }
    }

    /// The tallest body any race and sex is drawn (m).
    #[cfg(test)]
    pub(crate) fn tallest(&self) -> f32 {
        self.heights
            .values()
            .flat_map(|heights| [heights.male, heights.female])
            .fold(0.0, f32::max)
    }

    /// Parses and checks `text` against `data`'s schools and `vfx_id`s;
    /// every problem is reported at once.
    pub(crate) fn parse(text: &str, data: &CombatData) -> Result<Self, Vec<String>> {
        let mut file: File = visual_files::parse(text).map_err(|error| vec![error])?;
        let mut errors = Vec::new();
        check_fx(&file, &mut errors);
        // A new-form look stands for the 0122 parts it times, so every
        // check and lookup below sees one table of looks.
        for (id, look) in &file.fx {
            if file.vfx.contains_key(id) {
                errors.push(format!(
                    "{PATH}: `{id}` is a look of both `vfx` and `fx`; an id names one"
                ));
                continue;
            }
            file.vfx.insert(id.clone(), fx_data::parts_of(look));
        }
        check(&file, data, &mut errors);
        glows::check(&file.glows, &file.emitters, &mut errors);
        if !errors.is_empty() {
            let placed = errors.into_iter();
            return Err(placed
                .map(|error| visual_files::place(text, error))
                .collect());
        }
        // The accent of a bond without a line is its side's colour, shown
        // as faintly as `links` says.
        for look in file.fx.values() {
            if look.tether != fx_data::TetherStyle::Hidden {
                continue;
            }
            for id in look.aura.iter().flat_map(|aura| &aura.emit) {
                if let Some(emitter) = file.emitters.get_mut(id)
                    && emitter.color == ["accent"]
                {
                    for alpha in &mut emitter.alpha {
                        *alpha *= file.links.side_edge;
                    }
                }
            }
        }
        let (emitters, emitter_index) = match &file.fx_assets {
            Some(assets) => fx_data::resolve_emitters(&file.emitters, assets),
            None => (Vec::new(), BTreeMap::new()),
        };
        file.emitter_index = emitter_index;
        let looks: Vec<Look> = spells(data)
            .map(|spell| resolve(&file, data, spell))
            .collect();
        let classes = Class::ALL
            .iter()
            .map(|class| match file.classes.get(class.id()) {
                Some(entry) => ClassLooks {
                    weapons: [entry.weapon.clone(), entry.weapon_left.clone()],
                    swing: entry.swing.as_deref().map(|id| {
                        // Drawn in its weapon's colours (`weapon_tint`).
                        let steel = &file.held.swing;
                        look_of(&file, id, false, (&steel.core, &steel.glow))
                    }),
                    stance: entry.stance,
                },
                None => ClassLooks::default(),
            })
            .collect();
        let units = data
            .units()
            .iter()
            .map(|unit| {
                let Some(entry) = file.units.get(&unit.id) else {
                    return UnitLooks::default();
                };
                let school = &file.schools[unit.school.as_str()];
                let resolve = |id: &Option<String>| {
                    id.as_deref()
                        .map(|id| look_of(&file, id, false, (&school.core, &school.glow)))
                };
                UnitLooks {
                    model: entry.model.clone(),
                    swing: resolve(&entry.swing),
                    rise: resolve(&entry.rise),
                    body: resolve(&entry.body),
                    guard: resolve(&entry.guard),
                    harry: resolve(&entry.harry),
                    heel: resolve(&entry.heel),
                    guard_sign: resolve(&entry.guard_sign),
                    harry_sign: resolve(&entry.harry_sign),
                }
            })
            .collect();
        // An anchor has no school: its look's own tint, else the
        // schoolless swatches.
        let none = &file.schools[NO_SCHOOL];
        let anchors = data
            .anchors()
            .iter()
            .map(|anchor| {
                let look = |id: &String| look_of(&file, id, false, (&none.core, &none.glow));
                file.anchors.get(&anchor.id).map(|entry| AnchorLooks {
                    look: look(&entry.look),
                    bursts: entry.bursts().map(|(_, id)| id.as_ref().map(look)),
                })
            })
            .collect();
        let procs: Vec<Option<Look>> = spells(data)
            .map(|spell| {
                let id = file.procs.get(&data.ability(spell).id)?;
                let school = &file.schools[data.ability(spell).school.as_str()];
                Some(look_of(&file, id, false, (&school.core, &school.glow)))
            })
            .collect();
        let (mut stances, mut brought) = (Vec::new(), Vec::new());
        for (class, ability) in data
            .classes()
            .iter()
            .filter_map(|class| Some((Class::from_id(&class.id)?, class)))
            .flat_map(|(kind, class)| class.abilities.iter().map(move |ability| (kind, ability)))
        {
            let look = ability.vfx_id.as_ref().and_then(|id| file.fx.get(id));
            let (Some(look), Some(spell)) = (look, SpellId::from_key(&ability.id)) else {
                continue;
            };
            if let Some(id) = &look.without {
                let school = &file.schools[ability.school.as_str()];
                let off = look_of(&file, id, false, (&school.core, &school.glow));
                stances.push((class, spell, off));
            }
            if let Some(kind) = look.brings.as_deref().and_then(SummonId::named) {
                brought.push((class, kind));
            }
        }
        let health_cost = file
            .costs
            .health
            .as_deref()
            .map(|id| look_of(&file, id, false, (&none.core, &none.glow)));
        let beat = file
            .tempo
            .beat
            .as_deref()
            .map(|id| look_of(&file, id, false, (&none.core, &none.glow)));
        Ok(Self {
            limits: file.limits,
            side_edge: file.links.side_edge,
            body: file.body.points(),
            heights: file.body.heights.clone(),
            emitters: emitters.into(),
            fx_assets: file.fx_assets.clone(),
            looks: looks.into(),
            classes,
            units,
            anchors,
            procs: procs.into(),
            stances,
            brought,
            health_cost,
            beat,
            glows: glows::resolve(&file.glows, &file.emitter_index),
            weapons: Weapons::resolve(file.held.swing, file.weapons),
            held: file.held.default,
        })
    }

    /// This registry with the one glow `id` as `file` has it, all of its
    /// problems if it has any: the infusion lab's (ADR 0206), which cannot
    /// wait for the whole file at each number tried. `emitters` are the
    /// file's.
    pub(crate) fn with_glow(
        &self,
        id: &str,
        file: GlowFile,
        emitters: &BTreeMap<String, EmitterFile>,
    ) -> Result<Self, Vec<String>> {
        let one = BTreeMap::from([(id.to_owned(), file)]);
        let mut errors = Vec::new();
        glows::check(&one, emitters, &mut errors);
        let Some(slot) = self.glow_named(id) else {
            errors.push(format!("{PATH}: no glow `{id}`"));
            return Err(errors);
        };
        if !errors.is_empty() {
            return Err(errors);
        }
        // As the whole file numbers them: in id order.
        let index = emitters.keys().cloned().zip(0..).collect();
        let mut new = self.clone();
        new.glows[usize::from(slot)] = glows::resolve(&one, &index).remove(0);
        Ok(new)
    }

    /// This registry with the weapon `name` as `look` has it, all of its
    /// problems if it has any: as [`Self::with_glow`].
    pub(crate) fn with_weapon(&self, name: &str, look: WeaponLook) -> Result<Self, Vec<String>> {
        let mut errors = Vec::new();
        check_weapon_look(name, &look, &mut errors);
        if !errors.is_empty() {
            return Err(errors);
        }
        let mut looks = self.weapons.looks.clone();
        looks.insert(name.to_owned(), look);
        let mut new = self.clone();
        new.weapons = Weapons::resolve(self.weapons.steel.clone(), looks);
        Ok(new)
    }

    /// Whether the same weapon models have a map of their carving in both.
    pub(crate) fn carves_as(&self, other: &Self) -> bool {
        self.weapons.carved == other.weapons.carved
    }

    /// This registry with the emitters `edited` as `emitters`, the file's,
    /// have them now, or all that is wrong with those: the infusion lab's,
    /// as [`Self::with_glow`]. None may be new. What an infusion asks of its
    /// trail's emitters is not looked at; the whole file's check does.
    pub(crate) fn with_emitters(
        &self,
        edited: &[&str],
        emitters: &BTreeMap<String, EmitterFile>,
    ) -> Result<Self, Vec<String>> {
        let Some(assets) = &self.fx_assets else {
            return Err(vec![format!("{PATH}: `[fx_assets]` is missing")]);
        };
        let mut errors = Vec::new();
        let mut all = self.emitters.to_vec();
        for (slot, (id, emitter)) in all.iter_mut().zip(emitters) {
            if !edited.contains(&id.as_str()) {
                continue;
            }
            fx_data::check_emitter(id, emitter, assets, &mut errors);
            let one = BTreeMap::from([(id.clone(), emitter.clone())]);
            *slot = fx_data::resolve_emitters(&one, assets).0.remove(0);
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        let mut new = self.clone();
        new.emitters = all.into();
        Ok(new)
    }

    /// `spell`'s look.
    pub(crate) fn look(&self, spell: SpellId) -> &Look {
        &self.looks[spell.index()]
    }

    /// The look of `class`'s weapon swings, if it has one.
    pub(crate) fn swing(&self, class: Class) -> Option<&Look> {
        self.classes
            .get(usize::from(class.index()))
            .and_then(|looks| looks.swing.as_ref())
    }

    /// The look of the auras `spell`'s proc lays on the unit that set it
    /// off, if the file names one (`procs`).
    pub(crate) fn proc_look(&self, spell: SpellId) -> Option<&Look> {
        self.procs.get(spell.index()).and_then(Option::as_ref)
    }

    /// The look `fighter` wears because a stance of its class is off, if
    /// that has one (a look's `without`).
    pub(crate) fn off_stance(&self, fighter: &arena_sim::arena::Combatant) -> Option<&Look> {
        if fighter.unit.is_some() || fighter.health == 0 {
            return None;
        }
        self.stances
            .iter()
            .find(|(class, spell, _)| {
                *class == fighter.class && fighter.auras.iter().all(|aura| aura.spell != *spell)
            })
            .map(|(.., look)| look)
    }

    /// The bodies the auras of `class` bring along.
    pub(crate) fn brought_by(&self, class: Class) -> impl Iterator<Item = SummonId> + '_ {
        let of = self.brought.iter().filter(move |(by, _)| *by == class);
        of.map(|(_, kind)| *kind)
    }

    /// The burst drawn on a caster as it pays a spell's health cost, if
    /// the file names one (`costs.health`).
    pub(crate) fn health_cost(&self) -> Option<&Look> {
        self.health_cost.as_ref()
    }

    /// The motes drawn under a fighter while its beat is open, if the file
    /// names one (`tempo.beat`).
    pub(crate) fn beat(&self) -> Option<&Look> {
        self.beat.as_ref()
    }

    /// The looks of units of `kind`: none for a unit without an entry.
    pub(crate) fn unit(&self, kind: SummonId) -> Option<&UnitLooks> {
        self.units.get(kind.index())
    }

    /// The body units of `kind` are drawn with, if they have one of their own.
    pub(crate) fn unit_model(&self, kind: SummonId) -> Option<&UnitModel> {
        self.unit(kind)?.model.as_ref()
    }

    /// The look of anchors of `kind`: none for a kind without an entry.
    pub(crate) fn anchor(&self, kind: AnchorKind) -> Option<&Look> {
        Some(&self.anchors.get(kind.index())?.as_ref()?.look)
    }

    /// The look whose `impact` is `burst` of anchors of `kind`, if any.
    pub(crate) fn anchor_burst(&self, kind: AnchorKind, burst: AnchorBurst) -> Option<&Look> {
        self.anchors.get(kind.index())?.as_ref()?.bursts[burst as usize].as_ref()
    }

    /// Every emitter, in id order.
    pub(crate) fn emitters(&self) -> &[Emitter] {
        &self.emitters
    }

    /// Where the new form's textures and shapes are served from.
    pub(crate) fn fx_assets(&self) -> Option<&FxAssets> {
        self.fx_assets.as_ref()
    }

    /// The weapon model a fighter of `class` holds: its own, else the
    /// shared default if the file names one, else none (empty-handed).
    pub(crate) fn weapon(&self, class: Class) -> Option<&str> {
        self.classes
            .get(usize::from(class.index()))
            .and_then(|looks| looks.weapons[0].as_deref())
            .or(self.held.as_deref())
    }

    /// Whether the weapon model at `path` has a map of its carving.
    /// How an infusion finds its place on the model at `path`.
    pub(crate) fn glow_shape(&self, path: &str) -> GlowShape {
        (self.weapons.glow_shapes.iter())
            .find(|(model, _)| model == path)
            .map_or_else(GlowShape::default, |(_, shape)| *shape)
    }

    pub(crate) fn is_carved(&self, path: &str) -> bool {
        self.weapons.carved.iter().any(|model| model == path)
    }

    /// How the weapon model at `path` lies on a back, if it says so.
    pub(crate) fn back_pose(&self, path: &str) -> Option<BackPose> {
        let mut backs = self.weapons.backs.iter();
        backs
            .find(|(model, _)| model == path)
            .map(|(_, pose)| *pose)
    }

    /// How the weapon model at `path` is carried in the hand, if it says so.
    pub(crate) fn carried(&self, path: &str) -> Option<Carried> {
        let mut carries = self.weapons.carries.iter();
        carries
            .find(|(model, _)| model == path)
            .map(|(_, carried)| *carried)
    }

    #[cfg(test)]
    pub(crate) fn carved_weapons(&self) -> Vec<String> {
        self.weapons.carved.clone()
    }

    /// The colours each weapon swings in.
    pub(crate) fn weapon_tints(&self) -> &WeaponTints {
        &self.weapons.tints
    }

    /// The second model of a pair, in `class`'s left hand, if it has one.
    pub(crate) fn weapon_left(&self, class: Class) -> Option<&str> {
        self.classes
            .get(usize::from(class.index()))
            .and_then(|looks| looks.weapons[1].as_deref())
    }

    /// How a fighter of `class` stands with its weapons; `None` as everybody
    /// does.
    pub(crate) fn stance(&self, class: Class) -> Option<Stance> {
        self.classes
            .get(usize::from(class.index()))
            .and_then(|looks| looks.stance)
    }

    /// Every weapon glow, in id order (ADR 0150).
    pub(crate) fn glows(&self) -> &[Glow] {
        &self.glows
    }

    /// Glow `id`'s index, if there is one.
    pub(crate) fn glow_named(&self, id: &str) -> Option<u16> {
        self.glows
            .binary_search_by(|glow| glow.id.as_str().cmp(id))
            .ok()
            .map(|index| index as u16)
    }

    /// Whether some class holds the weapon model at `path`.
    pub(crate) fn holds(&self, path: &str) -> bool {
        self.held.as_deref() == Some(path)
            || self
                .classes
                .iter()
                .any(|looks| looks.weapons.iter().flatten().any(|model| model == path))
    }
}

/// Every spell of `data`, in index order.
fn spells(data: &CombatData) -> impl Iterator<Item = SpellId> + '_ {
    (0..data.spell_count()).filter_map(SpellId::from_index)
}

fn resolve(file: &File, data: &CombatData, spell: SpellId) -> Look {
    let ability = data.ability(spell);
    let school = &file.schools[ability.school.as_str()];
    let (id, fallback) = match ability.vfx_id.as_deref() {
        Some(id) => (id, false),
        None => (school.fallback.as_str(), true),
    };
    look_of(file, id, fallback, (&school.core, &school.glow))
}

/// Look `id` of a checked file, in its own tint or else `school`'s swatches.
fn look_of(file: &File, id: &str, fallback: bool, school: (&str, &str)) -> Look {
    let parts = file.vfx[id].clone();
    let fx = file.fx.get(id);
    let (core, glow) = match &parts.tint {
        Some(tint) => (tint.core.as_str(), tint.glow.as_str()),
        None => school,
    };
    let linear = |swatch: &str| fx_data::linear(palette::by_id(swatch).expect("checked"));
    let (core, glow) = (linear(core), linear(glow));
    let accent = fx
        .and_then(|look| look.tint.as_ref())
        .and_then(|tint| tint.accent.as_deref())
        .map_or(glow, linear);
    Look {
        id: id.to_owned(),
        fallback,
        core,
        glow,
        fx: fx.map(|look| {
            let chain = |id: &String| file.emitters[id].kind == fx_data::Kind::Chain;
            Box::new(fx_data::Moments {
                tows: look
                    .trail
                    .as_ref()
                    .is_some_and(|trail| trail.emit.iter().any(chain)),
                ..fx_data::moments(look, &file.emitter_index, [core, glow, accent])
            })
        }),
        decal: fx.map(|look| look.decal).unwrap_or_default(),
        tether: fx.map(|look| look.tether).unwrap_or_default(),
        covers: fx.and_then(|look| look.covers.clone()),
        brings: fx
            .and_then(|look| look.brings.as_deref())
            .and_then(SummonId::named),
        parts,
    }
}

/// Checks the new form (ADR 0130): its assets, emitters and looks; an
/// emitter no look runs is refused too, so the file holds no dead ones.
fn check_fx(file: &File, errors: &mut Vec<String>) {
    if file.fx.is_empty() && file.emitters.is_empty() {
        return;
    }
    let Some(assets) = &file.fx_assets else {
        errors.push(format!(
            "{PATH}: `fx` and `emitters` draw with `[fx_assets]`, which is missing"
        ));
        return;
    };
    fx_data::check_assets(assets, errors);
    for (id, emitter) in &file.emitters {
        fx_data::check_emitter(id, emitter, assets, errors);
    }
    for (id, look) in &file.fx {
        fx_data::check_look(id, look, &file.emitters, errors);
        if let Some(other) = look.covers.as_ref().filter(|id| !file.fx.contains_key(*id)) {
            errors.push(format!(
                "{PATH}: `fx.{id}.covers` `{other}` is not a look of `fx`"
            ));
        }
        if let Some(unit) = &look.brings
            && (look.aura.is_none()
                || (file.units.get(unit)).is_none_or(|unit| unit.model.is_none()))
        {
            errors.push(format!(
                "{PATH}: `fx.{id}.brings` `{unit}` must be one of `units` with a `model`, and the look needs an `aura`"
            ));
        }
        if let Some(off) = &look.without
            && (look.aura.is_none() || (file.fx.get(off)).is_none_or(|off| off.aura.is_none()))
        {
            errors.push(format!(
                "{PATH}: `fx.{id}.without` `{off}` must be a look of `fx` with an `aura`, as the look itself"
            ));
        }
    }
    for id in file.emitters.keys() {
        let used = file.fx.values().any(|look| {
            let lists = [
                look.cast.as_ref().map(|m| m.emit.as_slice()),
                look.cast.as_ref().and_then(|m| m.flash.as_deref()),
                look.projectile.as_ref().map(|m| m.emit.as_slice()),
                look.impact.as_ref().map(|m| m.emit.as_slice()),
                (look.impact.as_ref())
                    .and_then(|m| m.more.as_ref())
                    .map(|m| m.emit.as_slice()),
                look.aura.as_ref().map(|m| m.emit.as_slice()),
                look.aura.as_ref().map(|m| m.held.as_slice()),
                look.ground.as_ref().map(|m| m.emit.as_slice()),
                look.aura_end.as_ref().map(|m| m.emit.as_slice()),
                look.ground_open.as_ref().map(|m| m.emit.as_slice()),
                look.ground_end.as_ref().map(|m| m.emit.as_slice()),
                look.trail.as_ref().map(|m| m.emit.as_slice()),
                look.swing.as_ref().map(|m| m.emit.as_slice()),
                look.wake.as_ref().map(|m| m.emit.as_slice()),
            ];
            lists.into_iter().flatten().flatten().any(|name| name == id)
        }) || glows::runs(&file.glows, id);
        if !used {
            errors.push(format!(
                "{PATH}: `emitters.{id}` is run by no look of `fx` and no glow's trail"
            ));
        }
    }
}

fn check(file: &File, data: &CombatData, errors: &mut Vec<String>) {
    let limits = file.limits;
    for (name, value) in [
        ("projectiles", limits.projectiles),
        ("impacts", limits.impacts),
        ("trails", limits.trails),
        ("lightning", limits.lightning),
        ("flashes", limits.flashes),
        ("swings", limits.swings),
        ("casts", limits.casts),
        ("auras", limits.auras),
        ("auras_per_unit", limits.auras_per_unit),
        ("ground", limits.ground),
        ("fx_sprites", limits.fx_sprites),
        ("fx_meshes", limits.fx_meshes),
    ] {
        if !(1..=MAX_LIMIT).contains(&value) {
            errors.push(format!(
                "{PATH}: `limits.{name}` {value} must be 1 to {MAX_LIMIT}"
            ));
        }
    }
    if !(1..=MAX_PARTICLES).contains(&limits.particles) {
        errors.push(format!(
            "{PATH}: `limits.particles` {} must be 1 to {MAX_PARTICLES}",
            limits.particles
        ));
    }
    let body = &file.body;
    range(errors, "links.side_edge", file.links.side_edge, 0.0, 1.0);
    range(errors, "body.stature", body.stature, 1.0, 3.0);
    if !body.heights.contains_key(HUMAN) {
        errors.push(format!(
            "{PATH}: `body.heights` must have `{HUMAN}`, the height of a race without its own"
        ));
    }
    for (race, heights) in &body.heights {
        range(
            errors,
            &format!("body.heights.{race}.male"),
            heights.male,
            1.0,
            3.0,
        );
        range(
            errors,
            &format!("body.heights.{race}.female"),
            heights.female,
            1.0,
            3.0,
        );
    }
    range(errors, "body.chest", body.chest, 0.0, 3.0);
    range(errors, "body.head", body.head, 0.0, 3.0);
    let Hands {
        cast_throw,
        cast_heavy,
        cast_crush,
    } = body.hands;
    for (at, point) in [
        ("hand", body.hand),
        ("hands.cast_throw.hold", cast_throw.hold),
        ("hands.cast_throw.strike", cast_throw.strike),
        ("hands.cast_heavy.hold", cast_heavy.hold),
        ("hands.cast_heavy.strike", cast_heavy.strike),
        ("hands.cast_crush.hold", cast_crush.hold),
        ("hands.cast_crush.strike", cast_crush.strike),
    ] {
        for (axis, value) in ["right", "up", "forward"].iter().zip(point) {
            range(errors, &format!("body.{at} {axis}"), value, -3.0, 3.0);
        }
    }
    // Schools: exactly the combat data's, plus "None".
    let mut wanted: Vec<&str> = data
        .rules()
        .schools
        .iter()
        .map(|school| school.id.as_str())
        .collect();
    wanted.push(NO_SCHOOL);
    for key in &wanted {
        if !file.schools.contains_key(*key) {
            errors.push(format!(
                "{PATH}: `schools` has no entry for `{key}` (every school of the combat data, and `{NO_SCHOOL}`)"
            ));
        }
    }
    for (key, look) in &file.schools {
        if !wanted.contains(&key.as_str()) {
            errors.push(format!(
                "{PATH}: `schools.{key}` is not a school of the combat data"
            ));
        }
        for (which, swatch) in [("core", &look.core), ("glow", &look.glow)] {
            if palette::by_id(swatch).is_none() {
                errors.push(format!(
                    "{PATH}: `schools.{key}.{which}` `{swatch}` is not a swatch of docs/palette.json"
                ));
            }
        }
        if !file.vfx.contains_key(&look.fallback) {
            errors.push(format!(
                "{PATH}: `schools.{key}.fallback` `{}` is not a look of `vfx`",
                look.fallback
            ));
        }
    }
    if let Some(model) = &file.held.default {
        check_weapon(errors, "held.default", model);
    }
    weapon_tint::check_tint("held.swing", &file.held.swing, errors);
    for (name, look) in &file.weapons {
        check_weapon_look(name, look, errors);
    }
    for (key, entry) in &file.classes {
        let at = format!("classes.{key}");
        let Some(class) = data.class(key) else {
            errors.push(format!("{PATH}: `{at}` is not a class of the combat data"));
            continue;
        };
        if entry.weapon.is_none() && entry.swing.is_none() {
            errors.push(format!(
                "{PATH}: `{at}` names neither a `weapon` nor a `swing`"
            ));
        }
        if let Some(model) = &entry.weapon {
            check_weapon(errors, &format!("{at}.weapon"), model);
        }
        if let Some(model) = &entry.weapon_left {
            check_weapon(errors, &format!("{at}.weapon_left"), model);
            if entry.weapon.is_none() {
                errors.push(format!(
                    "{PATH}: `{at}.weapon_left` needs a `weapon` in the right hand"
                ));
            }
        }
        if let Some(swing) = &entry.swing {
            if !file.vfx.contains_key(swing) {
                errors.push(format!(
                    "{PATH}: `{at}.swing` `{swing}` is not a look of `vfx`"
                ));
            } else {
                let look = (swing.as_str(), file.fx.get(swing));
                weapon_tint::check_swing(key, look, &file.emitters, errors);
            }
            if class.auto_attack.weapon == Weapon::None {
                errors.push(format!(
                    "{PATH}: `{at}.swing`: class `{key}` has no weapon swings (`auto_attack.weapon` is none)"
                ));
            }
        }
    }
    for (key, entry) in &file.units {
        let at = format!("units.{key}");
        let Some(index) = data.unit_index(key) else {
            errors.push(format!("{PATH}: `{at}` is not a unit of the combat data"));
            continue;
        };
        let unit = &data.units()[index];
        if entry.model.is_none()
            && entry.swing.is_none()
            && entry.rise.is_none()
            && entry.body.is_none()
        {
            errors.push(format!(
                "{PATH}: `{at}` names none of `model`, `swing`, `rise` or `body`"
            ));
        }
        if let Some(fault) = entry.model.as_ref().and_then(UnitModel::fault) {
            errors.push(format!("{PATH}: `{at}.model`: {fault}"));
        }
        if !file.schools.contains_key(&unit.school) {
            // Reported with the schools above.
            continue;
        }
        let orders = [
            &entry.guard,
            &entry.harry,
            &entry.heel,
            &entry.guard_sign,
            &entry.harry_sign,
        ];
        if unit.companion.is_none() && orders.iter().any(|id| id.is_some()) {
            errors.push(format!(
                "{PATH}: `{at}`: only a companion takes orders by target (`guard`, `harry`, `heel`, `guard_sign`, `harry_sign`)"
            ));
        }
        for (which, id, part) in [
            ("swing", &entry.swing, "swing"),
            ("rise", &entry.rise, "impact"),
            ("body", &entry.body, "aura"),
            ("guard", &entry.guard, "aura"),
            ("harry", &entry.harry, "aura"),
            ("heel", &entry.heel, "impact"),
            ("guard_sign", &entry.guard_sign, "aura"),
            ("harry_sign", &entry.harry_sign, "aura"),
        ] {
            let Some(id) = id else {
                continue;
            };
            let Some(parts) = file.vfx.get(id) else {
                errors.push(format!(
                    "{PATH}: `{at}.{which}` `{id}` is not a look of `vfx`"
                ));
                continue;
            };
            let has = match part {
                "swing" => parts.swing.is_some() || parts.impact.is_some(),
                "impact" => parts.impact.is_some(),
                _ => parts.aura.is_some(),
            };
            if !has {
                errors.push(format!(
                    "{PATH}: `{at}.{which}` `{id}` has no `{part}` part to draw"
                ));
            }
        }
    }
    for (key, entry) in &file.anchors {
        let at = format!("anchors.{key}");
        if data.anchor_index(key).is_none() {
            errors.push(format!(
                "{PATH}: `{at}` is not an anchor of the combat data"
            ));
        }
        if !file.vfx.contains_key(&entry.look) {
            errors.push(format!(
                "{PATH}: `{at}.look` `{}` is not a look of `vfx`",
                entry.look
            ));
        }
        for (which, id) in entry.bursts() {
            let Some(id) = id else {
                continue;
            };
            if !file.fx.get(id).is_some_and(|look| look.impact.is_some()) {
                errors.push(format!(
                    "{PATH}: `{at}.{which}` `{id}` is not a look of `fx` with an `impact`"
                ));
            }
        }
    }
    for (key, id) in &file.procs {
        let at = format!("procs.{key}");
        let Some(spell) = data.spell_id(key) else {
            errors.push(format!(
                "{PATH}: `{at}` is not an ability of the combat data"
            ));
            continue;
        };
        let reaches_other = spell.spell().effects.iter().any(|effect| {
            matches!(
                effect,
                arena_sim::spells::SpellEffect::Proc { rule, .. }
                    if rule.to == arena_sim::data::ProcRecipient::Other
            )
        });
        if !reaches_other {
            errors.push(format!(
                "{PATH}: `{at}`: ability `{key}` has no proc reaching the unit that sets it off (`to = \"Other\"`)"
            ));
        }
        match file.vfx.get(id) {
            None => errors.push(format!("{PATH}: `{at}` `{id}` is not a look of `vfx`")),
            Some(parts) if parts.aura.is_none() => {
                errors.push(format!("{PATH}: `{at}` `{id}` has no `aura` part to draw"))
            }
            Some(_) => {}
        }
    }
    if let Some(id) = &file.costs.health {
        match file.vfx.get(id) {
            None => errors.push(format!(
                "{PATH}: `costs.health` `{id}` is not a look of `vfx`"
            )),
            Some(parts) if parts.impact.is_none() => errors.push(format!(
                "{PATH}: `costs.health` `{id}` has no `impact` part to draw"
            )),
            Some(_) => {}
        }
    }
    if let Some(id) = &file.tempo.beat {
        match file.vfx.get(id) {
            None => errors.push(format!(
                "{PATH}: `tempo.beat` `{id}` is not a look of `vfx`"
            )),
            Some(parts) if parts.aura.is_none() => errors.push(format!(
                "{PATH}: `tempo.beat` `{id}` has no `aura` part to draw"
            )),
            Some(_) => {}
        }
    }
    for (id, parts) in &file.vfx {
        if !file.fx.contains_key(id) && !arena_sim::data::is_vfx_id(id) {
            errors.push(format!(
                "{PATH}: `vfx.{id}`: a look's id is lowercase letters and digits in words joined by single hyphens, at most {} characters",
                arena_sim::data::MAX_VFX_ID_CHARS
            ));
        }
        // A new-form look's parts are placeholders, checked as `fx`.
        if !file.fx.contains_key(id) {
            check_parts(&format!("vfx.{id}"), parts, errors);
        }
    }
    // Every `vfx_id` an ability names is a look here.
    for spell in spells(data) {
        let ability = data.ability(spell);
        if let Some(id) = ability.vfx_id.as_deref()
            && !file.vfx.contains_key(id)
        {
            errors.push(format!(
                "{PATH}: ability `{}` names `vfx_id` `{id}`, which is not a look of `vfx`",
                ability.id
            ));
        }
        // Only an instant has nothing to show while it is cast.
        if ability.cast_time_ms > 0
            && let Some(id) = ability.vfx_id.as_deref()
            && let Some(cast) = file.fx.get(id).and_then(|look| look.cast.as_ref())
            && cast.emit.is_empty()
        {
            errors.push(format!(
                "{PATH}: `fx.{id}.cast` needs `emit`: `{}` takes {} ms to cast",
                ability.id, ability.cast_time_ms
            ));
        }
    }
    for (id, look) in &file.fx {
        fx_data::check_marks(id, look, data, errors);
    }
}

/// Checks `[weapons.<name>]`.
fn check_weapon_look(name: &str, look: &WeaponLook, errors: &mut Vec<String>) {
    if let Some(pose) = &look.back {
        let at = format!("weapons.{name}.back");
        // Past 180: head up, as a staff is worn.
        range(errors, &at, pose.tilt, -90.0, 270.0);
        for (value, most) in [(pose.lean, 45.0), (pose.roll, 180.0)] {
            range(errors, &at, value, -most, most);
        }
        for value in pose.grip {
            range(errors, &at, value, -0.6, 0.6);
        }
    }
    if let Some(carried) = &look.carry {
        let at = format!("weapons.{name}.carry");
        for (value, least, most) in carried.bounds() {
            range(errors, &at, value, least, most);
        }
    }
    if look.glow.whole && !look.carved {
        errors.push(format!(
            "{PATH}: `weapons.{name}.glow.whole` needs `carved` and a map of all of it"
        ));
    }
    for value in look.glow.vent.iter().flatten().flatten() {
        range(
            errors,
            &format!("weapons.{name}.glow.vent"),
            *value,
            -2.0,
            2.0,
        );
    }
    range(
        errors,
        &format!("weapons.{name}.glow.clear"),
        look.glow.clear,
        0.0,
        0.5,
    );
    if let Some(tint) = &look.swing {
        weapon_tint::check_tint(&format!("weapons.{name}.swing"), tint, errors);
    }
}

/// A weapon model's path: a GLB under the served `weapons/` folder.
fn check_weapon(errors: &mut Vec<String>, at: &str, model: &str) {
    let name = model.strip_prefix(WEAPON_DIR).unwrap_or("");
    let ok = name
        .strip_suffix(".glb")
        .is_some_and(arena_sim::data::is_vfx_id);
    if !ok {
        errors.push(format!(
            "{PATH}: `{at}` `{model}` must be `{WEAPON_DIR}<name>.glb`, its name lowercase words joined by hyphens"
        ));
    }
}

fn range(errors: &mut Vec<String>, at: &str, value: f32, min: f32, max: f32) {
    if !(value.is_finite() && (min..=max).contains(&value)) {
        errors.push(format!("{PATH}: `{at}` {value} must be {min} to {max}"));
    }
}

fn positive(errors: &mut Vec<String>, at: &str, value: f32, max: f32) {
    if !(value.is_finite() && value > 0.0 && value <= max) {
        errors.push(format!(
            "{PATH}: `{at}` {value} must be above 0 and at most {max}"
        ));
    }
}

fn count(errors: &mut Vec<String>, at: &str, value: u32, min: u32, max: u32) {
    if !(min..=max).contains(&value) {
        errors.push(format!("{PATH}: `{at}` {value} must be {min} to {max}"));
    }
}

fn check_parts(at: &str, parts: &Parts, errors: &mut Vec<String>) {
    if parts.draws_nothing() {
        errors.push(format!("{PATH}: `{at}` has no parts"));
    }
    if let Some(tint) = &parts.tint {
        for (which, swatch) in [("core", &tint.core), ("glow", &tint.glow)] {
            if palette::by_id(swatch).is_none() {
                errors.push(format!(
                    "{PATH}: `{at}.tint.{which}` `{swatch}` is not a swatch of docs/palette.json"
                ));
            }
        }
    }
    if let Some(swing) = parts.swing {
        range(
            errors,
            &format!("{at}.swing.arc"),
            swing.arc,
            10.0,
            MAX_DEGREES,
        );
        positive(
            errors,
            &format!("{at}.swing.radius"),
            swing.radius,
            MAX_SIZE,
        );
        positive(errors, &format!("{at}.swing.width"), swing.width, MAX_SIZE);
        range(
            errors,
            &format!("{at}.swing.height"),
            swing.height,
            0.0,
            MAX_SIZE,
        );
        range(
            errors,
            &format!("{at}.swing.tilt"),
            swing.tilt,
            -180.0,
            180.0,
        );
        count(
            errors,
            &format!("{at}.swing.duration_ms"),
            swing.duration_ms,
            1,
            MAX_MS,
        );
        range(
            errors,
            &format!("{at}.swing.spin"),
            swing.spin,
            -MAX_RATE,
            MAX_RATE,
        );
        positive(
            errors,
            &format!("{at}.swing.brightness"),
            swing.brightness,
            MAX_BRIGHTNESS,
        );
    }
    if parts.projectile.is_some() && parts.beam.is_some() {
        errors.push(format!(
            "{PATH}: `{at}` has both a `projectile` and a `beam`; a hit draws one"
        ));
    }
    if let Some(cast) = parts.cast {
        positive(errors, &format!("{at}.cast.size"), cast.size, MAX_SIZE);
        range(
            errors,
            &format!("{at}.cast.pulse_hz"),
            cast.pulse_hz,
            0.0,
            MAX_RATE,
        );
        count(
            errors,
            &format!("{at}.cast.flash_ms"),
            cast.flash_ms,
            1,
            MAX_MS,
        );
        positive(
            errors,
            &format!("{at}.cast.brightness"),
            cast.brightness,
            MAX_BRIGHTNESS,
        );
    }
    if let Some(p) = parts.projectile {
        positive(errors, &format!("{at}.projectile.size"), p.size, MAX_SIZE);
        positive(
            errors,
            &format!("{at}.projectile.speed"),
            p.speed,
            MAX_SPEED,
        );
        count(
            errors,
            &format!("{at}.projectile.max_flight_ms"),
            p.max_flight_ms,
            1,
            MAX_MS,
        );
        range(
            errors,
            &format!("{at}.projectile.arc"),
            p.arc,
            0.0,
            MAX_SIZE,
        );
        range(
            errors,
            &format!("{at}.projectile.tail"),
            p.tail,
            0.0,
            MAX_SIZE,
        );
        positive(
            errors,
            &format!("{at}.projectile.brightness"),
            p.brightness,
            MAX_BRIGHTNESS,
        );
    }
    if let Some(impact) = parts.impact {
        count(
            errors,
            &format!("{at}.impact.shards"),
            impact.shards,
            0,
            MAX_SHARDS,
        );
        positive(errors, &format!("{at}.impact.size"), impact.size, MAX_SIZE);
        count(
            errors,
            &format!("{at}.impact.duration_ms"),
            impact.duration_ms,
            1,
            MAX_MS,
        );
        range(
            errors,
            &format!("{at}.impact.periodic"),
            impact.periodic,
            0.0,
            1.0,
        );
        positive(
            errors,
            &format!("{at}.impact.brightness"),
            impact.brightness,
            MAX_BRIGHTNESS,
        );
    }
    if let Some(aura) = parts.aura {
        count(
            errors,
            &format!("{at}.aura.motes"),
            aura.motes,
            1,
            MAX_MOTES,
        );
        positive(errors, &format!("{at}.aura.radius"), aura.radius, MAX_SIZE);
        range(
            errors,
            &format!("{at}.aura.height"),
            aura.height,
            0.0,
            MAX_SIZE,
        );
        positive(errors, &format!("{at}.aura.size"), aura.size, MAX_SIZE);
        range(
            errors,
            &format!("{at}.aura.spin"),
            aura.spin,
            -MAX_RATE,
            MAX_RATE,
        );
        range(errors, &format!("{at}.aura.bob"), aura.bob, 0.0, MAX_SIZE);
        positive(
            errors,
            &format!("{at}.aura.brightness"),
            aura.brightness,
            MAX_BRIGHTNESS,
        );
    }
    if let Some(ground) = parts.ground {
        count(
            errors,
            &format!("{at}.ground.points"),
            ground.points,
            3,
            MAX_POINTS,
        );
        positive(errors, &format!("{at}.ground.size"), ground.size, 1.0);
        positive(errors, &format!("{at}.ground.width"), ground.width, 1.0);
        range(
            errors,
            &format!("{at}.ground.spin"),
            ground.spin,
            -MAX_RATE,
            MAX_RATE,
        );
        for (phase, value) in ["telegraph", "warning", "zone"].iter().zip(ground.phases) {
            range(
                errors,
                &format!("{at}.ground.phases {phase}"),
                value,
                0.0,
                2.0,
            );
        }
        positive(
            errors,
            &format!("{at}.ground.brightness"),
            ground.brightness,
            MAX_BRIGHTNESS,
        );
    }
    if let Some(trail) = parts.trail {
        positive(errors, &format!("{at}.trail.width"), trail.width, MAX_SIZE);
        count(
            errors,
            &format!("{at}.trail.duration_ms"),
            trail.duration_ms,
            1,
            MAX_MS,
        );
        range(
            errors,
            &format!("{at}.trail.height"),
            trail.height,
            0.0,
            MAX_SIZE,
        );
        positive(
            errors,
            &format!("{at}.trail.brightness"),
            trail.brightness,
            MAX_BRIGHTNESS,
        );
    }
}
