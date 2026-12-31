//! How tall each unit is drawn (ADR 0040, amended 2026-12-21). A kit's race
//! and sex name its height in `[body.heights]` of assets/data/visuals/
//! (a man 1.83 m, a woman 1.73 m); everything drawn on or about a unit at a
//! height follows it: its spell effects, its nameplate and combat text, the
//! hover box, and the camera's eyes when it is the one followed.
//! Presentation only: the rules' collision, reach and projectile heights
//! never read it.
use bevy::prelude::*;

use crate::{
    MAX_ACTORS, appearance::Desired, character::CharacterModel, spell_vfx::registry::Registry,
};

/// Each actor's drawn height (m), sole to crown; `None` for one drawn
/// without a kit or a model of its own (some summons, the procedural
/// fallback), which keeps the visuals file's `stature`.
#[derive(Resource, Clone, Debug, PartialEq)]
pub(crate) struct Statures([Option<f32>; MAX_ACTORS]);

impl Default for Statures {
    fn default() -> Self {
        Self([None; MAX_ACTORS])
    }
}

impl Statures {
    /// How tall `actor` is drawn (m).
    pub(crate) fn height(&self, actor: usize) -> f32 {
        self.0
            .get(actor)
            .copied()
            .flatten()
            .unwrap_or_else(|| Registry::embedded().body.stature)
    }

    /// `actor`'s height over the visuals file's `stature`: what every height
    /// written for that body is multiplied by on this one.
    pub(crate) fn factor(&self, actor: usize) -> f32 {
        self.height(actor) / Registry::embedded().body.stature
    }

    /// Sets `actor`'s height, or (`None`) the file's.
    pub(crate) fn set(&mut self, actor: usize, height: Option<f32>) {
        if let Some(slot) = self.0.get_mut(actor) {
            *slot = height;
        }
    }
}

/// Each actor's height from the look it wears: its kit's race and sex, or,
/// for the player drawn as a single character model, that model's.
pub(crate) fn update(
    desired: Option<Res<Desired>>,
    model: Option<Res<CharacterModel>>,
    practice: Option<Res<crate::Practice>>,
    mut statures: ResMut<Statures>,
) {
    let registry = Registry::embedded();
    let single = model
        .as_deref()
        .filter(|model| !model.kit)
        .and_then(|model| model.profile)
        .map(crate::character::Profile::height);
    let mut next = Statures::default();
    for actor in 0..MAX_ACTORS {
        let kit = desired
            .as_deref()
            .and_then(|desired| desired.spec_for(actor))
            .map(|spec| registry.height(&spec.kit.ancestry, &spec.kit.body));
        let unit = practice
            .as_deref()
            .and_then(|practice| practice.arena.fighters().get(actor))
            .and_then(crate::unit_body::model_of)
            .map(|model| model.height);
        next.set(actor, unit.or(kit).or(single.filter(|_| actor == 0)));
    }
    if *statures != next {
        *statures = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_unit_without_a_kit_keeps_the_files_stature() {
        let mut statures = Statures::default();
        let stature = Registry::embedded().body.stature;
        assert_eq!(statures.height(3), stature);
        assert_eq!(statures.factor(3), 1.0);
        statures.set(3, Some(stature * 0.9));
        assert!((statures.factor(3) - 0.9).abs() < 1e-6);
        // Past the roster: ignored, and the file's.
        statures.set(MAX_ACTORS, Some(1.0));
        assert_eq!(statures.height(MAX_ACTORS), stature);
    }
}
