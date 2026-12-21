//! Weapon glows in the visuals registry (ADR 0150): `[glows.<id>]`, how an
//! enchanted blade shines and what trails behind it, and `[blades]`, where
//! the blade of each weapon model begins and ends. Checked and resolved
//! with the rest of `visuals.toml`; `weapon_glow` draws them. Which glow a
//! player owns and wears is the economy's (its catalogue names the same
//! ids); nothing here is a rule.
use std::collections::BTreeMap;

use bevy::math::Vec3;
use serde::Deserialize;

use super::fx_data::{self, EmitterFile, FxTint, Kind, pair, range};
use super::registry::PATH;
use crate::palette;

/// Bounds the file's glow numbers are checked against.
const MAX_BRIGHTNESS: f32 = 12.0;
/// A halo stands out at most this far from the steel (m).
const MAX_HALO_WIDTH: f32 = 0.2;
const MAX_PULSES: f32 = 8.0;
const MAX_FLOW: f32 = 10.0;
const MAX_TRAIL_SPEED: f32 = 50.0;
/// The longest blade a model may name (m).
const MAX_BLADE: f32 = 3.0;

/// A glow as written.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct GlowFile {
    /// `core`: the white-hot cutting edge; `glow`: the light of the blade
    /// and its halo; `accent`: what trails behind it (its smoke).
    pub tint: FxTint,
    /// The blade's light leant toward a second swatch, by 0 to 1: a blend
    /// whose anchors are both swatches (docs/palette.json).
    #[serde(default)]
    pub lean: Option<Lean>,
    /// Brightness of the light over the blade's faces.
    pub body: f32,
    /// Brightness of the line along its cutting edge.
    pub edge: f32,
    /// Brightness of its outline, where the eye grazes the steel.
    pub rim: f32,
    /// Brightness of the soft light round it, and how far that stands
    /// out from the steel (m): the same on a dagger as on a greatsword,
    /// whose wider blade makes it larger anyway.
    pub halo: f32,
    pub halo_width: f32,
    /// How much its light also covers what is behind it, 0 to 1, so its
    /// colour holds over the pale sunlit floor.
    #[serde(default)]
    pub cover: f32,
    /// How broken its edge line is, 0 (whole) to 1 (in pieces).
    #[serde(default)]
    pub torn: f32,
    /// Blade lengths a second its light runs up toward the tip.
    #[serde(default)]
    pub flow: f32,
    /// How deep its breathing goes (0 to 1), and breaths a second.
    #[serde(default)]
    pub pulse: [f32; 2],
    /// What it leaves behind while the blade moves.
    #[serde(default)]
    pub trail: Option<TrailFile>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Lean {
    pub toward: String,
    pub by: f32,
}

/// A glow's trail: ribbon emitters drawn like a weapon swing's wake (ADR
/// 0144), their sizes and offsets in blade lengths, while the tip moves at
/// least `speed` m/s.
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
    pub body: f32,
    pub edge: f32,
    pub rim: f32,
    pub halo: f32,
    pub halo_width: f32,
    pub cover: f32,
    pub torn: f32,
    pub flow: f32,
    pub pulse: [f32; 2],
    pub trail: Vec<u16>,
    pub trail_speed: f32,
}

/// Where a model's blade begins (at the guard) and ends (its tip), in
/// metres up the model, which is built in the hand socket's frame.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct BladeFile {
    pub blade: [f32; 2],
}

/// Checks every glow and blade; `held` are the models some class holds,
/// each of which must say where its blade is.
pub(crate) fn check(
    glows: &BTreeMap<String, GlowFile>,
    blades: &BTreeMap<String, BladeFile>,
    emitters: &BTreeMap<String, EmitterFile>,
    held: &[&str],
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
            ("halo", glow.halo, MAX_BRIGHTNESS),
            ("halo_width", glow.halo_width, MAX_HALO_WIDTH),
            ("cover", glow.cover, 1.0),
            ("torn", glow.torn, 1.0),
            ("flow", glow.flow, MAX_FLOW),
            ("pulse depth", glow.pulse[0], 1.0),
            ("pulse rate", glow.pulse[1], MAX_PULSES),
        ] {
            range(errors, &format!("{at}.{name}"), value, 0.0, most);
        }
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
        if trail.emit.is_empty() || trail.emit.len() > fx_data::MAX_EMITTERS {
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
    for (model, blade) in blades {
        pair(
            errors,
            &format!("blades.\"{model}\".blade"),
            blade.blade,
            -MAX_BLADE,
            MAX_BLADE,
        );
        if blade.blade[1] - blade.blade[0] < 0.05 {
            errors.push(format!(
                "{PATH}: `blades.\"{model}\".blade` is shorter than 5 cm"
            ));
        }
        if !held.contains(&model.as_str()) {
            errors.push(format!(
                "{PATH}: `blades.\"{model}\"` is a model no class holds"
            ));
        }
    }
    for model in held {
        if !blades.contains_key(*model) {
            errors.push(format!(
                "{PATH}: `{model}` is held but `blades` does not say where its blade is"
            ));
        }
    }
}

/// Whether emitter `id` is run by some glow's trail.
pub(crate) fn runs(glows: &BTreeMap<String, GlowFile>, id: &str) -> bool {
    glows
        .values()
        .filter_map(|glow| glow.trail.as_ref())
        .any(|trail| trail.emit.iter().any(|name| name == id))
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
            let (trail, trail_speed) = file.trail.as_ref().map_or((Vec::new(), 0.0), |trail| {
                let ids = trail
                    .emit
                    .iter()
                    .filter_map(|name| index.get(name).copied());
                (ids.collect(), trail.speed)
            });
            Glow {
                id: id.clone(),
                colors: [core, glow, accent],
                body: file.body,
                edge: file.edge,
                rim: file.rim,
                halo: file.halo,
                halo_width: file.halo_width,
                cover: file.cover,
                torn: file.torn,
                flow: file.flow,
                pulse: file.pulse,
                trail,
                trail_speed,
            }
        })
        .collect()
}
