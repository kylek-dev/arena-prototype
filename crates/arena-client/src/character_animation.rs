//! Authored character clips driven by presentation samples; never writes rules.
#[cfg(test)]
mod tests;

use std::{f32::consts::FRAC_PI_2, time::Duration};

use arena_sim::arena::{Combatant, GRAVITY, JUMP_SPEED};
use bevy::prelude::*;

use crate::{
    held_weapon, leap,
    spell_clips::{self, Performance},
    spell_vfx::registry::{ClipName, Registry},
    stances::{self, Body, Posture, Stance, Standing},
    swing_clip::{self, SwingClip, Swinging},
    waist::Bearing,
};

/// Indices are fixed by scripts/prepare_character.py, not source export order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum Clip {
    Idle,
    Forward,
    Backward,
    Left,
    Right,
    Jump,
    Attack,
    Cast,
    JumpStart,
    JumpLand,
    // A spell's own performance (`spell_clips`), added to a finished kit by
    // scripts/character_kits.py.
    ThrowCharge,
    ThrowRelease,
    HeavyCharge,
    HeavyRelease,
    CrushCharge,
    CrushRelease,
    // A weapon's own move (`swing_clip`), whole and from the waist up.
    SlashRight,
    SlashRightUpper,
    // Both hands in turn while blow follows blow (ADR 0145); a kit may have
    // none of these and the stances yet.
    PairRight,
    PairRightUpper,
    PairLeft,
    PairLeftUpper,
    SlashLeft,
    SlashLeftUpper,
    // The gaits with a dagger in each hand, blades kept steady (ADR 0172).
    DaggerRunForward,
    DaggerRunBackward,
    DaggerRunLeft,
    DaggerRunRight,
    // The jump with a dagger in each hand and with empty ones (ADR 0175),
    // and the loop of a longer fall (ADR 0179).
    DaggerJumpStart,
    DaggerJumpLand,
    DaggerFall,
    RestJumpStart,
    RestJumpLand,
    RestFall,
    // How a fighter with a dagger in each hand stands and the moves between
    // (`stances`), those that go over a gait again from the waist up.
    DaggerAway,
    DaggerOut,
    DaggerReady,
    DaggerToReady,
    DaggerToOut,
    DaggerDraw,
    DaggerDrawReady,
    DaggerStow,
    DaggerDrawUpper,
    DaggerDrawReadyUpper,
    DaggerStowUpper,
}

impl Clip {
    pub const BASE_COUNT: usize = 8;
    /// What every kit carries; the spell performances and weapon moves
    /// follow.
    pub const KIT_COUNT: usize = 10;
    /// With the spell performances and weapon moves; the pair, the gaits
    /// with weapons and the stances follow.
    pub const PERFORM_COUNT: usize = 18;
    /// Where the stances begin.
    pub const STANCES: usize = Self::DaggerAway as usize;
    pub const ALL: [Self; 45] = [
        Self::Idle,
        Self::Forward,
        Self::Backward,
        Self::Left,
        Self::Right,
        Self::Jump,
        Self::Attack,
        Self::Cast,
        Self::JumpStart,
        Self::JumpLand,
        Self::ThrowCharge,
        Self::ThrowRelease,
        Self::HeavyCharge,
        Self::HeavyRelease,
        Self::CrushCharge,
        Self::CrushRelease,
        Self::SlashRight,
        Self::SlashRightUpper,
        Self::PairRight,
        Self::PairRightUpper,
        Self::PairLeft,
        Self::PairLeftUpper,
        Self::SlashLeft,
        Self::SlashLeftUpper,
        Self::DaggerRunForward,
        Self::DaggerRunBackward,
        Self::DaggerRunLeft,
        Self::DaggerRunRight,
        Self::DaggerJumpStart,
        Self::DaggerJumpLand,
        Self::DaggerFall,
        Self::RestJumpStart,
        Self::RestJumpLand,
        Self::RestFall,
        Self::DaggerAway,
        Self::DaggerOut,
        Self::DaggerReady,
        Self::DaggerToReady,
        Self::DaggerToOut,
        Self::DaggerDraw,
        Self::DaggerDrawReady,
        Self::DaggerStow,
        Self::DaggerDrawUpper,
        Self::DaggerDrawReadyUpper,
        Self::DaggerStowUpper,
    ];

    fn loops(self) -> bool {
        matches!(
            self,
            Self::Idle
                | Self::Forward
                | Self::Backward
                | Self::Left
                | Self::Right
                | Self::DaggerRunForward
                | Self::DaggerRunBackward
                | Self::DaggerRunLeft
                | Self::DaggerRunRight
                | Self::DaggerAway
                | Self::DaggerOut
                | Self::DaggerReady
        )
    }

    /// Whether the hands of this clip are its own around a weapon: the game
    /// closes them on it in every other (`weapon_hold`).
    fn grips(self) -> bool {
        self as usize >= Self::STANCES
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JumpEdges {
    /// Authored segments of the included Jump_Start / Jump_Land clips. The
    /// start segment ends on the airborne loop's first pose.
    pub start: (f32, f32),
    pub land: (f32, f32),
}

/// Authored clip segments, in seconds of each model's own clip time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timing {
    /// Jump: leaving the floor to touching down; seeked against rule flight.
    pub jump: (f32, f32),
    /// Cast: the cosmetic gather/release portion played on a successful Pulse.
    pub cast: (f32, f32),
    /// Attack: the strike played on a weapon blow or a look's `clip =
    /// "attack"` (ADR 0127).
    pub attack: (f32, f32),
    /// Older local characters have one combined jump clip, not separate edges.
    pub jump_edges: Option<JumpEdges>,
    /// Shared length of locomotion loops whose footfalls are frame-aligned
    /// (Backward's in reverse). Switching between them keeps the
    /// step phase instead of restarting the new loop from its first frame.
    pub locomotion_cycle: Option<f32>,
}

impl Timing {
    /// BaseMale keys start at 1/30 s; its Jump is 1.6 s and Cast 2.0 s long.
    pub const BASE_MALE: Self = Self {
        jump: (1.0 / 30.0 + 1.6 * 0.19, 1.0 / 30.0 + 1.6 * 0.79),
        cast: (1.0 / 30.0 + 2.0 * 0.60, 1.0 / 30.0 + 2.0 * 0.60 + 0.8),
        // Not measured: this model no longer ships (ADR 0053).
        attack: (1.0 / 30.0, 1.0 / 30.0 + 0.8),
        jump_edges: None,
        locomotion_cycle: None,
    };
}

const CAST_SPEED: f32 = 1.5;
/// The strike plays a little quicker than authored, so a blow reads at once.
const ATTACK_SPEED: f32 = 1.3;
const CHANNEL_SPEED: f32 = 0.55;
/// How much of a spell's strike or cast gesture is recovery (s), which a
/// weapon move may take over.
const GESTURE_TAIL: f32 = 0.25;
/// Share of rule flight that plays the complete authored takeoff, so it hands
/// over to the airborne loop exactly on that loop's first pose.
const TAKEOFF_SHARE: f32 = 0.70;
const LANDING_SECONDS: f32 = 0.80;
/// The share of such a kit's flight at which it holds the top of its jump
/// while the ground is still far (ADR 0179): the rest of the clip reaches for
/// the ground and is kept for it.
const HOLD: f32 = 0.66;
/// So much longer than a jump's a fall is before it floats in a loop of its
/// own (rule ticks).
const FLOATS: f32 = 6.0;
/// How long the change into that loop and out of it blends (ms).
const FLOAT_BLEND: u64 = 180;
/// The same for a kit whose jump is one movement (ADR 0175): its takeoff
/// clip is the whole flight, and it is up again sooner (`LANDING` of
/// `scripts/finished_kit/jump.py`).
const QUICK_LANDING: f32 = 0.80;
/// Any clear sideways component plays the strafe: forward/back + strafe keys
/// (45 degrees) always strafe, with the feet stepping across. The two bounds
/// (about 24 and 19 degrees off straight) leave a band where the current clip
/// is kept, so jitter near the boundary cannot alternate clips every frame.
const STRAFE_ENTER: f32 = 0.45;
const STRAFE_EXIT: f32 = 0.35;
/// The same going back, for a body whose hips turn the way it goes
/// (`waist`): it runs backwards at a slant, and to the side only within
/// about 27 degrees of it (34 to leave).
const STRAFE_BACK_ENTER: f32 = 2.0;
const STRAFE_BACK_EXIT: f32 = 1.5;
/// How fast the backpedal's feet pass over the ground as made, in metres a
/// second (3.6 / `PACE` of `scripts/finished_kit/backpedal.py`).
const BACKPEDAL: f32 = 2.25;
/// How long a body still drawn on its last step keeps the way its player
/// held once they let go (s): a slide's end must not flash a strafe.
const LETS_GO: f32 = 0.1;
/// The furthest the legs run round to a side (radians).
const FURTHEST: f32 = 1.85;

#[derive(Component)]
pub(crate) struct Controller {
    actor: usize,
    timing: Timing,
    /// Per-kit animation graph node indices; empty falls back to `CharacterModel.nodes`.
    nodes: Vec<AnimationNodeIndex>,
    previous: Option<Vec3>,
    tick: u64,
    pulse_cd: u32,
    cast_remaining: f32,
    was_channeling: bool,
    /// The tick of the last clip a look asked of this character
    /// (`spell_vfx::Gesture`), so each is played once.
    gesture_tick: Option<u64>,
    attack_remaining: f32,
    /// The charge or release of a spell with clips of its own.
    performance: Performance,
    /// The cast, strike or performance as it plays.
    gesture: Option<Gesturing>,
    /// The weapon move, and its share of a body that runs or flies.
    swinging: Swinging,
    layer: swing_clip::Layer,
    /// How its class stands with its weapons, and where they are.
    stance: Option<Stance>,
    standing: Standing,
    /// The clip as every body knows it, and the one its stance plays for it.
    current: Option<Clip>,
    shown: Option<Clip>,
    locomotion: Option<Clip>,
    was_airborne: bool,
    /// How far its flight was, and whether another began in this frame
    /// without its feet being seen on the ground.
    flown: f32,
    /// How far its clip of the flight is, and since when it floats down in
    /// the loop of a long fall (s).
    rise: f32,
    floats: Option<f32>,
    again: Option<leap::Join>,
    takeoff: bool,
    land_remaining: f32,
    /// The highest it was in the air (m), and how long ago and how hard it
    /// came down on the run (`leap`).
    top: f32,
    gave: Option<(f32, f32)>,
    /// The last join of a jump with a gait, and how many there were.
    joined: (leap::Join, u32),
    /// Which way the legs run, between the clips' ways (`waist`).
    bearing: Bearing,
    /// The way its legs last ran on the ground, and whether backwards.
    way: (f32, bool),
    /// The way its player last held, and how long ago they let go (s).
    held_way: Option<(Vec2, f32)>,
}

/// What a body's legs do, for the sound of its steps (ADR 0199).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Legs {
    pub actor: usize,
    pub airborne: bool,
    /// The gait and how far through its two steps it is, 0 to 1, by the
    /// clip's own time: it runs on where the bones are posed less often.
    pub gait: Option<(Clip, f32)>,
}

impl Controller {
    /// `nodes` are the model's, for a body without a kit.
    pub(crate) fn legs(&self, nodes: &[AnimationNodeIndex], player: &AnimationPlayer) -> Legs {
        let nodes = if self.nodes.is_empty() {
            nodes
        } else {
            &self.nodes
        };
        let gait = self
            .current
            .filter(|&clip| gait(clip))
            .zip(self.timing.locomotion_cycle)
            .and_then(|(clip, cycle)| {
                let &node = nodes.get(self.shown? as usize)?;
                let time = player.animation(node)?.seek_time();
                Some((clip, time.rem_euclid(cycle) / cycle))
            });
        Legs {
            actor: self.actor,
            airborne: self.was_airborne,
            gait,
        }
    }
}

struct Sample {
    position: Vec3,
    rotation: Quat,
    tick: u64,
    fighter: Combatant,
    /// The surface under the fighter (millimetres above the floor): the
    /// floor, or a block it stands on or is coming down onto (ADR 0141).
    ground: i32,
    overstep: f32,
    dt: f32,
    /// The way its player walks it, beside its heading (x to its right, y
    /// behind it): the local player's own body only, and only while the
    /// rules let them walk it.
    walks: Option<Vec2>,
    /// How fast it runs on the spot against what stops it (m/s, ADR 0190);
    /// 0 with nothing in its way.
    pressed: f32,
    /// Whether a heavy blow holds this character (ADR 0132): what its
    /// gestures count stands still with the clip.
    held: bool,
    /// The clip last asked of this character by a spell's look or a weapon
    /// swing (ADR 0127).
    gesture: Option<crate::spell_vfx::Gesture>,
    /// The move of its next weapon blow and the seconds until it lands.
    due: Option<(&'static SwingClip, f32)>,
}

/// A cast, strike or performance this far into its clip (s).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Gesturing {
    clip: Clip,
    time: f32,
    speed: f32,
    started: bool,
    /// On the upper body, over whatever the legs do (`animation_masks`).
    over: bool,
}

impl Gesturing {
    fn over(self) -> Option<swing_clip::Over> {
        self.over.then_some(swing_clip::Over {
            clip: self.clip,
            time: self.time,
            started: self.started,
            speed: self.speed,
            masked: true,
        })
    }
}

#[derive(Debug)]
struct Playback {
    clip: Clip,
    speed: f32,
    seek: Option<f32>,
    reset: bool,
    cast_started: bool,
    attack_started: bool,
    performance_started: bool,
    /// The weapon move playing, over `clip` when it is an upper one.
    swing: Option<swing_clip::Pose>,
    /// A cast or strike on the upper body over `clip` (`animation_masks`).
    over_gait: Option<swing_clip::Over>,
}

impl Playback {
    /// What the body does, as its stance sees it.
    fn body(&self) -> Body {
        match self.clip {
            _ if self.swing.is_some() => Body::Strikes,
            _ if self.over_gait.is_some() => Body::Gestures,
            Clip::Idle => Body::Stands,
            Clip::Forward
            | Clip::Backward
            | Clip::Left
            | Clip::Right
            | Clip::Jump
            | Clip::JumpStart => Body::Moves,
            Clip::JumpLand => Body::Lands,
            _ => Body::Gestures,
        }
    }
}

/// Whether `clip` is a way of going, or standing.
pub(crate) fn gait(clip: Clip) -> bool {
    matches!(
        clip,
        Clip::Idle | Clip::Forward | Clip::Backward | Clip::Left | Clip::Right
    )
}

/// How long the hips of a kit whose strafe is a run to the side (ADR 0173)
/// take to turn into one or out of it (ms): they go 70 degrees, and twice
/// that from one side to the other. Off the ground there is less time.
fn turn_ms(from: Option<Clip>, to: Clip) -> Option<u64> {
    let aside = |clip| matches!(clip, Clip::Left | Clip::Right);
    let from = from?;
    if aside(from) && matches!(to, Clip::JumpStart | Clip::Jump) {
        Some(130)
    } else if aside(from) && aside(to) {
        Some(280)
    } else if (aside(from) && gait(to)) || (aside(to) && (gait(from) || from == Clip::JumpLand)) {
        Some(220)
    } else {
        None
    }
}

/// Whether a jump meets a gait or a stand where `to` takes over from `from`.
/// It ends in the stand's first pose by itself.
fn joins(from: Option<Clip>, to: Clip) -> Option<leap::Join> {
    let runs = |clip| gait(clip) && clip != Clip::Idle;
    let flies = |clip| matches!(clip, Clip::JumpStart | Clip::Jump);
    match from? {
        Clip::Idle | Clip::JumpLand if to == Clip::JumpStart => Some(leap::Join::Stand),
        from if runs(from) && flies(to) => Some(leap::Join::Off),
        from if flies(from) && gait(to) => Some(leap::Join::Down),
        Clip::JumpLand if runs(to) => Some(leap::Join::Up),
        _ => None,
    }
}

/// Where the legs of `clip` run for a body going at `velocity` (radians to
/// its left of ahead; a run backwards counts from behind).
fn bearing(clip: Clip, velocity: Vec2) -> f32 {
    let way = match clip {
        Clip::Forward | Clip::Left | Clip::Right => (-velocity.x).atan2(-velocity.y),
        Clip::Backward => velocity.x.atan2(velocity.y),
        _ => 0.0,
    };
    way.clamp(-FURTHEST, FURTHEST)
}

/// How fast a gait plays for a body going at `velocity`; `stands`: its kit
/// walks backwards with small steps (ADR 0174) and keeps its feet in place.
fn pace(clip: Clip, velocity: Vec2, stands: bool) -> f32 {
    let made_for = if stands && clip == Clip::Backward {
        BACKPEDAL
    } else {
        2.4
    };
    (velocity.length() / made_for).clamp(0.65, 2.0)
}

/// The gait for `velocity`; `turns`: the hips turn the way the body goes.
fn locomotion(velocity: Vec2, previous: Option<Clip>, turns: bool) -> Clip {
    let (along, across) = (velocity.y.abs(), velocity.x.abs());
    let (enter, exit) = if turns && velocity.y > 0.0 {
        (STRAFE_BACK_ENTER, STRAFE_BACK_EXIT)
    } else {
        (STRAFE_ENTER, STRAFE_EXIT)
    };
    let longitudinal = match previous {
        Some(Clip::Left | Clip::Right) => across < along * exit,
        _ => across <= along * enter,
    };
    if velocity.length() < 0.08 {
        Clip::Idle
    } else if longitudinal {
        if velocity.y < 0.0 {
            Clip::Forward
        } else {
            Clip::Backward
        }
    } else if velocity.x < 0.0 {
        Clip::Left
    } else {
        Clip::Right
    }
}

/// Map the rule-owned flight onto the authored takeoff-to-landing segment.
/// Jump root translation is removed at build time; this only poses the limbs.
fn jump_seek(timing: Timing, fighter: &Combatant, ground: i32, overstep: f32) -> f32 {
    let phase = flight_phase(fighter, ground, overstep);
    let (takeoff, landing) = timing.jump;
    takeoff + (landing - takeoff) * phase
}

/// Pose phase of an aligned locomotion loop; Backward's feet go through the
/// step the other way round.
fn pose_phase(clip: Clip, time: f32, cycle: f32) -> Option<f32> {
    match clip {
        Clip::Forward | Clip::Left | Clip::Right => Some(time.rem_euclid(cycle)),
        Clip::Backward => Some((cycle - time).rem_euclid(cycle)),
        _ => None,
    }
}

/// Where `to` should start so its feet continue `from`'s step.
fn carried_seek(from: Clip, time: f32, to: Clip, cycle: f32) -> Option<f32> {
    pose_phase(to, pose_phase(from, time, cycle)?, cycle)
}

/// A jump on level ground, in rule ticks.
const FLIGHT_TICKS: f32 = 2.0 * JUMP_SPEED as f32 / GRAVITY as f32 + 1.0;

/// Rule ticks until a body as it is drawn comes down on `ground`.
fn ticks_left(fighter: &Combatant, ground: i32, overstep: f32) -> f32 {
    let (mut height, mut speed, mut ticks) = (fighter.height, fighter.vertical_velocity, 0);
    while height > ground && ticks < 300 {
        height += speed;
        speed -= GRAVITY;
        ticks += 1;
    }
    ticks as f32 + 1.0 - overstep.clamp(0.0, 1.0)
}

fn flight_phase(fighter: &Combatant, ground: i32, overstep: f32) -> f32 {
    let flight_ticks = FLIGHT_TICKS;
    let elapsed = if fighter.height > ground {
        (JUMP_SPEED - fighter.vertical_velocity) as f32 / GRAVITY as f32 - 1.0
            + overstep.clamp(0.0, 1.0)
    } else {
        // The rules have it down: it is drawn on its last tick to there.
        flight_ticks - 1.0 + overstep.clamp(0.0, 1.0)
    };
    (elapsed / flight_ticks).clamp(0.0, 1.0)
}

impl Controller {
    /// The fighter this character shows.
    pub(crate) fn actor(&self) -> usize {
        self.actor
    }

    /// The way its legs last ran on the ground (as [`Controller::bearing`]),
    /// and whether backwards.
    pub(crate) fn way(&self) -> (f32, bool) {
        self.way
    }

    /// How much of the upper body a move over the gait has.
    pub(crate) fn over_gait(&self) -> f32 {
        self.layer.share()
    }

    /// The casts and strikes among them ([`swing_clip::Layer::masked`]).
    pub(crate) fn masked(&self) -> impl Iterator<Item = (AnimationNodeIndex, f32)> + '_ {
        self.layer.masked()
    }

    /// The way the legs run (radians to its left of ahead).
    pub(crate) fn bearing(&self) -> f32 {
        self.bearing.get()
    }

    /// The way the clips `player` blends run by themselves, as
    /// [`Controller::bearing`] counts: the moves over a gait have no legs.
    pub(crate) fn clips_bearing(&self, player: &AnimationPlayer) -> f32 {
        let (mut turn, mut all) = (0.0, 0.0);
        for (node, active) in player.playing_animations() {
            if self.layer.has(*node) {
                continue;
            }
            let of = |clips: [Clip; 2]| {
                let mut nodes = clips.iter().map(|clip| self.nodes.get(*clip as usize));
                nodes.any(|found| found == Some(node))
            };
            let way = if of([Clip::Left, Clip::DaggerRunLeft]) {
                FRAC_PI_2
            } else if of([Clip::Right, Clip::DaggerRunRight]) {
                -FRAC_PI_2
            } else {
                0.0
            };
            turn += active.weight() * way;
            all += active.weight();
        }
        if all > 0.0 { turn / all } else { 0.0 }
    }

    /// A body of a kit with every clip, its legs running to `bearing` and a
    /// move having `over` of its upper body.
    #[cfg(test)]
    pub(crate) fn running(bearing: f32, over: f32) -> Self {
        let nodes = (1..=Clip::ALL.len()).map(AnimationNodeIndex::new).collect();
        let mut body = Self::new_for(0, crate::character::QUATERNIUS_FEMALE.timing, nodes);
        body.bearing.set(bearing);
        body.layer = swing_clip::Layer::with_share(AnimationNodeIndex::new(99), over);
        body
    }

    #[cfg(test)]
    pub(crate) fn node(&self, clip: Clip) -> AnimationNodeIndex {
        self.nodes[clip as usize]
    }

    /// The clip last played, for the `?debug` state.
    pub(crate) fn clip(&self) -> Option<Clip> {
        self.current
    }

    pub(crate) fn new(timing: Timing) -> Self {
        Self::new_for(0, timing, Vec::new())
    }

    pub(crate) fn new_for(actor: usize, timing: Timing, nodes: Vec<AnimationNodeIndex>) -> Self {
        Self {
            actor,
            timing,
            nodes,
            previous: None,
            tick: 0,
            pulse_cd: 0,
            cast_remaining: 0.0,
            was_channeling: false,
            gesture_tick: None,
            held_way: None,
            attack_remaining: 0.0,
            performance: Performance::default(),
            gesture: None,
            swinging: Swinging::default(),
            layer: swing_clip::Layer::default(),
            stance: None,
            standing: Standing::default(),
            current: None,
            shown: None,
            locomotion: None,
            was_airborne: false,
            flown: 0.0,
            rise: 0.0,
            floats: None,
            again: None,
            takeoff: false,
            land_remaining: 0.0,
            top: 0.0,
            gave: None,
            joined: (leap::Join::Off, 0),
            bearing: Bearing::default(),
            way: (0.0, false),
        }
    }

    /// Whether this character's file carries the spell performances and
    /// weapon moves; others play the shared clips for them.
    pub(crate) fn performs(&self) -> bool {
        self.nodes.len() >= Clip::PERFORM_COUNT
    }

    /// Seconds until the blade of the move it plays is on its target; 0
    /// with none, or past it.
    pub(crate) fn until_strike(&self) -> f32 {
        self.swing()
            .map_or(0.0, |pose| (pose.swing.strike - pose.time).max(0.0))
    }

    /// The weapon move it plays, if any.
    pub(crate) fn swing(&self) -> Option<swing_clip::Pose> {
        self.swinging.pose()
    }

    /// Whether it strikes now with the weapon in `side`'s hand: its weapon
    /// move is at its cut or just past it, the blade still flying, or it
    /// plays the kit's plain strike.
    pub(crate) fn strikes(&self, side: held_weapon::Hand) -> bool {
        match self.swing() {
            Some(pose) => {
                let (from, to) = pose.swing.cut;
                pose.swing.hand == side && (from..=to + 0.12).contains(&pose.time)
            }
            None => {
                let strike = self.nodes.get(Clip::Attack as usize);
                self.current == Some(Clip::Attack)
                    || self
                        .masked()
                        .any(|(node, weight)| Some(&node) == strike && weight > 0.3)
            }
        }
    }

    /// Whether it carries the stances and the pair of cuts as well.
    pub(crate) fn stands(&self) -> bool {
        self.nodes.len() == Clip::ALL.len()
    }

    /// The last join of a jump with a gait, and its number.
    pub(crate) fn joined(&self) -> (leap::Join, u32) {
        self.joined
    }

    #[cfg(test)]
    pub(crate) fn join(&mut self, join: leap::Join) {
        self.joined = (join, self.joined.1 + 1);
    }

    /// How long ago it came down on the run (s) and how hard (0 to 1), while
    /// that shows.
    pub(crate) fn giving(&self) -> Option<(f32, f32)> {
        self.gave
    }

    /// Whether it is in the air, as it is drawn.
    pub(crate) fn flies(&self) -> bool {
        matches!(self.current, Some(Clip::JumpStart | Clip::Jump))
    }

    /// Where the clip of its flight is, and whether it floats in the loop of
    /// a long fall instead (ADR 0179): `phase` of a jump on level ground,
    /// `left` rule ticks above what is under it.
    fn fall(&mut self, airborne: bool, phase: f32, left: f32, dt: f32) {
        if !airborne || self.again.is_some() {
            (self.rise, self.floats) = (if airborne { phase } else { 0.0 }, None);
            return;
        }
        // The end of the clip belongs to the end of the fall, wherever it is.
        let reaches = 1.0 - left / FLIGHT_TICKS;
        self.floats = match self.floats {
            Some(since) if reaches < HOLD => Some(since + dt),
            None if phase >= HOLD && reaches < HOLD - FLOATS / FLIGHT_TICKS => Some(0.0),
            Some(_) => {
                self.rise = HOLD;
                None
            }
            None => None,
        };
        let due = if phase < HOLD {
            phase
        } else {
            reaches.clamp(HOLD, phase)
        };
        // Off an edge as it reaches down, it waits; it does not go back.
        self.rise = self.rise.max(due);
    }

    /// How long its landing takes (s).
    fn landing(&self) -> f32 {
        if self.stands() {
            QUICK_LANDING
        } else {
            LANDING_SECONDS
        }
    }

    /// Whether its right and left weapon are in their hands, if its body
    /// has a stance to carry them in.
    pub(crate) fn hands(&self) -> Option<[bool; 2]> {
        self.stance.map(|_| self.standing.hands())
    }

    /// How far each weapon on its back has settled there.
    pub(crate) fn settled(&self) -> [f32; 2] {
        self.stance.map_or([1.0; 2], |_| self.standing.settled())
    }

    /// The share of its pose that comes from clips whose hands grip by
    /// themselves ([`Clip::grips`]), as `player` blends them.
    pub(crate) fn grips(&self, player: &AnimationPlayer) -> f32 {
        let (mut own, mut all) = (0.0, 0.0);
        for (node, active) in player.playing_animations() {
            let at = self.nodes.iter().position(|other| other == node);
            all += active.weight();
            if at.is_some_and(|at| Clip::ALL[at].grips()) {
                own += active.weight();
            }
        }
        if all > 0.0 { own / all } else { 0.0 }
    }

    /// The gesture `clip` this frame, `played` seconds after the last, and
    /// whether it leaves the legs alone: they are needed (`legs`), or were
    /// when it began.
    fn gestures(
        &self,
        clip: Clip,
        speed: f32,
        started: bool,
        legs: bool,
        played: f32,
    ) -> Gesturing {
        let begins = match clip {
            Clip::Cast => self.timing.cast.0,
            Clip::Attack => self.timing.attack.0,
            _ => 0.0,
        };
        let before = self
            .gesture
            .filter(|before| !started && before.clip == clip);
        let time = before.map_or(begins, |before| {
            let time = before.time + played * before.speed;
            spell_clips::held(clip, time).unwrap_or(time)
        });
        // Once the legs have left it, they never snap back into it; and it
        // does not start under one that still has the arms.
        let over = crate::animation_masks::on()
            && (legs || before.is_some_and(|before| before.over) || self.layer.share() > 0.0);
        Gesturing {
            clip,
            time,
            speed,
            started: before.is_none(),
            over,
        }
    }

    /// `velocity` turned to the way the player walks the body. Along a wall
    /// or round an object it slides aside, and hips that followed the slide
    /// turned a body still run straight ahead (the user, 2026-12-24). What
    /// carries it against that way (a shove, a correction) shows as it is.
    /// Stopped by something, it runs on the spot at `pressed`.
    fn as_walked(
        &mut self,
        velocity: Vec2,
        (walks, pressed): (Option<Vec2>, f32),
        dt: f32,
    ) -> Vec2 {
        self.held_way = match (walks.and_then(Vec2::try_normalize), self.held_way) {
            (Some(way), _) => Some((way, 0.0)),
            (None, Some((way, since))) if since + dt < LETS_GO => Some((way, since + dt)),
            _ => None,
        };
        let speed = velocity.length().max(pressed);
        match self.held_way {
            Some((way, _)) if way.dot(velocity) >= -0.1 * speed => way * speed,
            _ => velocity,
        }
    }

    fn step(&mut self, sample: Sample) -> Playback {
        let delta = self
            .previous
            .map(|p| sample.position - p)
            .unwrap_or_default();
        let reset = self.previous.is_none()
            || sample.tick < self.tick
            || !(0.0..=0.1).contains(&sample.dt)
            || delta.xz().length() > 1.0;
        // The class's basic spell (ADR 0125); a weapon's swings play their
        // own clip.
        let pulse_cd = match sample.fighter.class_kit().attack {
            Some(arena_sim::spells::Attack::Spell(spell)) => {
                sample.fighter.cooldown_remaining(spell)
            }
            _ => 0,
        };
        // A clip a look asked for, once per asking tick (ADR 0127). A
        // reset forgets it rather than replaying it.
        let asked = sample
            .gesture
            .filter(|gesture| self.gesture_tick != Some(gesture.tick));
        if reset || sample.gesture.is_some() {
            // A new round counts its ticks afresh: one asked there on the
            // tick of the last one here is not that one again.
            self.gesture_tick = sample.gesture.map(|gesture| gesture.tick);
        }
        let performs = self.performs();
        let asked = asked.filter(|_| !reset).map(|gesture| match gesture.clip {
            clip if !performs && spell_clips::named(clip).is_some() => ClipName::Cast,
            clip if !performs && swing_clip::named(clip).is_some() => ClipName::Attack,
            clip => clip,
        });
        let pulse_started = !reset && (pulse_cd > self.pulse_cd || asked == Some(ClipName::Cast));
        let attack_started = asked == Some(ClipName::Attack);
        let channeling = !reset && sample.fighter.active_cast.is_some();
        let channel_started = channeling && !self.was_channeling;
        let cast_started = pulse_started || channel_started;
        self.previous = Some(sample.position);
        self.tick = sample.tick;
        self.pulse_cd = pulse_cd;
        let played = if sample.held { 0.0 } else { sample.dt };
        // The newest gesture wins: a strike ends a cast gesture, and back.
        self.attack_remaining = if reset || cast_started {
            0.0
        } else if attack_started {
            (self.timing.attack.1 - self.timing.attack.0) / ATTACK_SPEED
        } else {
            (self.attack_remaining - played).max(0.0)
        };
        self.cast_remaining = if reset || (attack_started && !channeling) {
            0.0
        } else if pulse_started {
            (self.timing.cast.1 - self.timing.cast.0) / CAST_SPEED
        } else if !channeling && self.was_channeling {
            0.0
        } else {
            (self.cast_remaining - played).max(0.0)
        };
        self.was_channeling = channeling;
        let velocity = if reset || sample.dt <= 0.0 {
            Vec2::ZERO
        } else {
            (sample.rotation.inverse() * delta).xz() / sample.dt
        };
        // Above what it stands on, as the rules have it or as still drawn
        // coming down to it: on top of a block is on the ground.
        let ground = sample.ground as f32 / 1000.0;
        let airborne = sample.fighter.height > sample.ground || sample.position.y > ground + 0.01;
        let landed = !reset && self.was_airborne && !airborne;
        self.takeoff = !reset && airborne && (self.takeoff || !self.was_airborne);
        self.land_remaining = if reset || airborne {
            0.0
        } else if landed && sample.ground == 0 {
            // Coming down on something (a bench, a counter) it stands at
            // once, without the crouched recovery (ADR 0141, the user's
            // request of 2026-12-19).
            self.landing()
        } else {
            (self.land_remaining - played).max(0.0)
        };
        self.was_airborne = airborne;
        let velocity = if reset || airborne {
            self.held_way = None;
            velocity
        } else {
            self.as_walked(velocity, (sample.walks, sample.pressed), played)
        };
        let moving = locomotion(velocity, self.locomotion, self.stands());
        if moving != Clip::Idle {
            // The planted landing recovery cannot carry a moving body: running
            // out of a landing (or starting to move during recovery) goes
            // straight to the gait instead of sliding the crouched pose.
            self.land_remaining = 0.0;
        }
        self.gave = if reset || airborne {
            None
        } else if landed && moving != Clip::Idle && sample.ground == 0 {
            Some((0.0, leap::weight(self.top - ground)))
        } else {
            self.gave
                .map(|(since, share)| (since + played, share))
                .filter(|(since, _)| *since < leap::OVER)
        };
        self.top = if airborne && !reset {
            self.top.max(sample.position.y)
        } else {
            sample.position.y
        };
        let performance = if reset || !performs {
            self.performance.clear();
            None
        } else {
            self.performance.step(&spell_clips::Frame {
                dt: played,
                cast: sample
                    .fighter
                    .active_cast
                    .map(|cast| (Registry::embedded().look(cast.spell).parts.clip, cast)),
                asked,
                other: pulse_started || attack_started,
                moving: moving != Clip::Idle,
            })
        };
        // A spell's gesture has the body until it has been read; then a
        // weapon move takes over from its recovery.
        let gesture = self.attack_remaining.max(self.cast_remaining);
        let swing = if reset || !performs {
            self.swinging.clear();
            None
        } else {
            self.swinging.step(&swing_clip::Frame {
                dt: played,
                blow: asked.and_then(swing_clip::named),
                due: sample.due,
                pair: self.stands(),
                busy: channeling || performance.is_some() || gesture > GESTURE_TAIL,
                legs: airborne || moving != Clip::Idle || self.land_remaining > 0.0,
            })
        };
        if swing.is_some() {
            self.attack_remaining = 0.0;
            self.cast_remaining = 0.0;
        }
        // Start follows the first part of actual rule flight: never delay takeoff
        // or play anticipation while the rules say the player is still grounded.
        let phase = flight_phase(&sample.fighter, sample.ground, sample.overstep);
        self.again = (airborne && !reset && phase + 0.3 < self.flown).then(|| {
            if moving == Clip::Idle {
                leap::Join::Stand
            } else {
                leap::Join::Again
            }
        });
        self.flown = if airborne { phase } else { 0.0 };
        let left = ticks_left(&sample.fighter, sample.ground, sample.overstep);
        self.fall(airborne && !reset, phase, left, played);
        let share = if self.stands() { 1.0 } else { TAKEOFF_SHARE };
        let flight_seconds =
            (2.0 * JUMP_SPEED as f32 / GRAVITY as f32 + 1.0) / arena_sim::TICKS_PER_SECOND as f32;
        // Out of a landing it stands in it casts with its whole body.
        let legs = airborne || moving != Clip::Idle;
        let gesture = if let Some(pose) = performance {
            Some((pose.clip, pose.speed, pose.started))
        } else if swing.is_some() {
            None
        } else if self.cast_remaining > 0.0 || channeling {
            // Play the cast clip on a rule-owned Pulse cooldown edge or while
            // channeling an authoritative timed cast, never on rejected input.
            let speed = if channeling && self.cast_remaining <= 0.0 {
                CHANNEL_SPEED
            } else {
                CAST_SPEED
            };
            Some((Clip::Cast, speed, cast_started))
        } else if self.attack_remaining > 0.0 {
            // A weapon blow or a strike the rules confirmed (ADR 0127).
            Some((Clip::Attack, ATTACK_SPEED, attack_started))
        } else {
            None
        };
        self.gesture =
            gesture.map(|(clip, speed, started)| self.gestures(clip, speed, started, legs, played));
        // On the legs as well: standing, or with the masks off.
        let gesture = self.gesture.filter(|gesture| !gesture.over);
        let clip = if airborne {
            let rises = if self.stands() {
                self.floats.is_none()
            } else {
                self.takeoff && phase < share
            };
            if self.timing.jump_edges.is_some() && rises {
                Clip::JumpStart
            } else {
                Clip::Jump
            }
        } else if let Some(gesture) = gesture {
            gesture.clip
        } else if let Some(pose) = swing.filter(|pose| !pose.upper) {
            pose.swing.whole
        } else if self.timing.jump_edges.is_some() && self.land_remaining > 0.0 {
            Clip::JumpLand
        } else {
            self.locomotion = Some(moving);
            moving
        };
        let playback = Playback {
            clip,
            speed: match clip {
                Clip::Jump | Clip::JumpStart | Clip::JumpLand => 0.0,
                Clip::Idle => 1.0,
                _ if let Some(gesture) = gesture => gesture.speed,
                _ if swing.is_some_and(|pose| pose.swing.whole == clip) => 1.0,
                _ => pace(clip, velocity, self.stands()),
            },
            seek: match clip {
                // After a complete takeoff the loop continues from its first
                // pose in real flight time; without edges it spans the flight.
                Clip::Jump if self.stands() => self.floats.map(|since| {
                    self.timing.jump.0 + since % (self.timing.jump.1 - self.timing.jump.0)
                }),
                Clip::Jump if self.takeoff && self.timing.jump_edges.is_some() => Some(
                    (self.timing.jump.0 + (phase - share).max(0.0) * flight_seconds)
                        .min(self.timing.jump.1),
                ),
                Clip::Jump => Some(jump_seek(
                    self.timing,
                    &sample.fighter,
                    sample.ground,
                    sample.overstep,
                )),
                Clip::JumpStart => self.timing.jump_edges.map(|edges| {
                    edges.start.0
                        + (edges.start.1 - edges.start.0)
                            * if self.stands() {
                                self.rise
                            } else {
                                (phase / share).clamp(0.0, 1.0)
                            }
                }),
                Clip::JumpLand => self.timing.jump_edges.map(|edges| {
                    edges.land.0
                        + (edges.land.1 - edges.land.0)
                            * (1.0 - self.land_remaining / self.landing()).clamp(0.0, 1.0)
                }),
                Clip::Cast => Some(self.timing.cast.0),
                Clip::Attack => Some(self.timing.attack.0),
                _ => performance.map(|_| 0.0).or(swing
                    .filter(|pose| pose.swing.whole == clip)
                    .map(|pose| pose.time)),
            },
            reset,
            cast_started,
            attack_started,
            performance_started: performance.is_some_and(|pose| pose.started && pose.clip == clip),
            swing,
            over_gait: self.gesture.and_then(Gesturing::over),
        };
        let mut way = bearing(playback.clip, velocity);
        if gait(playback.clip) {
            self.way = (way, playback.clip == Clip::Backward);
        } else if self.stands() && matches!(playback.clip, Clip::JumpStart | Clip::Jump) {
            // In the air the hips stay the way she leapt (`leap`).
            way = self.way.0;
        }
        if reset {
            self.bearing.set(way);
        } else {
            self.bearing.follow(way, played);
        }
        playback
    }
}

/// How long the change to a stance, or to a move between two, blends (ms).
/// A move ends on the first frame of its stance; a stance is left wherever
/// its breath and its weight are, and a strike or a run ends far from any.
fn stance_blend_ms(from: Option<Clip>, to: Clip) -> u64 {
    match from {
        Some(from) if from.grips() && !from.loops() => 120,
        Some(from) if from.grips() || from.loops() => 200,
        _ => 260,
    }
    .min(if to.loops() { 260 } else { 200 })
}

/// `shown` (the snapshot's fighter: its casts, auras and weapon) moving as
/// `predicted` does: where it is, its height and its fall.
fn moved_as(mut shown: Combatant, predicted: &Combatant) -> Combatant {
    shown.position = predicted.position;
    shown.height = predicted.height;
    shown.vertical_velocity = predicted.vertical_velocity;
    shown.momentum = predicted.momentum;
    shown
}

/// How far `fighter` walks in a tick the way `movement` goes (mm).
fn tick_pace(fighter: &Combatant, movement: Vec2) -> f32 {
    let axes = arena_sim::arena::Axes {
        x: (movement.x * 1000.0) as i16,
        z: (movement.y * 1000.0) as i16,
    };
    let percent = fighter.pace_percent(axes, fighter.facing);
    (arena_sim::arena::MOVE_PER_TICK * percent / 100) as f32
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn animate(
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    practice: Res<crate::Practice>,
    sheathed: Option<Res<held_weapon::Sheathed>>,
    model: Res<crate::character::CharacterModel>,
    fighters: Query<(&crate::FighterVisual, &Transform)>,
    net: Option<Res<crate::Net>>,
    mut players: Query<(
        &mut Controller,
        &mut AnimationPlayer,
        &mut AnimationTransitions,
    )>,
) {
    let mut transforms = [None::<Transform>; crate::MAX_ACTORS];
    for (visual, transform) in &fighters {
        if visual.0 < transforms.len() {
            transforms[visual.0] = Some(*transform);
        }
    }
    let roster = practice.arena.fighters();
    // Online, the player's own body is drawn where its prediction is
    // (`network::Own`), a round trip and the view's delay ahead of the
    // snapshot: it moves, jumps and lands as drawn (ADR 0141).
    let own = net
        .as_ref()
        .and_then(|net| net.session.as_ref())
        .filter(|session| !session.is_spectator())
        .and_then(crate::network::Session::predicted);
    let spectating = net
        .as_ref()
        .and_then(|net| net.session.as_ref())
        .is_some_and(crate::network::Session::is_spectator);
    for (mut controller, mut player, mut transitions) in &mut players {
        let actor = controller.actor;
        let Some(fighter) = roster.get(actor).cloned() else {
            continue;
        };
        let fighter = match &own {
            Some(own) if actor == 0 => moved_as(fighter, own),
            _ => fighter,
        };
        let Some(transform) = transforms.get(actor).copied().flatten() else {
            continue;
        };
        let controller = &mut *controller;
        let held = practice.vfx.holds(actor);
        // Its class's stance; a mirror stands in its owner's.
        let person = fighter.unit.is_none() || crate::shade::caster_of(&fighter).is_some();
        let stance = Registry::embedded()
            .stance(fighter.class)
            .filter(|_| person)
            .filter(|_| controller.stands());
        let sheathed = sheathed.as_deref().is_some_and(|sheathed| sheathed.0);
        let wanted = held_weapon::wanted_posture(roster, actor, sheathed);
        let tick = practice.arena.tick();
        let overstep = fixed.overstep_fraction();
        let walks = (actor == 0
            && !spectating
            && practice.movement != Vec2::ZERO
            && fighter.motion.is_none()
            && !fighter.auras.controls().cannot_walk())
        .then(|| {
            let way = Vec3::new(practice.movement.x, 0.0, practice.movement.y);
            (transform.rotation.inverse() * way).xz()
        });
        let pressed = walks.map_or(0.0, |_| {
            let pace = tick_pace(&fighter, practice.movement);
            let step = practice.movement * pace;
            let step = arena_sim::arena::Position {
                x: step.x as i32,
                z: step.y as i32,
            };
            let stopped = practice
                .arena
                .layout()
                .stops(fighter.position, step, fighter.height);
            if stopped {
                pace * arena_sim::TICKS_PER_SECOND as f32 / 1000.0
            } else {
                0.0
            }
        });
        let playback = controller.step(Sample {
            position: transform.translation,
            rotation: transform.rotation,
            tick,
            ground: practice
                .arena
                .layout()
                .ground(fighter.position, fighter.height),
            fighter,
            overstep,
            dt: time.delta_secs(),
            walks,
            pressed,
            held,
            gesture: practice.vfx.gesture(actor),
            due: swing_clip::due(roster, actor, practice.vfx.swung(actor), tick, overstep),
        });
        let nodes = if controller.nodes.is_empty() {
            &model.nodes
        } else {
            &controller.nodes
        };
        let standing = &mut controller.standing;
        if playback.reset || controller.stance != stance {
            standing.reset(wanted);
        }
        controller.stance = stance;
        // A move from one stance to the next takes the place of standing in
        // either, or goes over the gait.
        let (mut shown, mut passing) = (playback.clip, None);
        let mut over = playback
            .over_gait
            .or(playback.swing.and_then(swing_clip::Pose::over));
        if let Some(stance) = stance {
            let dt = if held { 0.0 } else { time.delta_secs() };
            if !playback.reset {
                standing.step(stance, wanted, playback.body(), dt);
            }
            passing = standing.whole();
            over = over.or(standing.layer());
            shown = passing.map_or(stance.clip(shown, standing.posture()), |(clip, _)| clip);
        } else if person && controller.stands() && wanted == Posture::Away {
            // Its weapon on the back, whatever it is (ADR 0175).
            shown = stances::at_rest(shown);
        }
        let turns_aside = controller.stands();
        let Some(&index) = nodes.get(shown as usize) else {
            continue;
        };
        if playback.reset {
            player.stop_all();
            *transitions = AnimationTransitions::new();
            controller.layer.clear();
        }
        let swing_started = playback
            .swing
            .is_some_and(|pose| pose.started && pose.swing.whole == playback.clip);
        let change = playback.reset
            || controller.current != Some(playback.clip)
            || controller.shown != Some(shown)
            || (playback.clip == Clip::Cast && playback.cast_started)
            || (playback.clip == Clip::Attack && playback.attack_started)
            || playback.performance_started
            || swing_started;
        if let Some(join) = controller.again.filter(|_| {
            // The clip goes on, from its beginning (`Playback::seek`).
            turns_aside && !change && playback.clip == Clip::JumpStart
        }) {
            controller.joined = (join, controller.joined.1 + 1);
        }
        if change {
            // Aligned loops continue the current step rather than restarting.
            let carried = controller
                .timing
                .locomotion_cycle
                .filter(|_| !playback.reset)
                .zip(controller.current.zip(controller.shown))
                .and_then(|(cycle, (from, was_shown))| {
                    let &from_node = nodes.get(was_shown as usize)?;
                    let time = player.animation(from_node)?.seek_time();
                    carried_seek(from, time, playback.clip, cycle)
                });
            let join =
                joins(controller.current, playback.clip).filter(|_| turns_aside && !playback.reset);
            if let Some(join) = join {
                controller.joined = (join, controller.joined.1 + 1);
            }
            let active = transitions.play(
                &mut player,
                index,
                if playback.reset || join.is_some() {
                    // `leap` carries the pose over a jump's joins.
                    Duration::ZERO
                } else if let Some(turn) =
                    turn_ms(controller.current, playback.clip).filter(|_| turns_aside)
                {
                    Duration::from_millis(turn)
                } else if turns_aside
                    && matches!(
                        (controller.current, playback.clip),
                        (Some(Clip::JumpStart), Clip::Jump) | (Some(Clip::Jump), Clip::JumpStart)
                    )
                {
                    Duration::from_millis(FLOAT_BLEND)
                } else if matches!(playback.clip, Clip::JumpStart | Clip::Jump | Clip::JumpLand) {
                    Duration::from_millis(45)
                } else {
                    let time = playback.swing.map_or(0.0, |pose| pose.time);
                    let blend = swing_clip::blend_ms(controller.current, playback.clip, time)
                        .or_else(|| spell_clips::blend_ms(controller.current, playback.clip));
                    Duration::from_millis(if shown.grips() {
                        stance_blend_ms(controller.shown, shown)
                    } else {
                        blend.unwrap_or(120)
                    })
                },
            );
            if shown.loops() {
                active.repeat();
            }
            if let Some(seek) = playback.seek.or(carried) {
                active.seek_to(seek);
            }
            controller.current = Some(playback.clip);
            controller.shown = Some(shown);
        }
        if let Some(active) = player.animation_mut(index) {
            // A heavy blow holds both characters a moment (ADR 0132).
            active.set_speed(if held { 0.0 } else { playback.speed });
            if matches!(playback.clip, Clip::Jump | Clip::JumpStart | Clip::JumpLand) {
                // Speed zero, not pause(): paused clips bypass transition cleanup.
                active.seek_to(playback.seek.unwrap_or_default());
            } else if let Some((_, time)) = passing {
                // The weapons change hands by this clock, so the arms keep it.
                active.set_speed(0.0).seek_to(time);
            } else if let Some(time) = spell_clips::held(playback.clip, active.seek_time()) {
                // One long frame may have run it out, and a finished clip
                // does not move again by itself.
                if active.is_finished() {
                    active.replay();
                }
                active.seek_to(time);
            }
        }
        controller
            .layer
            .drive(&mut player, nodes, over, held, time.delta_secs());
    }
}
