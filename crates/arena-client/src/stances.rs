//! How a fighter with weapons stands (ADR 0138): ready while they are
//! engaged with an enemy, relaxed while they are only drawn, at rest while
//! they are on the back, and the moves from one to the other.
//! Presentation only: which of the three follows the rules' own
//! `Combatant::engaged` and the local player's sheathing.
//! `character_animation` plays the clips this picks, and
//! `held_weapon` puts the weapons where [`Standing::hands`] says.
use serde::Deserialize;

use crate::{armed_clips::Layer, character_animation::Clip};

/// How a class carries its weapons, by its `stance` in
/// `assets/data/visuals.toml`. Another class adds its own here, with its
/// clips in [`Stance::clip`] and its moves in [`Stance::passages`].
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Stance {
    /// A curved dagger in each hand, clear of the body in every clip.
    Daggers,
}

/// Where the weapons are and what for, from the least ready to the most.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Posture {
    /// On the back.
    Away,
    /// In the hands, nobody in mind.
    #[default]
    Out,
    /// Engaged with an enemy.
    Ready,
}

impl Posture {
    /// An enemy engaged draws the weapons whatever the player chose; their
    /// choice holds again once it is let go.
    pub fn wanted(engaged: bool, sheathed: bool) -> Self {
        match (engaged, sheathed) {
            (true, _) => Self::Ready,
            (false, false) => Self::Out,
            (false, true) => Self::Away,
        }
    }
}

/// A move from one posture to another, and its authored times (s), as keyed
/// in `scripts/blender/dagger_clip_keys.py`.
#[derive(Debug, PartialEq)]
pub(crate) struct Passage {
    pub from: Posture,
    pub to: Posture,
    pub clip: Clip,
    pub length: f32,
    /// When the right and the left weapon change between the back and the
    /// hand; `None` where they stay in the hands.
    pub takes: Option<[f32; 2]>,
}

const DAGGERS: [Passage; 5] = [
    Passage {
        from: Posture::Out,
        to: Posture::Ready,
        clip: Clip::DaggerToReady,
        length: 0.4,
        takes: None,
    },
    Passage {
        from: Posture::Ready,
        to: Posture::Out,
        clip: Clip::DaggerToIdle,
        length: 0.65,
        takes: None,
    },
    Passage {
        from: Posture::Away,
        to: Posture::Out,
        clip: Clip::DaggerDraw,
        length: 0.8,
        takes: Some([0.3, 0.34]),
    },
    Passage {
        from: Posture::Away,
        to: Posture::Ready,
        clip: Clip::DaggerDrawReady,
        length: 0.66,
        takes: Some([0.22, 0.26]),
    },
    Passage {
        from: Posture::Out,
        to: Posture::Away,
        clip: Clip::DaggerStow,
        length: 0.9,
        takes: Some([0.562, 0.518]),
    },
];

impl Stance {
    /// The stance's own clip for a shared one in that posture; the others
    /// stay as they are.
    pub fn clip(self, clip: Clip, posture: Posture) -> Clip {
        use Posture::{Away, Out, Ready};
        match self {
            Self::Daggers => match (clip, posture) {
                (Clip::Idle, Ready) => Clip::DaggerReady,
                (Clip::Idle, Out) => Clip::DaggerIdle,
                (Clip::Idle, Away) => Clip::DaggerRest,
                (Clip::JumpLand, Ready) => Clip::DaggerReadyLand,
                (Clip::JumpLand, Out | Away) => Clip::DaggerJumpLand,
                (Clip::Jump, _) => Clip::DaggerJump,
                (Clip::JumpStart, _) => Clip::DaggerJumpStart,
                // Empty hands run as everybody's do.
                (Clip::Forward, Ready | Out) => Clip::DaggerForward,
                (Clip::Backward, Ready | Out) => Clip::DaggerBackward,
                (Clip::Left, Ready | Out) => Clip::DaggerLeft,
                (Clip::Right, Ready | Out) => Clip::DaggerRight,
                _ => clip,
            },
        }
    }

    pub fn passages(self) -> &'static [Passage] {
        match self {
            Self::Daggers => &DAGGERS,
        }
    }

    /// The move that takes a body in `from` to `to`, or on its way there.
    fn passage(self, from: Posture, to: Posture) -> Option<&'static Passage> {
        let find = |to| {
            let mut passages = self.passages().iter();
            passages.find(|passage| passage.from == from && passage.to == to)
        };
        // Weapons go to the back by way of the relaxed stance.
        find(to).or_else(|| find(Posture::Out))
    }
}

/// What the body does this frame, as far as its stance minds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Body {
    Stands,
    /// Runs, flies or lands.
    Moves,
    /// Plays a strike or a charge of its own, which ends in the ready stance.
    Strikes,
    /// Plays a gesture every body shares.
    Gestures,
}

/// One move in progress.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Passing {
    passage: &'static Passage,
    time: f32,
    started: bool,
    /// Over moving legs, to its end.
    over: bool,
}

/// One character's posture and the move it is in.
#[derive(Debug, Default)]
pub(crate) struct Standing {
    posture: Posture,
    passing: Option<Passing>,
}

impl Standing {
    /// Stands at once as it would, with no move there: a reset, or a
    /// character seen for the first time.
    pub fn reset(&mut self, wanted: Posture) {
        *self = Self {
            posture: wanted,
            passing: None,
        };
    }

    /// The posture the body is in; a move's until it arrives is the one it
    /// left.
    pub fn posture(&self) -> Posture {
        self.posture
    }

    /// One frame of `dt` seconds, toward `wanted`.
    pub fn step(&mut self, stance: Stance, wanted: Posture, body: Body, dt: f32) {
        match body {
            // It cuts any move short: the weapons are in the hands at once.
            Body::Strikes => return self.reset(Posture::Ready),
            Body::Gestures => {
                if let Some(passing) = self.passing.take() {
                    self.posture = passing.passage.to;
                }
                return;
            }
            Body::Stands | Body::Moves => {}
        }
        if let Some(passing) = &mut self.passing {
            passing.started = false;
            passing.time += dt;
            let Passage {
                from, to, length, ..
            } = *passing.passage;
            if passing.time >= length {
                // Over other legs it never set the feet of the ready stance.
                self.posture = if passing.over {
                    to.min(Posture::Out)
                } else {
                    to
                };
                self.passing = None;
            } else if wanted == from || (wanted > from) != (to > from) {
                // A change of mind goes back the way it came.
                let mut passages = stance.passages().iter();
                let back = passages.find(|back| (back.from, back.to) == (to, from));
                if let Some(back) = back {
                    self.posture = to;
                    passing.time = (1.0 - passing.time / length) * back.length;
                    passing.passage = back;
                    passing.started = true;
                }
            }
        }
        if body == Body::Moves {
            match &mut self.passing {
                Some(passing) if passing.passage.takes.is_some() => passing.over = true,
                // The gaits are the same for both postures with weapons drawn.
                _ => {
                    if let Some(passing) = self.passing.take() {
                        self.posture = passing.passage.to;
                    }
                    if self.posture != Posture::Away {
                        self.posture = wanted.max(Posture::Out);
                    }
                }
            }
        }
        if self.passing.is_none() && self.posture != wanted {
            let over = body == Body::Moves;
            // On the run the weapons come out to the gait's own carry.
            let (from, to) = if over {
                (self.posture.min(Posture::Out), wanted.min(Posture::Out))
            } else {
                (self.posture, wanted)
            };
            if let Some(passage) = (from != to).then(|| stance.passage(from, to)).flatten() {
                self.posture = from;
                self.passing = Some(Passing {
                    passage,
                    time: 0.0,
                    started: true,
                    over,
                });
            }
        }
    }

    /// The move a standing body plays with its legs as well, and its time.
    pub fn whole(&self) -> Option<(Clip, f32)> {
        let passing = self.passing.filter(|passing| !passing.over)?;
        Some((passing.passage.clip, passing.time))
    }

    /// The move of the arms over the legs' own clip.
    pub fn layer(&self) -> Option<Layer> {
        let passing = self.passing.filter(|passing| passing.over)?;
        Some(Layer {
            clip: passing.passage.clip,
            time: passing.time,
            started: passing.started,
        })
    }

    /// Whether the right and the left weapon are in their hands.
    pub fn hands(&self) -> [bool; 2] {
        match self.passing {
            Some(Passing { passage, time, .. }) if let Some(takes) = passage.takes => {
                takes.map(|take| (time >= take) == (passage.from == Posture::Away))
            }
            _ => [self.posture != Posture::Away; 2],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Posture::*, *};

    const DT: f32 = 1.0 / 60.0;
    const IN_HAND: [bool; 2] = [true; 2];
    const ON_BACK: [bool; 2] = [false; 2];

    /// Steps until no move is left; the clips played whole, in order.
    fn settle(standing: &mut Standing, wanted: Posture) -> Vec<Clip> {
        let mut clips = Vec::new();
        for _ in 0..400 {
            standing.step(Stance::Daggers, wanted, Body::Stands, DT);
            let Some((clip, _)) = standing.whole() else {
                assert_eq!(standing.posture(), wanted);
                return clips;
            };
            if clips.last() != Some(&clip) {
                clips.push(clip);
            }
        }
        panic!("never settled: {standing:?}");
    }

    fn standing(posture: Posture) -> Standing {
        let mut standing = Standing::default();
        standing.reset(posture);
        standing
    }

    #[test]
    fn an_engaged_enemy_is_ready_stance_and_the_players_choice_returns_after() {
        assert_eq!(Posture::wanted(true, true), Ready);
        assert_eq!(Posture::wanted(true, false), Ready);
        assert_eq!(Posture::wanted(false, false), Out);
        assert_eq!(Posture::wanted(false, true), Away);
    }

    #[test]
    fn every_change_of_posture_is_played_and_ends_where_it_should() {
        for (from, to, clips) in [
            (Out, Ready, vec![Clip::DaggerToReady]),
            (Ready, Out, vec![Clip::DaggerToIdle]),
            (Away, Out, vec![Clip::DaggerDraw]),
            (Away, Ready, vec![Clip::DaggerDrawReady]),
            (Out, Away, vec![Clip::DaggerStow]),
            (Ready, Away, vec![Clip::DaggerToIdle, Clip::DaggerStow]),
        ] {
            let mut body = standing(from);
            assert_eq!(settle(&mut body, to), clips, "{from:?} {to:?}");
            assert_eq!(body.hands(), [to != Away; 2]);
            // And it stays there.
            assert_eq!(settle(&mut body, to), vec![]);
        }
    }

    #[test]
    fn each_weapon_changes_owner_once_when_its_hand_is_there() {
        for (from, to) in [(Away, Out), (Away, Ready), (Out, Away)] {
            let mut body = standing(from);
            let (before, after) = ([from != Away; 2], [to != Away; 2]);
            let mut changes = [0; 2];
            let mut last = before;
            let mut played = 0.0;
            loop {
                body.step(Stance::Daggers, to, Body::Stands, DT);
                let hands = body.hands();
                for side in 0..2 {
                    if hands[side] != last[side] {
                        changes[side] += 1;
                        assert!(played > 0.15, "the hand is not there yet");
                    }
                }
                last = hands;
                played += DT;
                if body.whole().is_none() {
                    break;
                }
            }
            assert_eq!((changes, last), ([1; 2], after), "{from:?} {to:?}");
        }
    }

    #[test]
    fn a_strike_cuts_a_move_short_with_the_weapons_in_the_hands() {
        for (from, to) in [(Away, Ready), (Out, Away), (Away, Out), (Ready, Away)] {
            let mut body = standing(from);
            body.step(Stance::Daggers, to, Body::Stands, DT);
            assert!(body.whole().is_some());
            body.step(Stance::Daggers, to, Body::Strikes, DT);
            assert_eq!((body.whole(), body.layer()), (None, None));
            assert_eq!((body.posture(), body.hands()), (Ready, IN_HAND));
        }
        // With the weapons put away and nobody engaged, they go back after.
        let mut body = standing(Away);
        body.step(Stance::Daggers, Away, Body::Strikes, DT);
        let clips = vec![Clip::DaggerToIdle, Clip::DaggerStow];
        assert_eq!(settle(&mut body, Away), clips);
        assert_eq!(body.hands(), ON_BACK);
    }

    #[test]
    fn a_change_of_mind_goes_back_from_where_the_body_is() {
        let mut body = standing(Out);
        for _ in 0..12 {
            body.step(Stance::Daggers, Ready, Body::Stands, DT);
        }
        let (clip, time) = body.whole().unwrap();
        assert_eq!(clip, Clip::DaggerToReady);
        body.step(Stance::Daggers, Out, Body::Stands, DT);
        let (clip, back) = body.whole().unwrap();
        assert_eq!(clip, Clip::DaggerToIdle);
        assert!((back / 0.65 - (1.0 - (time + DT) / 0.4)).abs() < 1e-3);
        assert_eq!(settle(&mut body, Out), vec![Clip::DaggerToIdle]);
        // Stowed half way and engaged: each weapon is where it was.
        let mut body = standing(Out);
        for _ in 0..20 {
            body.step(Stance::Daggers, Away, Body::Stands, DT);
        }
        assert_eq!(body.hands(), IN_HAND);
        let clips = settle(&mut body, Ready);
        assert_eq!(clips, vec![Clip::DaggerDraw, Clip::DaggerToReady]);
        assert_eq!(body.hands(), IN_HAND);
    }

    #[test]
    fn on_the_run_only_the_weapons_move_and_the_arms_alone_carry_them() {
        // Engaged or not, drawn weapons run alike.
        let mut body = standing(Ready);
        body.step(Stance::Daggers, Out, Body::Moves, DT);
        assert_eq!((body.whole(), body.layer()), (None, None));
        assert_eq!(body.posture(), Out);
        // A step into the stance is left for the gait.
        let mut body = standing(Out);
        body.step(Stance::Daggers, Ready, Body::Stands, DT);
        body.step(Stance::Daggers, Ready, Body::Moves, DT);
        assert_eq!((body.whole(), body.layer()), (None, None));
        assert_eq!(body.posture(), Ready);
        // Drawn on the run: over the legs, to its end even if the run stops.
        let mut body = standing(Away);
        body.step(Stance::Daggers, Ready, Body::Moves, DT);
        let layer = body.layer().unwrap();
        assert_eq!((layer.clip, layer.started), (Clip::DaggerDraw, true));
        assert_eq!((body.whole(), body.hands()), (None, ON_BACK));
        for _ in 0..30 {
            body.step(Stance::Daggers, Ready, Body::Stands, DT);
            assert!(!body.layer().unwrap().started);
        }
        assert_eq!(body.hands(), IN_HAND);
        // Then it steps into the stance with its own feet.
        for _ in 0..20 {
            body.step(Stance::Daggers, Ready, Body::Stands, DT);
        }
        assert_eq!(body.whole().unwrap().0, Clip::DaggerToReady);
        // Begun standing, it goes on over the gait from the same moment.
        let mut body = standing(Away);
        for _ in 0..10 {
            body.step(Stance::Daggers, Ready, Body::Stands, DT);
        }
        let (clip, time) = body.whole().unwrap();
        body.step(Stance::Daggers, Ready, Body::Moves, DT);
        let layer = body.layer().unwrap();
        assert_eq!(layer.clip, clip);
        assert!((layer.time - time - DT).abs() < 1e-5);
        // Stowed on the run, from the ready stance too.
        let mut body = standing(Ready);
        body.step(Stance::Daggers, Away, Body::Moves, DT);
        assert_eq!(body.layer().unwrap().clip, Clip::DaggerStow);
        for _ in 0..60 {
            body.step(Stance::Daggers, Away, Body::Moves, DT);
        }
        assert_eq!((body.posture(), body.hands()), (Away, ON_BACK));
    }

    #[test]
    fn a_shared_gesture_ends_a_move_where_it_was_going() {
        let mut body = standing(Away);
        body.step(Stance::Daggers, Out, Body::Stands, DT);
        body.step(Stance::Daggers, Out, Body::Gestures, DT);
        assert_eq!((body.posture(), body.hands()), (Out, IN_HAND));
        assert_eq!((body.whole(), body.layer()), (None, None));
    }

    #[test]
    fn each_posture_has_its_own_standing_and_empty_hands_run_as_everybodys() {
        let idles = [Away, Out, Ready].map(|posture| Stance::Daggers.clip(Clip::Idle, posture));
        let own = [Clip::DaggerRest, Clip::DaggerIdle, Clip::DaggerReady];
        assert_eq!(idles, own);
        for clip in Clip::ALL {
            let gait = matches!(
                clip,
                Clip::Forward | Clip::Backward | Clip::Left | Clip::Right
            );
            let body = matches!(
                clip,
                Clip::Idle | Clip::Jump | Clip::JumpStart | Clip::JumpLand
            );
            for posture in [Away, Out, Ready] {
                let replaced = Stance::Daggers.clip(clip, posture) != clip;
                let wanted = body || (gait && posture != Away);
                assert_eq!(replaced, wanted, "{clip:?} {posture:?}");
            }
        }
    }
}
