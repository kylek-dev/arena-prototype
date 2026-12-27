//! Weapon glows in the visuals registry (ADR 0150): `[glows.<id>]`, how an
//! enchanted blade shines, what trails behind it, the light it throws and
//! what it sheds. Players call them infusions; the code keeps "glow". Checked and resolved
//! with the rest of `visuals.toml`; `weapon_glow` draws them over the part
//! each weapon model marks as its `Glow`, so nothing here says where a
//! blade is. Which glow a
//! player owns and wears is the economy's (its catalogue names the same
//! ids); nothing here is a rule.
use std::collections::BTreeMap;

use bevy::math::{Vec3, Vec4};
use serde::Deserialize;

use super::fx_data::{self, EmitterFile, FxTint, Kind, range};
use super::registry::PATH;
use crate::palette;

/// Bounds the file's glow numbers are checked against.
const MAX_BRIGHTNESS: f32 = 12.0;
/// The aura of a dagger reaches at most this far from the blade's line (m):
/// further, and it washes over the whole body (ADR 0180).
const MAX_HALO_WIDTH: f32 = 0.3;
/// And at least this far, unless there is none: nearer, and it draws the
/// blade's outline again, the bubble the user refused.
const MIN_HALO_WIDTH: f32 = 0.08;
/// What a blade sheds lives at most this long (s) and falls at most this
/// far (m), so it stays by the blade and off the legs.
const MAX_SHED_LIFE: f32 = 0.9;
const MAX_SHED_FALL: f32 = 0.3;
/// The room a glow's air may take beside, below or above a dagger (m).
const MAX_ROOM: f32 = 0.7;
/// The furthest a skin may stand off a dagger's steel (m): further, and it is
/// a second blade round the first.
const MAX_SKIN: f32 = 0.12;
const MAX_PULSES: f32 = 8.0;
const MAX_FLOW: f32 = 10.0;
const MAX_TRAIL_SPEED: f32 = 50.0;
/// A glow's light: at most this bright (1 is the effects' light of
/// brightness 1, `fx::LUMENS`) and this far (m).
const MAX_LIGHT: f32 = 0.2;
const MAX_LIGHT_RANGE: f32 = 6.0;
const MAX_FLICKER_RATE: f32 = 30.0;
/// Pattern grain and speed, as multiples of the pattern's own.
const MAX_PATTERN: f32 = 8.0;
/// An aura's lobes drift at most this fast (m/s), up or down the blade.
const MAX_DRIFT: f32 = 4.0;
/// What a glow sheds and holds: lists of emitters, pieces along the blade,
/// orbs round it, and the longest between two strikes (s).
const MAX_SHED: usize = 4;
pub(crate) const MAX_STUDS: usize = 12;
pub(crate) const MAX_ORBS: usize = 6;
const MAX_ORBIT_RADIUS: f32 = 0.5;
const MAX_ORBIT_SPEED: f32 = 4.0;
const MAX_STRIKE_EVERY: f32 = 20.0;
const MAX_REACH: f32 = 3.0;
/// The blade length (m) a shed emitter's `rate` is written for: a longer
/// blade sheds more, by the square root of how much longer, so a
/// greatsword is richer than a dagger without burying it.
pub(crate) const REFERENCE_LENGTH: f32 = 0.6;

/// What an infusion has made of the blade (`weapon_glow.wesl`): its matter,
/// where its light breaks out of that, and how each moves.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Pattern {
    /// Steel from the fire, hot in patches, under flaking scale.
    #[default]
    Forge,
    /// Metal burnt black, its branched scars glowing; arcs at odd moments.
    Storm,
    /// Dirty white rime in splinters from both edges, over cold black steel.
    Frost,
    /// Black that eats the light in bites; scraps of it left in the middle.
    Void,
    /// Basalt plates, lava in the cracks between them.
    Molten,
    /// Rough letters burnt into black steel, each flaring and dying alone.
    Runes,
    /// Bile, thick and dark, bright where it is thin, on eaten metal.
    Venom,
    /// Grey rock broken open on raw crystal, its faces dark or lit.
    Crystal,
    /// Ragged tongues of dead fire off a black blade.
    Spectral,
    /// Scorched gilding lifting off, a strong light behind its cracks.
    Gilt,
    /// Charcoal under white ash, alive only down in its cracks.
    Smoke,
    /// Steel scored by a whetstone, oiled, its bevel bare.
    Sheen,
    /// Clear black ice, clouded and split, light deep in it.
    Ice,
    /// Wet blood, near black where it is thick, running to the point.
    Blood,
    /// A black blade split down a crooked line, light standing in the gap.
    Rift,
    /// Tarnished cratered silver, a cold light crossing it.
    Lunar,
}

/// What stands in the air round the blade: its shape and how that moves
/// (`weapon_glow.wesl`), what an infusion is told by from the game's
/// camera, before its colour.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub(crate) enum AirForm {
    /// A soft torn light along the blade.
    #[default]
    Haze,
    /// Clotted blood that covers it and hangs from it in ropes, which neck
    /// and snap.
    Clots,
    /// Arcs that crawl on black steel, and now and then a great forked bolt.
    Arcs,
    /// Broken ice grown out of it, lit from inside.
    Shards,
    /// A hole that swallows the light, a torn disc of it going in.
    Maw,
}

impl AirForm {
    /// Whether it covers the blade in a skin of its own art.
    pub(crate) fn wears_skin(self) -> bool {
        matches!(self, Self::Clots | Self::Arcs | Self::Shards)
    }
}

/// The air as written: `form`, and the room it needs about a dagger 0.3 m
/// long, on the eye's own axes (m): to the sides, below and above. More on
/// a longer blade, by the square root. One that wears a skin says how far
/// that stands off the steel at most (`skin`, m, likewise), the one or two
/// places along the blade where it does (`at`, 0 to 1), and how far from
/// there it thins (`wide`, 0 to 1).
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct AirFile {
    pub form: AirForm,
    #[serde(default)]
    pub side: f32,
    #[serde(default)]
    pub down: f32,
    #[serde(default)]
    pub up: f32,
    #[serde(default)]
    pub skin: f32,
    #[serde(default)]
    pub at: [f32; 2],
    #[serde(default)]
    pub wide: f32,
}

impl AirFile {
    /// Its form's number in the shader, and its room.
    pub(crate) fn room(self) -> [f32; 4] {
        [f32::from(self.form as u8), self.side, self.down, self.up]
    }

    /// Where its skin is thickest, how wide about there, and how far off.
    pub(crate) fn place(self) -> [f32; 4] {
        [self.at[0], self.at[1], self.wide.max(0.01), self.skin]
    }
}

impl Pattern {
    /// Its number in the shader.
    pub(crate) fn id(self) -> f32 {
        f32::from(self as u8)
    }
}

/// A glow as written.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct GlowFile {
    /// `core`: the white-hot cutting edge; `glow`: the light's own colour;
    /// `accent`: what trails behind it (its smoke or its deep light).
    pub tint: FxTint,
    /// The blade's light leant toward a second swatch, by 0 to 1: a blend
    /// whose anchors are both swatches (docs/palette.json).
    #[serde(default)]
    pub lean: Option<Lean>,
    /// The saturated swatch of the light in the air round it, deep far out.
    pub outer: String,
    /// Brightness of its light.
    pub body: f32,
    /// Brightness of the bare metal along its cutting edge.
    pub edge: f32,
    /// Brightness of its outline, where the eye grazes the steel.
    pub rim: f32,
    /// How far the blade is the infusion's matter rather than its own
    /// steel, 0 to 1.
    #[serde(default = "burning")]
    pub veil: f32,
    /// Brightness of its hottest places.
    #[serde(default = "one")]
    pub heart: f32,
    /// How much of it is dark crust and soot rather than light, 0 to 1.
    #[serde(default = "middle")]
    pub grime: f32,
    /// Brightness of the aura, the light in the air round the blade (0: none
    /// is drawn), and how far it reaches from the blade's line on a dagger
    /// 0.3 m long (m); further on a longer blade, by the square root.
    pub halo: f32,
    pub halo_width: f32,
    /// How far smoke tears that air into rags and soot, 0 (whole) to 1.
    #[serde(default = "burning")]
    pub rag: f32,
    /// What stands in that air; a haze unless given.
    #[serde(default)]
    pub air: AirFile,
    /// How much its light also covers what is behind it where it shines, 0
    /// to 1, so its colour holds over the pale sunlit floor.
    #[serde(default)]
    pub cover: f32,
    /// How broken its edge line is, 0 (whole) to 1 (in pieces).
    #[serde(default)]
    pub torn: f32,
    /// Blade lengths a second its light runs up toward the tip.
    #[serde(default)]
    pub flow: f32,
    /// How deep it gutters (0 to 1), and flickers a second, uneven ones.
    #[serde(default)]
    pub pulse: [f32; 2],
    /// What it leaves behind while the blade moves.
    #[serde(default)]
    pub trail: Option<TrailFile>,
    /// How the light moves over the blade, and its grain and speed (1:
    /// the pattern's own).
    #[serde(default)]
    pub pattern: Pattern,
    #[serde(default = "one")]
    pub pattern_scale: f32,
    #[serde(default = "one")]
    pub pattern_speed: f32,
    /// How far its aura is stained darkness in the accent instead of light,
    /// 0 to 1.
    #[serde(default)]
    pub dark: f32,
    /// How fast the aura's lobes run toward the tip, or toward the guard
    /// when negative; 0: each sways in its place.
    #[serde(default)]
    pub drift: f32,
    /// The light it throws on the hand, arm and floor.
    #[serde(default)]
    pub light: Option<LightFile>,
    /// Particles shed from the blade while it is held.
    #[serde(default)]
    pub shed: Vec<ShedFile>,
    /// Pieces standing out from its edges (crystals).
    #[serde(default)]
    pub studs: Option<StudsFile>,
    /// The blade under a painted coat instead of its shell (ADR 0200).
    #[serde(default)]
    pub coat: Option<Coat>,
    /// The same set into the carving of a weapon that has a map of it.
    #[serde(default)]
    pub carved: Option<CarvedFile>,
    /// Orbs circling the blade.
    #[serde(default)]
    pub orbit: Option<OrbitFile>,
    /// Now and then, something from the tip to the ground (an arc).
    #[serde(default)]
    pub strike: Option<StrikeFile>,
}

const fn one() -> f32 {
    1.0
}

const fn burning() -> f32 {
    0.8
}

const fn whole() -> f32 {
    1.0
}

const fn middle() -> f32 {
    0.5
}

/// A glow's light: no shadows, turned away from its bearer, in its glow
/// colour, at `at` along the blade (0 the heel, 1 the tip).
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct LightFile {
    /// 1 is an effect light of brightness 1 (`fx::LUMENS`).
    pub brightness: f32,
    /// Metres.
    pub range: f32,
    /// How deep it flickers, 0 to 1, and how fast (flickers a second).
    #[serde(default)]
    pub flicker: f32,
    #[serde(default)]
    pub flicker_rate: f32,
    #[serde(default = "middle")]
    pub at: f32,
}

/// Particle emitters run all the time along the blade from `from` to `to`
/// (0 the heel, 1 the tip), born anywhere on that line (`shape = "line"`).
/// Their `rate` is for a blade [`REFERENCE_LENGTH`] long.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct ShedFile {
    pub emit: Vec<String>,
    /// Whether it is fog: written for a dagger and larger on a longer
    /// blade, laid along the whole way of a swing, and drawn after its
    /// bearer rather than left where they were.
    #[serde(default)]
    pub fog: bool,
    #[serde(default)]
    pub from: f32,
    #[serde(default = "whole")]
    pub to: f32,
}

/// `count` pieces on the blade's edges from `from` to `to`, sides taken in
/// turn, unevenly spaced, each standing out from the edge: mesh or sprite
/// emitters drawn there every frame (a mesh with `orient = "path"` points
/// out of the edge, its `size` its length).
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct StudsFile {
    pub emit: Vec<String>,
    pub count: u32,
    /// How far each leans from straight out toward the tip, 0 to 1.
    #[serde(default)]
    pub lean: f32,
    #[serde(default)]
    pub from: f32,
    #[serde(default = "whole")]
    pub to: f32,
}

/// The infusion set into a weapon's carving (`weapon_glow/carved.rs`) instead
/// of its coat: how bright its light, how bright what it lights beside it, how
/// high it stands and how deep it looks; `extra` is its `carved.wesl`'s. And
/// what rises from the whole head, in place of the glow's own `shed`.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct CarvedFile {
    #[serde(default = "one")]
    pub light: f32,
    #[serde(default = "one")]
    pub edge: f32,
    #[serde(default = "one")]
    pub relief: f32,
    #[serde(default = "one")]
    pub depth: f32,
    #[serde(default)]
    pub extra: [f32; 4],
    /// Lightning round the head, of an infusion whose cards are that.
    #[serde(default)]
    pub bolts: Option<Bolts>,
    #[serde(default)]
    pub shed: Vec<CarvedShedFile>,
}

/// An infusion's bolts on a carved weapon: how many pieces they are made of,
/// how bright they are, how far they reach at least and at most (m, on a
/// dagger) and how often each strikes in a second.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bolts {
    pub cards: u8,
    pub light: f32,
    pub reach: [f32; 2],
    pub often: f32,
}

/// Emitters born on a line across the head: `at` how far up it (0 its foot, 1
/// its top), `spread` how much of its width.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct CarvedShedFile {
    pub emit: Vec<String>,
    #[serde(default)]
    pub fog: bool,
    pub at: f32,
    #[serde(default = "whole")]
    pub spread: f32,
}

/// [`CarvedFile`], resolved.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Carved {
    pub light: f32,
    pub edge: f32,
    pub relief: f32,
    pub depth: f32,
    pub extra: [f32; 4],
    pub bolts: Option<Bolts>,
    /// Each list's emitters, how far up and how wide, and whether it is fog.
    pub shed: Vec<(Vec<u16>, [f32; 2], bool)>,
}

/// The blade under a painted coat (`weapon_glow/coat.rs`): how bright the
/// light in it is, how bright its edges, how high its relief stands and how
/// deep it looks, each 1 as painted. Then the painted sheets on its edges:
/// how bright (0: none), how far they reach (1 as made), and in blade widths
/// how high the painting stands and how long it is, how far the sheets lean
/// apart (radians), and where they begin along the blade. Then the cards round
/// it, for bolts and moons only: how many (0: none) and how bright; the air is
/// `shed`. `extra` is the infusion's own shaders': the blade and the edges read
/// it as well as the cards, so it stays when `cards` goes.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Coat {
    pub light: f32,
    pub edge: f32,
    pub relief: f32,
    pub depth: f32,
    #[serde(default)]
    pub fringe: f32,
    #[serde(default = "one")]
    pub reach: f32,
    #[serde(default = "tall")]
    pub tall: f32,
    #[serde(default = "long")]
    pub long: f32,
    #[serde(default = "open")]
    pub open: f32,
    #[serde(default = "tenth")]
    pub from: f32,
    #[serde(default)]
    pub cards: u8,
    #[serde(default = "one")]
    pub air: f32,
    #[serde(default)]
    pub extra: [f32; 4],
    /// Ropes of liquid round it.
    #[serde(default)]
    pub coil: Option<Coil>,
    /// The charge on it and round it.
    #[serde(default)]
    pub plasma: Option<Plasma>,
}

/// A blade charged with plasma (`levin-edge/{blade,air}.wesl`): white in its
/// middle, then the mid colour, then the outer one. Colours are linear and may
/// go past 1; the light of all three is added to what is behind it.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Plasma {
    /// How many times brighter than white the middle of the blade and of each
    /// arc is: past about 1.5 it blooms.
    pub core_hdr_intensity: f32,
    pub core_color: [f32; 3],
    /// The arcs and the wisps on the steel.
    pub mid_color: [f32; 3],
    /// The soft fringe.
    pub outer_color: [f32; 3],
    /// How fast the wisps run from heel to tip (1 as made).
    pub scroll_speed: f32,
    /// Half an arc's white middle at its root (m).
    pub arc_thickness: f32,
    /// How far the plasma stands off the steel (m).
    pub blade_envelope_radius: f32,
    /// How many arcs at most at a time.
    pub arcs: u8,
    /// How far one reaches from the blade, at least and at most (m, on a
    /// dagger).
    pub arc_reach: [f32; 2],
    /// They come in bursts, a new pattern each time: how many flashes one
    /// has, how long a flash lasts, the dark between two of them and the dark
    /// after the last (s), and how uneven that rest is (0: a steady beat, 1:
    /// from none to twice as long).
    pub arc_flashes: u8,
    pub arc_flash_seconds: f32,
    pub arc_gap_seconds: f32,
    pub arc_rest_seconds: f32,
    pub arc_rest_random: f32,
    /// 1: all arcs flash at once; 0: each on its own clock.
    pub arc_together: f32,
    /// How many times a second an arc changes its fine shape while it shows
    /// (0: it holds), how crooked it is and how long its limbs are (1 as made).
    pub arc_snap: f32,
    pub arc_jagged: f32,
    pub arc_branches: f32,
    /// The glow round the blade: 0 in thin licks, 1 even and soft; and how
    /// bright it is (1 as made).
    pub glow_softness: f32,
    pub glow_brightness: f32,
}

impl Plasma {
    /// As the shaders read it: core and its brightness, mid and the speed,
    /// outer and the arcs' thickness, then the envelope, the arcs' reach and
    /// flashes, and the rest in the order of the fields.
    pub(crate) fn uniform(plasma: Option<Self>) -> [Vec4; 7] {
        plasma.map_or([Vec4::ZERO; 7], |p| {
            [
                Vec3::from(p.core_color).extend(p.core_hdr_intensity),
                Vec3::from(p.mid_color).extend(p.scroll_speed),
                Vec3::from(p.outer_color).extend(p.arc_thickness),
                Vec4::new(
                    p.blade_envelope_radius,
                    p.arc_reach[0],
                    p.arc_reach[1],
                    f32::from(p.arc_flashes),
                ),
                Vec4::new(
                    p.arc_flash_seconds,
                    p.arc_gap_seconds,
                    p.arc_rest_seconds,
                    p.arc_rest_random,
                ),
                Vec4::new(p.arc_together, p.arc_snap, p.arc_jagged, p.arc_branches),
                Vec4::new(p.glow_softness, p.glow_brightness, 0.0, 0.0),
            ]
        })
    }
}

/// Ropes of liquid round a blade (`weapon_glow/coil.rs`). Sizes are in parts
/// of the blade's width.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Coil {
    /// How many: the first is the heaviest.
    pub strands: u8,
    /// How often one goes round a blade six times as long as wide, more on a
    /// slimmer one; 0: it lies along the blade.
    pub turns: f32,
    /// How far it stands off the edges, and how thick it is.
    pub radius: f32,
    pub thickness: f32,
    /// Where it begins and ends along the blade (0 the heel, 1 the tip).
    pub from: f32,
    #[serde(default = "whole")]
    pub to: f32,
    /// How often it is torn through, how far its threads part, and how many
    /// tongues and drops it throws.
    #[serde(default = "one")]
    pub torn: f32,
    #[serde(default = "one")]
    pub braid: f32,
    #[serde(default = "one")]
    pub spray: f32,
    /// Over 0 it is no rope but slime lying this thick on the blade from one
    /// edge (`weapon_glow/slime.rs`), and how many strings hang from it.
    #[serde(default)]
    pub slab: f32,
    #[serde(default)]
    pub strings: u8,
    /// The light in it, how clear it is, how fast it runs, how far it drips.
    #[serde(default = "one")]
    pub light: f32,
    #[serde(default = "one")]
    pub clear: f32,
    #[serde(default = "one")]
    pub flow: f32,
    #[serde(default = "one")]
    pub drip: f32,
}

impl Coil {
    /// Every number of it, what its mesh depends on first.
    pub(crate) fn numbers(&self) -> [(&'static str, f32, f32, f32); 15] {
        [
            ("strands", f32::from(self.strands), 1.0, 4.0),
            ("turns", self.turns, 0.0, 5.0),
            ("radius", self.radius, 0.0, 1.0),
            ("thickness", self.thickness, 0.04, 0.6),
            ("from", self.from, 0.0, 0.9),
            ("to", self.to, 0.1, 1.0),
            ("torn", self.torn, 0.0, 3.0),
            ("braid", self.braid, 0.0, 3.0),
            ("spray", self.spray, 0.0, 3.0),
            ("slab", self.slab, 0.0, 0.3),
            ("strings", f32::from(self.strings), 0.0, 6.0),
            ("light", self.light, 0.0, 4.0),
            ("clear", self.clear, 0.0, 4.0),
            ("flow", self.flow, 0.0, 4.0),
            ("drip", self.drip, 0.0, 4.0),
        ]
    }
}

const fn tall() -> f32 {
    0.38
}
const fn long() -> f32 {
    4.0
}
const fn open() -> f32 {
    0.42
}
const fn tenth() -> f32 {
    0.1
}

/// The most cards a coat has: Thunder Vein's six bolts of 24 pieces each.
const MAX_CARDS: u8 = 240;
const MAX_ARCS: u8 = 24;

/// `count` orbs circling the blade's line between `from` and `to`, each at
/// its own pace about `speed` turns a second, `radius` metres out, drifting
/// up and down it: sprite, mesh and particle emitters run at each.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct OrbitFile {
    pub emit: Vec<String>,
    pub count: u32,
    pub radius: f32,
    pub speed: f32,
    #[serde(default)]
    pub from: f32,
    #[serde(default = "whole")]
    pub to: f32,
}

/// Every `every` seconds, by `chance`, a one-off moment along a line from
/// the blade's tip to the ground up to `reach` metres away: ribbons along
/// it, particles at its end (`at = "to"`).
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct StrikeFile {
    pub emit: Vec<String>,
    pub every: f32,
    pub chance: f32,
    pub reach: f32,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Lean {
    pub toward: String,
    pub by: f32,
}

/// A glow's trail: ribbon emitters drawn like a weapon swing's wake (ADR
/// 0144), their sizes and offsets in blade lengths, while the tip moves at
/// least `speed` m/s beside its bearer in a strike of its hand: never at a
/// run (ADR 0200).
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct TrailFile {
    pub emit: Vec<String>,
    pub speed: f32,
}

/// A glow resolved: its colours linear, its trail's emitters indices.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Glow {
    pub id: String,
    /// Core, glow (leant) and accent.
    pub colors: [Vec3; 3],
    pub outer: Vec3,
    pub veil: f32,
    pub heart: f32,
    pub grime: f32,
    pub rag: f32,
    pub body: f32,
    pub edge: f32,
    pub rim: f32,
    pub halo: f32,
    pub halo_width: f32,
    pub air: AirFile,
    pub cover: f32,
    pub torn: f32,
    pub flow: f32,
    pub pulse: [f32; 2],
    pub trail: Vec<u16>,
    pub trail_speed: f32,
    pub pattern: Pattern,
    pub pattern_scale: f32,
    pub pattern_speed: f32,
    pub dark: f32,
    pub drift: f32,
    pub light: Option<GlowLight>,
    /// Each list's emitters, and from and to along the blade.
    pub shed: Vec<(Vec<u16>, [f32; 2], bool)>,
    pub studs: Option<Studs>,
    pub coat: Option<Coat>,
    pub carved: Option<Carved>,
    pub orbit: Option<Orbit>,
    pub strike: Option<Strike>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GlowLight {
    pub brightness: f32,
    pub range: f32,
    pub flicker: f32,
    pub flicker_rate: f32,
    pub at: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Studs {
    pub emit: Vec<u16>,
    pub count: usize,
    pub lean: f32,
    pub span: [f32; 2],
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Orbit {
    pub emit: Vec<u16>,
    pub count: usize,
    pub radius: f32,
    pub speed: f32,
    pub span: [f32; 2],
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Strike {
    pub emit: Vec<u16>,
    pub every: f32,
    pub chance: f32,
    pub reach: f32,
}

/// Checks that `list` (at `at`) names 1 to `MAX_EMITTERS` emitters, each
/// of one of `kinds`.
fn check_list(
    at: &str,
    list: &[String],
    kinds: &[Kind],
    emitters: &BTreeMap<String, EmitterFile>,
    errors: &mut Vec<String>,
) {
    if list.is_empty() || list.len() > fx_data::MAX_EMITTERS {
        errors.push(format!(
            "{PATH}: `{at}` names {} emitters; 1 to {}",
            list.len(),
            fx_data::MAX_EMITTERS
        ));
    }
    for name in list {
        match emitters.get(name) {
            None => errors.push(format!(
                "{PATH}: `{at}` `{name}` is no emitter of `emitters`"
            )),
            Some(e) if !kinds.contains(&e.kind) => errors.push(format!(
                "{PATH}: `{at}` `{name}` is a {:?}; here only {kinds:?}",
                e.kind
            )),
            Some(e) if e.at == fx_data::At::Palm => errors.push(format!(
                "{PATH}: `{at}` `{name}`: `at = \"palm\"` is a caster's hand as it casts; a blade has none"
            )),
            Some(_) => {}
        }
    }
}

/// How far (m) an emitter's particles can fall in their life: thrown down
/// unless they go up or in to the blade, slowed by their drag.
fn longest_fall(e: &EmitterFile) -> f32 {
    let life = e.life[1];
    let thrown = match e.direction {
        fx_data::Direction::Up if e.cone <= 90.0 => 0.0,
        fx_data::Direction::In => 0.0,
        _ => e.speed[1],
    };
    let coasts = if e.drag > 0.0 {
        (1.0 - (-e.drag * life).exp()) / e.drag
    } else {
        life
    };
    thrown * coasts + 0.5 * e.gravity.max(0.0) * life * life
}

/// Checks a span along the blade, 0 to 1 and in order.
fn check_span(at: &str, from: f32, to: f32, errors: &mut Vec<String>) {
    range(errors, &format!("{at}.from"), from, 0.0, 1.0);
    range(errors, &format!("{at}.to"), to, 0.0, 1.0);
    if from > to {
        errors.push(format!("{PATH}: `{at}`: `from` {from} is past `to` {to}"));
    }
}

/// Checks every glow.
pub(crate) fn check(
    glows: &BTreeMap<String, GlowFile>,
    emitters: &BTreeMap<String, EmitterFile>,
    errors: &mut Vec<String>,
) {
    for (id, glow) in glows {
        let at = format!("glows.{id}");
        if !arena_sim::data::is_vfx_id(id) {
            errors.push(format!(
                "{PATH}: `{at}`: a glow's id is lowercase letters and digits in words joined by single hyphens"
            ));
        }
        let tint = &glow.tint;
        let lean = glow.lean.as_ref().map(|lean| &lean.toward);
        for (which, swatch) in [
            ("tint.core", Some(&tint.core)),
            ("tint.glow", Some(&tint.glow)),
            ("tint.accent", tint.accent.as_ref()),
            ("lean.toward", lean),
            ("outer", Some(&glow.outer)),
        ] {
            if let Some(swatch) = swatch
                && palette::by_id(swatch).is_none()
            {
                errors.push(format!(
                    "{PATH}: `{at}.{which}` `{swatch}` is not a swatch of docs/palette.json"
                ));
            }
        }
        if let Some(lean) = &glow.lean {
            range(errors, &format!("{at}.lean.by"), lean.by, 0.0, 1.0);
        }
        for (name, value, most) in [
            ("body", glow.body, MAX_BRIGHTNESS),
            ("edge", glow.edge, MAX_BRIGHTNESS),
            ("rim", glow.rim, MAX_BRIGHTNESS),
            ("veil", glow.veil, 1.0),
            ("heart", glow.heart, MAX_BRIGHTNESS),
            ("halo", glow.halo, MAX_BRIGHTNESS),
            ("halo_width", glow.halo_width, MAX_HALO_WIDTH),
            ("cover", glow.cover, 1.0),
            ("torn", glow.torn, 1.0),
            ("flow", glow.flow, MAX_FLOW),
            ("pulse depth", glow.pulse[0], 1.0),
            ("pulse rate", glow.pulse[1], MAX_PULSES),
            ("pattern_scale", glow.pattern_scale, MAX_PATTERN),
            ("pattern_speed", glow.pattern_speed, MAX_PATTERN),
            ("dark", glow.dark, 1.0),
            ("grime", glow.grime, 1.0),
            ("rag", glow.rag, 1.0),
        ] {
            range(errors, &format!("{at}.{name}"), value, 0.0, most);
        }
        if glow.halo > 0.0 && glow.halo_width < MIN_HALO_WIDTH {
            errors.push(format!(
                "{PATH}: `{at}.halo_width` {} is a rim round the blade, not a light in the air; \
                 at least {MIN_HALO_WIDTH}",
                glow.halo_width
            ));
        }
        range(
            errors,
            &format!("{at}.drift"),
            glow.drift,
            -MAX_DRIFT,
            MAX_DRIFT,
        );
        for (name, metres) in [
            ("side", glow.air.side),
            ("down", glow.air.down),
            ("up", glow.air.up),
        ] {
            range(errors, &format!("{at}.air.{name}"), metres, 0.0, MAX_ROOM);
        }
        if glow.air.form != AirForm::Haze && glow.air.side <= 0.0 {
            errors.push(format!(
                "{PATH}: `{at}.air`: a form other than a haze needs room at its `side`"
            ));
        }
        range(
            errors,
            &format!("{at}.air.skin"),
            glow.air.skin,
            0.0,
            MAX_SKIN,
        );
        range(errors, &format!("{at}.air.wide"), glow.air.wide, 0.0, 1.0);
        for place in glow.air.at {
            range(errors, &format!("{at}.air.at"), place, 0.0, 1.0);
        }
        if glow.air.form.wears_skin() != (glow.air.skin > 0.0) {
            errors.push(format!(
                "{PATH}: `{at}.air.skin`: `clots`, `arcs` and `shards` wear one, the others none"
            ));
        }
        check_more(&at, glow, emitters, errors);
        let Some(trail) = &glow.trail else {
            continue;
        };
        range(
            errors,
            &format!("{at}.trail.speed"),
            trail.speed,
            0.0,
            MAX_TRAIL_SPEED,
        );
        if trail.emit.len() > fx_data::MAX_EMITTERS || trail.emit.is_empty() {
            errors.push(format!(
                "{PATH}: `{at}.trail.emit` names {} emitters; 1 to {}",
                trail.emit.len(),
                fx_data::MAX_EMITTERS
            ));
        }
        for name in &trail.emit {
            let Some(e) = emitters.get(name) else {
                errors.push(format!(
                    "{PATH}: `{at}.trail.emit` `{name}` is no emitter of `emitters`"
                ));
                continue;
            };
            if e.kind != Kind::Ribbon || e.arc != 0.0 {
                errors.push(format!(
                    "{PATH}: `{at}.trail.emit` `{name}`: a trail is ribbons without an `arc`"
                ));
            }
            if e.life[0] > super::blades::LONGEST {
                errors.push(format!(
                    "{PATH}: `{at}.trail.emit` `{name}`: a trail lives at most {} s",
                    super::blades::LONGEST
                ));
            }
        }
    }
}

/// Checks the lists of particles a glow sheds, each from and to along its
/// line.
fn check_shed(
    at: &str,
    lists: Vec<(&Vec<String>, [f32; 2])>,
    emitters: &BTreeMap<String, EmitterFile>,
    errors: &mut Vec<String>,
) {
    if lists.len() > MAX_SHED {
        errors.push(format!(
            "{PATH}: `{at}` has {} lists; at most {MAX_SHED}",
            lists.len()
        ));
    }
    for (k, (emit, [from, to])) in lists.into_iter().enumerate() {
        let at = format!("{at}[{k}]");
        check_list(
            &format!("{at}.emit"),
            emit,
            &[Kind::Particles],
            emitters,
            errors,
        );
        check_span(&at, from, to, errors);
        for name in emit {
            if emitters.get(name).is_some_and(|e| {
                e.at != fx_data::At::Origin
                    || e.shape != fx_data::Spawn::Line
                    || e.space != fx_data::Space::World
            }) {
                errors.push(format!(
                    "{PATH}: `{at}.emit` `{name}`: what a blade sheds is born on its line \
                     (`shape = \"line\"`, at its origin, in the world)"
                ));
            }
            let Some(e) = emitters.get(name) else {
                continue;
            };
            if e.life[1] > MAX_SHED_LIFE {
                errors.push(format!(
                    "{PATH}: `{at}.emit` `{name}`: what a blade sheds lives at most {MAX_SHED_LIFE} s, not {}",
                    e.life[1]
                ));
            }
            let falls = longest_fall(e);
            if falls > MAX_SHED_FALL {
                errors.push(format!(
                    "{PATH}: `{at}.emit` `{name}`: falls {falls:.2} m; what a blade sheds falls at most {MAX_SHED_FALL} m"
                ));
            }
        }
    }
}

/// Checks a glow's light and what it sheds, holds and strikes.
fn check_more(
    at: &str,
    glow: &GlowFile,
    emitters: &BTreeMap<String, EmitterFile>,
    errors: &mut Vec<String>,
) {
    if let Some(light) = &glow.light {
        for (name, value, most) in [
            ("brightness", light.brightness, MAX_LIGHT),
            ("range", light.range, MAX_LIGHT_RANGE),
            ("flicker", light.flicker, 1.0),
            ("flicker_rate", light.flicker_rate, MAX_FLICKER_RATE),
            ("at", light.at, 1.0),
        ] {
            range(errors, &format!("{at}.light.{name}"), value, 0.0, most);
        }
    }
    let own = glow
        .shed
        .iter()
        .map(|shed| (&shed.emit, [shed.from, shed.to]));
    check_shed(&format!("{at}.shed"), own.collect(), emitters, errors);
    if let Some(carved) = &glow.carved {
        let at = format!("{at}.carved");
        for (name, value) in [
            ("light", carved.light),
            ("edge", carved.edge),
            ("relief", carved.relief),
            ("depth", carved.depth),
        ] {
            range(errors, &format!("{at}.{name}"), value, 0.0, 10.0);
        }
        for value in carved.extra {
            range(errors, &format!("{at}.extra"), value, -20.0, 20.0);
        }
        if let Some(bolts) = &carved.bolts {
            range(errors, &format!("{at}.bolts.light"), bolts.light, 0.0, 20.0);
            range(errors, &format!("{at}.bolts.often"), bolts.often, 0.1, 5.0);
            for reach in bolts.reach {
                range(errors, &format!("{at}.bolts.reach"), reach, 0.0, 2.0);
            }
        }
        for shed in &carved.shed {
            range(errors, &format!("{at}.shed.at"), shed.at, -0.5, 1.5);
            range(errors, &format!("{at}.shed.spread"), shed.spread, 0.0, 1.5);
        }
        let own = carved.shed.iter().map(|shed| (&shed.emit, [0.0, 1.0]));
        check_shed(&format!("{at}.shed"), own.collect(), emitters, errors);
    }
    if let Some(coat) = &glow.coat {
        for (name, value, low, high) in [
            ("light", coat.light, 0.0, 10.0),
            ("edge", coat.edge, 0.0, 10.0),
            ("relief", coat.relief, 0.0, 10.0),
            ("depth", coat.depth, 0.0, 10.0),
            ("fringe", coat.fringe, 0.0, 10.0),
            ("reach", coat.reach, 0.0, 4.0),
            ("tall", coat.tall, 0.05, 3.0),
            ("long", coat.long, 0.5, 16.0),
            ("open", coat.open, 0.0, 1.5),
            ("from", coat.from, 0.0, 0.9),
            ("air", coat.air, 0.0, 10.0),
            ("cards", f32::from(coat.cards), 0.0, f32::from(MAX_CARDS)),
            ("extra", coat.extra[0], -20.0, 20.0),
            ("extra", coat.extra[1], -20.0, 20.0),
            ("extra", coat.extra[2], -20.0, 20.0),
            ("extra", coat.extra[3], -20.0, 20.0),
        ] {
            range(errors, &format!("{at}.coat.{name}"), value, low, high);
        }
        if let Some(plasma) = &coat.plasma {
            let at = format!("{at}.coat.plasma");
            for (name, value, low, high) in [
                ("core_hdr_intensity", plasma.core_hdr_intensity, 0.0, 40.0),
                ("scroll_speed", plasma.scroll_speed, 0.0, 20.0),
                ("arc_thickness", plasma.arc_thickness, 0.0002, 0.03),
                ("arcs", f32::from(plasma.arcs), 0.0, f32::from(MAX_ARCS)),
                ("arc_reach", plasma.arc_reach[0], 0.0, 2.0),
                ("arc_reach", plasma.arc_reach[1], 0.0, 2.0),
                ("arc_flashes", f32::from(plasma.arc_flashes), 1.0, 12.0),
                ("arc_flash_seconds", plasma.arc_flash_seconds, 0.02, 2.0),
                ("arc_gap_seconds", plasma.arc_gap_seconds, 0.0, 2.0),
                ("arc_rest_seconds", plasma.arc_rest_seconds, 0.0, 10.0),
                ("arc_rest_random", plasma.arc_rest_random, 0.0, 1.0),
                ("arc_together", plasma.arc_together, 0.0, 1.0),
                ("arc_snap", plasma.arc_snap, 0.0, 60.0),
                ("arc_jagged", plasma.arc_jagged, 0.0, 4.0),
                ("arc_branches", plasma.arc_branches, 0.0, 4.0),
                ("glow_softness", plasma.glow_softness, 0.0, 1.0),
                ("glow_brightness", plasma.glow_brightness, 0.0, 10.0),
                (
                    "blade_envelope_radius",
                    plasma.blade_envelope_radius,
                    0.005,
                    0.3,
                ),
            ] {
                range(errors, &format!("{at}.{name}"), value, low, high);
            }
            for (name, color) in [
                ("core_color", plasma.core_color),
                ("mid_color", plasma.mid_color),
                ("outer_color", plasma.outer_color),
            ] {
                for value in color {
                    range(errors, &format!("{at}.{name}"), value, 0.0, 10.0);
                }
            }
        }
        if let Some(coil) = &coat.coil {
            for (name, value, low, high) in coil.numbers() {
                range(errors, &format!("{at}.coat.coil.{name}"), value, low, high);
            }
            if coil.from >= coil.to {
                errors.push(format!("{PATH}: `{at}.coat.coil`: `from` is past `to`"));
            }
        }
    }
    if let Some(studs) = &glow.studs {
        let at = format!("{at}.studs");
        check_list(
            &format!("{at}.emit"),
            &studs.emit,
            &[Kind::Mesh, Kind::Sprite],
            emitters,
            errors,
        );
        check_span(&at, studs.from, studs.to, errors);
        range(errors, &format!("{at}.lean"), studs.lean, 0.0, 1.0);
        if !(1..=MAX_STUDS as u32).contains(&studs.count) {
            errors.push(format!(
                "{PATH}: `{at}.count` {}; 1 to {MAX_STUDS}",
                studs.count
            ));
        }
    }
    if let Some(orbit) = &glow.orbit {
        let at = format!("{at}.orbit");
        check_list(
            &format!("{at}.emit"),
            &orbit.emit,
            &[Kind::Sprite, Kind::Mesh, Kind::Particles],
            emitters,
            errors,
        );
        check_span(&at, orbit.from, orbit.to, errors);
        if !(1..=MAX_ORBS as u32).contains(&orbit.count) {
            errors.push(format!(
                "{PATH}: `{at}.count` {}; 1 to {MAX_ORBS}",
                orbit.count
            ));
        }
        range(
            errors,
            &format!("{at}.radius"),
            orbit.radius,
            0.0,
            MAX_ORBIT_RADIUS,
        );
        range(
            errors,
            &format!("{at}.speed"),
            orbit.speed,
            0.0,
            MAX_ORBIT_SPEED,
        );
    }
    if let Some(strike) = &glow.strike {
        let at = format!("{at}.strike");
        check_list(
            &format!("{at}.emit"),
            &strike.emit,
            &[Kind::Ribbon, Kind::Particles, Kind::Sprite],
            emitters,
            errors,
        );
        for name in &strike.emit {
            if emitters
                .get(name)
                .is_some_and(|e| e.kind == Kind::Ribbon && e.arc != 0.0)
            {
                errors.push(format!(
                    "{PATH}: `{at}.emit` `{name}`: a strike's ribbon runs along its line, without an `arc`"
                ));
            }
        }
        range(
            errors,
            &format!("{at}.every"),
            strike.every,
            0.2,
            MAX_STRIKE_EVERY,
        );
        range(errors, &format!("{at}.chance"), strike.chance, 0.0, 1.0);
        range(errors, &format!("{at}.reach"), strike.reach, 0.0, MAX_REACH);
    }
}

/// Every emitter list of a glow: its trail's, what it sheds, holds and
/// strikes.
fn lists(glow: &GlowFile) -> impl Iterator<Item = &Vec<String>> {
    glow.trail
        .iter()
        .flat_map(|trail| [&trail.emit])
        .chain(glow.shed.iter().map(|shed| &shed.emit))
        .chain(
            glow.carved
                .iter()
                .flat_map(|carved| carved.shed.iter().map(|shed| &shed.emit)),
        )
        .chain(glow.studs.iter().map(|studs| &studs.emit))
        .chain(glow.orbit.iter().map(|orbit| &orbit.emit))
        .chain(glow.strike.iter().map(|strike| &strike.emit))
}

/// Whether emitter `id` is run by some glow.
pub(crate) fn runs(glows: &BTreeMap<String, GlowFile>, id: &str) -> bool {
    glows
        .values()
        .flat_map(lists)
        .any(|list| list.iter().any(|name| name == id))
}

/// Every glow of a checked file, in id order.
pub(crate) fn resolve(
    glows: &BTreeMap<String, GlowFile>,
    index: &BTreeMap<String, u16>,
) -> Vec<Glow> {
    let linear = |swatch: &str| fx_data::linear(palette::by_id(swatch).expect("checked"));
    glows
        .iter()
        .map(|(id, file)| {
            let core = linear(&file.tint.core);
            let mut glow = linear(&file.tint.glow);
            if let Some(lean) = &file.lean {
                glow = glow.lerp(linear(&lean.toward), lean.by);
            }
            let accent = file.tint.accent.as_deref().map_or(glow, linear);
            let ids = |list: &[String]| -> Vec<u16> {
                list.iter()
                    .filter_map(|name| index.get(name).copied())
                    .collect()
            };
            let (trail, trail_speed) = file
                .trail
                .as_ref()
                .map_or((Vec::new(), 0.0), |trail| (ids(&trail.emit), trail.speed));
            Glow {
                id: id.clone(),
                colors: [core, glow, accent],
                outer: linear(&file.outer),
                veil: file.veil,
                heart: file.heart,
                grime: file.grime,
                rag: file.rag,
                body: file.body,
                edge: file.edge,
                rim: file.rim,
                halo: file.halo,
                halo_width: file.halo_width,
                air: file.air,
                cover: file.cover,
                torn: file.torn,
                flow: file.flow,
                pulse: file.pulse,
                trail,
                trail_speed,
                pattern: file.pattern,
                pattern_scale: file.pattern_scale,
                pattern_speed: file.pattern_speed,
                dark: file.dark,
                drift: file.drift,
                light: file.light.as_ref().map(|light| GlowLight {
                    brightness: light.brightness,
                    range: light.range,
                    flicker: light.flicker,
                    flicker_rate: light.flicker_rate,
                    at: light.at,
                }),
                shed: file
                    .shed
                    .iter()
                    .map(|shed| (ids(&shed.emit), [shed.from, shed.to], shed.fog))
                    .collect(),
                coat: file.coat,
                carved: file.carved.as_ref().map(|carved| Carved {
                    light: carved.light,
                    edge: carved.edge,
                    relief: carved.relief,
                    depth: carved.depth,
                    extra: carved.extra,
                    bolts: carved.bolts,
                    shed: (carved.shed.iter())
                        .map(|shed| (ids(&shed.emit), [shed.at, shed.spread], shed.fog))
                        .collect(),
                }),
                studs: file.studs.as_ref().map(|studs| Studs {
                    emit: ids(&studs.emit),
                    count: studs.count as usize,
                    lean: studs.lean,
                    span: [studs.from, studs.to],
                }),
                orbit: file.orbit.as_ref().map(|orbit| Orbit {
                    emit: ids(&orbit.emit),
                    count: orbit.count as usize,
                    radius: orbit.radius,
                    speed: orbit.speed,
                    span: [orbit.from, orbit.to],
                }),
                strike: file.strike.as_ref().map(|strike| Strike {
                    emit: ids(&strike.emit),
                    every: strike.every,
                    chance: strike.chance,
                    reach: strike.reach,
                }),
            }
        })
        .collect()
}
