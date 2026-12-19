//! Clips that play on the upper body of a class with blades in its hands
//! while the legs run or fly on (ADR 0138): its strikes, and weapons drawn
//! or put away on the move. How such a class stands is `stances`.
//! Presentation only. `character_animation` drives the clips this picks.
use bevy::{animation::AnimationTargetId, prelude::*};

use crate::character_animation::Clip;

/// Strikes a moving or flying body plays over its gait, and the moves that
/// draw its weapons or put them away, each a second graph node after
/// [`Clip::ALL`]'s. The reel takes the legs too.
pub(crate) const LAYERED: [Clip; 11] = [
    Clip::DaggerDraw,
    Clip::DaggerDrawReady,
    Clip::DaggerStow,
    Clip::SlashRight,
    Clip::SlashLeft,
    Clip::SlashBoth,
    Clip::Finisher,
    Clip::Toss,
    Clip::Reel,
    Clip::Guard,
    Clip::CallRelease,
];

/// The mask group of the bones that carry the body.
const LEGS: u32 = 0;
const LEG_BONES: [&str; 10] = [
    "root", "pelvis", "thigh_l", "calf_l", "foot_l", "ball_l", "thigh_r", "calf_r", "foot_r",
    "ball_r",
];

/// Which of a character's nodes plays `clip` over its gait.
pub(crate) fn layer(clip: Clip) -> Option<usize> {
    let nth = LAYERED.iter().position(|layered| *layered == clip)?;
    Some(Clip::ALL.len() + nth)
}

/// How many nodes a file with `clips` clips uses.
pub(crate) fn node_count(clips: usize) -> usize {
    if clips == Clip::ALL.len() {
        clips + LAYERED.len()
    } else {
        clips.max(Clip::KIT_COUNT)
    }
}

/// The graph of a character's clips in [`Clip`] order; a kit's also has the
/// layered strikes.
pub(crate) fn graph(
    clips: Vec<Handle<AnimationClip>>,
) -> (AnimationGraph, Vec<AnimationNodeIndex>) {
    let (mut graph, mut nodes) = AnimationGraph::from_clips(clips.iter().cloned());
    if clips.len() == Clip::ALL.len() {
        let root = graph.root;
        for clip in LAYERED {
            let mask = if clip == Clip::Reel { 0 } else { 1 << LEGS };
            let handle = clips[clip as usize].clone();
            nodes.push(graph.add_clip_with_mask(handle, mask, 1.0, root));
        }
    }
    (graph, nodes)
}

/// Tells a kit's graph which bones are its legs, once its first body is
/// there to name them.
pub(crate) fn mask_legs<'a>(
    graphs: &mut Assets<AnimationGraph>,
    graph: &Handle<AnimationGraph>,
    bones: impl Iterator<Item = (&'a Name, &'a AnimationTargetId)>,
) {
    if graphs
        .get(graph)
        .is_none_or(|graph| !graph.mask_groups.is_empty())
    {
        return;
    }
    let legs: Vec<_> = bones
        .filter(|(name, _)| LEG_BONES.contains(&name.as_str()))
        .map(|(_, target)| *target)
        .collect();
    if let Some(mut graph) = graphs.get_mut(graph) {
        for target in legs {
            graph.add_target_to_mask_group(target, LEGS);
        }
    }
}

/// A strike to play over the gait this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Layer {
    pub clip: Clip,
    /// Its time (s): a strike begun standing goes on where it was.
    pub time: f32,
    pub started: bool,
}

/// How long a layered strike takes to own the upper body, to give way to
/// the next one, and to hand it back (s).
const RISE: f32 = 0.035;
/// A draw starts from arms that swing with the run, and nothing waits for
/// it. One taken up half way finds the arms where it has them.
const RISE_DRAWING: f32 = 0.16;
const REPLACED: f32 = 0.05;
const FALL: f32 = 0.16;
/// The share of the upper body a strike takes at most. The gait's weight is
/// 1, so a strike's share `s` is a weight of `s / (1 - s)`.
const FULL: f32 = 0.995;

fn rise(begun: &Layer) -> f32 {
    match begun.clip {
        Clip::DaggerDraw | Clip::DaggerDrawReady | Clip::DaggerStow if begun.time <= 0.0 => {
            RISE_DRAWING
        }
        _ => RISE,
    }
}

/// The layered strikes a character is blending: node, share, and how long
/// that takes to rise.
#[derive(Debug, Default)]
pub(crate) struct Layers(Vec<(AnimationNodeIndex, f32, f32)>);

impl Layers {
    /// Forgets them: their player was stopped.
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// Blends toward `wanted` over `dt`, at `speed`; with none, hands the
    /// upper body back to `under`, the clip below.
    pub fn drive(
        &mut self,
        player: &mut AnimationPlayer,
        nodes: &[AnimationNodeIndex],
        wanted: Option<Layer>,
        under: Clip,
        speed: f32,
        dt: f32,
    ) {
        let wanted = wanted.and_then(|strike| Some((*nodes.get(layer(strike.clip)?)?, strike)));
        if let Some((node, strike)) = wanted {
            let playing = self.0.iter().any(|(active, ..)| *active == node);
            if strike.started || !playing {
                player.start(node).seek_to(strike.time);
            }
            if !playing {
                self.0.push((node, 0.0, rise(&strike)));
            }
        }
        // A strike of the whole body lands too soon to wait for the last one.
        let fall = if layer(under).is_some() {
            REPLACED
        } else {
            FALL
        };
        for (node, share, rise) in &mut self.0 {
            let change = match wanted {
                Some((wanted, _)) if wanted == *node => dt / *rise,
                Some(_) => -dt / REPLACED,
                None => -dt / fall,
            };
            *share = (*share + change).clamp(0.0, 1.0);
            if let Some(active) = player.animation_mut(*node) {
                let part = *share * FULL;
                active.set_weight(part / (1.0 - part)).set_speed(speed);
            }
        }
        self.0.retain(|(node, share, _)| {
            let gone = *share <= 0.0;
            if gone {
                player.stop(*node);
            }
            !gone
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kit() -> (AnimationGraph, Vec<AnimationNodeIndex>) {
        graph(vec![Handle::default(); Clip::ALL.len()])
    }

    #[test]
    fn a_kit_has_a_node_for_every_clip_and_layered_strike_and_others_only_their_clips() {
        let (graph, nodes) = kit();
        assert_eq!(nodes.len(), Clip::ALL.len() + LAYERED.len());
        assert_eq!(nodes.len(), node_count(Clip::ALL.len()));
        for clip in LAYERED {
            // Its own node, which leaves the legs alone unless it is the reel.
            let node = nodes[layer(clip).unwrap()];
            assert_ne!(node, nodes[clip as usize]);
            let mask = graph.get(node).unwrap().mask;
            assert_eq!(mask == 0, clip == Clip::Reel, "{clip:?}");
            assert_eq!(graph.get(nodes[clip as usize]).unwrap().mask, 0);
        }
        assert_eq!(layer(Clip::Attack), None);
        assert_eq!(super::graph(vec![Handle::default(); 8]).1.len(), 8);
        assert_eq!(node_count(0), Clip::KIT_COUNT);
        assert_eq!(node_count(Clip::KIT_COUNT), Clip::KIT_COUNT);
    }

    #[test]
    fn the_legs_are_masked_once_by_their_bones_names() {
        let mut graphs = Assets::<AnimationGraph>::default();
        let handle = graphs.add(kit().0);
        let bones: Vec<_> = ["pelvis", "thigh_r", "spine_01", "hand_r"]
            .map(|bone| {
                let name = Name::new(bone);
                let target = AnimationTargetId::from_name(&name);
                (name, target)
            })
            .into();
        mask_legs(&mut graphs, &handle, bones.iter().map(|(n, t)| (n, t)));
        let masks = &graphs.get(&handle).unwrap().mask_groups;
        assert_eq!(masks.len(), 2);
        assert!(masks.contains_key(&bones[0].1) && masks.contains_key(&bones[1].1));
        // A second body of the same kit changes nothing.
        mask_legs(&mut graphs, &handle, bones[2..].iter().map(|(n, t)| (n, t)));
        assert_eq!(graphs.get(&handle).unwrap().mask_groups.len(), 2);
    }

    #[test]
    fn a_layered_strike_takes_the_upper_body_at_once_and_hands_it_back() {
        const DT: f32 = 1.0 / 60.0;
        let (_, nodes) = kit();
        let mut player = AnimationPlayer::default();
        let mut layers = Layers::default();
        let strike = |clip, started| {
            Some(Layer {
                clip,
                time: 0.1,
                started,
            })
        };
        let run = Clip::DaggerForward;
        let right = nodes[layer(Clip::SlashRight).unwrap()];
        let left = nodes[layer(Clip::SlashLeft).unwrap()];
        layers.drive(
            &mut player,
            &nodes,
            strike(Clip::SlashRight, false),
            run,
            1.0,
            DT,
        );
        // Begun standing: it goes on where it was.
        assert_eq!(player.animation(right).unwrap().seek_time(), 0.1);
        for _ in 0..3 {
            layers.drive(
                &mut player,
                &nodes,
                strike(Clip::SlashRight, false),
                run,
                1.0,
                DT,
            );
        }
        assert!(player.animation(right).unwrap().weight() > 100.0);
        // So do arms drawing a weapon, at once; begun here they take longer.
        for (time, owns) in [(0.3, true), (0.0, false)] {
            let mut layers = Layers::default();
            let draw = Some(Layer {
                clip: Clip::DaggerDrawReady,
                time,
                started: true,
            });
            for _ in 0..3 {
                layers.drive(&mut player, &nodes, draw, Clip::Idle, 1.0, DT);
            }
            let node = nodes[layer(Clip::DaggerDrawReady).unwrap()];
            assert_eq!(player.animation(node).unwrap().weight() > 100.0, owns);
            player.stop(node);
        }
        // The next strike replaces it within a few frames.
        for _ in 0..4 {
            layers.drive(
                &mut player,
                &nodes,
                strike(Clip::SlashLeft, false),
                run,
                1.0,
                DT,
            );
        }
        assert!(player.animation(right).is_none());
        assert!(player.animation(left).unwrap().weight() > 100.0);
        // Held by a heavy blow, it stands still.
        layers.drive(
            &mut player,
            &nodes,
            strike(Clip::SlashLeft, false),
            run,
            0.0,
            DT,
        );
        assert_eq!(player.animation(left).unwrap().speed(), 0.0);
        for _ in 0..11 {
            layers.drive(&mut player, &nodes, None, run, 1.0, DT);
        }
        assert_eq!(player.playing_animations().count(), 0);
        // A strike begun standing has the body to itself before it lands.
        for (clip, gone) in [(Clip::SlashLeft, true), (Clip::DaggerIdle, false)] {
            for _ in 0..4 {
                layers.drive(
                    &mut player,
                    &nodes,
                    strike(Clip::SlashRight, false),
                    run,
                    1.0,
                    DT,
                );
            }
            for _ in 0..3 {
                layers.drive(&mut player, &nodes, None, clip, 1.0, DT);
            }
            assert_eq!(player.animation(right).is_none(), gone, "{clip:?}");
        }
        for _ in 0..11 {
            layers.drive(&mut player, &nodes, None, run, 1.0, DT);
        }
        // A character whose file lacks these clips plays none.
        layers.drive(
            &mut player,
            &nodes[..Clip::KIT_COUNT],
            strike(Clip::Toss, true),
            run,
            1.0,
            DT,
        );
        assert_eq!(player.playing_animations().count(), 0);
    }
}
