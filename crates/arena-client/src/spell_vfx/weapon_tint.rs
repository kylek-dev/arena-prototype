//! What colour a weapon swing is drawn in. Weapons are to be interchangeable,
//! so it is never the swing's own say: the weapon in hand names three
//! swatches (`[weapons.<name>]` in assets/data/visuals/), an infusion on it brings
//! its own `tint` instead (ADR 0150), and a weapon that names none, or an
//! empty hand, swings in plain steel (`[held].swing`). A swing's look says
//! only how much of each it uses: `core` the edge, `glow` the body, `accent`
//! the dark behind it.
use std::collections::BTreeMap;

use arena_sim::classes::Class;
use bevy::math::Vec3;
use serde::Deserialize;

use super::blades::Blade;
use super::fx_data::{EmitterFile, FxLook, FxTint, linear};
use super::registry::{PATH, Registry};
use crate::{held_weapon::BackPose, palette, staff_carry::Carried, weapon_glow::GlowWake};

/// A weapon model's own look, by its name (`weapons/<name>.glb`).
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct WeaponLook {
    /// What its swings are drawn in; plain steel when absent.
    #[serde(default)]
    pub swing: Option<FxTint>,
    /// Whether it has a map of its carving, which infusions are set into
    /// (`weapon_glow/carved.rs`).
    #[serde(default)]
    pub carved: bool,
    /// How it lies on a back when put away; as a sword does when absent.
    #[serde(default)]
    pub back: Option<BackPose>,
    /// How it is carried in the hand; as the clips turn it when absent.
    #[serde(default)]
    pub carry: Option<Carried>,
    /// How an infusion finds its place on it; as on a sword when absent.
    #[serde(default)]
    pub glow: GlowShape,
}

/// What an infusion must know of a glowing part that is not a sword's blade,
/// in the grip's frame.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct GlowShape {
    /// Whether its cutting edge is on the low side across it: a scythe's.
    /// What takes one edge only (a flame, slime) takes that one.
    pub low_edge: bool,
    /// Whether it is two blades side by side, each to have its own edges.
    pub prongs: bool,
    /// Whether the carved place is a broad one (a bell's mouth, a glass)
    /// rather than an emblem: what fills it then has depths in it.
    pub broad: bool,
    /// Whether an infusion covers all of it, from the head, where it is
    /// strongest, thinning to the foot, and not its `Glow` part alone. That
    /// part still says where the head is. For a carved weapon, whose map then
    /// is of all of it (`carve_map.py`, `whole=`).
    pub whole: bool,
    /// The line that what a carved head sheds is born on (m), for a head that
    /// is hollow or bent; across its middle when absent.
    pub vent: Option<[[f32; 3]; 2]>,
    /// How much farther than on a sword its fog is drawn from it (m), behind
    /// and before: a flat cloud cuts a wide blade in a hard line.
    pub clear: f32,
}

/// Every weapon's swing colours, linear: core, glow and accent.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct WeaponTints {
    steel: [Vec3; 3],
    named: BTreeMap<String, [Vec3; 3]>,
}

impl WeaponTints {
    /// Of a checked file.
    pub(crate) fn resolve(steel: &FxTint, weapons: &BTreeMap<String, WeaponLook>) -> Self {
        let named = weapons
            .iter()
            .filter_map(|(name, look)| Some((name.clone(), colors(look.swing.as_ref()?))))
            .collect();
        Self {
            steel: colors(steel),
            named,
        }
    }

    /// The colours of the weapon `model` (its served path), or of steel.
    pub(crate) fn of(&self, model: Option<&str>) -> [Vec3; 3] {
        model
            .and_then(|path| path.strip_prefix("weapons/")?.strip_suffix(".glb"))
            .and_then(|name| self.named.get(name))
            .copied()
            .unwrap_or(self.steel)
    }
}

fn colors(tint: &FxTint) -> [Vec3; 3] {
    let swatch = |id: &str| linear(palette::by_id(id).expect("checked"));
    let glow = swatch(&tint.glow);
    [
        swatch(&tint.core),
        glow,
        tint.accent.as_deref().map_or(glow, swatch),
    ]
}

pub(crate) fn check_tint(at: &str, tint: &FxTint, errors: &mut Vec<String>) {
    for swatch in [&tint.core, &tint.glow].into_iter().chain(&tint.accent) {
        if palette::by_id(swatch).is_none() {
            errors.push(format!(
                "{PATH}: `{at}` `{swatch}` is not a swatch of docs/palette.json"
            ));
        }
    }
}

/// Checks that the swing look `id` of `class` bakes no colour in: no `tint`,
/// and nothing it runs names a swatch or white.
pub(crate) fn check_swing(
    class: &str,
    (id, look): (&str, Option<&FxLook>),
    emitters: &BTreeMap<String, EmitterFile>,
    errors: &mut Vec<String>,
) {
    let at = format!("classes.{class}.swing");
    let Some(look) = look else {
        errors.push(format!(
            "{PATH}: `{at}` `{id}` must be a look of `fx`: only those take the weapon's colours"
        ));
        return;
    };
    if look.tint.is_some() {
        errors.push(format!(
            "{PATH}: `{at}` `{id}` has a `tint`; a swing's colours are its weapon's (`[weapons.<name>]`)"
        ));
    }
    let lists = [
        look.wake.as_ref().map(|m| &m.emit),
        look.swing.as_ref().map(|m| &m.emit),
        look.impact.as_ref().map(|m| &m.emit),
    ];
    for name in lists.into_iter().flatten().flatten() {
        let Some(emitter) = emitters.get(name) else {
            continue;
        };
        for key in emitter.color.iter().chain([&emitter.hot]) {
            if !["core", "glow", "accent"].contains(&key.as_str()) {
                errors.push(format!(
                    "{PATH}: `{at}` `{id}`: `{name}` names the colour `{key}`; a swing uses its weapon's `core`, `glow` and `accent`"
                ));
            }
        }
    }
}

/// What `actor` of `class` swings in now: the infusion on the blade that cut
/// last, else its weapon's own colours. A striker this viewer must not see
/// (`None`) shows no infusion.
pub(super) fn swing_colors(
    registry: &Registry,
    (blades, glowing): (&[Blade], &[GlowWake]),
    actor: Option<usize>,
    class: Class,
) -> [Vec3; 3] {
    let heel = actor
        .and_then(|actor| blades.get(actor)?.edges().last())
        .map(|edge| edge.heel);
    // A pair may wear two: the one on the hand that swings.
    let far = |wake: &GlowWake| heel.map_or(0.0, |heel| heel.distance_squared(wake.heel));
    glowing
        .iter()
        .filter(|wake| Some(wake.actor) == actor)
        .min_by(|a, b| far(a).total_cmp(&far(b)))
        .and_then(|wake| registry.glows().get(usize::from(wake.glow)))
        .map_or_else(
            || registry.weapon_tints().of(registry.weapon(class)),
            |glow| glow.colors,
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{spell_vfx::glows::MAX_STUDS, weapon_glow::Trail};

    fn colour(id: &str) -> Vec3 {
        linear(palette::by_id(id).unwrap())
    }

    fn glowing(actor: usize, glow: u16, heel: Vec3) -> GlowWake {
        GlowWake {
            actor,
            glow,
            seed: 0,
            scale: 1.0,
            trail: Trail::default(),
            heel,
            tip: heel + Vec3::Y,
            worn: None,
            carved: None,
            vent: None,
            clear: 0.0,
            across: Vec3::X,
            through: Vec3::Z,
            studs: [(Vec3::ZERO, Vec3::ZERO); MAX_STUDS],
            stud_count: 0,
        }
    }

    #[test]
    fn a_swing_is_drawn_in_its_weapons_colours() {
        let registry = Registry::embedded();
        let class = |id: &str| Class::from_id(id).unwrap();
        let swings = |glowing: &[GlowWake], actor, class| {
            swing_colors(registry, (&[], glowing), actor, class)
        };
        // Two weapons and no weapon: the daggers' violet, then steel.
        let steel = ["night-12", "night-10", "night-3"].map(colour);
        let violet = ["arcane-6", "arcane-4", "arcane-2"].map(colour);
        assert_eq!(swings(&[], Some(0), class("nightblade")), violet);
        assert_eq!(swings(&[], Some(0), class("gladiator")), steel);
        assert_eq!(swings(&[], Some(0), class("sunwarden")), steel);
        assert_eq!(registry.weapon_tints().of(Some("weapons/new.glb")), steel);
        // An infusion brings its own, to the hand that swings; not another
        // body's, and never one the viewer must not see.
        let two = [glowing(0, 1, Vec3::X), glowing(0, 2, Vec3::NEG_X)];
        let glow = |k: usize| registry.glows()[k].colors;
        assert_ne!(glow(1), glow(2));
        assert_eq!(swings(&two, Some(1), class("nightblade")), violet);
        assert_eq!(swings(&two, None, class("nightblade")), violet);
        for (x, k) in [(1.0, 1), (-1.0, 2)] {
            let mut blade = Blade::default();
            blade.step(0.016, Some((Vec3::X * x, Vec3::Y)));
            let worn = (&[blade][..], &two[..]);
            assert_eq!(
                swing_colors(registry, worn, Some(0), class("gladiator")),
                glow(k)
            );
        }
    }
}
