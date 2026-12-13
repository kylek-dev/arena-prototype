//! The spell visuals registry (ADR 0122): `assets/data/visuals.toml` parsed,
//! checked and resolved into one [`Look`] per spell. Presentation only; the
//! file is the client's, never part of the hashed combat data.
use std::collections::BTreeMap;

use arena_sim::{data::CombatData, spells::SpellId};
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

/// The file as written.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct File {
    pub limits: Limits,
    pub body: Body,
    pub schools: BTreeMap<String, SchoolLook>,
    pub vfx: BTreeMap<String, Parts>,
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

/// One look: its parts, each optional.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Parts {
    #[serde(default)]
    pub cast: Option<CastPart>,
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
        Ok(Self {
            limits: file.limits,
            body: file.body,
            looks,
        })
    }

    /// `spell`'s look.
    pub(crate) fn look(&self, spell: SpellId) -> &Look {
        &self.looks[spell.index()]
    }
}

/// Every spell of `data`, in index order.
fn spells(data: &CombatData) -> impl Iterator<Item = SpellId> + '_ {
    (0..data.spell_count()).filter_map(SpellId::from_index)
}

fn resolve(file: &File, data: &CombatData, spell: SpellId) -> Look {
    let ability = data.ability(spell);
    let tint = &file.schools[ability.school.as_str()];
    let (id, fallback) = match ability.vfx_id.as_deref() {
        Some(id) => (id, false),
        None => (tint.fallback.as_str(), true),
    };
    let linear = |swatch: &str| {
        let c = palette::color(palette::by_id(swatch).expect("checked")).to_linear();
        Vec3::new(c.red, c.green, c.blue)
    };
    Look {
        id: id.to_owned(),
        fallback,
        parts: file.vfx[id].clone(),
        core: linear(&tint.core),
        glow: linear(&tint.glow),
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
    if parts == &Parts::default() {
        errors.push(format!("{PATH}: `{at}` has no parts"));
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
