//! The second-generation look schema (ADR 0130): `[fx.<id>]` looks made of
//! moments that run named `[emitters.<id>]` (particles, sprites and mesh
//! effects), and `[fx_assets]`, the painted texture layers and effect
//! shapes they draw with. Parsed with the rest of the registry
//! ([`super::registry`]), checked here (every problem listed), and resolved
//! into the compact, copyable forms the particle system reads every frame
//! ([`Emitter`], [`Moments`]).
use std::collections::BTreeMap;

use arena_sim::spells::SpellId;
use bevy::math::Vec3;
use serde::Deserialize;

use super::fx::chain::{self, Chain, ChainFile};
use super::registry::{
    AuraPart, CastPart, ClipName, GroundPart, ImpactPart, Launch, PATH, Parts, ProjectilePart,
    ProjectileShape, SwingPart, TrailPart,
};
use crate::palette;

/// Bounds the new form's numbers are checked against.
const MAX_SIZE: f32 = 12.0;
/// A ribbon's longest, past any spell's reach.
const MAX_LENGTH: f32 = 60.0;
/// A light's longest range.
const MAX_REACH: f32 = 20.0;
/// Longer than this a frozen character reads as a stutter.
const MAX_HIT_PAUSE_MS: u32 = 120;
const MAX_SPEED: f32 = 200.0;
const MAX_MS: u32 = 5_000;
const MAX_LIFE: f32 = 5.0;
const MAX_RATE: f32 = 400.0;
const MAX_BURST: u32 = 128;
const MAX_BRIGHTNESS: f32 = 16.0;
pub(crate) const MAX_EMITTERS: usize = 16;
/// Longest opening or ending (ms), and the latest anything of an ending
/// may still be seen: it must never look like a ward or an area that is
/// gone.
const MAX_EDGE_MS: u32 = 1_200;
/// Most flipbook sheets: each 2048 px one is 22 MB on the GPU.
const MAX_SHEETS: usize = 12;
/// Keys a curve may have.
pub(crate) const MAX_KEYS: usize = 4;
/// The shader's scrolling noise: always the texture array's first layer.
pub(crate) const NOISE_LAYER: &str = "noise";

/// `[fx_assets]`: where the painted sprite layers and the effect shapes are
/// served from, and the layers' names in order.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct FxAssets {
    /// A served PNG: the layers stacked vertically, each `layer_size` square.
    pub texture: String,
    pub layer_size: u32,
    pub layers: Vec<String>,
    /// A served GLB holding one mesh per [`ShapeName`].
    pub shapes: String,
    /// A served PNG of flipbook sheets stacked vertically, each
    /// `sheet_size` square and cut into the cells its entry of
    /// `sheet_layers` says; linear data: red is heat, green the erosion
    /// map, blue the light on a painted element, alpha its coverage. All
    /// three together, or none.
    #[serde(default)]
    pub sheets: Option<String>,
    #[serde(default)]
    pub sheet_size: u32,
    #[serde(default)]
    pub sheet_layers: Vec<Sheet>,
}

/// One flipbook sheet: its name, and its cells a side (4 or 8), read left
/// to right, then top to bottom.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Sheet {
    pub name: String,
    pub grid: u32,
}

impl FxAssets {
    /// The sheet called `name`, by its number.
    fn sheet(&self, name: &str) -> Option<(u16, &Sheet)> {
        self.sheet_layers
            .iter()
            .position(|sheet| sheet.name == name)
            .map(|i| (i as u16, &self.sheet_layers[i]))
    }
}

/// What a look is for, kept apart by the lab and the tests.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Role {
    Damage,
    Control,
    Defensive,
    Mobility,
    Utility,
}

/// A look in the new form, as written.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct FxLook {
    pub role: Role,
    #[serde(default)]
    pub tint: Option<FxTint>,
    #[serde(default)]
    pub clip: Option<ClipName>,
    #[serde(default)]
    pub cast: Option<CastMoment>,
    #[serde(default)]
    pub projectile: Option<ProjectileMoment>,
    #[serde(default)]
    pub impact: Option<ImpactMoment>,
    #[serde(default)]
    pub aura: Option<AuraMoment>,
    /// Once as an aura with this look ends on a unit that lives and is
    /// shown ([`super::edges`]).
    #[serde(default)]
    pub aura_end: Option<BurstMoment>,
    #[serde(default)]
    pub ground: Option<GroundMoment>,
    /// Once as a ground area begins to act as a zone, in place of `ground`
    /// while it plays; and once as an area ends.
    #[serde(default)]
    pub ground_open: Option<BurstMoment>,
    #[serde(default)]
    pub ground_end: Option<BurstMoment>,
    /// Of a wall its spell raises (ADR 0232), along its line: as it comes up,
    /// each time it shows more damage, and as it falls. With a `wall_rise`
    /// the wall is drawn as the wall of bone (`bone_wall`).
    #[serde(default)]
    pub wall_rise: Option<BurstMoment>,
    #[serde(default)]
    pub wall_hurt: Option<BurstMoment>,
    #[serde(default)]
    pub wall_fall: Option<BurstMoment>,
    #[serde(default)]
    pub trail: Option<TrailMoment>,
    #[serde(default)]
    pub swing: Option<SwingMoment>,
    #[serde(default)]
    pub wake: Option<WakeMoment>,
    /// How the rules' ground decal of an area the look's spell lays is
    /// drawn (`ground_areas`): the side's ring and fill, or its outline
    /// alone.
    #[serde(default)]
    pub decal: DecalStyle,
    /// How a link the look's spell lays is drawn between its bearer and
    /// its caster (`bond_tether`): the side's plain line, none, or a line of
    /// blood.
    #[serde(default)]
    pub tether: TetherStyle,
    /// Hardened blood (or any second skin) drawn on the bearer's own body
    /// while its `aura` lasts ([`super::skin`], ADR 0171).
    #[serde(default)]
    pub skin: Option<SkinFile>,
    /// The look of an aura the same cast lays beside its own, which this
    /// one already tells (Hollow Rend's wound says Gloomscar's): that one
    /// is drawn neither landing with it nor while both last.
    #[serde(default)]
    pub covers: Option<String>,
    /// A body its aura brings along (a unit of the `units` table with a
    /// `model`): drawn beside the bearer for as long as the aura lasts,
    /// clawing at it with each of its blows (`unit_body::brought`). No unit
    /// of the rules.
    #[serde(default)]
    pub brings: Option<String>,
    /// For a stance (one spell puts it on and takes it off): its `impact`
    /// is drawn on its caster as it is put on, and that of the look named
    /// here as the same spell takes it off. Nothing else that ends it does.
    #[serde(default)]
    pub off: Option<String>,
    /// Candles on its bearer's shoulders while its `aura` lasts, burning
    /// down as its time runs out ([`super::candles`]).
    #[serde(default)]
    pub candles: Option<CandlesFile>,
    /// Tongues of flame off the body of a bearer of its `skin`
    /// ([`super::flames`]).
    #[serde(default)]
    pub flames: Option<FlamesFile>,
}

/// `candles = { left = [[out, forward, tall, thick], ...], right = [...],
/// stub = 0.2 }`: each shoulder's, in metres on a body in its rest pose: out
/// and forward from where the upper arm begins (moved a little, to where
/// what is worn there is level), how tall and how thick; and the share of its
/// height a candle has left as its time is up.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct CandlesFile {
    pub left: Vec<[f32; 4]>,
    pub right: Vec<[f32; 4]>,
    pub stub: f32,
}

/// Most candles on one shoulder.
const MAX_CANDLES: usize = 4;

/// `decal`: how the rules' ground decal of an area is drawn (ADR 0102).
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum DecalStyle {
    /// The side's ring and its translucent fill, as every area is drawn.
    #[default]
    Full,
    /// No fill in any phase: a telegraph's and a warning's ring as ever, a
    /// zone's a thin, soft line of the side's colour, so the look's own
    /// pool fills the circle.
    Outline,
    /// No ring for anybody: a slight red tint on the floor, fading out at
    /// the edge, under an enemy's area, and nothing under an ally's.
    Tint,
}

/// `tether`: how a link is drawn between its bearer and its caster (ADR
/// 0113).
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TetherStyle {
    /// Nothing: the look's own aura shows the link (Communion of Blood).
    Hidden,
    /// The thin side-coloured line, every link's placeholder.
    #[default]
    Line,
    /// A dark, wet strand of blood, sagging and wavering, slow crimson
    /// pulses running along it from the caster to the bearer.
    Blood,
}

/// Up to three palette swatches: a hot `core`, a body `glow` and an
/// `accent` (the glow when absent).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct FxTint {
    pub core: String,
    pub glow: String,
    #[serde(default)]
    pub accent: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct AuraMoment {
    pub emit: Vec<String>,
    /// Whether its bearer's animation stands where the aura found it, for
    /// one that stops a body dead (a stun).
    #[serde(default)]
    pub still: bool,
    /// Drawn beside `emit` only while it holds its bearer: for a spell that
    /// roots and then slows, whose two auras share this look.
    #[serde(default)]
    pub held: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct CastMoment {
    /// While a timed cast or channel runs; an instant spell, which has no
    /// such while, may leave it out and name only its `flash`.
    #[serde(default)]
    pub emit: Vec<String>,
    /// Once as the cast is released: an instant one (`emit` when absent),
    /// or a timed one's completion (nothing when absent).
    #[serde(default)]
    pub flash: Option<Vec<String>>,
    pub flash_ms: u32,
    /// How hard the view shakes as the cast is released (an instant one's
    /// flash, a timed one's completion), 0 to 1.
    #[serde(default)]
    pub shake: f32,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProjectileMoment {
    pub emit: Vec<String>,
    pub speed: f32,
    pub max_flight_ms: u32,
    #[serde(default)]
    pub arc: f32,
    #[serde(default)]
    pub returns: bool,
    /// Degrees it comes in from the caster's right by, low over the floor to
    /// the target's ankles, instead of flying at its chest.
    #[serde(default)]
    pub sweep: f32,
    /// Where it leaves from: `"hand"` (the body's fixed point, the
    /// default) or `"palm"` (the caster's real palm as it lets go).
    #[serde(default)]
    pub from: Launch,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct ImpactMoment {
    pub emit: Vec<String>,
    pub duration_ms: u32,
    #[serde(default)]
    pub periodic: f32,
    /// How hard the view shakes as it lands, 0 to 1 (a pulse over time by
    /// its `periodic` share of it).
    #[serde(default)]
    pub shake: f32,
    /// How long a direct blow freezes the struck character's animation and
    /// its caster's, in milliseconds. Their animation alone: they move,
    /// cast and turn as ever.
    #[serde(default)]
    pub hit_pause_ms: u32,
    /// What a direct blow draws beside `emit` when it did more than it
    /// always does.
    #[serde(default)]
    pub more: Option<MoreMoment>,
    /// The wound or burn a direct blow leaves on the struck body itself for
    /// the moment's length: a skin of the `wound` pattern, on the side the
    /// blow came from. It turns and bends with the body, whoever looks.
    #[serde(default)]
    pub mark: Option<SkinFile>,
}

/// `impact = { more = { when = "stunned", emit = [...], shake = 0.3 } }`:
/// drawn only on a blow that found what it says (ADR 0219).
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct MoreMoment {
    pub when: When,
    pub emit: Vec<String>,
    /// How hard the view shakes in place of the impact's own `shake`.
    #[serde(default)]
    pub shake: f32,
}

/// What a blow found on the one it struck.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum When {
    /// It was stunned (Crowd-Pleaser's heavier blow).
    Stunned,
    /// An absorb shield of its broke with the blow (Guardbreaker).
    ShieldBroken,
    /// The blow stopped its cast (Pommel Crack).
    Interrupted,
    /// Its aura came to its end and struck (Knell's toll): not the blow
    /// that laid it.
    Tolled,
    /// The blow made an aura of its caster's there hurt once more right
    /// away (Marrow Shard on Soulwither).
    Echoed,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct GroundMoment {
    pub emit: Vec<String>,
    /// Brightness by phase: telegraph, warning, zone.
    pub phases: [f32; 3],
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct TrailMoment {
    pub emit: Vec<String>,
    pub duration_ms: u32,
    #[serde(default = "one")]
    pub height: f32,
    /// Where on the target its chain takes hold ([`super::tow`]): the
    /// chest unless given, the head, the feet or the palm (its weapon
    /// hand's).
    #[serde(default)]
    pub to: At,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct SwingMoment {
    pub emit: Vec<String>,
    pub duration_ms: u32,
}

/// What a class's weapon swing leaves behind its blade while it cuts (ADR
/// 0142): ribbons with no `arc`, drawn across the blade. There `offset`'s
/// second number moves one along the blade from its tip, `tip` is the length
/// of the point it begins in, and its curves run back in time over `life`.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct WakeMoment {
    pub emit: Vec<String>,
    /// Where the blade begins and ends, in metres up the weapon's model.
    pub blade: [f32; 2],
}

/// A one-off moment of a lasting look: its opening or its ending.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct BurstMoment {
    pub emit: Vec<String>,
    pub duration_ms: u32,
}

const fn one() -> f32 {
    1.0
}

/// An emitter's kind.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kind {
    Particles,
    Sprite,
    Mesh,
    /// A smooth strip facing the camera, along its moment's line (a
    /// flight's from its head back, a blow's, a streak's) or, with an
    /// `arc`, swept round its point.
    Ribbon,
    /// Iron links along its moment's line or, with an `arc`, wrapped round
    /// its point ([`super::fx::chain`]); `size` is a link's length.
    Chain,
    /// A point light on what stands round it, with no shadows: `size` its
    /// range in metres, `brightness` its intensity (1 is about
    /// two thirds of the arena's sun at 4 m). Draws nothing itself.
    Light,
}

/// What a ribbon is painted with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Paint {
    /// Its sprite.
    #[default]
    Sprite,
    /// Streaks along it, torn open where it dissolves (`fx.wesl`'s `torn`).
    Torn,
    /// Sea water (`fx.wesl`'s `water`, [`super::fx::sea`], ADR 0225): a dark
    /// body lit by the sky, `lip` of it foam. On a mesh, or on a ribbon,
    /// which is then a round rope of it.
    Water,
    /// Mother-of-pearl (`fx.wesl`'s `nacre`, [`super::fx::nacre`]): `color`
    /// turning to a dull `hot` with the light, on the mesh `valves`.
    Nacre,
    /// A picture in its own colours on a solid mesh (`fx.wesl`'s `picture`):
    /// its sprite is a layer of them, `color` what they are multiplied by
    /// (`"white"`: nothing) and `hot` what its shining parts shine with.
    Picture,
}

/// How an element blends: added light, painted over (smoke), or bending
/// what is behind it.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Blend {
    #[default]
    Add,
    Alpha,
    /// Bends the scene behind it (the ground, the units: not other effects)
    /// by its noise times `distort`, like hot air or glass; `brightness` (0
    /// unless given) tints that toward `color`, and `edge` lights its rim
    /// in `hot`. On WebGL2, a faint added sprite instead.
    Warp,
}

/// Where on its moment an element sits.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum At {
    /// The moment's own point: the hand for a cast, the head of a
    /// projectile, the chest for an impact, the feet for an aura or a
    /// swing, the centre of a ground area, the end of a line.
    #[default]
    Origin,
    /// A fixed point of the body: `[body].hand`, or the clip's
    /// `[body.hands]` point (ADR 0134). It stays where it is written while
    /// the gesture moves the real hand.
    Hand,
    /// The caster's real palm, this frame: it follows the hand bone of the
    /// hand its look's clip casts with (the left for `cast`, the right for
    /// `cast_throw`, between the two for `cast_heavy` and `cast_crush`),
    /// so `offset = [0.0, 0.0, 0.1]` is a hand-width in front of the palm.
    /// Only on a cast (`cast.emit`, `cast.flash`); a body without bones
    /// (a summon, a stand-in) has its `hand` here.
    Palm,
    /// The foot and the wick of each candle of the look's `candles`, this
    /// frame: the emitter runs once a candle. Sizes there are in the
    /// candle's own thickness, a mesh stands as the candle does (at the
    /// wick, as its flame does), and one that `fit`s is as tall as it is.
    /// Only in `aura.emit` and `aura_end`.
    Candle,
    Wick,
    Chest,
    Head,
    Feet,
    /// The start and the end of the moment's line (a flight, a streak; while
    /// a cast fills, from the hand to its target's chest, and nothing at
    /// `to` when that target is not shown).
    From,
    To,
}

/// Whether particles stay where they were born or follow their anchor.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Space {
    #[default]
    World,
    Local,
}

/// Where particles are born about their point.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Spawn {
    #[default]
    Point,
    /// Anywhere inside a ball of `radius`.
    Sphere,
    /// On a level circle of `radius`.
    Ring,
    /// Anywhere on a level disc of `radius`.
    Disc,
    /// At the point, heading within `cone` degrees of the direction.
    Cone,
    /// Anywhere along the moment's line.
    Line,
}

/// Which way particles set off.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Direction {
    /// Away from the point (from the centre of the spawn shape).
    #[default]
    Out,
    /// Toward it: drawn in (a gathering cast).
    In,
    Up,
    Down,
    /// The moment's forward: a flight's heading, a unit's facing.
    Forward,
    Back,
    /// Along the moment's line, from its start to its end.
    Path,
    /// Any way at all.
    Random,
}

/// How a quad faces.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Align {
    /// The camera, turned by its spin.
    #[default]
    Camera,
    /// The camera, its sprite's top up: no spin, no turn of its own (a rip
    /// standing at the hands).
    Upright,
    /// Stretched along its motion on screen (sparks).
    Velocity,
    /// Lying on the floor.
    Ground,
    /// Lying on the floor, the picture's length the way it moves (a furrow).
    /// Particles only.
    Along,
    /// Lying on the floor along its moment's line, from its start to its
    /// end, `size` wide (a scar under a lance). Sprites only.
    Path,
}

/// What a curve runs over.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Over {
    #[default]
    Life,
    /// A cast's progress (the `cast` moment only).
    Progress,
}

/// How a mesh effect is turned.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Orient {
    /// Upright in the world, its forward the moment's.
    #[default]
    Up,
    /// Its +Y along the moment's line, from start to end, stretched to it.
    Path,
    /// Facing the camera.
    Camera,
}

/// The effect shapes of `assets/vfx/shapes.glb` (scripts/vfx).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ShapeName {
    Crescent,
    Swirl,
    Ring,
    Cone,
    Beam,
    Seam,
    Shell,
    Pane,
    Dome,
    // Broken glass and stone, flat facets for `facet` to light.
    Gap,
    GapRim,
    Crystal,
    Blade,
    Splinters,
    Chunk,
    BrokenRing,
    BrokenDome,
    // Stones with their light baked in the `rubble` layer, what runs from
    // a chest to the floor, and a sheet on the floor that turns with its unit.
    RockA,
    RockB,
    RockC,
    RockD,
    Pour,
    Mat,
    // Three sheets crossed along one line (the emitter's right, turned by
    // its `tilt`): the flash of an edge, a line from every side.
    Cut,
    // Two upright sheets crossed at a right angle, the first across the
    // moment's forward: a rip in the air. A sliver of glass about its own
    // middle, and teeth of glass set round a ball, pointing in.
    Rift,
    Sliver,
    Maw,
    // A slab of iron with a torn top and a slanted foot, a dagger along its
    // right, and small stones scattered in a ball (ADR 0221).
    Slab,
    Dagger,
    Grit,
    // Wide tongues that stand round a body, and a ring of low ones.
    Licks,
    Surge,
    // Dead things (ADR 0226): a withered hand on its forearm, five of them
    // closing on what stands in the middle, a long bone, a rib cage open in
    // front, a coffin nail and strips of torn cloth that hang round a body.
    Hand,
    Grasp,
    Bone,
    Ribs,
    Nail,
    Splinter,
    Shroud,
    Wrap,
    Mantle,
    Clutch,
    Casket,
    Crown,
    Mire,
    // The emblems of the two stances (ADR 0221): reliefs of two pictures,
    // with a front on both sides. A grave candle, the wax set round its
    // foot, and its flame.
    EmblemEye,
    EmblemShield,
    Candle,
    CandleWax,
    Flame,
    // Water, and the bell it drowned, made by `super::fx::sea` and not in the
    // file: a breaking wave 1 across and 1 high that rolls forward, water
    // standing round a body, shallow water on the floor, water turning into a
    // hole, a bell with its mouth down.
    Breaker,
    Splash,
    Pool,
    Eddy,
    Bell,
    Gouts,
    Curl,
    // Open round a body: streams that climb it, a bank before one side of it,
    // a mound welling up, tongues breaking up off it.
    Lee,
    Boil,
    // Shells over a body's upper half.
    Valves,
}

impl ShapeName {
    pub(crate) const ALL: [Self; 60] = [
        Self::Crescent,
        Self::Swirl,
        Self::Ring,
        Self::Cone,
        Self::Beam,
        Self::Seam,
        Self::Shell,
        Self::Pane,
        Self::Dome,
        Self::Gap,
        Self::GapRim,
        Self::Crystal,
        Self::Blade,
        Self::Splinters,
        Self::Chunk,
        Self::BrokenRing,
        Self::BrokenDome,
        Self::RockA,
        Self::RockB,
        Self::RockC,
        Self::RockD,
        Self::Pour,
        Self::Mat,
        Self::Cut,
        Self::Rift,
        Self::Sliver,
        Self::Maw,
        Self::Slab,
        Self::Dagger,
        Self::Grit,
        Self::Licks,
        Self::Surge,
        Self::Hand,
        Self::Grasp,
        Self::Bone,
        Self::Ribs,
        Self::Nail,
        Self::Splinter,
        Self::Shroud,
        Self::Wrap,
        Self::Mantle,
        Self::Clutch,
        Self::Casket,
        Self::Crown,
        Self::Mire,
        Self::EmblemEye,
        Self::EmblemShield,
        Self::Candle,
        Self::CandleWax,
        Self::Flame,
        Self::Breaker,
        Self::Splash,
        Self::Pool,
        Self::Eddy,
        Self::Bell,
        Self::Gouts,
        Self::Curl,
        Self::Lee,
        Self::Boil,
        Self::Valves,
    ];

    /// Its mesh's name in the GLB.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Crescent => "crescent",
            Self::Swirl => "swirl",
            Self::Ring => "ring",
            Self::Cone => "cone",
            Self::Beam => "beam",
            Self::Seam => "seam",
            Self::Shell => "shell",
            Self::Pane => "pane",
            Self::Dome => "dome",
            Self::Gap => "gap",
            Self::GapRim => "gap_rim",
            Self::Crystal => "crystal",
            Self::Blade => "blade",
            Self::Splinters => "splinters",
            Self::Chunk => "chunk",
            Self::BrokenRing => "broken_ring",
            Self::BrokenDome => "broken_dome",
            Self::RockA => "rock_a",
            Self::RockB => "rock_b",
            Self::RockC => "rock_c",
            Self::RockD => "rock_d",
            Self::Pour => "pour",
            Self::Mat => "mat",
            Self::Cut => "cut",
            Self::Rift => "rift",
            Self::Sliver => "sliver",
            Self::Maw => "maw",
            Self::Slab => "slab",
            Self::Dagger => "dagger",
            Self::Grit => "grit",
            Self::Licks => "licks",
            Self::Surge => "surge",
            Self::Hand => "hand",
            Self::Grasp => "grasp",
            Self::Bone => "bone",
            Self::Ribs => "ribs",
            Self::Nail => "nail",
            Self::Splinter => "splinter",
            Self::Shroud => "shroud",
            Self::Wrap => "wrap",
            Self::Mantle => "mantle",
            Self::Clutch => "clutch",
            Self::Casket => "casket",
            Self::Crown => "crown",
            Self::Mire => "mire",
            Self::EmblemEye => "emblem_eye",
            Self::EmblemShield => "emblem_shield",
            Self::Candle => "candle",
            Self::CandleWax => "candle_wax",
            Self::Flame => "flame",
            Self::Breaker => "breaker",
            Self::Splash => "splash",
            Self::Pool => "pool",
            Self::Eddy => "eddy",
            Self::Bell => "bell",
            Self::Gouts => "gouts",
            Self::Curl => "curl",
            Self::Lee => "lee",
            Self::Boil => "boil",
            Self::Valves => "valves",
        }
    }

    pub(crate) const fn index(self) -> usize {
        self as usize
    }
}

/// An emitter as written: every field but `kind`, `sprite` and `size` has
/// a default.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct EmitterFile {
    pub kind: Kind,
    /// A layer of `fx_assets.layers`, or a sheet of `sheet_layers`; a light
    /// has none.
    #[serde(default)]
    pub sprite: String,
    #[serde(default)]
    pub blend: Blend,
    #[serde(default)]
    pub at: At,
    /// Metres right, up and forward of the point, in its frame.
    #[serde(default)]
    pub offset: [f32; 3],
    #[serde(default)]
    pub space: Space,
    #[serde(default)]
    pub shape: Spawn,
    #[serde(default)]
    pub radius: f32,
    /// Degrees from the direction (`shape = "cone"`).
    #[serde(default = "cone")]
    pub cone: f32,
    #[serde(default)]
    pub direction: Direction,
    /// Particles a second while the moment lasts (or for `emit_ms`).
    #[serde(default)]
    pub rate: f32,
    /// Particles as a moment starts.
    #[serde(default)]
    pub burst: u32,
    /// How long a one-off moment keeps emitting at `rate`; 0 for its burst
    /// alone.
    #[serde(default)]
    pub emit_ms: u32,
    /// How long after its moment starts the emitter starts: its burst, its
    /// stream, its sprite or mesh. Only in a moment that plays once
    /// (`cast.flash`, `impact`, `swing`, `trail`); a lasting one runs on a
    /// clock with no start. A trail behind a moving unit is lasting, and
    /// ignores it.
    #[serde(default)]
    pub delay_ms: u32,
    /// Stays where its moment began instead of following its unit (a scorch
    /// mark); a particle emitter keeps starting its particles there. Only
    /// in a moment that plays once, like `delay_ms`.
    #[serde(default)]
    pub pin: bool,
    /// Seconds, from the first to the second (a sprite or a mesh loops over
    /// its life while its moment lasts).
    #[serde(default = "life")]
    pub life: [f32; 2],
    /// A mesh moves too, by the first of each: up, down, forward, back or
    /// along its line (`direction`), slowed by `drag`, pulled by `gravity`,
    /// and leaning by `spin` as it goes.
    #[serde(default)]
    pub speed: [f32; 2],
    /// m/s² downward (negative rises).
    #[serde(default)]
    pub gravity: f32,
    /// Speed lost a second, as a share.
    #[serde(default)]
    pub drag: f32,
    /// Turns a second about the point's vertical.
    #[serde(default)]
    pub swirl: f32,
    /// Radians a second, from the first to the second.
    #[serde(default)]
    pub spin: [f32; 2],
    #[serde(default)]
    pub align: Align,
    /// Seconds of motion a velocity-aligned quad is stretched by.
    #[serde(default)]
    pub stretch: f32,
    /// Flipbook cells in the layer: 1, 4 (2×2) or 16 (4×4). A sheet has
    /// its own.
    #[serde(default = "one_u32")]
    pub frames: u32,
    /// Flipbook cells a second, looping; 0 plays them once over the life.
    #[serde(default)]
    pub fps: f32,
    /// Metres across (a mesh: times its `scale`).
    pub size: Vec<f32>,
    /// ± share each particle's size differs by.
    #[serde(default)]
    pub size_jitter: f32,
    /// Body colour keys: `core`, `glow`, `accent`, `white` or a swatch.
    #[serde(default = "glow")]
    pub color: Vec<String>,
    /// The colour where the sprite is hottest.
    #[serde(default = "core")]
    pub hot: String,
    #[serde(default)]
    pub brightness: Option<Vec<f32>>,
    #[serde(default = "ones")]
    pub alpha: Vec<f32>,
    /// Erosion threshold by noise, 0 (whole) to 1 (gone).
    #[serde(default = "zeros")]
    pub dissolve: Vec<f32>,
    /// How far the noise bends the sprite.
    #[serde(default)]
    pub distort: f32,
    #[serde(default = "one")]
    pub noise_scale: f32,
    /// The noise's scroll, in its tiles a second.
    #[serde(default)]
    pub scroll: [f32; 2],
    /// Glow of the eroding edge.
    #[serde(default)]
    pub edge: f32,
    #[serde(default)]
    pub over: Over,
    /// On the ground: radius, offset and size in the area's radii.
    #[serde(default)]
    pub fit: bool,
    #[serde(default)]
    pub mesh: Option<ShapeName>,
    #[serde(default)]
    pub orient: Orient,
    #[serde(default = "unit_scale")]
    pub scale: [f32; 3],
    /// Degrees the mesh leans about its forward axis, a swept ribbon's
    /// plane is turned about it, or an `align = "upright"` sprite is rolled
    /// on the screen (counter-clockwise).
    #[serde(default)]
    pub tilt: f32,
    /// Turns a second about the mesh's up.
    #[serde(default)]
    pub turn: f32,
    /// Where in its turn the mesh starts, in turns: three panes at 0, 1/3
    /// and 2/3 stay evenly apart.
    #[serde(default)]
    pub phase: f32,
    /// The sprite's scroll over a mesh, a ribbon or an `align = "path"`
    /// sprite, in tiles a second.
    #[serde(default)]
    pub uv_scroll: [f32; 2],
    #[serde(default = "unit_tile")]
    pub uv_tile: [f32; 2],
    /// A ribbon's longest, in metres from its head; 0 for its whole line.
    #[serde(default)]
    pub length: f32,
    /// Metres a ribbon's head takes to widen from its point; 0 for a head
    /// as wide as `size` says.
    #[serde(default)]
    pub tip: f32,
    /// Metres of a ribbon (or an `align = "path"` sprite) one tile of its
    /// sprite covers, so a strand keeps
    /// its grain however long the line; 0 to spread `uv_tile` over it all.
    #[serde(default)]
    pub uv_metres: f32,
    /// How far a ribbon strays from its line, in metres at its tail (none
    /// at its head), and how fast that moves.
    #[serde(default)]
    pub wobble: f32,
    #[serde(default = "one")]
    pub wobble_speed: f32,
    /// How much further a ribbon's tail is dissolved than its head, 0 to 1
    /// (gone): a torn end. A blade's wake reads it only when `paint` is torn.
    #[serde(default)]
    pub tail_dissolve: f32,
    /// What a ribbon (or a blade's wake) is painted with: its sprite, or
    /// `"torn"`: a sheet torn into long streaks along it (its sprite is not
    /// read). Its v runs from the outer edge, a wake's tip side, inward.
    #[serde(default)]
    pub paint: Paint,
    /// A torn ribbon's streaks: more and finer above 1, 0.25 to 4.
    #[serde(default = "one")]
    pub streaks: f32,
    /// How strongly the `hot` colour lies along a torn ribbon's outer edge
    /// toward its head, 0 to 1.
    #[serde(default)]
    pub lip: f32,
    /// How far a torn ribbon has the shape of a stroke, 0 (as wide as `size`
    /// says) to 1: a pointed tail, a neck and a heavy head, never stubby.
    #[serde(default)]
    pub profile: f32,
    /// Degrees a ribbon sweeps round its point at `radius`, from the right
    /// of the moment's forward to the left (negative: left to right), its
    /// head leading over its life and its tail catching up.
    #[serde(default)]
    pub arc: f32,
    /// The layer whose red and green, a slope about a half, bend the scene
    /// behind a warp, laid over it like the noise (`noise_scale`,
    /// `scroll`); the noise itself unless given. Its coverage, lines that
    /// catch the light, glows in `hot` by `edge`.
    #[serde(default)]
    pub bend: Option<String>,
    /// How much an added element also covers what is behind it, 0 to 1, so
    /// its colour holds against a bright scene instead of washing out; its
    /// white-hot heart covers half as much. A `blend = "alpha"` one always
    /// covers in full.
    #[serde(default)]
    pub cover: f32,
    /// How much of the `hot` colour falls as light on an alpha-blended
    /// element, 0 to 1, where its sheet's blue channel is lit.
    #[serde(default)]
    pub wash: f32,
    /// How much the faces of a mesh catch the light, 0 (none: drawn flat)
    /// to 1: each turned its own way to one fixed light and the eye, so
    /// some are dark, some shine and some flash in `hot` as they turn.
    #[serde(default)]
    pub facet: f32,
    /// Whether a mesh's `dissolve` takes it face by face, each whole face
    /// lit as it goes: it breaks, where without it holes spread in it.
    #[serde(default)]
    pub crumble: bool,
    /// Whether a mesh is a closed, solid thing (a stone): its faces turned
    /// away from the eye are left out, or they would show through it.
    #[serde(default)]
    pub solid: bool,
    /// Whether a mesh of thin sheets (`licks`, `surge`) fades where the eye
    /// sees a sheet from its edge, so smoke on it never ends in a hard line.
    #[serde(default)]
    pub sheer: bool,
    /// Metres a sprite or particle stands nearer the eye than its place, on
    /// the line of sight: it covers the body it is on from every side and
    /// stays where it is on screen. Below 0 it stands behind: the fog of a
    /// blade, which is not to hide it. A mesh stays where it is, and is only
    /// drawn as if it stood there: a glow round a ball goes behind it.
    #[serde(default)]
    pub nearer: f32,
    /// How a chain hangs, and how hot it is.
    #[serde(default)]
    pub chain: Option<ChainFile>,
    /// Whether the sprite of a `shell` is laid on it as a ball is seen: its
    /// middle toward the eye, its edge at the ball's outline, the same from
    /// every side. The noise stays on the ball, so what it bends, bites and
    /// dissolves stands in the world.
    #[serde(default)]
    pub round: bool,
    /// Whether only the side of a mesh beyond its own middle shows: the far
    /// wall of what stands round a body, which never hides it.
    #[serde(default)]
    pub far: bool,
    /// How many of a mesh stand evenly round its point.
    #[serde(default = "one_u32")]
    pub copies: u32,
    /// Above 0, a ribbon is this many sheets crossed along its line, each
    /// turned a fixed way in the world, instead of one turned to the eye.
    #[serde(default)]
    pub planes: u32,
}

impl EmitterFile {
    /// Its brightness curve: 1 unless given, but 0 for a warp, whose
    /// brightness is how far it tints what it bends.
    fn brightness(&self) -> &[f32] {
        match &self.brightness {
            Some(keys) => keys,
            None if self.blend == Blend::Warp => &[0.0],
            None => &[1.0],
        }
    }
}

const fn cone() -> f32 {
    30.0
}
const fn life() -> [f32; 2] {
    [0.5, 0.5]
}
const fn one_u32() -> u32 {
    1
}
fn glow() -> Vec<String> {
    vec!["glow".into()]
}
fn core() -> String {
    "core".into()
}
fn ones() -> Vec<f32> {
    vec![1.0]
}
fn zeros() -> Vec<f32> {
    vec![0.0]
}
const fn unit_scale() -> [f32; 3] {
    [1.0; 3]
}
const fn unit_tile() -> [f32; 2] {
    [1.0; 2]
}

/// One to four keys spread evenly over 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Curve {
    keys: [f32; MAX_KEYS],
    len: u8,
}

impl Curve {
    pub(crate) fn new(values: &[f32]) -> Self {
        let mut keys = [0.0; MAX_KEYS];
        let len = values.len().clamp(1, MAX_KEYS);
        for (key, value) in keys.iter_mut().zip(values) {
            *key = *value;
        }
        if values.is_empty() {
            keys[0] = 1.0;
        }
        Self {
            keys,
            len: len as u8,
        }
    }

    /// Its value at `t` (0 to 1).
    pub(crate) fn at(&self, t: f32) -> f32 {
        let len = usize::from(self.len);
        if len == 1 {
            return self.keys[0];
        }
        let x = t.clamp(0.0, 1.0) * (len - 1) as f32;
        let i = (x.floor() as usize).min(len - 2);
        let f = x - i as f32;
        self.keys[i] + (self.keys[i + 1] - self.keys[i]) * f
    }
}

/// A colour key: one of the look's swatches, white, or a fixed swatch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Hue {
    Core,
    Glow,
    Accent,
    White,
    Fixed(Vec3),
}

impl Hue {
    /// Its linear colour in a look of `colors` (core, glow, accent).
    pub(crate) fn resolve(self, colors: &[Vec3; 3]) -> Vec3 {
        match self {
            Self::Core => colors[0],
            Self::Glow => colors[1],
            Self::Accent => colors[2],
            Self::White => Vec3::ONE,
            Self::Fixed(color) => color,
        }
    }

    fn parse(key: &str) -> Option<Self> {
        match key {
            "core" => Some(Self::Core),
            "glow" => Some(Self::Glow),
            "accent" => Some(Self::Accent),
            "white" => Some(Self::White),
            swatch => palette::by_id(swatch).map(|s| Self::Fixed(linear(s))),
        }
    }
}

/// A swatch as linear RGB.
pub(crate) fn linear(swatch: palette::Swatch) -> Vec3 {
    let c = palette::color(swatch).to_linear();
    Vec3::new(c.red, c.green, c.blue)
}

/// An emitter resolved: its layer an index, its colours keys, its curves
/// fixed arrays; `Copy`, so drawing never allocates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Emitter {
    pub kind: Kind,
    /// Its layer, or with a `grid` its sheet.
    pub layer: u16,
    /// A flipbook sheet's cells a side; 0 for a painted layer.
    pub grid: u8,
    pub blend: Blend,
    pub at: At,
    pub offset: Vec3,
    pub space: Space,
    pub shape: Spawn,
    pub radius: f32,
    pub cone: f32,
    pub direction: Direction,
    pub rate: f32,
    pub burst: u32,
    pub emit_s: f32,
    /// Seconds after a one-off moment starts that it starts.
    pub delay: f32,
    pub pin: bool,
    pub life: [f32; 2],
    pub speed: [f32; 2],
    pub gravity: f32,
    pub drag: f32,
    pub swirl: f32,
    pub spin: [f32; 2],
    pub align: Align,
    pub stretch: f32,
    pub frames: u32,
    pub fps: f32,
    pub size: Curve,
    pub size_jitter: f32,
    pub color: [Hue; MAX_KEYS],
    pub colors: u8,
    pub hot: Hue,
    pub brightness: Curve,
    pub alpha: Curve,
    pub dissolve: Curve,
    pub distort: f32,
    pub noise_scale: f32,
    pub scroll: [f32; 2],
    pub edge: f32,
    pub over: Over,
    pub fit: bool,
    pub mesh: Option<ShapeName>,
    pub orient: Orient,
    pub scale: Vec3,
    pub tilt: f32,
    pub turn: f32,
    pub phase: f32,
    pub uv_scroll: [f32; 2],
    pub uv_tile: [f32; 2],
    pub length: f32,
    pub tip: f32,
    pub uv_metres: f32,
    pub wobble: f32,
    pub wobble_speed: f32,
    pub tail_dissolve: f32,
    pub paint: Paint,
    pub streaks: f32,
    pub lip: f32,
    pub profile: f32,
    /// Radians.
    pub arc: f32,
    pub cover: f32,
    pub wash: f32,
    pub facet: f32,
    pub crumble: bool,
    pub solid: bool,
    pub sheer: bool,
    pub nearer: f32,
    pub chain: Option<Chain>,
    /// The layer a warp bends by; 0 is the noise.
    pub bend: u16,
    pub round: bool,
    pub far: bool,
    pub copies: u8,
    pub planes: u8,
}

impl Emitter {
    /// Whether it lies on the floor, under everything that stands there.
    pub(crate) fn on_floor(&self) -> bool {
        matches!(self.kind, Kind::Particles | Kind::Sprite)
            && matches!(self.align, Align::Ground | Align::Along | Align::Path)
    }

    /// Whether it lies along its moment's line rather than at its point.
    pub(crate) fn along_line(&self) -> bool {
        (matches!(self.kind, Kind::Ribbon | Kind::Chain) && self.arc == 0.0)
            || (self.kind == Kind::Mesh && self.orient == Orient::Path)
            || (self.kind == Kind::Sprite && self.align == Align::Path)
    }

    /// Whether it covers any of what is behind it, so it must be drawn in
    /// its turn, back to front.
    pub(crate) fn covers(&self) -> bool {
        self.blend == Blend::Alpha || self.cover > 0.0
    }

    /// The body colour at `t` of its life in a look of `colors`.
    pub(crate) fn color_at(&self, colors: &[Vec3; 3], t: f32) -> Vec3 {
        let len = usize::from(self.colors.max(1));
        if len == 1 {
            return self.color[0].resolve(colors);
        }
        let x = t.clamp(0.0, 1.0) * (len - 1) as f32;
        let i = (x.floor() as usize).min(len - 2);
        let f = x - i as f32;
        self.color[i]
            .resolve(colors)
            .lerp(self.color[i + 1].resolve(colors), f)
    }
}

/// An opening or ending, resolved: no emitters when its look has none.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Burst {
    pub emit: Vec<u16>,
    pub seconds: f32,
}

/// A look's moments, each the emitters it runs (indices into the
/// registry's emitters), with its three colours.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Moments {
    pub role: Option<Role>,
    /// Core, glow and accent, linear.
    pub colors: [Vec3; 3],
    pub cast: Vec<u16>,
    pub flash: Vec<u16>,
    /// Whether the look names a `flash` of its own, so a timed cast ends
    /// with it too.
    pub looses: bool,
    pub projectile: Vec<u16>,
    pub impact: Vec<u16>,
    /// Beside `impact` on a blow that found this, and its shake.
    pub more: Vec<u16>,
    pub more_when: Option<When>,
    pub more_shake: f32,
    /// What a direct blow leaves on the struck body ([`ImpactMoment::mark`]).
    pub mark: Option<Skin>,
    pub aura: Vec<u16>,
    /// Beside `aura` while it holds its bearer ([`AuraMoment::held`]).
    pub held: Vec<u16>,
    /// Whether its aura holds its bearer's animation ([`AuraMoment::still`]).
    pub still: bool,
    pub aura_end: Burst,
    pub ground: Vec<u16>,
    pub ground_open: Burst,
    pub ground_end: Burst,
    pub wall_rise: Burst,
    pub wall_hurt: Burst,
    pub wall_fall: Burst,
    pub trail: Vec<u16>,
    /// Whether its trail is a chain between two units ([`super::tow`]).
    pub tows: bool,
    /// Where that chain takes hold ([`TrailMoment::to`]).
    pub tows_to: At,
    pub swing: Vec<u16>,
    pub wake: Vec<u16>,
    pub blade: [f32; 2],
    /// How hard the view shakes as a cast is released and as it lands.
    pub cast_shake: f32,
    pub impact_shake: f32,
    /// Seconds a direct blow freezes both characters' animation.
    pub hit_pause: f32,
    /// What its aura draws on the bearer's body, if anything.
    pub skin: Option<Skin>,
    /// The candles its aura stands on its bearer.
    pub candles: Option<CandlesFile>,
}

/// The 0122 parts a new-form look stands for, so the events decide when it
/// draws exactly as for an old-form look; only their timing numbers
/// matter, their drawing numbers are placeholders never drawn.
pub(crate) fn parts_of(look: &FxLook) -> Parts {
    Parts {
        tint: look.tint.as_ref().map(|tint| super::registry::Tint {
            core: tint.core.clone(),
            glow: tint.glow.clone(),
        }),
        clip: look.clip,
        cast: look.cast.as_ref().map(|cast| CastPart {
            size: 0.2,
            pulse_hz: 0.0,
            flash_ms: cast.flash_ms,
            brightness: 1.0,
        }),
        swing: look.swing.as_ref().map(|swing| SwingPart {
            arc: 360.0,
            radius: 1.0,
            width: 0.1,
            height: 0.0,
            tilt: 0.0,
            duration_ms: swing.duration_ms,
            spin: 0.0,
            brightness: 1.0,
        }),
        projectile: look.projectile.as_ref().map(|p| ProjectilePart {
            shape: ProjectileShape::Orb,
            size: 0.1,
            speed: p.speed,
            max_flight_ms: p.max_flight_ms,
            arc: p.arc,
            tail: 0.0,
            brightness: 1.0,
            returns: p.returns,
            sweep: p.sweep.to_radians(),
            from: p.from,
        }),
        beam: None,
        impact: look.impact.as_ref().map(|impact| ImpactPart {
            shards: 0,
            size: 1.0,
            duration_ms: impact.duration_ms,
            periodic: impact.periodic,
            brightness: 1.0,
        }),
        aura: look.aura.as_ref().map(|_| AuraPart {
            motes: 1,
            radius: 0.5,
            height: 1.0,
            size: 0.05,
            spin: 0.0,
            bob: 0.0,
            brightness: 1.0,
        }),
        ground: look.ground.as_ref().map(|ground| GroundPart {
            points: 3,
            size: 1.0,
            width: 0.1,
            spin: 0.0,
            phases: ground.phases,
            brightness: 1.0,
        }),
        trail: look.trail.as_ref().map(|trail| TrailPart {
            width: 0.1,
            duration_ms: trail.duration_ms,
            height: trail.height,
            brightness: 1.0,
        }),
    }
}

/// Resolves every emitter of a checked file, in id order, with a map from
/// id to index.
pub(crate) fn resolve_emitters(
    emitters: &BTreeMap<String, EmitterFile>,
    assets: &FxAssets,
) -> (Vec<Emitter>, BTreeMap<String, u16>) {
    let mut out = Vec::with_capacity(emitters.len());
    let mut index = BTreeMap::new();
    for (id, e) in emitters {
        index.insert(id.clone(), out.len() as u16);
        let (layer, grid) = match assets.sheet(&e.sprite) {
            Some((layer, sheet)) => (layer, sheet.grid as u8),
            None => {
                let layer = assets.layers.iter().position(|name| *name == e.sprite);
                (layer.unwrap_or(0) as u16, 0)
            }
        };
        let mut color = [Hue::Glow; MAX_KEYS];
        for (slot, key) in color.iter_mut().zip(&e.color) {
            *slot = Hue::parse(key).unwrap_or(Hue::Glow);
        }
        out.push(Emitter {
            kind: e.kind,
            layer,
            grid,
            blend: e.blend,
            at: e.at,
            offset: Vec3::from(e.offset),
            space: e.space,
            shape: e.shape,
            radius: e.radius,
            cone: e.cone.to_radians(),
            direction: e.direction,
            rate: e.rate,
            burst: e.burst,
            emit_s: e.emit_ms as f32 / 1000.0,
            delay: e.delay_ms as f32 / 1000.0,
            pin: e.pin,
            life: e.life,
            speed: e.speed,
            gravity: e.gravity,
            drag: e.drag,
            swirl: e.swirl,
            spin: e.spin,
            align: e.align,
            stretch: e.stretch,
            frames: e.frames,
            fps: e.fps,
            size: Curve::new(&e.size),
            size_jitter: e.size_jitter,
            color,
            colors: e.color.len().clamp(1, MAX_KEYS) as u8,
            hot: Hue::parse(&e.hot).unwrap_or(Hue::Core),
            brightness: Curve::new(e.brightness()),
            alpha: Curve::new(&e.alpha),
            dissolve: Curve::new(&e.dissolve),
            distort: e.distort,
            noise_scale: e.noise_scale,
            scroll: e.scroll,
            edge: e.edge,
            over: e.over,
            fit: e.fit,
            mesh: e.mesh,
            orient: e.orient,
            scale: Vec3::from(e.scale),
            tilt: e.tilt.to_radians(),
            turn: e.turn,
            phase: e.phase,
            uv_scroll: e.uv_scroll,
            uv_tile: e.uv_tile,
            length: e.length,
            tip: e.tip,
            uv_metres: e.uv_metres,
            wobble: e.wobble,
            wobble_speed: e.wobble_speed,
            tail_dissolve: e.tail_dissolve,
            paint: e.paint,
            streaks: e.streaks,
            lip: e.lip,
            profile: e.profile,
            arc: e.arc.to_radians(),
            cover: e.cover,
            wash: e.wash,
            facet: e.facet,
            crumble: e.crumble,
            solid: e.solid,
            sheer: e.sheer,
            nearer: e.nearer,
            chain: e.chain.as_ref().map(ChainFile::resolve),
            round: e.round,
            far: e.far,
            copies: e.copies as u8,
            planes: e.planes as u8,
            bend: e
                .bend
                .as_ref()
                .and_then(|bend| assets.layers.iter().position(|name| name == bend))
                .unwrap_or(0) as u16,
        });
    }
    (out, index)
}

/// A checked look's moments, its colours resolved by the caller.
pub(crate) fn moments(look: &FxLook, index: &BTreeMap<String, u16>, colors: [Vec3; 3]) -> Moments {
    let ids = |list: &[String]| -> Vec<u16> {
        list.iter()
            .filter_map(|id| index.get(id).copied())
            .collect()
    };
    let burst = |moment: &Option<BurstMoment>| {
        moment.as_ref().map_or_else(Burst::default, |m| Burst {
            emit: ids(&m.emit),
            seconds: m.duration_ms as f32 / 1000.0,
        })
    };
    let cast = look.cast.as_ref().map(|c| ids(&c.emit)).unwrap_or_default();
    let flash = look
        .cast
        .as_ref()
        .map(|c| ids(c.flash.as_deref().unwrap_or(&c.emit)))
        .unwrap_or_default();
    let more = look.impact.as_ref().and_then(|m| m.more.as_ref());
    Moments {
        role: Some(look.role),
        colors,
        cast,
        flash,
        looses: look.cast.as_ref().is_some_and(|cast| cast.flash.is_some()),
        projectile: look
            .projectile
            .as_ref()
            .map(|m| ids(&m.emit))
            .unwrap_or_default(),
        impact: look
            .impact
            .as_ref()
            .map(|m| ids(&m.emit))
            .unwrap_or_default(),
        more: more.map(|m| ids(&m.emit)).unwrap_or_default(),
        more_when: more.map(|m| m.when),
        more_shake: more.map_or(0.0, |m| m.shake),
        mark: look
            .impact
            .as_ref()
            .and_then(|m| m.mark.as_ref())
            .map(|mark| mark.resolve(&colors)),
        aura: look.aura.as_ref().map(|m| ids(&m.emit)).unwrap_or_default(),
        held: look.aura.as_ref().map(|m| ids(&m.held)).unwrap_or_default(),
        still: look.aura.as_ref().is_some_and(|aura| aura.still),
        aura_end: burst(&look.aura_end),
        ground_open: burst(&look.ground_open),
        ground_end: burst(&look.ground_end),
        wall_rise: burst(&look.wall_rise),
        wall_hurt: burst(&look.wall_hurt),
        wall_fall: burst(&look.wall_fall),
        ground: look
            .ground
            .as_ref()
            .map(|m| ids(&m.emit))
            .unwrap_or_default(),
        trail: look
            .trail
            .as_ref()
            .map(|m| ids(&m.emit))
            .unwrap_or_default(),
        tows: false,
        tows_to: look
            .trail
            .as_ref()
            .map(|trail| trail.to)
            .unwrap_or_default(),
        swing: look
            .swing
            .as_ref()
            .map(|m| ids(&m.emit))
            .unwrap_or_default(),
        wake: look.wake.as_ref().map(|m| ids(&m.emit)).unwrap_or_default(),
        blade: look.wake.as_ref().map_or([0.0; 2], |m| m.blade),
        cast_shake: look.cast.as_ref().map_or(0.0, |cast| cast.shake),
        impact_shake: look.impact.as_ref().map_or(0.0, |impact| impact.shake),
        hit_pause: look
            .impact
            .as_ref()
            .map_or(0.0, |impact| impact.hit_pause_ms as f32 / 1000.0),
        candles: look.candles.clone(),
        skin: look.skin.as_ref().map(|skin| Skin {
            flames: look.flames.as_ref().map(|flames| flames.resolve(&colors)),
            ..skin.resolve(&colors)
        }),
    }
}

pub(crate) fn range(errors: &mut Vec<String>, at: &str, value: f32, min: f32, max: f32) {
    if !(value.is_finite() && (min..=max).contains(&value)) {
        errors.push(format!("{PATH}: `{at}` {value} must be {min} to {max}"));
    }
}

fn count(errors: &mut Vec<String>, at: &str, value: u32, min: u32, max: u32) {
    if !(min..=max).contains(&value) {
        errors.push(format!("{PATH}: `{at}` {value} must be {min} to {max}"));
    }
}

pub(crate) fn pair(errors: &mut Vec<String>, at: &str, value: [f32; 2], min: f32, max: f32) {
    range(errors, &format!("{at} from"), value[0], min, max);
    range(errors, &format!("{at} to"), value[1], min, max);
    if value[0] > value[1] {
        errors.push(format!(
            "{PATH}: `{at}` [{}, {}] must not run backwards",
            value[0], value[1]
        ));
    }
}

pub(crate) fn curve(errors: &mut Vec<String>, at: &str, keys: &[f32], min: f32, max: f32) {
    if keys.is_empty() || keys.len() > MAX_KEYS {
        errors.push(format!(
            "{PATH}: `{at}` has {} keys; a curve has 1 to {MAX_KEYS}",
            keys.len()
        ));
    }
    for (i, key) in keys.iter().enumerate() {
        range(errors, &format!("{at}[{i}]"), *key, min, max);
    }
}

/// Checks `[fx_assets]`: a noise layer first, names unique and well formed.
pub(crate) fn check_assets(assets: &FxAssets, errors: &mut Vec<String>) {
    if assets.layers.first().map(String::as_str) != Some(NOISE_LAYER) {
        errors.push(format!(
            "{PATH}: `fx_assets.layers` must start with `{NOISE_LAYER}` (the shader's scrolling noise)"
        ));
    }
    if !(1..=64).contains(&assets.layers.len()) {
        errors.push(format!(
            "{PATH}: `fx_assets.layers` has {} layers; 1 to 64",
            assets.layers.len()
        ));
    }
    for (i, name) in assets.layers.iter().enumerate() {
        if !arena_sim::data::is_vfx_id(name) {
            errors.push(format!(
                "{PATH}: `fx_assets.layers` `{name}` must be lowercase words joined by hyphens"
            ));
        }
        if assets.layers[..i].contains(name) {
            errors.push(format!("{PATH}: `fx_assets.layers` names `{name}` twice"));
        }
    }
    if ![64, 128, 256, 512].contains(&assets.layer_size) {
        errors.push(format!(
            "{PATH}: `fx_assets.layer_size` {} must be 64, 128, 256 or 512",
            assets.layer_size
        ));
    }
    check_sheets(assets, errors);
    for (which, path, ext) in [
        ("texture", Some(&assets.texture), ".png"),
        ("shapes", Some(&assets.shapes), ".glb"),
        ("sheets", assets.sheets.as_ref(), ".png"),
    ] {
        let Some(path) = path else {
            continue;
        };
        let ok = path.starts_with("vfx/") && path.ends_with(ext) && !path.contains("..");
        if !ok {
            errors.push(format!(
                "{PATH}: `fx_assets.{which}` `{path}` must be `vfx/<name>{ext}`"
            ));
        }
    }
}

/// Checks the flipbook sheets: a file, a size and its sheets together, or
/// none of them; each named once, apart from the layers, and cut 4 or 8 a
/// side.
fn check_sheets(assets: &FxAssets, errors: &mut Vec<String>) {
    let sheets = &assets.sheet_layers;
    if assets.sheets.is_none() && sheets.is_empty() && assets.sheet_size == 0 {
        return;
    }
    if assets.sheets.is_none() || !(1..=MAX_SHEETS).contains(&sheets.len()) {
        errors.push(format!(
            "{PATH}: `fx_assets.sheets` (a file), `sheet_size` and `sheet_layers` (1 to {MAX_SHEETS} sheets, here {}) come together",
            sheets.len()
        ));
    }
    if ![512, 1024, 2048].contains(&assets.sheet_size) {
        errors.push(format!(
            "{PATH}: `fx_assets.sheet_size` {} must be 512, 1024 or 2048",
            assets.sheet_size
        ));
    }
    for (i, sheet) in sheets.iter().enumerate() {
        let name = &sheet.name;
        if !arena_sim::data::is_vfx_id(name) {
            errors.push(format!(
                "{PATH}: `fx_assets.sheet_layers` `{name}` must be lowercase words joined by hyphens"
            ));
        }
        if ![4, 8].contains(&sheet.grid) {
            errors.push(format!(
                "{PATH}: `fx_assets.sheet_layers` `{name}`: `grid` {} must be 4 or 8",
                sheet.grid
            ));
        }
        if assets.layers.contains(name) || sheets[..i].iter().any(|s| s.name == *name) {
            errors.push(format!(
                "{PATH}: `fx_assets.sheet_layers` `{name}` is already the name of a layer or a sheet"
            ));
        }
    }
}

/// Checks one emitter against the layers and sheets it may draw.
pub(crate) fn check_emitter(
    id: &str,
    e: &EmitterFile,
    assets: &FxAssets,
    errors: &mut Vec<String>,
) {
    let at = format!("emitters.{id}");
    if !arena_sim::data::is_vfx_id(id) {
        errors.push(format!(
            "{PATH}: `{at}`: an emitter's id is lowercase letters and digits in words joined by single hyphens"
        ));
    }
    let light = e.kind == Kind::Light;
    if light
        && (!e.sprite.is_empty() || e.blend != Blend::Add || e.cover != 0.0 || e.mesh.is_some())
    {
        errors.push(format!(
            "{PATH}: `{at}`: a light draws nothing, so it takes no `sprite`, `mesh`, `blend` or `cover`"
        ));
    }
    let sheet = assets.sheet(&e.sprite).is_some();
    if !light && !sheet && !assets.layers.contains(&e.sprite) {
        errors.push(format!(
            "{PATH}: `{at}.sprite` `{}` is not a layer of `fx_assets.layers` nor a sheet of `sheet_layers` (a missing texture)",
            e.sprite
        ));
    }
    if sheet && e.frames != 1 {
        errors.push(format!(
            "{PATH}: `{at}`: `{}` is a sheet and has its own cells; `frames` is for a layer",
            e.sprite
        ));
    }
    match (e.kind, e.mesh) {
        (Kind::Mesh, None) => {
            errors.push(format!("{PATH}: `{at}`: a mesh emitter names its `mesh`"))
        }
        (Kind::Sprite | Kind::Ribbon | Kind::Chain, Some(_)) => errors.push(format!(
            "{PATH}: `{at}`: only `kind = \"mesh\"` or a particle names a `mesh`"
        )),
        _ => {}
    }
    if e.align == Align::Path && (e.kind != Kind::Sprite || e.at != At::Origin) {
        errors.push(format!(
            "{PATH}: `{at}`: `align = \"path\"` lays a sprite along its moment's line; only a sprite, with no `at`"
        ));
    }
    if e.align == Align::Along && e.kind != Kind::Particles {
        errors.push(format!(
            "{PATH}: `{at}`: `align = \"along\"` lies the way a particle moves; only particles"
        ));
    }
    chain::check(&at, e, errors);
    if matches!(e.kind, Kind::Ribbon | Kind::Chain) {
        if e.arc != 0.0 && e.radius <= 0.0 {
            errors.push(format!("{PATH}: `{at}`: an `arc` needs a `radius`"));
        }
        if e.arc == 0.0 && e.at != At::Origin {
            errors.push(format!(
                "{PATH}: `{at}`: a ribbon lies along its moment's line; `at` places only one with an `arc`"
            ));
        }
    } else {
        for (field, set) in [
            ("length", e.length != 0.0),
            ("tip", e.tip != 0.0),
            ("uv_metres", e.uv_metres != 0.0 && e.align != Align::Path),
            ("wobble", e.wobble != 0.0),
            ("tail_dissolve", e.tail_dissolve != 0.0),
            ("arc", e.arc != 0.0),
            (
                "paint",
                e.paint == Paint::Torn
                    || (matches!(e.paint, Paint::Water | Paint::Nacre | Paint::Picture)
                        && e.kind != Kind::Mesh),
            ),
        ] {
            if set {
                errors.push(format!(
                    "{PATH}: `{at}`: only `kind = \"ribbon\"` takes `{field}`"
                ));
            }
        }
    }
    if e.paint == Paint::Torn {
        if e.blend == Blend::Warp {
            errors.push(format!(
                "{PATH}: `{at}`: a torn ribbon is painted or added; it cannot `warp`"
            ));
        }
    } else {
        for (field, set) in [
            ("streaks", e.streaks != 1.0),
            ("lip", e.lip != 0.0 && e.paint != Paint::Water),
            ("profile", e.profile != 0.0),
        ] {
            if set {
                errors.push(format!(
                    "{PATH}: `{at}`: only `paint = \"torn\"` takes `{field}`"
                ));
            }
        }
    }
    if matches!(e.paint, Paint::Water | Paint::Nacre)
        && (e.blend != Blend::Alpha || e.edge != 0.0 || e.facet != 0.0)
    {
        errors.push(format!(
            "{PATH}: `{at}`: `paint = \"water\"` or `\"nacre\"` needs `blend = \"alpha\"` and has a light of its own: no `edge`, no `facet`"
        ));
    }
    if e.paint == Paint::Picture && (e.blend != Blend::Alpha || !e.solid || e.facet != 0.0 || sheet)
    {
        errors.push(format!(
            "{PATH}: `{at}`: `paint = \"picture\"` needs a layer as its sprite, `blend = \"alpha\"` and `solid`, and has a light of its own: no `facet`"
        ));
    }
    range(errors, &format!("{at}.streaks"), e.streaks, 0.25, 4.0);
    range(errors, &format!("{at}.lip"), e.lip, 0.0, 1.0);
    range(errors, &format!("{at}.profile"), e.profile, 0.0, 1.0);
    if let Some(bend) = &e.bend
        && (e.blend != Blend::Warp || !assets.layers.contains(bend))
    {
        errors.push(format!(
            "{PATH}: `{at}`: `bend` `{bend}` must be a layer of `fx_assets.layers`, on a `blend = \"warp\"`"
        ));
    }
    if e.cover != 0.0 && e.blend != Blend::Add {
        errors.push(format!(
            "{PATH}: `{at}`: `cover` is how much an added element covers; a painted one covers in full already"
        ));
    }
    range(errors, &format!("{at}.cover"), e.cover, 0.0, 1.0);
    if e.wash != 0.0 && e.blend != Blend::Alpha {
        errors.push(format!(
            "{PATH}: `{at}`: `wash` lights a painted element; it needs `blend = \"alpha\"`"
        ));
    }
    range(errors, &format!("{at}.length"), e.length, 0.0, MAX_LENGTH);
    range(errors, &format!("{at}.tip"), e.tip, 0.0, MAX_SIZE);
    range(
        errors,
        &format!("{at}.uv_metres"),
        e.uv_metres,
        0.0,
        MAX_LENGTH,
    );
    range(errors, &format!("{at}.wobble"), e.wobble, 0.0, 4.0);
    range(
        errors,
        &format!("{at}.wobble_speed"),
        e.wobble_speed,
        0.0,
        20.0,
    );
    range(
        errors,
        &format!("{at}.tail_dissolve"),
        e.tail_dissolve,
        0.0,
        1.0,
    );
    range(errors, &format!("{at}.arc"), e.arc, -720.0, 720.0);
    range(errors, &format!("{at}.wash"), e.wash, 0.0, 1.0);
    if e.facet != 0.0 && (e.mesh.is_none() || e.blend == Blend::Warp) {
        errors.push(format!(
            "{PATH}: `{at}`: `facet` lights the faces of a mesh that is painted or added"
        ));
    }
    range(errors, &format!("{at}.facet"), e.facet, 0.0, 1.0);
    if e.crumble && (e.kind != Kind::Mesh || e.dissolve.iter().all(|key| *key <= 0.0)) {
        errors.push(format!(
            "{PATH}: `{at}`: `crumble` breaks a mesh by its `dissolve`, and needs one"
        ));
    }
    let faces = matches!(e.kind, Kind::Sprite | Kind::Particles)
        && !matches!(e.align, Align::Ground | Align::Along | Align::Path);
    let stands = faces || (e.kind == Kind::Mesh && e.orient != Orient::Path);
    if e.nearer != 0.0 && !(stands && (-0.2..=1.0).contains(&e.nearer)) {
        errors.push(format!(
            "{PATH}: `{at}`: `nearer` is -0.2 to 1 metres, for what faces the eye or a mesh"
        ));
    }
    if e.round && (e.mesh != Some(ShapeName::Shell) || e.facet != 0.0) {
        errors.push(format!(
            "{PATH}: `{at}`: `round` lays a sprite on a `shell` as a ball is seen, with no `facet`"
        ));
    }
    if (e.far || e.copies != 1) && e.kind != Kind::Mesh {
        errors.push(format!(
            "{PATH}: `{at}`: only `kind = \"mesh\"` takes `far` and `copies`"
        ));
    }
    count(errors, &format!("{at}.copies"), e.copies, 1, 6);
    if e.planes != 0 && e.kind != Kind::Ribbon {
        errors.push(format!("{PATH}: `{at}`: only a ribbon takes `planes`"));
    }
    count(errors, &format!("{at}.planes"), e.planes, 0, 3);
    if e.solid && e.kind != Kind::Mesh && e.mesh.is_none() {
        errors.push(format!("{PATH}: `{at}`: only a mesh is `solid`"));
    }
    if e.sheer && (e.kind != Kind::Mesh || e.solid) {
        errors.push(format!(
            "{PATH}: `{at}`: `sheer` is for a mesh of thin sheets, not a solid one"
        ));
    }
    if e.kind == Kind::Particles && e.rate <= 0.0 && e.burst == 0 {
        errors.push(format!(
            "{PATH}: `{at}`: particles need a `rate` or a `burst`"
        ));
    }
    if e.kind != Kind::Particles && (e.rate != 0.0 || e.burst != 0) {
        errors.push(format!(
            "{PATH}: `{at}`: only particles take a `rate` or a `burst`"
        ));
    }
    if e.pin && e.space == Space::Local {
        errors.push(format!(
            "{PATH}: `{at}`: `pin` stays where the moment began and `space = \"local\"` follows the unit; one or the other"
        ));
    }
    for (axis, value) in ["right", "up", "forward"].iter().zip(e.offset) {
        range(
            errors,
            &format!("{at}.offset {axis}"),
            value,
            -MAX_SIZE,
            MAX_SIZE,
        );
    }
    range(errors, &format!("{at}.radius"), e.radius, 0.0, MAX_SIZE);
    range(errors, &format!("{at}.cone"), e.cone, 0.0, 180.0);
    range(errors, &format!("{at}.rate"), e.rate, 0.0, MAX_RATE);
    count(errors, &format!("{at}.burst"), e.burst, 0, MAX_BURST);
    count(errors, &format!("{at}.emit_ms"), e.emit_ms, 0, MAX_MS);
    count(errors, &format!("{at}.delay_ms"), e.delay_ms, 0, MAX_MS);
    pair(errors, &format!("{at}.life"), e.life, 0.02, MAX_LIFE);
    pair(errors, &format!("{at}.speed"), e.speed, 0.0, MAX_SPEED);
    range(errors, &format!("{at}.gravity"), e.gravity, -50.0, 50.0);
    range(errors, &format!("{at}.drag"), e.drag, 0.0, 20.0);
    range(errors, &format!("{at}.swirl"), e.swirl, -10.0, 10.0);
    pair(errors, &format!("{at}.spin"), e.spin, -50.0, 50.0);
    range(errors, &format!("{at}.stretch"), e.stretch, 0.0, 1.0);
    if ![1, 4, 16].contains(&e.frames) {
        errors.push(format!(
            "{PATH}: `{at}.frames` {} must be 1, 4 or 16",
            e.frames
        ));
    }
    range(errors, &format!("{at}.fps"), e.fps, 0.0, 60.0);
    let widest = if light { MAX_REACH } else { MAX_SIZE };
    curve(errors, &format!("{at}.size"), &e.size, 0.0, widest);
    range(
        errors,
        &format!("{at}.size_jitter"),
        e.size_jitter,
        0.0,
        1.0,
    );
    if e.color.is_empty() || e.color.len() > MAX_KEYS {
        errors.push(format!(
            "{PATH}: `{at}.color` has {} keys; 1 to {MAX_KEYS}",
            e.color.len()
        ));
    }
    for key in e.color.iter().chain(std::iter::once(&e.hot)) {
        if Hue::parse(key).is_none() {
            errors.push(format!(
                "{PATH}: `{at}` colour `{key}` is neither `core`, `glow`, `accent`, `white` nor a swatch of docs/palette.json"
            ));
        }
    }
    curve(
        errors,
        &format!("{at}.brightness"),
        e.brightness(),
        0.0,
        MAX_BRIGHTNESS,
    );
    curve(errors, &format!("{at}.alpha"), &e.alpha, 0.0, 1.0);
    curve(errors, &format!("{at}.dissolve"), &e.dissolve, 0.0, 1.0);
    range(errors, &format!("{at}.distort"), e.distort, 0.0, 1.0);
    range(
        errors,
        &format!("{at}.noise_scale"),
        e.noise_scale,
        0.05,
        16.0,
    );
    for (axis, value) in ["u", "v"].iter().zip(e.scroll) {
        range(errors, &format!("{at}.scroll {axis}"), value, -20.0, 20.0);
    }
    range(errors, &format!("{at}.edge"), e.edge, 0.0, MAX_BRIGHTNESS);
    for (axis, value) in ["x", "y", "z"].iter().zip(e.scale) {
        range(errors, &format!("{at}.scale {axis}"), value, 0.0, MAX_SIZE);
    }
    range(errors, &format!("{at}.tilt"), e.tilt, -180.0, 180.0);
    range(errors, &format!("{at}.turn"), e.turn, -10.0, 10.0);
    range(errors, &format!("{at}.phase"), e.phase, -1.0, 1.0);
    for (axis, value) in ["u", "v"].iter().zip(e.uv_scroll) {
        range(
            errors,
            &format!("{at}.uv_scroll {axis}"),
            value,
            -20.0,
            20.0,
        );
    }
    for (axis, value) in ["u", "v"].iter().zip(e.uv_tile) {
        range(errors, &format!("{at}.uv_tile {axis}"), value, 0.05, 16.0);
    }
}

impl EmitterFile {
    /// When the last of it is gone, in ms after the start of a one-off
    /// moment of `lasts` ms: what is drawn stops with the moment, while
    /// particles live on.
    fn seen_until(&self, lasts: u32) -> f32 {
        let life = self.life[1] * 1000.0;
        let born = (self.delay_ms + self.emit_ms) as f32;
        match self.kind {
            Kind::Particles => born + life,
            _ => (self.delay_ms as f32 + life).min(lasts as f32),
        }
    }
}

/// Checks one new-form look: its swatches, its moments' numbers, and that
/// every emitter it names exists (and the `progress` curves only on a cast).
pub(crate) fn check_look(
    id: &str,
    look: &FxLook,
    emitters: &BTreeMap<String, EmitterFile>,
    errors: &mut Vec<String>,
) {
    let at = format!("fx.{id}");
    if !arena_sim::data::is_vfx_id(id) {
        errors.push(format!(
            "{PATH}: `{at}`: a look's id is lowercase letters and digits in words joined by single hyphens, at most {} characters",
            arena_sim::data::MAX_VFX_ID_CHARS
        ));
    }
    if let Some(tint) = &look.tint {
        for (which, swatch) in [
            ("core", Some(&tint.core)),
            ("glow", Some(&tint.glow)),
            ("accent", tint.accent.as_ref()),
        ] {
            if let Some(swatch) = swatch
                && palette::by_id(swatch).is_none()
            {
                errors.push(format!(
                    "{PATH}: `{at}.tint.{which}` `{swatch}` is not a swatch of docs/palette.json"
                ));
            }
        }
    }
    if let Some(skin) = &look.skin {
        check_skin(&at, skin, look.aura.is_some(), errors);
    }
    if let Some(flames) = &look.flames {
        check_flames(&at, flames, look.skin.is_some(), errors);
    }
    // Each moment's emitters and, for one that plays once, how long it
    // lasts (ms); a lasting one has no end (and no start to delay from).
    let mut lists: Vec<(&str, &[String], Option<u32>)> = Vec::new();
    if let Some(cast) = &look.cast {
        count(
            errors,
            &format!("{at}.cast.flash_ms"),
            cast.flash_ms,
            1,
            MAX_MS,
        );
        range(errors, &format!("{at}.cast.shake"), cast.shake, 0.0, 1.0);
        if !cast.emit.is_empty() || cast.flash.is_none() {
            lists.push(("cast.emit", &cast.emit, None));
        }
        if let Some(flash) = &cast.flash {
            lists.push(("cast.flash", flash, Some(cast.flash_ms)));
        }
    }
    if let Some(p) = &look.projectile {
        if !(p.speed.is_finite() && p.speed > 0.0 && p.speed <= MAX_SPEED) {
            errors.push(format!(
                "{PATH}: `{at}.projectile.speed` {} must be above 0 and at most {MAX_SPEED}",
                p.speed
            ));
        }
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
            &format!("{at}.projectile.sweep"),
            p.sweep,
            -180.0,
            180.0,
        );
        lists.push(("projectile.emit", &p.emit, None));
    }
    if let Some(impact) = &look.impact {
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
        range(
            errors,
            &format!("{at}.impact.shake"),
            impact.shake,
            0.0,
            1.0,
        );
        count(
            errors,
            &format!("{at}.impact.hit_pause_ms"),
            impact.hit_pause_ms,
            0,
            MAX_HIT_PAUSE_MS,
        );
        lists.push(("impact.emit", &impact.emit, Some(impact.duration_ms)));
        if let Some(mark) = &impact.mark {
            check_mark(&at, mark, impact.duration_ms, errors);
        }
        if let Some(more) = &impact.more {
            range(
                errors,
                &format!("{at}.impact.more.shake"),
                more.shake,
                0.0,
                1.0,
            );
            lists.push(("impact.more.emit", &more.emit, Some(impact.duration_ms)));
        }
    }
    if let Some(aura) = &look.aura {
        lists.push(("aura.emit", &aura.emit, None));
        if !aura.held.is_empty() {
            lists.push(("aura.held", &aura.held, None));
        }
    }
    if let Some(ground) = &look.ground {
        for (phase, value) in ["telegraph", "warning", "zone"].iter().zip(ground.phases) {
            range(
                errors,
                &format!("{at}.ground.phases {phase}"),
                value,
                0.0,
                2.0,
            );
        }
        lists.push(("ground.emit", &ground.emit, None));
    }
    for (which, burst, of, lasting) in [
        ("aura_end", &look.aura_end, "aura", look.aura.is_some()),
        (
            "ground_open",
            &look.ground_open,
            "ground",
            look.ground.is_some(),
        ),
        (
            "ground_end",
            &look.ground_end,
            "ground",
            look.ground.is_some(),
        ),
        ("wall_rise", &look.wall_rise, "wall", true),
        ("wall_hurt", &look.wall_hurt, "wall", true),
        ("wall_fall", &look.wall_fall, "wall", true),
    ] {
        let Some(burst) = burst else {
            continue;
        };
        count(
            errors,
            &format!("{at}.{which}.duration_ms"),
            burst.duration_ms,
            1,
            MAX_EDGE_MS,
        );
        if !lasting {
            errors.push(format!(
                "{PATH}: `{at}.{which}` is the edge of `{of}`, which the look does not have"
            ));
        }
        if which != "ground_open" {
            for (name, e) in burst
                .emit
                .iter()
                .filter_map(|n| Some((n, emitters.get(n)?)))
            {
                let seen = e.seen_until(burst.duration_ms);
                if seen > MAX_EDGE_MS as f32 {
                    errors.push(format!(
                        "{PATH}: `{at}.{which}` `{name}` is seen for {seen} ms after the end; at most {MAX_EDGE_MS}"
                    ));
                }
            }
        }
        let emit = match which {
            "aura_end" => "aura_end.emit",
            "ground_open" => "ground_open.emit",
            "wall_rise" => "wall_rise.emit",
            "wall_hurt" => "wall_hurt.emit",
            "wall_fall" => "wall_fall.emit",
            _ => "ground_end.emit",
        };
        lists.push((emit, &burst.emit, Some(burst.duration_ms)));
    }
    if let Some(trail) = &look.trail {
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
        if matches!(trail.to, At::Hand | At::From | At::To) {
            errors.push(format!(
                "{PATH}: `{at}.trail.to` must be chest, head, feet or palm"
            ));
        }
        lists.push(("trail.emit", &trail.emit, Some(trail.duration_ms)));
    }
    if let Some(swing) = &look.swing {
        count(
            errors,
            &format!("{at}.swing.duration_ms"),
            swing.duration_ms,
            1,
            MAX_MS,
        );
        lists.push(("swing.emit", &swing.emit, Some(swing.duration_ms)));
    }
    if let Some(wake) = &look.wake {
        pair(
            errors,
            &format!("{at}.wake.blade"),
            wake.blade,
            0.0,
            MAX_SIZE,
        );
        for (name, e) in wake.emit.iter().filter_map(|n| Some((n, emitters.get(n)?))) {
            if e.kind != Kind::Ribbon || e.arc != 0.0 {
                errors.push(format!(
                    "{PATH}: `{at}.wake.emit` `{name}`: a wake is ribbons without an `arc`"
                ));
            }
            if e.life[0] > super::blades::LONGEST {
                errors.push(format!(
                    "{PATH}: `{at}.wake.emit` `{name}`: a wake lives at most {} s",
                    super::blades::LONGEST
                ));
            }
        }
        lists.push(("wake.emit", &wake.emit, None));
    }
    if let Some(candles) = &look.candles {
        let fits = |list: &[[f32; 4]]| {
            let ok = |[out, forward, tall, thick]: &[f32; 4]| {
                out.abs() <= 0.2
                    && forward.abs() <= 0.2
                    && (0.02..=0.5).contains(tall)
                    && (0.01..=0.15).contains(thick)
            };
            (1..=MAX_CANDLES).contains(&list.len()) && list.iter().all(ok)
        };
        if look.aura.is_none()
            || !fits(&candles.left)
            || !fits(&candles.right)
            || !(0.05..=1.0).contains(&candles.stub)
        {
            errors.push(format!(
                "{PATH}: `{at}.candles` needs an `aura`, 1 to {MAX_CANDLES} candles a side within 0.2 m of the shoulder, 0.02 to 0.5 m tall and 0.01 to 0.15 thick, and a `stub` of 0.05 to 1"
            ));
        }
    }
    if lists.is_empty() && look.clip.is_none() {
        errors.push(format!("{PATH}: `{at}` has no moments"));
    }
    for (which, list, lasts) in lists {
        if list.is_empty() || list.len() > MAX_EMITTERS {
            errors.push(format!(
                "{PATH}: `{at}.{which}` names {} emitters; 1 to {MAX_EMITTERS}",
                list.len()
            ));
        }
        for name in list {
            match emitters.get(name) {
                None => errors.push(format!(
                    "{PATH}: `{at}.{which}` `{name}` is not an emitter of `emitters`"
                )),
                Some(e) if e.over == Over::Progress && which != "cast.emit" => {
                    errors.push(format!(
                        "{PATH}: `{at}.{which}` `{name}`: `over = \"progress\"` follows a cast's progress and draws only in `cast.emit`"
                    ));
                }
                Some(e) => {
                    let at = format!("{at}.{which}");
                    check_start(&at, name, e, lasts, errors);
                    check_line(&at, which, name, e, errors);
                    check_palm(&at, which, name, e, errors);
                    if matches!(e.at, At::Candle | At::Wick)
                        && (look.candles.is_none()
                            || !["aura.emit", "aura_end.emit"].contains(&which)
                            || e.space == Space::Local
                            || e.pin
                            || e.kind == Kind::Light)
                    {
                        errors.push(format!(
                            "{PATH}: `{at}` `{name}`: `at = \"candle\"` and `\"wick\"` are the look's `candles`', in `aura.emit` and `aura_end` only, and take no `space = \"local\"`, `pin` or light"
                        ));
                    }
                }
            }
        }
    }
}

/// Checks that an element lying along its moment's line runs in a moment
/// that has one.
fn check_line(at: &str, which: &str, name: &str, e: &EmitterFile, errors: &mut Vec<String>) {
    let lies =
        (matches!(e.kind, Kind::Ribbon | Kind::Chain) && e.arc == 0.0) || e.align == Align::Path;
    let has_one = ["projectile.emit", "impact.emit", "trail.emit", "wake.emit"].contains(&which)
        || which.starts_with("wall_");
    if lies && !has_one {
        errors.push(format!(
            "{PATH}: `{at}` `{name}` lies along its moment's line, and only `projectile`, `impact`, `trail`, `wake` and the `wall_` moments have one"
        ));
    }
}

/// Checks that an element at a palm runs while its caster casts or while its
/// bearer wears an aura (there the palm of the weapon hand), and
/// moves with the hand rather than staying where its moment began.
fn check_palm(at: &str, which: &str, name: &str, e: &EmitterFile, errors: &mut Vec<String>) {
    if e.at != At::Palm {
        return;
    }
    if !["cast.emit", "cast.flash", "aura.emit"].contains(&which) {
        errors.push(format!(
            "{PATH}: `{at}` `{name}`: `at = \"palm\"` is the caster's hand as it casts, or an aura's bearer's weapon hand; only `cast.emit`, `cast.flash` and `aura.emit` have one (`hand` is the body's fixed point)"
        ));
    }
    if e.pin {
        errors.push(format!(
            "{PATH}: `{at}` `{name}`: `pin` stays where the moment began and `at = \"palm\"` follows the hand; one or the other"
        ));
    }
}

/// Checks what an emitter asks of its moment's start: a delay needs a
/// moment that plays once, and to end before it does.
fn check_start(
    at: &str,
    name: &str,
    e: &EmitterFile,
    lasts: Option<u32>,
    errors: &mut Vec<String>,
) {
    for (field, asked) in [("delay_ms", e.delay_ms > 0), ("pin", e.pin)] {
        if asked && lasts.is_none() {
            errors.push(format!(
                "{PATH}: `{at}` `{name}`: `{field}` goes by when a moment began, and this one lasts with no start; only `cast.flash`, `impact`, `swing`, `trail`, `aura_end`, `ground_open`, `ground_end` and the `wall_` ones take it"
            ));
        }
    }
    if let Some(ms) = lasts
        && e.delay_ms >= ms
        && e.delay_ms > 0
    {
        errors.push(format!(
            "{PATH}: `{at}` `{name}`: `delay_ms` {} is past the moment's own {ms} ms, so it would never draw",
            e.delay_ms
        ));
    }
}

/// A look's `decal`, `tether` and `wall_rise` change how the rules' own marks
/// of its spells are drawn, so each needs every ability naming the look to lay
/// such a mark, and at least one to: a ground decal (an area that stays on
/// the floor, flares round anchors, or is shown while a timed cast fills)
/// for `decal`, a link for `tether`, a raised wall for the `wall_` moments.
pub(crate) fn check_marks(
    id: &str,
    look: &FxLook,
    data: &arena_sim::data::CombatData,
    errors: &mut Vec<String>,
) {
    let named: Vec<SpellId> = (0..data.spell_count())
        .filter_map(SpellId::from_index)
        .filter(|&spell| data.ability(spell).vfx_id.as_deref() == Some(id))
        .collect();
    // A key, whether the look sets it, what it needs, and whether a spell
    // (cast in so many ms) lays that.
    type Needs<'a> = (&'a str, bool, &'a str, fn(SpellId, u32) -> bool);
    let walls = [&look.wall_rise, &look.wall_hurt, &look.wall_fall];
    let checks: [Needs<'_>; 3] = [
        (
            "wall_rise",
            walls.iter().any(|burst| burst.is_some()),
            "a wall (`type = \"RaiseWall\"`)",
            |spell, _| arena_sim::walls::rule_of(spell).is_some(),
        ),
        (
            "decal",
            look.decal != DecalStyle::Full,
            "a ground area (one that stays on the floor, flares round anchors, or shows while its cast fills)",
            lays_decal,
        ),
        (
            "tether",
            look.tether != TetherStyle::Line,
            "a link (`type = \"Link\"`)",
            lays_link,
        ),
    ];
    for (key, set, what, lays) in checks {
        if !set {
            continue;
        }
        if named.is_empty() {
            errors.push(format!(
                "{PATH}: `fx.{id}.{key}`: no ability names `{id}` as its `vfx_id`, so nothing is drawn by it; `{key}` needs one that lays {what}"
            ));
        }
        for &spell in &named {
            let ability = data.ability(spell);
            if !lays(spell, ability.cast_time_ms) {
                errors.push(format!(
                    "{PATH}: `fx.{id}.{key}`: ability `{}` names `{id}` but lays no {what}, so `{key}` would change nothing; take it out",
                    ability.id
                ));
            }
        }
    }
}

/// The body regions of the character kits a `skin` may lie on: its name in
/// the file, and the kit's mesh node (`regions` of each kit's `kit.json`).
pub(crate) const REGIONS: [(&str, &str); 13] = [
    ("head", "Body_Head"),
    ("neck", "Body_Neck"),
    ("chest", "Body_Chest"),
    ("abdomen", "Body_Abdomen"),
    ("shoulders", "Body_Shoulders"),
    ("upper_arms", "Body_UpperArms"),
    ("forearms", "Body_Forearms"),
    ("hands", "Body_Hands"),
    ("knees", "Body_Knees"),
    ("calves", "Body_Calves"),
    ("shins", "Body_Shins"),
    ("feet", "Body_Feet"),
    ("trunks", "Trunks"),
];

/// The region `hair` of a `skin`: whichever hair and beard the kit wears.
/// Only [`SkinPattern::Slag`] and a burn that sinks have a look for it.
pub(crate) const HAIR: u16 = 1 << REGIONS.len();
/// The region `armor` of a `skin`: every piece of armor worn but the
/// helmet, which would otherwise hide what lies on the body under it.
pub(crate) const ARMOR: u16 = HAIR << 1;
/// The region `helmet` of a `skin`: what is worn on the head.
pub(crate) const HELMET: u16 = ARMOR << 1;
/// What the kits' nodes and meshes of hair begin with ...
const HAIR_NODES: [&str; 2] = ["Hair_", "Beard_"];
/// ... and those among them that only shade the skin: painted on it with a
/// see-through texture, so a skin would show their whole sheet.
const HAIR_SHADING: [&str; 2] = ["_Scalp", "_Stubble"];

/// Whether a kit's node or mesh is hair a `skin` may cover; `None` if it is
/// no hair at all.
pub(crate) fn hair_covered(name: &str) -> Option<bool> {
    HAIR_NODES
        .iter()
        .any(|node| name.starts_with(node))
        .then(|| !HAIR_SHADING.iter().any(|end| name.ends_with(end)))
}

/// Names that stand for several regions.
const REGION_GROUPS: [(&str, &[&str]); 4] = [
    ("arms", &["shoulders", "upper_arms", "forearms", "hands"]),
    ("legs", &["knees", "calves", "shins", "feet"]),
    ("torso", &["chest", "abdomen"]),
    (
        "body",
        &[
            "neck",
            "chest",
            "abdomen",
            "shoulders",
            "upper_arms",
            "forearms",
            "hands",
            "knees",
            "calves",
            "shins",
            "feet",
            "trunks",
        ],
    ),
];

/// The regions `name` stands for, as bits by [`REGIONS`]' order.
pub(crate) fn region_bits(name: &str) -> Option<u16> {
    if name == "hair" {
        return Some(HAIR);
    }
    if name == "armor" {
        return Some(ARMOR);
    }
    if name == "helmet" {
        return Some(HELMET);
    }
    if let Some(i) = REGIONS.iter().position(|(id, _)| *id == name) {
        return Some(1 << i);
    }
    let (_, members) = REGION_GROUPS.iter().find(|(id, _)| *id == name)?;
    members.iter().map(|member| region_bits(member)).sum()
}

/// What a `skin` draws over the body.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum SkinPattern {
    /// Glossy plates of set blood with wet crimson cracks between them;
    /// `cover` below 1 leaves some plates out.
    #[default]
    Crust,
    /// Branching raised veins with a crimson pulse in them, the skin about
    /// them stained and hardened; `cover` is how much of it they mark.
    Veins,
    /// An even film with a faint grain: a tint of the body (`cover` its
    /// strength).
    Plain,
    /// The skin burnt to black, broken rock over fire that drifts and
    /// breathes in its cracks (`edge` its colour, `hot` its heart), flaring
    /// where a blow falls; `from` the feet it turns behind a burning front,
    /// and it ends cooling from there up before the crust breaks off.
    Slag,
    /// A wound, or a burn: what `wound` says, cut into the body on the side
    /// it was struck from, dark (`deep`) inside, wet (`color`) at its lips
    /// and in what runs down from it, `edge` its glow (`glow` 0 for none).
    Wound,
    /// Heat stamped into the body on the side it was struck from: `wound`
    /// says where, how large and in what shape. `hot` at first, it cools
    /// through `edge` to a black scar (`color`, `deep`); an aura's keeps its
    /// heat (`keeps`), beats by `pulse` and flares at each pulse of the aura.
    Burn,
    /// Thin runs of water climbing the body, a beat apart: `color` with foam
    /// (`edge`) along them. `cover` is how much of it they take.
    Runs,
}

impl SkinPattern {
    /// Its number in `skin.wesl`.
    pub(crate) const fn id(self) -> f32 {
        match self {
            Self::Crust => 0.0,
            Self::Veins => 1.0,
            Self::Plain => 2.0,
            Self::Slag => 3.0,
            Self::Wound => 4.0,
            Self::Burn => 5.0,
            Self::Runs => 6.0,
        }
    }
}

/// Whether `spell` (cast in `cast_time_ms`) puts a ground decal on the
/// floor (`ground_areas`).
fn lays_decal(spell: SpellId, cast_time_ms: u32) -> bool {
    use arena_sim::area::{Centre, Shape};
    spell.spell().area.as_ref().is_some_and(|area| {
        area.lingers()
            || area.around_anchors()
            || (cast_time_ms > 0
                && matches!(
                    area.shape,
                    Shape::Circle {
                        centre: Centre::Point,
                        ..
                    } | Shape::Line { .. }
                ))
    })
}

/// Whether `spell` lays a link (`bond_tether`).
fn lays_link(spell: SpellId, _: u32) -> bool {
    (0..spell.spell().leaves().len())
        .any(|effect| u8::try_from(effect).is_ok_and(|e| arena_sim::links::is_link_aura(spell, e)))
}

/// Where on the body a `skin` starts as it comes, crawling out from there.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum SkinFrom {
    #[default]
    Chest,
    Feet,
    Head,
}

impl SkinFrom {
    /// The point in the kits' rest pose (metres from the soles, +Z the
    /// body's front), and the farthest a body reaches from it.
    pub(crate) const fn point(self) -> ([f32; 3], f32) {
        match self {
            Self::Chest => ([0.0, 1.38, 0.1], 1.45),
            Self::Feet => ([0.0, 0.0, 0.0], 1.85),
            Self::Head => ([0.0, 1.75, 0.0], 1.85),
        }
    }
}

/// `skin`, as written: drawn on the bearer's own body for as long as the
/// look's aura lasts (ADR 0171). Only `regions` must be given.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct SkinFile {
    /// The body regions it lies on: [`REGIONS`]' names, or `arms`, `legs`,
    /// `torso` and `body` (all but the head); `armor`, what is worn over
    /// them; for `slag` also `hair`.
    pub regions: Vec<String>,
    #[serde(default)]
    pub pattern: SkinPattern,
    /// Its lit colour, its colour in the dark between the light, and its
    /// wet edge's glow: `core`, `glow`, `accent`, `white` or a swatch.
    #[serde(default = "glow_key")]
    pub color: String,
    #[serde(default = "deep_key")]
    pub deep: String,
    #[serde(default = "core")]
    pub edge: String,
    /// The heart of its glow where it is hottest (`slag`).
    #[serde(default = "white_key")]
    pub hot: String,
    /// How much of its regions it covers, 0 to 1.
    #[serde(default = "one")]
    pub cover: f32,
    /// How solid it is where it covers, 0 to 1.
    #[serde(default = "skin_opacity")]
    pub opacity: f32,
    /// Its grain: plates or veins a metre.
    #[serde(default = "skin_scale")]
    pub scale: f32,
    /// 0 (matt) to 1 (glossy, near metallic).
    #[serde(default = "skin_gloss")]
    pub gloss: f32,
    /// How much pale dust lies in its cracks and on it, 0 to 1: dry stone
    /// that stays light in the shade and from afar (not for `slag`).
    #[serde(default)]
    pub dust: f32,
    /// How bright its wet edge glows: cracks, veins, the crawling front.
    #[serde(default = "skin_glow")]
    pub glow: f32,
    /// How deep its heartbeat is (0 to 1) and beats a second, running out
    /// from where it began.
    #[serde(default = "skin_pulse")]
    pub pulse: [f32; 2],
    /// Metres it stands off the skin.
    #[serde(default = "skin_lift")]
    pub lift: f32,
    #[serde(default)]
    pub from: SkinFrom,
    /// How long it takes to crawl over the body as the aura begins, and
    /// to crumble away once it ends.
    #[serde(default = "skin_spread_ms")]
    pub spread_ms: u32,
    #[serde(default = "skin_fade_ms")]
    pub fade_ms: u32,
    /// Where and how large the `wound` pattern's cut is.
    #[serde(default)]
    pub wound: Option<WoundFile>,
    /// Of a mark's `slag` (Knell): what its caster must have dealt the
    /// bearer for it to cover the whole body. It begins as a patch where it
    /// starts `from` and comes on with every blow.
    #[serde(default)]
    pub charge: Option<u32>,
}

/// `wound`, as written: a cut in the body, in the kits' rest pose. It opens
/// over the first fifth of the skin's `spread_ms`, from one end to the other,
/// and what runs from it runs over the rest.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct WoundFile {
    /// The middle of the limb it is on: metres to the body's left, up from
    /// the soles, and forward. The chest unless given.
    #[serde(default = "wound_axis")]
    pub axis: [f32; 3],
    /// How thick that limb is, from its middle to its skin (m).
    #[serde(default = "wound_radius")]
    pub radius: f32,
    /// Metres along it, and across it where it gapes most. As wide as long
    /// is a burn.
    pub length: f32,
    pub width: f32,
    /// Degrees it is turned from level, counter-clockwise as it is faced.
    #[serde(default)]
    pub tilt: f32,
    /// Degrees round the body from where the blow came, to the body's left.
    #[serde(default)]
    pub turn: f32,
    /// Metres the longest run of blood goes down from it.
    #[serde(default)]
    pub runs: f32,
    /// How many cuts lie side by side, one after another, and how far apart
    /// (m): the teeth of a saw.
    #[serde(default = "one_u32")]
    pub count: u32,
    #[serde(default)]
    pub apart: f32,
    /// What a `burn` was made with, and how much of its heat it keeps once it
    /// has come, 0 (it cools over the skin's `spread_ms`) to 1.
    #[serde(default)]
    pub stamp: Stamp,
    #[serde(default)]
    pub keeps: f32,
    /// Stitches drawn across it, up to 12: a wound sewn shut.
    #[serde(default)]
    pub stitches: u32,
}

/// The shape of a `burn`.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Stamp {
    /// A hammer's face: a square with its corners beaten off, sunk in.
    #[default]
    Face,
    /// A disc with uneven rays: the sun, branded.
    Sun,
    /// A soft, glowing place that sags in `runs`.
    Melt,
    /// Clots of slag all round the limb.
    Spatter,
    /// No mark of its own size: a band of light that sinks through all the
    /// skin's regions, from the head to the soles.
    Sink,
}

impl Stamp {
    /// Its number in `skin.wesl`.
    pub(crate) const fn id(self) -> f32 {
        match self {
            Self::Face => 0.0,
            Self::Sun => 1.0,
            Self::Melt => 2.0,
            Self::Spatter => 3.0,
            Self::Sink => 4.0,
        }
    }
}

const fn wound_axis() -> [f32; 3] {
    [0.0, 1.25, 0.0]
}
const fn wound_radius() -> f32 {
    0.17
}
/// The most cuts of one wound (`skin.wesl` goes through them all).
const MAX_CUTS: u32 = 4;

fn glow_key() -> String {
    "glow".into()
}
fn white_key() -> String {
    "white".into()
}
fn deep_key() -> String {
    "obsidian-1".into()
}
const fn skin_opacity() -> f32 {
    0.95
}
const fn skin_scale() -> f32 {
    9.0
}
const fn skin_gloss() -> f32 {
    0.6
}
const fn skin_glow() -> f32 {
    1.5
}
const fn skin_pulse() -> [f32; 2] {
    [0.4, 1.0]
}
const fn skin_lift() -> f32 {
    0.004
}
const fn skin_spread_ms() -> u32 {
    700
}
const fn skin_fade_ms() -> u32 {
    600
}

/// The most a skin stands off the body (m).
const MAX_LIFT: f32 = 0.03;

/// A `skin` resolved: its regions bits, its colours linear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Skin {
    pub regions: u16,
    pub pattern: SkinPattern,
    pub color: Vec3,
    pub deep: Vec3,
    pub edge: Vec3,
    pub hot: Vec3,
    pub cover: f32,
    pub opacity: f32,
    pub scale: f32,
    pub gloss: f32,
    pub dust: f32,
    pub glow: f32,
    pub pulse: [f32; 2],
    pub lift: f32,
    pub from: SkinFrom,
    /// Seconds.
    pub spread: f32,
    pub fade: f32,
    /// The flames off the body that wears it, if its look has any.
    pub flames: Option<Flames>,
    /// Its cut, for the `wound` and `burn` patterns.
    pub wound: Option<WoundFile>,
    /// What its caster must have dealt for it to cover the body.
    pub charge: Option<u32>,
}

impl SkinFile {
    /// Resolved in a look of `colors` (core, glow, accent); checked first.
    pub(crate) fn resolve(&self, colors: &[Vec3; 3]) -> Skin {
        let hue = |key: &str| Hue::parse(key).unwrap_or(Hue::Glow).resolve(colors);
        Skin {
            regions: self
                .regions
                .iter()
                .filter_map(|name| region_bits(name))
                .fold(0, |all, bits| all | bits),
            pattern: self.pattern,
            color: hue(&self.color),
            deep: hue(&self.deep),
            edge: hue(&self.edge),
            hot: hue(&self.hot),
            cover: self.cover,
            opacity: self.opacity,
            scale: self.scale,
            gloss: self.gloss,
            dust: self.dust,
            glow: self.glow,
            pulse: self.pulse,
            lift: self.lift,
            from: self.from,
            spread: self.spread_ms as f32 / 1000.0,
            fade: self.fade_ms as f32 / 1000.0,
            flames: None,
            wound: self.wound,
            charge: self.charge,
        }
    }
}

/// Checks a look's `skin`: it lasts with an aura, on regions a kit has, in
/// colours of the palette, its numbers in bounds.
fn check_skin(at: &str, skin: &SkinFile, aura: bool, errors: &mut Vec<String>) {
    let at = format!("{at}.skin");
    if !aura {
        errors.push(format!(
            "{PATH}: `{at}` is drawn while the look's aura lasts, and the look has no `aura`"
        ));
    }
    check_skin_parts(&at, skin, errors);
}

/// Checks an impact's `mark`: a wound or a burn, gone when its moment is.
fn check_mark(at: &str, mark: &SkinFile, lasts: u32, errors: &mut Vec<String>) {
    let at = format!("{at}.impact.mark");
    if !matches!(mark.pattern, SkinPattern::Wound | SkinPattern::Burn) {
        errors.push(format!(
            "{PATH}: `{at}`: a blow leaves a mark of `pattern = \"wound\"` or `\"burn\"`; what covers a body goes with an aura, as `skin`"
        ));
    }
    if mark.fade_ms > lasts {
        errors.push(format!(
            "{PATH}: `{at}.fade_ms` {} is longer than its impact ({lasts})",
            mark.fade_ms
        ));
    }
    check_skin_parts(&at, mark, errors);
}

/// Checks a skin's cut: only a `wound` or a `burn` has one, and needs it.
fn check_wound(at: &str, skin: &SkinFile, errors: &mut Vec<String>) {
    let marks = matches!(skin.pattern, SkinPattern::Wound | SkinPattern::Burn);
    let wound = match (&skin.wound, marks) {
        (Some(wound), true) => wound,
        (None, false) => return,
        _ => {
            errors.push(format!(
                "{PATH}: `{at}`: `pattern = \"wound\"` or `\"burn\"` and a `wound` go together"
            ));
            return;
        }
    };
    let at = format!("{at}.wound");
    for (axis, value, low, high) in [
        ("left", wound.axis[0], -1.0, 1.0),
        ("up", wound.axis[1], 0.0, 2.2),
        ("forward", wound.axis[2], -0.5, 0.5),
    ] {
        range(errors, &format!("{at}.axis {axis}"), value, low, high);
    }
    for (field, value, low, high) in [
        ("radius", wound.radius, 0.02, 0.5),
        ("length", wound.length, 0.03, 1.2),
        ("width", wound.width, 0.005, 0.6),
        ("tilt", wound.tilt, -180.0, 180.0),
        ("turn", wound.turn, -180.0, 180.0),
        ("runs", wound.runs, 0.0, 1.0),
        ("apart", wound.apart, 0.0, 0.5),
        ("keeps", wound.keeps, 0.0, 1.0),
    ] {
        range(errors, &format!("{at}.{field}"), value, low, high);
    }
    count(errors, &format!("{at}.count"), wound.count, 1, MAX_CUTS);
    count(errors, &format!("{at}.stitches"), wound.stitches, 0, 12);
    if wound.stitches > 0 && skin.pattern == SkinPattern::Burn {
        errors.push(format!("{PATH}: `{at}`: a burn takes no `stitches`"));
    }
}

/// Checks what a `skin` and a `mark` have in common.
fn check_skin_parts(at: &str, skin: &SkinFile, errors: &mut Vec<String>) {
    check_wound(at, skin, errors);
    if skin.regions.is_empty() {
        errors.push(format!("{PATH}: `{at}.regions` names no region"));
    }
    for name in &skin.regions {
        if region_bits(name).is_none() {
            let known: Vec<&str> = REGIONS
                .iter()
                .map(|(id, _)| *id)
                .chain(REGION_GROUPS.iter().map(|(id, _)| *id))
                .chain(["armor", "helmet", "hair"])
                .collect();
            errors.push(format!(
                "{PATH}: `{at}.regions` `{name}` is not a body region; one of {}",
                known.join(", ")
            ));
        }
    }
    let sinks = skin.pattern == SkinPattern::Burn
        && skin.wound.as_ref().is_some_and(|w| w.stamp == Stamp::Sink);
    if skin.pattern != SkinPattern::Slag && !sinks && skin.regions.iter().any(|name| name == "hair")
    {
        errors.push(format!(
            "{PATH}: `{at}.regions` names `hair`, which only `slag` and a `burn` that sinks are drawn on"
        ));
    }
    if skin.charge.is_some_and(|all| all == 0)
        || skin.charge.is_some() && skin.pattern != SkinPattern::Slag
    {
        errors.push(format!(
            "{PATH}: `{at}.charge` is damage above 0, and only `slag` comes on with it"
        ));
    }
    for (field, key) in [
        ("color", &skin.color),
        ("deep", &skin.deep),
        ("edge", &skin.edge),
        ("hot", &skin.hot),
    ] {
        if Hue::parse(key).is_none() {
            errors.push(format!(
                "{PATH}: `{at}.{field}` `{key}` is neither `core`, `glow`, `accent`, `white` nor a swatch of docs/palette.json"
            ));
        }
    }
    range(errors, &format!("{at}.cover"), skin.cover, 0.0, 1.0);
    range(errors, &format!("{at}.opacity"), skin.opacity, 0.0, 1.0);
    range(errors, &format!("{at}.scale"), skin.scale, 0.5, 60.0);
    range(errors, &format!("{at}.gloss"), skin.gloss, 0.0, 1.0);
    range(errors, &format!("{at}.dust"), skin.dust, 0.0, 1.0);
    range(
        errors,
        &format!("{at}.glow"),
        skin.glow,
        0.0,
        MAX_BRIGHTNESS,
    );
    range(
        errors,
        &format!("{at}.pulse depth"),
        skin.pulse[0],
        0.0,
        1.0,
    );
    range(
        errors,
        &format!("{at}.pulse beats"),
        skin.pulse[1],
        0.0,
        4.0,
    );
    range(errors, &format!("{at}.lift"), skin.lift, 0.0, MAX_LIFT);
    count(
        errors,
        &format!("{at}.spread_ms"),
        skin.spread_ms,
        0,
        MAX_MS,
    );
    count(
        errors,
        &format!("{at}.fade_ms"),
        skin.fade_ms,
        1,
        MAX_EDGE_MS,
    );
}

/// `flames`, as written: tongues of flame rooted on the limbs of a body
/// wearing the look's `skin`, from its burning front on until it ends.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct FlamesFile {
    /// Metres the longest reach, on a body `stature` tall, and how wide.
    pub length: f32,
    pub width: f32,
    /// The fire's colour and its heart's: `core`, `glow`, `accent`, `white`
    /// or a swatch.
    #[serde(default = "glow_key")]
    pub color: String,
    #[serde(default = "core")]
    pub hot: String,
    #[serde(default = "one")]
    pub brightness: f32,
    /// How much they hide what is behind them, 0 to 1.
    #[serde(default)]
    pub cover: f32,
    /// How much longer they burn as they catch, and how long until they
    /// have settled.
    #[serde(default = "one")]
    pub surge: f32,
    #[serde(default)]
    pub settle_ms: u32,
}

/// `flames` resolved: colours linear and lit, times in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Flames {
    pub length: f32,
    pub width: f32,
    pub body: Vec3,
    pub hot: Vec3,
    pub cover: f32,
    pub surge: f32,
    pub settle: f32,
}

impl FlamesFile {
    /// Resolved in a look of `colors` (core, glow, accent); checked first.
    fn resolve(&self, colors: &[Vec3; 3]) -> Flames {
        let hue = |key: &str| Hue::parse(key).unwrap_or(Hue::Glow).resolve(colors);
        Flames {
            length: self.length,
            width: self.width,
            body: hue(&self.color) * self.brightness,
            hot: hue(&self.hot) * self.brightness,
            cover: self.cover,
            surge: self.surge,
            settle: self.settle_ms as f32 / 1000.0,
        }
    }
}

/// Checks a look's `flames`: on a body wearing its `skin`, in colours of the
/// palette, its numbers in bounds.
fn check_flames(at: &str, flames: &FlamesFile, skin: bool, errors: &mut Vec<String>) {
    let at = format!("{at}.flames");
    if !skin {
        errors.push(format!(
            "{PATH}: `{at}` burn on a body wearing the look's `skin`, and the look has none"
        ));
    }
    for (field, key) in [("color", &flames.color), ("hot", &flames.hot)] {
        if Hue::parse(key).is_none() {
            errors.push(format!(
                "{PATH}: `{at}.{field}` `{key}` is neither `core`, `glow`, `accent`, `white` nor a swatch of docs/palette.json"
            ));
        }
    }
    for (field, value, low, high) in [
        ("length", flames.length, 0.05, 2.0),
        ("width", flames.width, 0.02, 1.0),
        ("brightness", flames.brightness, 0.0, MAX_BRIGHTNESS),
        ("cover", flames.cover, 0.0, 1.0),
        ("surge", flames.surge, 1.0, 3.0),
    ] {
        range(errors, &format!("{at}.{field}"), value, low, high);
    }
    count(
        errors,
        &format!("{at}.settle_ms"),
        flames.settle_ms,
        0,
        MAX_MS,
    );
}
