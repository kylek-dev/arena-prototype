//! The spell visuals registry (ADR 0122): `assets/data/visuals.toml` parsed,
//! checked and resolved into one [`Look`] per spell. Presentation only; the
//! file is the client's, never part of the hashed combat data.
use std::collections::BTreeMap;

use arena_sim::{
    anchors::AnchorKind,
    classes::Class,
    data::{CombatData, Weapon},
    spells::{SpellId, SummonId},
};
use bevy::math::Vec3;
use serde::Deserialize;

use crate::palette;

/// The registry the client ships, embedded at build time.
pub(crate) const EMBEDDED: &str = include_str!("../../../../assets/data/visuals.toml");
/// Where it lives, for error messages.
pub(crate) const PATH: &str = "assets/data/visuals.toml";
/// The key the schools table gives schoolless abilities (combat data's
/// `school = "None"`).
pub(crate) const NO_SCHOOL: &str = arena_sim::data::NO_SCHOOL;

/// Bounds every number of the file is checked against.
const MAX_LIMIT: usize = 256;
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
    pub body: Body,
    pub schools: BTreeMap<String, SchoolLook>,
    #[serde(default)]
    pub held: Held,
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
    /// Looks drawn for what a cast costs (ADR 0108), for every class.
    #[serde(default)]
    pub costs: Costs,
    /// Looks drawn for a fighter's tempo (ADR 0108), for every class.
    #[serde(default)]
    pub tempo: Tempo,
    pub vfx: BTreeMap<String, Parts>,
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
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Held {
    #[serde(default)]
    pub default: Option<String>,
}

/// A class's weapon in hand and the look its weapon swings draw (ADR 0127).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct ClassLook {
    /// The model held in the right-hand socket, under the served assets.
    #[serde(default)]
    pub weapon: Option<String>,
    /// The look of each weapon swing (its auto attack, ADR 0099).
    #[serde(default)]
    pub swing: Option<String>,
}

/// A summoned unit's own looks (ADR 0110, 0127): each optional, each a
/// look of `vfx` tinted by its own `tint` or else the unit's school.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct UnitLook {
    /// The look of each of its swings (a Ghoul's claw).
    #[serde(default)]
    pub swing: Option<String>,
    /// The burst drawn on it as it rises (its `impact`).
    #[serde(default)]
    pub rise: Option<String>,
    /// Motes circling it for as long as it stands (its `aura`): its mark
    /// until it has a model of its own.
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

/// A ground anchor kind's look (ADR 0117, 0127): `look`, a look of `vfx`
/// whose tint colours the anchor's core (its edge keeps its owner's side's
/// colour) and whose motes drift about it while it stands.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct AnchorLook {
    pub look: String,
}

/// A unit's resolved looks.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct UnitLooks {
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
}

/// Where effects sit on a body (m).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Body {
    pub chest: f32,
    /// Right, up, forward of the unit's facing.
    pub hand: [f32; 3],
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
    /// (ADR 0127); timed casts and channels play the cast clip anyway.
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
    /// A thrown blade: a short arc spinning flat about its flight.
    Crescent,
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
}

/// The checked registry, resolved for every spell of the combat data.
#[derive(Clone, Debug)]
pub(crate) struct Registry {
    pub limits: Limits,
    pub body: Body,
    looks: Vec<Look>,
    /// By class index: its weapon model and its swings' look.
    classes: Vec<(Option<String>, Option<Look>)>,
    /// By unit index (`SummonId`): its own looks.
    units: Vec<UnitLooks>,
    /// By anchor kind index (`AnchorKind`): its look, if it has one.
    anchors: Vec<Option<Look>>,
    /// By spell index: the look of the auras its proc lays on another
    /// unit, if the file names one.
    procs: Vec<Option<Look>>,
    /// The burst on a caster paying a health cost, if the file names one.
    health_cost: Option<Look>,
    /// The motes under a fighter whose beat is open, if the file names one.
    beat: Option<Look>,
    held: Option<String>,
}

impl Registry {
    /// The shipped registry against the shipped combat data. A bad file
    /// fails the client's tests, so this never panics in a build that
    /// passed them.
    pub(crate) fn embedded() -> &'static Self {
        static REGISTRY: std::sync::OnceLock<Registry> = std::sync::OnceLock::new();
        REGISTRY.get_or_init(|| {
            Self::parse(EMBEDDED, CombatData::embedded())
                .unwrap_or_else(|errors| panic!("{PATH} is invalid:\n{}", errors.join("\n")))
        })
    }

    /// Parses and checks `text` against `data`'s schools and `vfx_id`s;
    /// every problem is reported at once.
    pub(crate) fn parse(text: &str, data: &CombatData) -> Result<Self, Vec<String>> {
        let file: File = toml::from_str(text).map_err(|error| vec![format!("{PATH}: {error}")])?;
        let mut errors = Vec::new();
        check(&file, data, &mut errors);
        if !errors.is_empty() {
            return Err(errors);
        }
        let looks = spells(data)
            .map(|spell| resolve(&file, data, spell))
            .collect();
        let classes = Class::ALL
            .iter()
            .map(|class| match file.classes.get(class.id()) {
                Some(entry) => (
                    entry.weapon.clone(),
                    entry.swing.as_deref().map(|id| {
                        let none = &file.schools[NO_SCHOOL];
                        look_of(&file, id, false, (&none.core, &none.glow))
                    }),
                ),
                None => (None, None),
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
                file.anchors
                    .get(&anchor.id)
                    .map(|entry| look_of(&file, &entry.look, false, (&none.core, &none.glow)))
            })
            .collect();
        let procs = spells(data)
            .map(|spell| {
                let id = file.procs.get(&data.ability(spell).id)?;
                let school = &file.schools[data.ability(spell).school.as_str()];
                Some(look_of(&file, id, false, (&school.core, &school.glow)))
            })
            .collect();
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
            body: file.body,
            looks,
            classes,
            units,
            anchors,
            procs,
            health_cost,
            beat,
            held: file.held.default,
        })
    }

    /// `spell`'s look.
    pub(crate) fn look(&self, spell: SpellId) -> &Look {
        &self.looks[spell.index()]
    }

    /// The look of `class`'s weapon swings, if it has one.
    pub(crate) fn swing(&self, class: Class) -> Option<&Look> {
        self.classes
            .get(usize::from(class.index()))
            .and_then(|(_, swing)| swing.as_ref())
    }

    /// The look of the auras `spell`'s proc lays on the unit that set it
    /// off, if the file names one (`procs`).
    pub(crate) fn proc_look(&self, spell: SpellId) -> Option<&Look> {
        self.procs.get(spell.index()).and_then(Option::as_ref)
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

    /// The look of anchors of `kind`: none for a kind without an entry.
    pub(crate) fn anchor(&self, kind: AnchorKind) -> Option<&Look> {
        self.anchors.get(kind.index()).and_then(Option::as_ref)
    }

    /// The weapon model a fighter of `class` holds: its own, else the
    /// shared default if the file names one, else none (empty-handed).
    pub(crate) fn weapon(&self, class: Class) -> Option<&str> {
        self.classes
            .get(usize::from(class.index()))
            .and_then(|(weapon, _)| weapon.as_deref())
            .or(self.held.as_deref())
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
    let (core, glow) = match &parts.tint {
        Some(tint) => (tint.core.as_str(), tint.glow.as_str()),
        None => school,
    };
    let linear = |swatch: &str| {
        let c = palette::color(palette::by_id(swatch).expect("checked")).to_linear();
        Vec3::new(c.red, c.green, c.blue)
    };
    Look {
        id: id.to_owned(),
        fallback,
        core: linear(core),
        glow: linear(glow),
        parts,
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
    ] {
        if !(1..=MAX_LIMIT).contains(&value) {
            errors.push(format!(
                "{PATH}: `limits.{name}` {value} must be 1 to {MAX_LIMIT}"
            ));
        }
    }
    let body = file.body;
    range(errors, "body.chest", body.chest, 0.0, 3.0);
    for (axis, value) in ["right", "up", "forward"].iter().zip(body.hand) {
        range(errors, &format!("body.hand {axis}"), value, -3.0, 3.0);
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
        if let Some(swing) = &entry.swing {
            if !file.vfx.contains_key(swing) {
                errors.push(format!(
                    "{PATH}: `{at}.swing` `{swing}` is not a look of `vfx`"
                ));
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
        if entry.swing.is_none() && entry.rise.is_none() && entry.body.is_none() {
            errors.push(format!(
                "{PATH}: `{at}` names none of `swing`, `rise` or `body`"
            ));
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
        if !arena_sim::data::is_vfx_id(id) {
            errors.push(format!(
                "{PATH}: `vfx.{id}`: a look's id is lowercase letters and digits in words joined by single hyphens, at most {} characters",
                arena_sim::data::MAX_VFX_ID_CHARS
            ));
        }
        check_parts(&format!("vfx.{id}"), parts, errors);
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
