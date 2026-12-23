//! Casting and striking over the run (ADR 0163), switched by `[mask]` in
//! `assets/data/animation.toml`.
//!
//! A cast, a strike or a spell's performance is a whole-body clip, and would
//! stop the legs of a character that runs or jumps. So each character's
//! animation graph carries a second copy of those clips, with an
//! [`AnimationMask`] that hides the gait's bones (`lower_bones`) from them.
//! While the legs are needed the body plays that copy on its upper body, as
//! the weapon moves' authored upper clips already are (`swing_clip::Layer`),
//! and its legs keep running.
//!
//! The authored upper clips also turn the spine so the chest keeps its
//! direction over the gait (`scripts/blender/motion_clips.py`). A mask
//! cannot: a masked spine is the clip's own on hips that are not. `waist`
//! makes up for it from the hips the clip itself has.
use bevy::animation::{AnimatedBy, AnimationTargetId, animated_field, graph::AnimationNodeType};
use bevy::prelude::*;

use crate::character_animation::{Clip, Controller};

const ANIMATION_TOML: &str = include_str!("../../../assets/data/animation.toml");

/// The mask group of the gait's bones.
const LOWER: u32 = 0;

/// The clips a moving character may play over its gait, in the order their
/// masked copies follow the graph's own nodes.
pub(crate) const MASKED: [Clip; 8] = [
    Clip::Cast,
    Clip::Attack,
    Clip::ThrowCharge,
    Clip::ThrowRelease,
    Clip::HeavyCharge,
    Clip::HeavyRelease,
    Clip::CrushCharge,
    Clip::CrushRelease,
];

#[derive(serde::Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Settings {
    pub cast_over_gait: bool,
    pub lower_bones: Vec<String>,
    /// The most a chest may turn from its hips under a masked clip, and how
    /// far the hips come round to help before the chest falls short.
    pub twist_degrees: f32,
    pub hips_degrees: f32,
}

impl Settings {
    fn parse(text: &str) -> Result<Self, String> {
        let mut table: toml::Table = toml::from_str(text).map_err(|error| error.to_string())?;
        let settings: Self = table
            .remove("mask")
            .ok_or("no [mask] table")?
            .try_into()
            .map_err(|error: toml::de::Error| error.to_string())?;
        if settings.lower_bones.is_empty() {
            return Err("[mask] lower_bones names no bone".into());
        }
        if !(0.0..=180.0).contains(&settings.twist_degrees)
            || !(0.0..=90.0).contains(&settings.hips_degrees)
        {
            return Err("[mask] twist_degrees or hips_degrees out of range".into());
        }
        Ok(settings)
    }

    pub(crate) fn get() -> &'static Self {
        static SETTINGS: std::sync::OnceLock<Settings> = std::sync::OnceLock::new();
        SETTINGS.get_or_init(|| {
            #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
            let mut settings =
                Self::parse(ANIMATION_TOML).expect("assets/data/animation.toml [mask] is valid");
            // Native films can switch it without a rebuild
            // (`ARENA_CAST_OVER_GAIT=1`); never in the web build.
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(value) = std::env::var_os("ARENA_CAST_OVER_GAIT") {
                settings.cast_over_gait = value == "1";
            }
            settings
        })
    }
}

/// Whether casts and strikes go over the gait.
pub(crate) fn on() -> bool {
    Settings::get().cast_over_gait
}

/// A character file's graph: its clips in [`Clip`] order, and, when they
/// are on, a masked copy of each of [`MASKED`] the file has. The
/// copies come after every clip, so the clips' own nodes are where they
/// always were.
pub(crate) fn graph(
    clips: impl IntoIterator<Item = Handle<AnimationClip>>,
) -> (AnimationGraph, Vec<AnimationNodeIndex>) {
    let clips: Vec<_> = clips.into_iter().collect();
    let (mut graph, nodes) = AnimationGraph::from_clips(clips.iter().cloned());
    if on() {
        let root = graph.root;
        for clip in MASKED {
            if let Some(handle) = clips.get(clip as usize) {
                graph.add_clip_with_mask(handle.clone(), 1 << LOWER, 1.0, root);
            }
        }
    }
    (graph, nodes)
}

/// The node of the masked copy of `clip`, as [`graph`] laid them out, for a
/// file whose clips play `nodes`; `None` when it has none.
pub(crate) fn node(nodes: &[AnimationNodeIndex], clip: Clip) -> Option<AnimationNodeIndex> {
    let first = nodes.first()?.index();
    // A kit that lacks clips has fewer nodes than its graph
    // (`character::resolve_assets`).
    let clips = if nodes.len() > Clip::BASE_COUNT {
        Clip::ALL.len()
    } else {
        nodes.len()
    };
    if clip as usize >= nodes.len() {
        return None;
    }
    let at = MASKED.into_iter().position(|masked| masked == clip)?;
    Some(AnimationNodeIndex::new(first + clips + at))
}

/// How the clips of `playing` (masked nodes and their shares) hold `bone`
/// between them, and their share together; `None` with none that has it.
pub(crate) fn sampled(
    playing: impl Iterator<Item = (AnimationNodeIndex, f32)>,
    (player, graph, clips): (&AnimationPlayer, &AnimationGraph, &Assets<AnimationClip>),
    bone: AnimationTargetId,
) -> Option<(Quat, f32)> {
    let mut found: Option<(Quat, f32)> = None;
    for (node, share) in playing.filter(|(_, share)| *share > 0.0) {
        let Some(AnimationNodeType::Clip(clip)) = graph.get(node).map(|node| &node.node_type)
        else {
            continue;
        };
        let at = player.animation(node).map(|active| active.seek_time());
        let rotation = clips.get(clip).zip(at).and_then(|(clip, at)| {
            clip.sample_clamped(animated_field!(Transform::rotation), bone, at)
        });
        let Some(rotation) = rotation else { continue };
        found = Some(found.map_or((rotation, share), |(all, shares)| {
            let together = shares + share;
            (all.slerp(rotation, share / together), together)
        }));
    }
    found.map(|(rotation, share)| (rotation, share.min(1.0)))
}

pub(crate) struct AnimationMasksPlugin;

impl Plugin for AnimationMasksPlugin {
    fn build(&self, app: &mut App) {
        Settings::get();
        if on() {
            app.add_systems(Update, group_lower_bones);
        }
    }
}

/// Puts the gait's bones of a newly spawned body into the mask group the
/// masked copies hide, in its player's graph (shared by everyone with that
/// file, so only the first one changes it).
pub(crate) fn group_lower_bones(
    players: Query<&AnimationGraphHandle, Added<Controller>>,
    bones: Query<(&AnimationTargetId, &AnimatedBy, &Name)>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    if players.is_empty() {
        return;
    }
    let lower = &Settings::get().lower_bones;
    for (target, by, name) in &bones {
        let Ok(handle) = players.get(by.0) else {
            continue;
        };
        let new = lower.iter().any(|bone| bone == name.as_str())
            && graphs
                .get(handle)
                .is_some_and(|graph| !graph.mask_groups.contains_key(target));
        if new && let Some(mut graph) = graphs.get_mut(handle) {
            graph.add_target_to_mask_group(*target, LOWER);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_mask_is_on_and_names_the_gait() {
        let settings = Settings::parse(ANIMATION_TOML).unwrap();
        assert!(settings.cast_over_gait);
        for bone in ["pelvis", "thigh_l", "foot_r"] {
            assert!(settings.lower_bones.iter().any(|b| b == bone), "{bone}");
        }
        assert!(!settings.lower_bones.iter().any(|b| b.starts_with("spine")));
    }

    /// Whichever clips a kit has: the woman's all, the man's 18 and the
    /// undead's 10, in graphs of the same size.
    #[test]
    fn masked_copies_follow_the_clips_whatever_a_kit_lacks() {
        let handles = |n: usize| (0..n).map(|_| Handle::<AnimationClip>::default());
        for (made, has) in [
            (Clip::ALL.len(), Clip::ALL.len()),
            (Clip::ALL.len(), Clip::PERFORM_COUNT),
            (Clip::ALL.len(), Clip::KIT_COUNT),
            (Clip::BASE_COUNT, Clip::BASE_COUNT),
        ] {
            let (graph, mut nodes) = graph(handles(made));
            // The clips' own nodes do not move.
            assert_eq!(nodes, AnimationGraph::from_clips(handles(made)).1);
            nodes.truncate(has);
            for clip in MASKED {
                let node = node(&nodes, clip);
                assert_eq!(node.is_some(), (clip as usize) < has, "{has} {clip:?}");
                if on()
                    && let Some(node) = node
                {
                    assert_eq!(graph.get(node).unwrap().mask, 1 << LOWER, "{has}");
                }
            }
            assert_eq!(node(&nodes, Clip::Forward), None);
        }
    }
}
