//! Casting and striking over the run (ADR 0163), a prototype that is off by
//! default (`[mask]` in `assets/data/animation.toml`).
//!
//! A moving character that casts or strikes plays a whole-body clip, so its
//! legs stop. With `cast_over_gait` on, each character's animation graph
//! carries a second copy of the shared cast and strike and of the spells'
//! performances, with an [`AnimationMask`] that hides the gait's bones
//! (`lower_bones`) from them. A moving character plays that copy on its
//! upper body, as the weapon moves' authored upper clips already are
//! (`swing_clip::Layer`), and its legs keep running.
//!
//! The authored upper clips also turn the spine so the chest keeps its
//! direction over the gait (`scripts/blender/motion_clips.py`); a mask
//! cannot, so a masked clip's spine is the clip's own, blended over the
//! run's.
use bevy::animation::{AnimatedBy, AnimationTargetId};
use bevy::prelude::*;

use crate::character_animation::Clip;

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

/// Whether a body playing `clip` plays it over its gait instead: with the
/// prototype `on`, on the ground, moving (`gait` is not Idle), and only a
/// cast, a strike or a spell's performance.
pub(crate) fn goes_over_gait(on: bool, airborne: bool, gait: Clip, clip: Clip) -> bool {
    on && !airborne && gait != Clip::Idle && MASKED.contains(&clip)
}

/// A character file's graph: its clips in [`Clip`] order, and, when the
/// prototype is on, a masked copy of each of [`MASKED`] the file has. The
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

/// The nodes a moving character's layer plays: `nodes` with each clip of
/// [`MASKED`] the file has in place of its masked copy, as [`graph`] laid
/// them out; `None` while the prototype is off.
pub(crate) fn over_nodes(nodes: &[AnimationNodeIndex]) -> Option<Vec<AnimationNodeIndex>> {
    if !on() {
        return None;
    }
    let after = nodes.last()?.index() + 1;
    let mut over = nodes.to_vec();
    let present = MASKED
        .into_iter()
        .filter(|clip| (*clip as usize) < nodes.len());
    for (k, clip) in present.enumerate() {
        over[clip as usize] = AnimationNodeIndex::new(after + k);
    }
    Some(over)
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

/// Puts each gait bone of a newly spawned body into the mask group the
/// masked copies hide, in its player's graph (shared by everyone with that
/// file, so adding it again changes nothing).
fn group_lower_bones(
    bones: Query<(&AnimationTargetId, &AnimatedBy, &Name), Added<AnimatedBy>>,
    players: Query<&AnimationGraphHandle>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    let lower = &Settings::get().lower_bones;
    for (target, by, name) in &bones {
        if !lower.iter().any(|bone| bone == name.as_str()) {
            continue;
        }
        let Ok(handle) = players.get(by.0) else {
            continue;
        };
        if let Some(mut graph) = graphs.get_mut(handle) {
            graph.add_target_to_mask_group(*target, LOWER);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_mask_is_off_and_names_the_gait() {
        let settings = Settings::parse(ANIMATION_TOML).unwrap();
        assert!(!settings.cast_over_gait);
        for bone in ["pelvis", "thigh_l", "foot_r"] {
            assert!(settings.lower_bones.iter().any(|b| b == bone), "{bone}");
        }
        assert!(!settings.lower_bones.iter().any(|b| b.starts_with("spine")));
    }

    #[test]
    fn masked_copies_follow_the_clips_in_order() {
        let count = Clip::ALL.len();
        let (mut graph, nodes) =
            AnimationGraph::from_clips((0..count).map(|_| Handle::<AnimationClip>::default()));
        let added: Vec<_> = MASKED
            .into_iter()
            .map(|_| graph.add_clip_with_mask(Handle::default(), 1 << LOWER, 1.0, graph.root))
            .collect();
        // What `over_nodes` would name with the prototype on.
        let after = nodes.last().unwrap().index() + 1;
        for (k, node) in added.iter().enumerate() {
            assert_eq!(*node, AnimationNodeIndex::new(after + k));
            assert_eq!(graph.get(*node).unwrap().mask, 1 << LOWER);
        }
        // The clips' own nodes do not move.
        assert_eq!(
            nodes[Clip::Cast as usize],
            AnimationNodeIndex::new(1 + Clip::Cast as usize)
        );
    }

    #[test]
    fn only_a_moving_grounded_cast_or_strike_goes_over_the_gait() {
        assert!(goes_over_gait(true, false, Clip::Forward, Clip::Cast));
        assert!(goes_over_gait(true, false, Clip::Left, Clip::ThrowRelease));
        assert!(
            !goes_over_gait(false, false, Clip::Forward, Clip::Cast),
            "off"
        );
        assert!(
            !goes_over_gait(true, true, Clip::Forward, Clip::Cast),
            "in the air"
        );
        assert!(
            !goes_over_gait(true, false, Clip::Idle, Clip::Cast),
            "standing"
        );
        assert!(
            !goes_over_gait(true, false, Clip::Forward, Clip::SlashRight),
            "has its own"
        );
    }

    #[test]
    fn off_the_graph_is_the_clips_alone() {
        if on() {
            return; // switched on for a native film
        }
        let (graph, nodes) = graph((0..Clip::ALL.len()).map(|_| Handle::default()));
        assert_eq!(graph.graph.node_count(), nodes.len() + 1);
        assert!(over_nodes(&nodes).is_none());
    }
}
