//! How a fighter with weapons stands (ADR 0143): ready while they are
//! engaged with an enemy, relaxed while they are only drawn, at rest while
//! they are on the back, and the moves from one to the other.
//! Presentation only: which of the three follows the rules' own
//! `Combatant::engaged` and the local player's sheathing.
//! `character_animation` plays the clips this picks, and
//! `held_weapon` puts the weapons where [`Standing::hands`] says.
use serde::Deserialize;

use crate::{character_animation::Clip, swing_clip::Over};

/// How a class carries its weapons, by its `stance` in
/// `assets/data/visuals.toml`. Another class adds its own here, with its
/// clips in [`Stance::clip`] and its moves in [`Stance::passages`].
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Stance {
    /// A curved dagger in each hand.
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

/// A move from one posture to another, and its authored times (s), as
/// `scripts/blender/stance_clips.py` prints them.
#[derive(Debug, PartialEq)]
pub(crate) struct Passage {
    pub from: Posture,
    pub to: Posture,
    pub clip: Clip,
    /// The same from the waist up, for a body that runs; a step has none.
    pub upper: Option<Clip>,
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
        upper: None,
        length: 0.46,
        takes: None,
    },
    Passage {
        from: Posture::Ready,
        to: Posture::Out,
        clip: Clip::DaggerToOut,
        upper: None,
        length: 0.7,
        takes: None,
    },
    Passage {
        from: Posture::Away,
        to: Posture::Out,
        clip: Clip::DaggerDraw,
        upper: Some(Clip::DaggerDrawUpper),
        length: 0.8,
        takes: Some([0.3, 0.34]),
    },
    Passage {
        from: Posture::Away,
        to: Posture::Ready,
        clip: Clip::DaggerDrawReady,
        upper: Some(Clip::DaggerDrawReadyUpper),
        length: 0.66,
        takes: Some([0.22, 0.26]),
    },
    Passage {
        from: Posture::Out,
        to: Posture::Away,
        clip: Clip::DaggerStow,
        upper: Some(Clip::DaggerStowUpper),
        length: 0.9,
        takes: Some([0.5625, 0.5175]),
    },
];

/// Seconds a weapon let go on the back takes to settle on thick clothes there.
const SETTLES: f32 = 0.12;

/// Where the two draws of a stance meet. The page clears the sheathing
/// before its attack reaches the rules, so a draw to [`Posture::Out`] is
/// often under way when the enemy is engaged: it goes over to the draw to
/// [`Posture::Ready`] at the same point of the arms' way.
#[derive(Debug, PartialEq)]
struct Crossing {
    /// When both blades are over the shoulders and on their way down: in
    /// the draw to `Out`, and in the one to `Ready`.
    over: [f32; 2],
    /// Until when the feet of the draw to `Ready` stand as the other's do.
    feet: f32,
    /// From when the arms of the draw to `Out` are nearer the relaxed stance
    /// than the ready one.
    lowered: f32,
}

const DAGGERS_CROSS: Crossing = Crossing {
    over: [0.6, 0.535],
    feet: 0.18,
    lowered: 0.66,
};

impl Crossing {
    /// The time in `to` at which the arms are where `from` has them at
    /// `time`. Each weapon's change of owner falls on its own in the other,
    /// so none changes twice.
    fn time(&self, from: &Passage, to: &Passage, time: f32) -> f32 {
        let marks = |passage: &Passage, over| {
            let [right, left] = passage.takes.unwrap_or_default();
            [0.0, right, left, over, passage.length]
        };
        let (from, to) = (marks(from, self.over[0]), marks(to, self.over[1]));
        let part = (1..4).rev().find(|part| time >= from[*part]).unwrap_or(0);
        let share = (time - from[part]) / (from[part + 1] - from[part]);
        to[part] + (to[part + 1] - to[part]) * share.min(1.0)
    }
}

/// The clip of a body with nothing in its hands for a shared one, whatever
/// its class (ADR 0175).
pub(crate) fn at_rest(clip: Clip) -> Clip {
    match clip {
        Clip::Idle => Clip::DaggerAway,
        Clip::JumpStart => Clip::RestJumpStart,
        Clip::JumpLand => Clip::RestJumpLand,
        Clip::Jump => Clip::RestFall,
        _ => clip,
    }
}

impl Stance {
    /// The stance's own clip for a shared one in that posture: standing,
    /// running and jumping. Gestures are everybody's.
    pub fn clip(self, clip: Clip, posture: Posture) -> Clip {
        use Posture::{Away, Out, Ready};
        match self {
            Self::Daggers => match (clip, posture) {
                (Clip::Idle, Ready) => Clip::DaggerReady,
                (Clip::Idle, Out) => Clip::DaggerOut,
                (_, Away) => at_rest(clip),
                // Blades in the hands stay steady while the legs run (ADRs
                // 0172 and 0173).
                (Clip::Forward, Out | Ready) => Clip::DaggerRunForward,
                (Clip::Backward, Out | Ready) => Clip::DaggerRunBackward,
                (Clip::Left, Out | Ready) => Clip::DaggerRunLeft,
                (Clip::Right, Out | Ready) => Clip::DaggerRunRight,
                (Clip::JumpStart, Out | Ready) => Clip::DaggerJumpStart,
                (Clip::JumpLand, Out | Ready) => Clip::DaggerJumpLand,
                (Clip::Jump, Out | Ready) => Clip::DaggerFall,
                _ => clip,
            },
        }
    }

    pub fn passages(self) -> &'static [Passage] {
        match self {
            Self::Daggers => &DAGGERS,
        }
    }

    fn crossing(self) -> &'static Crossing {
        match self {
            Self::Daggers => &DAGGERS_CROSS,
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
    /// Runs or flies.
    Moves,
    /// Takes up a landing, its feet planted.
    Lands,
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
    /// The step the legs take under its arms, and its time: a draw that
    /// went over to another when the feet of that one had already left.
    legs: Option<(&'static Passage, f32)>,
}

impl Passing {
    fn new(passage: &'static Passage) -> Self {
        Self {
            passage,
            time: 0.0,
            started: true,
            over: false,
            legs: None,
        }
    }

    /// A draw to `Out` this far on, now that the body is wanted `Ready`.
    fn cross(&self, stance: Stance) -> Option<Self> {
        let at = stance.crossing();
        let step = stance.passage(Posture::Out, Posture::Ready)?;
        if self.time >= at.lowered {
            return Some(Self::new(step));
        }
        let draw = stance.passage(Posture::Away, Posture::Ready)?;
        let time = at.time(self.passage, draw, self.time);
        Some(Self {
            time,
            legs: (time > at.feet).then_some((step, 0.0)),
            ..Self::new(draw)
        })
    }

    fn ended(&self) -> bool {
        let stepped = |(step, time): (&Passage, f32)| time >= step.length;
        self.time >= self.passage.length && self.legs.is_none_or(stepped)
    }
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
            Body::Stands | Body::Moves | Body::Lands => {}
        }
        if let Some(passing) = &mut self.passing {
            passing.started = false;
            passing.time += dt;
            if let Some((_, time)) = &mut passing.legs {
                *time += dt;
            }
            let Passage {
                from, to, length, ..
            } = *passing.passage;
            if passing.ended() {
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
            } else if body == Body::Stands
                && !passing.over
                && (from, to, wanted) == (Posture::Away, Posture::Out, Posture::Ready)
                && let Some(crossed) = passing.cross(stance)
            {
                if crossed.passage.from == Posture::Out {
                    self.posture = Posture::Out;
                }
                *passing = crossed;
            }
        }
        // A landing ends in the posture it began in: the next one's own
        // landing is another crouch.
        if body == Body::Lands && self.posture == Posture::Ready {
            return;
        }
        if body == Body::Moves {
            match &mut self.passing {
                Some(passing) if passing.passage.takes.is_some() => {
                    passing.over = true;
                    passing.legs = None;
                }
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
            let over = body != Body::Stands;
            // On the run the weapons come out to the gait's own carry.
            let (from, to) = if over {
                (self.posture.min(Posture::Out), wanted.min(Posture::Out))
            } else {
                (self.posture, wanted)
            };
            if let Some(passage) = (from != to).then(|| stance.passage(from, to)).flatten() {
                self.posture = from;
                self.passing = Some(Passing {
                    over,
                    ..Passing::new(passage)
                });
            }
        }
    }

    /// The move a standing body plays with its legs as well, and its time.
    pub fn whole(&self) -> Option<(Clip, f32)> {
        let passing = self.passing.filter(|passing| !passing.over)?;
        Some(match passing.legs {
            Some((step, time)) => (step.clip, time.min(step.length)),
            None => (passing.passage.clip, passing.time),
        })
    }

    /// The move of the arms over the legs' own clip.
    pub fn layer(&self) -> Option<Over> {
        let apart = |passing: &Passing| passing.over || passing.legs.is_some();
        let passing = self.passing.filter(apart)?;
        Some(Over {
            clip: passing.passage.upper?,
            time: passing.time,
            started: passing.started,
            speed: 1.0,
            masked: false,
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

    /// How far the right and the left weapon, on the back, have settled on
    /// what is worn there: not at all where a hand takes them or lets them
    /// go, since the clips were made on a bare back.
    pub fn settled(&self) -> [f32; 2] {
        match self.passing {
            Some(Passing { passage, time, .. }) if let Some(takes) = passage.takes => {
                takes.map(|take| {
                    let x = ((time - take).abs() / SETTLES).min(1.0);
                    x * x * (3.0 - 2.0 * x)
                })
            }
            _ => [1.0; 2],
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
            (Ready, Out, vec![Clip::DaggerToOut]),
            (Away, Out, vec![Clip::DaggerDraw]),
            (Away, Ready, vec![Clip::DaggerDrawReady]),
            (Out, Away, vec![Clip::DaggerStow]),
            (Ready, Away, vec![Clip::DaggerToOut, Clip::DaggerStow]),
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
        let clips = vec![Clip::DaggerToOut, Clip::DaggerStow];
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
        assert_eq!(clip, Clip::DaggerToOut);
        assert!((back / 0.7 - (1.0 - (time + DT) / 0.46)).abs() < 1e-3);
        assert_eq!(settle(&mut body, Out), vec![Clip::DaggerToOut]);
        // Stowed half way and engaged: each weapon is where it was.
        let mut body = standing(Out);
        for _ in 0..20 {
            body.step(Stance::Daggers, Away, Body::Stands, DT);
        }
        assert_eq!(body.hands(), IN_HAND);
        // Back over the draw, then the ready stance's own arms over a step.
        let clips = settle(&mut body, Ready);
        assert_eq!(clips, vec![Clip::DaggerDraw, Clip::DaggerToReady]);
        assert_eq!(body.hands(), IN_HAND);
    }

    #[test]
    fn an_enemy_engaged_after_the_draw_began_takes_the_draw_into_the_ready_stance() {
        // How many frames after the page's "drawn" its attack is accepted.
        for late in 1..48 {
            let mut body = standing(Away);
            let (mut changes, mut last) = ([0; 2], ON_BACK);
            let mut clips = Vec::new();
            let mut frames = 0;
            loop {
                let wanted = if frames < late { Out } else { Ready };
                let before = body.passing;
                body.step(Stance::Daggers, wanted, Body::Stands, DT);
                frames += 1;
                let hands = body.hands();
                for side in 0..2 {
                    changes[side] += usize::from(hands[side] != last[side]);
                }
                last = hands;
                if frames == late + 1 {
                    let (before, after) = (before.unwrap(), body.passing.unwrap());
                    assert!(after.started);
                    // No hand is ahead of where the draw would have it.
                    let takes = before.passage.takes.unwrap();
                    assert_eq!(hands, takes.map(|take| before.time + DT >= take));
                }
                let Some((clip, _)) = body.whole() else { break };
                if clips.last() != Some(&clip) {
                    clips.push(clip);
                }
                let layer = body.layer().map(|layer| layer.clip);
                assert!(layer.is_none_or(|clip| clip == Clip::DaggerDrawReadyUpper));
                assert!(layer.is_none() || clip == Clip::DaggerToReady);
            }
            assert_eq!((changes, last), ([1; 2], IN_HAND), "{late}");
            assert_eq!(body.posture(), Ready);
            let second = if late < 15 {
                Clip::DaggerDrawReady
            } else {
                Clip::DaggerToReady
            };
            assert_eq!(clips, [Clip::DaggerDraw, second], "{late}");
            // From the moment it is engaged: the draw's own rest, or the step's.
            let took = (frames - late) as f32 * DT;
            assert!(
                took < [0.67, 0.52][usize::from(late >= 15)],
                "{late} {took}"
            );
        }
        // The other way round, or both at once: that draw from the start.
        for sheathed_for in 0..3 {
            let mut body = standing(Away);
            for frame in 0..10 {
                let wanted = Posture::wanted(true, frame < sheathed_for);
                body.step(Stance::Daggers, wanted, Body::Stands, DT);
                assert_eq!(body.whole().unwrap().0, Clip::DaggerDrawReady);
            }
        }
        // Let go again before it is there: it arrives, then relaxes.
        let mut body = standing(Away);
        for wanted in [Out, Out, Ready, Ready] {
            body.step(Stance::Daggers, wanted, Body::Stands, DT);
        }
        let clips = vec![Clip::DaggerDrawReady, Clip::DaggerToOut];
        assert_eq!(settle(&mut body, Out), clips);
        // It runs off over the step: the arms go on over the gait.
        let mut body = standing(Away);
        for _ in 0..25 {
            body.step(Stance::Daggers, Out, Body::Stands, DT);
        }
        body.step(Stance::Daggers, Ready, Body::Stands, DT);
        let layer = body.layer().unwrap();
        body.step(Stance::Daggers, Ready, Body::Moves, DT);
        assert_eq!(body.whole(), None);
        let on = body.layer().unwrap();
        assert_eq!((on.clip, on.started), (layer.clip, false));
        assert!((on.time - layer.time - DT).abs() < 1e-5);
    }

    #[test]
    fn a_landing_keeps_the_posture_it_began_in_to_its_end() {
        for (begun, wanted, after) in [
            (Out, Ready, Clip::DaggerToReady),
            (Ready, Out, Clip::DaggerToOut),
            (Ready, Away, Clip::DaggerToOut),
        ] {
            let mut body = standing(begun);
            body.step(Stance::Daggers, begun, Body::Moves, DT);
            for _ in 0..30 {
                body.step(Stance::Daggers, wanted, Body::Lands, DT);
                assert_eq!((body.posture(), body.layer()), (begun, None));
            }
            body.step(Stance::Daggers, wanted, Body::Stands, DT);
            assert_eq!(body.whole().unwrap().0, after);
        }
        // Weapons on the back come out over it, into the same landing.
        let mut body = standing(Away);
        for _ in 0..60 {
            body.step(Stance::Daggers, Ready, Body::Lands, DT);
        }
        assert_eq!((body.posture(), body.hands()), (Out, IN_HAND));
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
        assert_eq!((layer.clip, layer.started), (Clip::DaggerDrawUpper, true));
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
        assert_eq!(
            (clip, layer.clip),
            (Clip::DaggerDrawReady, Clip::DaggerDrawReadyUpper)
        );
        assert!((layer.time - time - DT).abs() < 1e-5);
        // Stowed on the run, from the ready stance too.
        let mut body = standing(Ready);
        body.step(Stance::Daggers, Away, Body::Moves, DT);
        assert_eq!(body.layer().unwrap().clip, Clip::DaggerStowUpper);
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
    fn each_posture_has_its_own_standing_and_moves_as_everybody_does() {
        let idles = [Away, Out, Ready].map(|posture| Stance::Daggers.clip(Clip::Idle, posture));
        let own = [Clip::DaggerAway, Clip::DaggerOut, Clip::DaggerReady];
        assert_eq!(idles, own);
        for clip in Clip::ALL {
            for posture in [Away, Out, Ready] {
                let replaced = Stance::Daggers.clip(clip, posture) != clip;
                let runs =
                    clip != Clip::Idle && crate::character_animation::gait(clip) && posture != Away;
                let own = matches!(
                    clip,
                    Clip::Idle | Clip::Jump | Clip::JumpStart | Clip::JumpLand
                );
                assert_eq!(replaced, own || runs, "{clip:?} {posture:?}");
            }
        }
    }

    /// What `scripts/blender/stance_clips.py` wrote.
    #[test]
    fn the_shipped_clips_match_this_table() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/animations/stances/meshy-human-female.glb");
        let data = std::fs::read(path).unwrap();
        let size = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
        let doc: serde_json::Value = serde_json::from_slice(&data[20..20 + size]).unwrap();
        let clips = doc["animations"].as_array().unwrap();
        assert_eq!(clips.len(), Clip::ALL.len() - Clip::STANCES);
        let of = |clip: Clip| &clips[clip as usize - Clip::STANCES];
        for clip in &Clip::ALL[Clip::STANCES..] {
            // Dagger_To_Ready is `Clip::DaggerToReady`.
            let name = of(*clip)["name"].as_str().unwrap().replace('_', "");
            assert_eq!(name, format!("{clip:?}"));
        }
        for passage in &DAGGERS {
            for clip in [Some(passage.clip), passage.upper].into_iter().flatten() {
                let samplers = of(clip)["samplers"].as_array().unwrap();
                let end = samplers.iter().map(|sampler| {
                    let input = sampler["input"].as_u64().unwrap() as usize;
                    doc["accessors"][input]["max"][0].as_f64().unwrap() as f32
                });
                let end = end.fold(0.0, f32::max);
                assert!((end - passage.length).abs() < 1e-3, "{clip:?} {end}");
            }
            assert_eq!(passage.upper.is_some(), passage.takes.is_some());
        }
    }

    #[test]
    fn a_weapon_meets_its_hand_on_the_bare_back_and_settles_after_it() {
        let mut standing = Standing::default();
        assert_eq!(standing.settled(), [1.0; 2]);
        for passage in DAGGERS.iter().filter(|passage| passage.takes.is_some()) {
            let [right, left] = passage.takes.unwrap();
            let mut at = |time| {
                standing.passing = Some(Passing {
                    time,
                    ..Passing::new(passage)
                });
                standing.settled()
            };
            assert_eq!((at(right)[0], at(left)[1]), (0.0, 0.0));
            assert_eq!(at(right + SETTLES)[0], 1.0);
            assert_eq!(at(0.0), [1.0; 2]);
        }
    }
}
