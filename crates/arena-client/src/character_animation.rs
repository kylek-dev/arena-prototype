//! Authored character clips driven by presentation samples; never writes rules.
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

#[cfg(test)]
mod tests {
    use super::*;
    use arena_sim::arena::{Arena, ArenaCommand};
    use arena_sim::spells::SpellId;

    fn controller() -> Controller {
        Controller::new(Timing::BASE_MALE)
    }

    fn sample(position: Vec3, tick: u64) -> Sample {
        Sample {
            position,
            rotation: Quat::IDENTITY,
            tick,
            fighter: Arena::practice(arena_map::colosseum().layout, 1)
                .unwrap()
                .fighters()[0]
                .clone(),
            ground: 0,
            overstep: 0.5,
            dt: 1.0 / 60.0,
            walks: None,
            pressed: 0.0,
            held: false,
            gesture: None,
            due: None,
        }
    }

    #[test]
    fn a_slide_along_a_wall_never_turns_the_body_its_player_runs_ahead() {
        let (ahead, aside) = (Vec2::NEG_Y, Vec3::NEG_X * 0.05);
        let run = |walks: Option<Vec2>, by: Vec3| {
            let mut controller = controller();
            let mut last = controller.step(sample(Vec3::ZERO, 0));
            for tick in 1..30 {
                let mut next = sample(by * tick as f32, tick);
                next.walks = walks;
                last = controller.step(next);
            }
            (controller, last.clip)
        };
        // Pressed into a wall at a slant it slides to its left: it still
        // runs ahead, hips and all.
        let (mut slid, clip) = run(Some(ahead), aside);
        assert_eq!((clip, slid.way), (Clip::Forward, (0.0, false)));
        assert!(slid.bearing().abs() < 1e-6);
        // Let go, its last drawn step flashes no strafe.
        assert_eq!(slid.step(sample(aside * 30.0, 30)).clip, Clip::Forward);
        assert_eq!(slid.step(sample(aside * 30.0, 31)).clip, Clip::Idle);
        // Stopped by the wall altogether, it stands.
        assert_eq!(run(Some(ahead), Vec3::ZERO).1, Clip::Idle);
        // Run straight into something, it runs on the spot until let go.
        let mut stopped = controller();
        for tick in 0..30 {
            let mut next = sample(Vec3::ZERO, tick);
            (next.walks, next.pressed) = (Some(ahead), 7.2);
            let shown = stopped.step(next);
            assert!(tick == 0 || shown.clip == Clip::Forward);
        }
        assert_eq!(stopped.step(sample(Vec3::ZERO, 30)).clip, Clip::Idle);
        // A strafe the player asks for is one, also slowed by a wall.
        assert_eq!(run(Some(Vec2::NEG_X), aside * 0.5).1, Clip::Left);
        // Carried back against the keys, or moved by no key: as it goes.
        assert_eq!(run(Some(ahead), Vec3::Z * 0.05).1, Clip::Backward);
        assert_eq!(run(None, aside).1, Clip::Left);
    }

    #[test]
    fn movement_uses_actual_local_displacement_and_preserves_facing() {
        for (delta, expected) in [
            (Vec3::NEG_Z, Clip::Forward),
            (Vec3::Z, Clip::Backward),
            (Vec3::NEG_X, Clip::Left),
            (Vec3::X, Clip::Right),
            (Vec3::new(-1.0, 0.0, -1.0), Clip::Left),
            (Vec3::new(1.0, 0.0, 1.0), Clip::Right),
        ] {
            let mut controller = controller();
            controller.step(sample(Vec3::ZERO, 0));
            let rotation = Quat::from_rotation_y(1.2);
            let mut moving = sample(rotation * delta * 0.05, 1);
            moving.rotation = rotation;
            assert_eq!(controller.step(moving).clip, expected);
            // Blocked intent and orbit/turn without displacement are not walking.
            let mut stopped = sample(rotation * delta * 0.05, 2);
            stopped.rotation = Quat::IDENTITY;
            assert_eq!(controller.step(stopped).clip, Clip::Idle);
        }
    }

    #[test]
    fn accepted_cooldown_edge_casts_once_and_rejected_input_cannot_cast() {
        let mut controller = controller();
        controller.step(sample(Vec3::ZERO, 0));
        assert_eq!(controller.step(sample(Vec3::ZERO, 1)).clip, Clip::Idle);
        let mut accepted = sample(Vec3::ZERO, 2);
        accepted.fighter.cooldowns[SpellId::named("pulse").index()] = 29;
        let playback = controller.step(accepted);
        assert_eq!(playback.clip, Clip::Cast);
        assert!(playback.cast_started);
        for tick in 3..80 {
            let mut unchanged = sample(Vec3::ZERO, tick);
            unchanged.fighter.cooldowns[SpellId::named("pulse").index()] =
                32u32.saturating_sub(tick as u32);
            assert!(!controller.step(unchanged).cast_started);
        }
        assert_eq!(controller.cast_remaining, 0.0);
        assert_eq!(controller.step(sample(Vec3::ZERO, 80)).clip, Clip::Idle);
    }

    #[test]
    fn a_looks_strike_plays_the_attack_clip_once_and_a_cast_gesture_the_cast() {
        use crate::spell_vfx::Gesture;
        let asked = |tick: u64, clip| {
            let mut sample = sample(Vec3::ZERO, tick);
            sample.gesture = Some(Gesture { tick: 5, clip });
            sample
        };
        let mut animated = controller();
        animated.step(sample(Vec3::ZERO, 4));
        let playback = animated.step(asked(5, ClipName::Attack));
        assert_eq!(playback.clip, Clip::Attack);
        assert!(playback.attack_started && !playback.cast_started);
        assert_eq!(playback.seek, Some(animated.timing.attack.0));
        // The same asking tick is not replayed; the strike runs its length.
        let length = (animated.timing.attack.1 - animated.timing.attack.0) / ATTACK_SPEED;
        let frames = (length / (1.0 / 60.0)).ceil() as u64;
        for tick in 6..6 + frames - 1 {
            let playback = animated.step(asked(tick, ClipName::Attack));
            assert_eq!(playback.clip, Clip::Attack, "{tick}");
            assert!(!playback.attack_started);
        }
        let after = 6 + frames + 1;
        assert_eq!(
            animated.step(asked(after, ClipName::Attack)).clip,
            Clip::Idle
        );
        // A cast gesture plays the cast clip, as a basic spell's does.
        let mut animated = controller();
        animated.step(sample(Vec3::ZERO, 4));
        let playback = animated.step(asked(5, ClipName::Cast));
        assert_eq!(playback.clip, Clip::Cast);
        assert!(playback.cast_started);
        // A gesture seen across a reset is dropped, not replayed.
        let mut animated = controller();
        animated.step(sample(Vec3::ZERO, 20));
        let mut reset = asked(0, ClipName::Attack);
        reset.tick = 0;
        assert_eq!(animated.step(reset).clip, Clip::Idle);
        let playback = animated.step(asked(1, ClipName::Attack));
        assert_eq!(playback.clip, Clip::Idle);
        // The next round's gesture on the very tick of the last round's plays.
        let mut animated = controller();
        animated.step(sample(Vec3::ZERO, 4));
        assert!(animated.step(asked(5, ClipName::Attack)).attack_started);
        animated.step(sample(Vec3::ZERO, 0));
        assert!(animated.step(asked(5, ClipName::Attack)).attack_started);
    }

    /// ADR 0163: a gesture begun standing goes on where it was over the run,
    /// and stays off the legs once they have left it.
    #[test]
    fn a_strike_goes_over_the_run_from_where_it_is_and_never_snaps_back() {
        use crate::spell_vfx::Gesture;
        if !crate::animation_masks::on() {
            return;
        }
        let mut body = controller();
        let mut at = Vec3::ZERO;
        body.step(sample(at, 1));
        let mut last = 0.0;
        for frame in 0..30 {
            let runs = (5..15).contains(&frame);
            if runs {
                at.z -= 0.1;
            }
            let mut next = sample(at, 2 + frame);
            next.gesture = Some(Gesture {
                tick: 2,
                clip: ClipName::Attack,
            });
            let playback = body.step(next);
            if frame < 5 {
                assert_eq!((playback.clip, playback.over_gait), (Clip::Attack, None));
                last = body.gesture.unwrap().time;
                continue;
            }
            let expected = if runs { Clip::Forward } else { Clip::Idle };
            assert_eq!(playback.clip, expected, "{frame}");
            assert_eq!(playback.body(), Body::Gestures);
            let over = playback.over_gait.unwrap();
            assert_eq!((over.clip, over.started), (Clip::Attack, false));
            assert!((over.time - last - ATTACK_SPEED / 60.0).abs() < 1e-4);
            last = over.time;
        }
    }

    /// In the air as well, where a cast was not seen before.
    #[test]
    fn a_cast_in_the_air_leaves_the_legs_to_the_jump() {
        use crate::spell_vfx::Gesture;
        if !crate::animation_masks::on() {
            return;
        }
        let mut body = kit(Clip::KIT_COUNT);
        body.step(sample(Vec3::ZERO, 1));
        let mut leaps = sample(Vec3::Y * 0.3, 2);
        leaps.fighter.height = 300;
        leaps.fighter.vertical_velocity = 100;
        leaps.gesture = Some(Gesture {
            tick: 2,
            clip: ClipName::Cast,
        });
        let playback = body.step(leaps);
        assert_eq!(playback.clip, Clip::JumpStart);
        assert_eq!(playback.over_gait.map(|over| over.clip), Some(Clip::Cast));
    }

    #[test]
    fn reset_teleport_and_tab_resume_clear_stale_casts_and_velocity() {
        for mode in 0..3 {
            let mut controller = controller();
            controller.step(sample(Vec3::ZERO, 20));
            let mut accepted = sample(Vec3::ZERO, 21);
            accepted.fighter.cooldowns[SpellId::named("pulse").index()] = 29;
            assert_eq!(controller.step(accepted).clip, Clip::Cast);
            let mut reset = sample(Vec3::ZERO, 22);
            if mode == 0 {
                reset.tick = 0;
            } else if mode == 1 {
                reset.position = Vec3::X * 10.0;
            } else {
                reset.dt = 2.0;
            }
            let playback = controller.step(reset);
            assert!(playback.reset);
            assert_eq!(playback.clip, Clip::Idle);
            assert!(!playback.cast_started);
        }
    }

    #[test]
    fn jump_pose_tracks_rule_flight_without_supplying_height() {
        use crate::character::{BASE_FEMALE, BASE_MALE, QUATERNIUS_FEMALE};
        for timing in [
            BASE_MALE.timing,
            BASE_FEMALE.timing,
            QUATERNIUS_FEMALE.timing,
        ] {
            // The loop's seek contract is independent of optional edge clips.
            let timing = Timing {
                jump_edges: None,
                ..timing
            };
            let mut arena = Arena::practice(arena_map::colosseum().layout, 1).unwrap();
            let mut controller = Controller::new(timing);
            controller.step(sample(Vec3::ZERO, 0));
            arena.step(&[ArenaCommand::Jump { actor: 0 }]);
            let mut previous_seek = 0.0;
            let mut seeks = Vec::new();
            for _ in 0..25 {
                let fighter = arena.fighters()[0].clone();
                if fighter.height > 0 {
                    let mut airborne =
                        sample(Vec3::Y * fighter.height as f32 / 1000.0, arena.tick());
                    airborne.fighter = fighter;
                    let playback = controller.step(airborne);
                    assert_eq!(playback.clip, Clip::Jump);
                    assert_eq!(playback.speed, 0.0);
                    let seek = playback.seek.unwrap();
                    assert!(seek >= previous_seek);
                    assert!((timing.jump.0..=timing.jump.1).contains(&seek));
                    previous_seek = seek;
                    seeks.push(seek);
                }
                arena.step(&[]);
            }
            // Flight covers most of the authored airborne segment, in order.
            let span = timing.jump.1 - timing.jump.0;
            assert!(seeks[0] < timing.jump.0 + 0.15 * span);
            assert!(*seeks.last().unwrap() > timing.jump.1 - 0.15 * span);
            assert_eq!(arena.fighters()[0].height, 0);
            assert_eq!(
                controller.step(sample(Vec3::ZERO, arena.tick())).clip,
                Clip::Idle
            );
        }
    }

    #[test]
    fn included_jump_edges_follow_flight_and_landing_once_without_delaying_rules() {
        use crate::character::QUATERNIUS_FEMALE;
        let timing = QUATERNIUS_FEMALE.timing;
        let edges = timing.jump_edges.unwrap();
        let mut arena = Arena::practice(arena_map::colosseum().layout, 1).unwrap();
        let mut controller = Controller::new(timing);
        let rule_sample = |arena: &Arena| {
            let fighter = arena.fighters()[0].clone();
            let mut value = sample(Vec3::Y * fighter.height as f32 / 1000.0, arena.tick());
            value.fighter = fighter;
            value.dt = 1.0 / arena_sim::TICKS_PER_SECOND as f32;
            value
        };
        controller.step(rule_sample(&arena));
        arena.step(&[ArenaCommand::Jump { actor: 0 }]);
        assert!(
            arena.fighters()[0].height > 0,
            "animation must not delay takeoff"
        );
        let mut changes = Vec::new();
        let mut last = None;
        let mut start_frames = 0;
        let mut land_frames = 0;
        let mut last_start_seek = 0.0;
        let mut first_loop_seek = None;
        for _ in 0..80 {
            let playback = controller.step(rule_sample(&arena));
            if last != Some(playback.clip) {
                changes.push(playback.clip);
                last = Some(playback.clip);
            }
            match playback.clip {
                Clip::JumpStart => last_start_seek = playback.seek.unwrap(),
                Clip::Jump => {
                    first_loop_seek.get_or_insert(playback.seek.unwrap());
                }
                _ => {}
            }
            match playback.clip {
                Clip::JumpStart | Clip::Jump => {
                    start_frames += usize::from(playback.clip == Clip::JumpStart);
                    assert!(arena.fighters()[0].height > 0);
                    let range = if playback.clip == Clip::JumpStart {
                        edges.start
                    } else {
                        timing.jump
                    };
                    assert!((range.0..=range.1).contains(&playback.seek.unwrap()));
                    assert_eq!(playback.speed, 0.0);
                }
                Clip::JumpLand => {
                    land_frames += 1;
                    assert_eq!(arena.fighters()[0].height, 0);
                    assert!((edges.land.0..=edges.land.1).contains(&playback.seek.unwrap()));
                    assert_eq!(playback.speed, 0.0);
                }
                _ => {}
            }
            arena.step(&[]);
        }
        assert_eq!(
            changes,
            vec![Clip::JumpStart, Clip::Jump, Clip::JumpLand, Clip::Idle]
        );
        // Visible at the 30 Hz rule-sample cadence, not the former 0.12/0.28 s.
        assert!(start_frames >= 14);
        assert!(land_frames >= 23);
        // The takeoff finishes on the loop's first pose before handing over.
        let span = edges.start.1 - edges.start.0;
        assert!(last_start_seek > edges.start.1 - 0.1 * span);
        let first_loop_seek = first_loop_seek.unwrap();
        assert!(first_loop_seek - timing.jump.0 < 0.1);
    }

    /// ADR 0175: a kit with every clip rises, floats and comes down in one
    /// clip, and is up again half a second after it lands.
    #[test]
    fn a_kit_with_every_clip_jumps_in_one_movement() {
        // Out of the long idle its arms are carried over, never dropped.
        let stood = joins(Some(Clip::Idle), Clip::JumpStart);
        assert_eq!(stood, Some(leap::Join::Stand));
        assert_eq!(joins(Some(Clip::JumpLand), Clip::Idle), None);
        let mut body = kit(Clip::ALL.len());
        let timing = crate::character::QUATERNIUS_FEMALE.timing;
        let edges = timing.jump_edges.unwrap();
        let mut arena = Arena::practice(arena_map::colosseum().layout, 1).unwrap();
        let (mut flight, mut landing) = (Vec::new(), Vec::new());
        for tick in 0..60 {
            let fighter = arena.fighters()[0].clone();
            let height = fighter.height;
            let mut value = sample(Vec3::Y * height as f32 / 1000.0, arena.tick());
            value.fighter = fighter;
            value.dt = 1.0 / arena_sim::TICKS_PER_SECOND as f32;
            let playback = body.step(value);
            match playback.clip {
                Clip::JumpStart => flight.push(playback.seek.unwrap()),
                Clip::JumpLand => landing.push(playback.seek.unwrap()),
                clip => assert_eq!((clip, height), (Clip::Idle, 0)),
            }
            let jump = [ArenaCommand::Jump { actor: 0 }];
            arena.step(if tick == 0 { &jump } else { &[] });
        }
        assert_eq!(flight.len(), 24, "every tick off the ground");
        assert!(flight.is_sorted() && landing.is_sorted());
        assert!(*flight.last().unwrap() > 0.9 * edges.start.1);
        let seconds = landing.len() as f32 / arena_sim::TICKS_PER_SECOND as f32;
        assert!((seconds - QUICK_LANDING).abs() < 0.07, "{seconds}");
    }

    /// ADR 0179: longer in the air than a jump, it floats, and reaches for
    /// the ground only when that is near.
    #[test]
    fn a_long_fall_floats_until_the_ground_is_near() {
        let fall = |from: i32, jumps: bool| {
            let mut body = kit(Clip::ALL.len());
            let mut fighter = sample(Vec3::ZERO, 0).fighter;
            fighter.height = from;
            fighter.vertical_velocity = if jumps { JUMP_SPEED } else { 0 };
            let (mut clips, mut rise) = (Vec::new(), Vec::new());
            for tick in 0..200 {
                // It stands there for a frame, then the ground is far below.
                let mut value = sample(Vec3::Y * fighter.height as f32 / 1000.0, tick);
                value.ground = if tick == 0 { from } else { 0 };
                value.fighter = fighter.clone();
                value.dt = 1.0 / arena_sim::TICKS_PER_SECOND as f32;
                let playback = body.step(value);
                if tick > 0 && clips.last() != Some(&playback.clip) {
                    clips.push(playback.clip);
                }
                if playback.clip == Clip::JumpStart {
                    rise.push(body.rise);
                }
                if fighter.height == 0 {
                    break;
                }
                fighter.height = (fighter.height + fighter.vertical_velocity).max(0);
                fighter.vertical_velocity -= GRAVITY;
            }
            assert!(
                rise.windows(2).all(|two| two[1] - two[0] < 0.09),
                "never in a jerk: {rise:?}"
            );
            assert!(*rise.last().unwrap() > 0.9, "down with its feet: {rise:?}");
            clips
        };
        let whole = [Clip::JumpStart, Clip::JumpLand];
        let long = [Clip::JumpStart, Clip::Jump, Clip::JumpStart, Clip::JumpLand];
        assert_eq!(fall(300, true), whole);
        assert_eq!(fall(6_000, true), long);
        assert_eq!(fall(8_000, false), long);
    }

    /// A frame can miss the one tick on the ground between two jumps.
    #[test]
    fn a_jump_on_the_tick_of_the_landing_is_a_jump_of_its_own() {
        let mut body = kit(Clip::ALL.len());
        let mut arena = Arena::practice(arena_map::colosseum().layout, 1).unwrap();
        let mut again = Vec::new();
        for tick in 0..40 {
            let fighter = arena.fighters()[0].clone();
            if tick == 0 || fighter.height > 0 {
                let height = fighter.height as f32 / 1000.0;
                let mut value = sample(Vec3::Y * height, arena.tick());
                value.fighter = fighter;
                value.dt = 1.0 / arena_sim::TICKS_PER_SECOND as f32;
                let clip = body.step(value).clip;
                assert_eq!(clip == Clip::JumpStart, tick > 0);
                again.extend(body.again.map(|join| (tick, join)));
            }
            arena.step(&[ArenaCommand::Jump { actor: 0 }]);
        }
        assert!(
            matches!(again[..], [(25..=27, leap::Join::Stand)]),
            "once, at the second jump: {again:?}"
        );
    }

    #[test]
    fn landing_while_moving_runs_on_instead_of_sliding_the_recovery_pose() {
        use crate::character::QUATERNIUS_FEMALE;
        let timing = QUATERNIUS_FEMALE.timing;
        let run = |arena: &mut Arena, controller: &mut Controller, x: &mut f32, steps, moving| {
            let mut clips = Vec::new();
            for _ in 0..steps {
                let fighter = arena.fighters()[0].clone();
                let mut value = sample(
                    Vec3::new(*x, fighter.height as f32 / 1000.0, 0.0),
                    arena.tick(),
                );
                value.fighter = fighter;
                value.dt = 1.0 / arena_sim::TICKS_PER_SECOND as f32;
                clips.push(controller.step(value).clip);
                if moving {
                    *x -= 0.24;
                }
                arena.step(&[]);
            }
            clips
        };
        // Moving through touchdown never enters the planted landing pose.
        let mut arena = Arena::practice(arena_map::colosseum().layout, 1).unwrap();
        let mut controller = Controller::new(timing);
        let mut x = 0.0;
        run(&mut arena, &mut controller, &mut x, 1, true);
        arena.step(&[ArenaCommand::Jump { actor: 0 }]);
        let clips = run(&mut arena, &mut controller, &mut x, 40, true);
        assert!(clips.contains(&Clip::Jump));
        assert!(!clips.contains(&Clip::JumpLand));
        assert_eq!(*clips.last().unwrap(), Clip::Left);
        // A standing landing recovers until movement starts, then never resumes.
        let mut arena = Arena::practice(arena_map::colosseum().layout, 1).unwrap();
        let mut controller = Controller::new(timing);
        let mut x = 0.0;
        run(&mut arena, &mut controller, &mut x, 1, false);
        arena.step(&[ArenaCommand::Jump { actor: 0 }]);
        let clips = run(&mut arena, &mut controller, &mut x, 26, false);
        assert_eq!(*clips.last().unwrap(), Clip::JumpLand);
        let clips = run(&mut arena, &mut controller, &mut x, 3, true);
        assert!(clips[1..].iter().all(|clip| *clip == Clip::Left));
        let clips = run(&mut arena, &mut controller, &mut x, 3, false);
        assert!(clips[1..].iter().all(|clip| *clip == Clip::Idle));
    }

    #[test]
    fn diagonals_always_strafe_whichever_key_was_pressed_first() {
        // W then A, A then W, S then D, D then S: every diagonal is a strafe.
        for (first, diagonal, clip) in [
            (Vec3::NEG_Z, Vec3::new(-1.0, 0.0, -1.0), Clip::Left),
            (Vec3::NEG_X, Vec3::new(-1.0, 0.0, -1.0), Clip::Left),
            (Vec3::Z, Vec3::new(1.0, 0.0, 1.0), Clip::Right),
            (Vec3::X, Vec3::new(1.0, 0.0, 1.0), Clip::Right),
        ] {
            let mut controller = controller();
            controller.step(sample(Vec3::ZERO, 0));
            let mut position = first * 0.24;
            controller.step(sample(position, 1));
            let diagonal = diagonal.normalize() * 0.24;
            for tick in 2..40 {
                // Alternating jitter of a few degrees never flips the clip.
                let wobble = if tick % 2 == 0 { 1.05 } else { 0.95 };
                position += Vec3::new(diagonal.x * wobble, 0.0, diagonal.z);
                assert_eq!(controller.step(sample(position, tick)).clip, clip);
            }
        }
        // Near-straight drift (e.g. sliding along a wall) stays forward, and
        // jitter around the strafe boundary keeps the current clip.
        let mut controller = controller();
        controller.step(sample(Vec3::ZERO, 0));
        let mut position = Vec3::ZERO;
        for (tick, across) in [0.02, 0.0, 0.02, 0.10, 0.096, 0.10].into_iter().enumerate() {
            position += Vec3::new(-across, 0.0, -0.24);
            let clip = controller.step(sample(position, tick as u64 + 1)).clip;
            assert_eq!(clip, Clip::Forward, "{tick}");
        }
        position += Vec3::new(-0.12, 0.0, -0.24);
        assert_eq!(controller.step(sample(position, 10)).clip, Clip::Left);
        for (tick, across) in [0.10, 0.096, 0.10].into_iter().enumerate() {
            position += Vec3::new(-across, 0.0, -0.24);
            assert_eq!(
                controller.step(sample(position, tick as u64 + 11)).clip,
                Clip::Left
            );
        }
        position += Vec3::new(-0.03, 0.0, -0.24);
        assert_eq!(controller.step(sample(position, 20)).clip, Clip::Forward);
    }

    #[test]
    fn a_backpedals_feet_keep_their_place_at_the_rules_pace() {
        let rules = arena_sim::data::CombatData::embedded().rules();
        let ahead =
            arena_sim::arena::MOVE_PER_TICK as f32 / 1000.0 * arena_sim::TICKS_PER_SECOND as f32;
        let back = Vec2::new(0.0, ahead * rules.backward_percent as f32 / 100.0);
        assert!((pace(Clip::Backward, back, true) * BACKPEDAL - back.y).abs() < 1e-4);
        assert!((pace(Clip::Backward, back, false) - 1.5).abs() < 1e-4);
        assert_eq!(pace(Clip::Forward, Vec2::new(0.0, -ahead), true), 2.0);
    }

    #[test]
    fn aligned_loops_carry_the_step_phase_across_switches() {
        let cycle = 28.0 / 30.0;
        for (from, time, to, expected) in [
            (Clip::Forward, 0.2, Clip::Left, 0.2),
            (Clip::Left, 0.5, Clip::Right, 0.5),
            (Clip::Right, cycle + 0.1, Clip::Forward, 0.1),
            (Clip::Forward, 0.2, Clip::Backward, cycle - 0.2),
            (Clip::Backward, cycle - 0.2, Clip::Left, 0.2),
        ] {
            let seek = carried_seek(from, time, to, cycle).unwrap();
            assert!((seek - expected).abs() < 1e-5, "{from:?}->{to:?}: {seek}");
        }
        assert_eq!(carried_seek(Clip::Idle, 0.2, Clip::Left, cycle), None);
        assert_eq!(
            carried_seek(Clip::Forward, 0.2, Clip::JumpLand, cycle),
            None
        );
        use crate::character::{BASE_FEMALE, BASE_MALE, QUATERNIUS_FEMALE};
        // Only the profile whose loops are authored frame-aligned carries phase.
        assert_eq!(QUATERNIUS_FEMALE.timing.locomotion_cycle, Some(cycle));
        assert_eq!(BASE_FEMALE.timing.locomotion_cycle, None);
        assert_eq!(BASE_MALE.timing.locomotion_cycle, None);
    }

    #[test]
    fn standing_on_a_block_is_on_the_ground_and_landing_on_it_stands_at_once() {
        use crate::character::QUATERNIUS_FEMALE;
        let mut controller = Controller::new(QUATERNIUS_FEMALE.timing);
        let on_top = |tick| {
            let mut sample = sample(Vec3::Y * 0.9, tick);
            sample.fighter.height = 900;
            sample.ground = 900;
            sample
        };
        // Standing on a 0.9 m block: idle, not flying.
        assert_eq!(controller.step(on_top(10)).clip, Clip::Idle);
        assert_eq!(controller.step(on_top(11)).clip, Clip::Idle);
        // Coming down onto it: in the air until the rules put it on top.
        let mut falling = sample(Vec3::Y * 1.1, 12);
        falling.fighter.height = 1_100;
        falling.fighter.vertical_velocity = -100;
        falling.ground = 900;
        assert!(matches!(
            controller.step(falling).clip,
            Clip::JumpStart | Clip::Jump
        ));
        // Landing on it: standing at once, no crouched landing.
        assert_eq!(controller.step(on_top(13)).clip, Clip::Idle);
        assert_eq!(controller.step(on_top(14)).clip, Clip::Idle);
    }

    #[test]
    fn an_own_body_landed_by_its_prediction_stands_while_the_snapshot_still_falls() {
        use crate::character::QUATERNIUS_FEMALE;
        // The snapshot, a round trip behind, still has the player in the
        // air over a 0.5 m seat; the prediction (where it is drawn) has it
        // standing on the seat.
        let mut late = sample(Vec3::Y * 0.5, 30).fighter;
        late.height = 1_020;
        late.vertical_velocity = -120;
        let mut predicted = late.clone();
        predicted.height = 500;
        predicted.vertical_velocity = 0;
        let body = moved_as(late.clone(), &predicted);
        assert_eq!((body.height, body.vertical_velocity), (500, 0));
        assert_eq!(body.health, late.health);
        let mut controller = Controller::new(QUATERNIUS_FEMALE.timing);
        for tick in 30..34 {
            let mut standing = sample(Vec3::Y * 0.5, tick);
            standing.fighter = body.clone();
            standing.ground = 500;
            assert_eq!(controller.step(standing).clip, Clip::Idle);
        }
    }

    #[test]
    fn jump_edges_do_not_replay_after_loading_and_reset_or_block_a_new_jump_or_cast() {
        use crate::character::QUATERNIUS_FEMALE;
        let mut controller = Controller::new(QUATERNIUS_FEMALE.timing);
        let mut airborne = sample(Vec3::Y * 0.1, 10);
        airborne.fighter.height = 100;
        airborne.fighter.vertical_velocity = JUMP_SPEED - GRAVITY;
        assert_eq!(controller.step(airborne).clip, Clip::Jump);
        let mut airborne = sample(Vec3::Y * 0.2, 11);
        airborne.fighter.height = 200;
        airborne.fighter.vertical_velocity = JUMP_SPEED - 2 * GRAVITY;
        assert_eq!(controller.step(airborne).clip, Clip::Jump);
        assert_eq!(controller.step(sample(Vec3::ZERO, 12)).clip, Clip::JumpLand);
        let mut jump_again = sample(Vec3::Y * 0.1, 13);
        jump_again.fighter.height = 100;
        jump_again.fighter.vertical_velocity = JUMP_SPEED - GRAVITY;
        assert_eq!(controller.step(jump_again).clip, Clip::JumpStart);
        let mut successful_cast = sample(Vec3::ZERO, 14);
        successful_cast.fighter.cooldowns[SpellId::named("pulse").index()] = 29;
        assert_eq!(controller.step(successful_cast).clip, Clip::Cast);
        // A reset discards both the cast and any pending landing recovery.
        assert_eq!(controller.step(sample(Vec3::ZERO, 0)).clip, Clip::Idle);
        assert_eq!(controller.step(sample(Vec3::ZERO, 1)).clip, Clip::Idle);
    }

    #[test]
    fn each_profile_seeks_inside_its_authored_clips() {
        use crate::character::{BASE_FEMALE, BASE_MALE, QUATERNIUS_FEMALE};
        // (timing, Jump length, Cast length) measured from each authored GLB.
        for (timing, jump, cast) in [
            (BASE_MALE.timing, 1.0 / 30.0 + 1.6, 1.0 / 30.0 + 2.0),
            (BASE_FEMALE.timing, 1.1, 1.2),
            (QUATERNIUS_FEMALE.timing, 2.5, 0.5),
        ] {
            assert!(0.0 <= timing.jump.0 && timing.jump.0 < timing.jump.1);
            assert!(timing.jump.1 <= jump);
            assert!(0.0 <= timing.cast.0 && timing.cast.0 < timing.cast.1);
            assert!(timing.cast.1 <= cast + 1e-4);
            let mut controller = Controller::new(timing);
            controller.step(sample(Vec3::ZERO, 0));
            let mut accepted = sample(Vec3::ZERO, 1);
            accepted.fighter.cooldowns[SpellId::named("pulse").index()] = 29;
            let playback = controller.step(accepted);
            assert_eq!(playback.clip, Clip::Cast);
            assert_eq!(playback.seek, Some(timing.cast.0));
            // The cosmetic release ends when its authored segment does.
            let wall = controller.cast_remaining;
            assert!((timing.cast.0 + wall * playback.speed - timing.cast.1).abs() < 1e-4);
            assert!(wall < 0.6);
        }
    }

    #[test]
    fn late_asset_loading_does_not_replay_an_old_cast() {
        let mut first = sample(Vec3::ZERO, 100);
        first.fighter.cooldowns[SpellId::named("pulse").index()] = 10;
        let playback = controller().step(first);
        assert!(playback.reset);
        assert_eq!(playback.clip, Clip::Idle);
    }

    #[test]
    fn timed_cast_plays_cast_clip_and_clears_on_interrupt() {
        use arena_sim::arena::ActiveCastState;
        let mut controller = controller();
        controller.step(sample(Vec3::ZERO, 0));
        let mut channeling = sample(Vec3::ZERO, 1);
        channeling.fighter.active_cast = Some(ActiveCastState {
            spell: SpellId::named("rift_bolt"),
            target: Some(1),
            point: None,
            remaining_ticks: 44,
            total_ticks: 45,
        });
        let started = controller.step(channeling);
        assert_eq!(started.clip, Clip::Cast);
        assert!(started.cast_started);
        assert_eq!(started.speed, CHANNEL_SPEED);
        let mut continuing = sample(Vec3::ZERO, 2);
        continuing.fighter.active_cast = Some(ActiveCastState {
            spell: SpellId::named("rift_bolt"),
            target: Some(1),
            point: None,
            remaining_ticks: 43,
            total_ticks: 45,
        });
        let held = controller.step(continuing);
        assert_eq!(held.clip, Clip::Cast);
        assert!(!held.cast_started);
        let interrupted = controller.step(sample(Vec3::ZERO, 3));
        assert_eq!(interrupted.clip, Clip::Idle);
    }

    /// A caster of `spell` with `left` ticks to go, or done (`None`), and the
    /// clip its look asks for on this tick.
    fn casting(
        spell: &str,
        left: Option<u32>,
        tick: u64,
        asked: Option<(u64, ClipName)>,
    ) -> Sample {
        let mut sample = sample(Vec3::ZERO, tick);
        sample.fighter.active_cast =
            left.map(|remaining_ticks| arena_sim::arena::ActiveCastState {
                spell: SpellId::named(spell),
                target: Some(1),
                point: None,
                remaining_ticks,
                total_ticks: 45,
            });
        sample.gesture = asked.map(|(tick, clip)| crate::spell_vfx::Gesture { tick, clip });
        sample
    }

    /// A controller over a file with the first `clips` of [`Clip::ALL`].
    fn kit(clips: usize) -> Controller {
        let nodes = (0..clips).map(AnimationNodeIndex::new).collect();
        Controller::new_for(1, crate::character::QUATERNIUS_FEMALE.timing, nodes)
    }

    /// An infusion trails only then (ADR 0200): a run carries a blade as
    /// fast as some swings.
    #[test]
    fn a_body_strikes_with_the_hand_that_cuts_and_never_by_running() {
        use crate::spell_vfx::Gesture;
        use held_weapon::Hand::{Left, Right};
        let at = |x: f32, tick, clip| {
            let mut sample = sample(Vec3::X * x, tick);
            sample.gesture = Some(Gesture { tick: 5, clip });
            sample
        };
        let mut body = kit(Clip::ALL.len());
        for tick in 0..5 {
            body.step(sample(Vec3::X * 0.2 * tick as f32, tick));
            assert!(!body.strikes(Right) && !body.strikes(Left), "{tick}");
        }
        // The slash: only its own hand, and only about its cut.
        let mut struck = Vec::new();
        for tick in 5..60 {
            body.step(at(0.8, tick, ClipName::DaggerSlash));
            assert!(!body.strikes(Left), "{tick}");
            struck.push(body.strikes(Right));
        }
        let some = struck.iter().filter(|&&strikes| strikes).count();
        assert!((1..15).contains(&some), "{some}");
        // The kit's plain strike has no cut of its own: all of it.
        let mut body = kit(Clip::ALL.len());
        for tick in 0..5 {
            body.step(sample(Vec3::ZERO, tick));
        }
        let playback = body.step(at(0.0, 5, ClipName::Attack));
        body.current = Some(playback.clip);
        assert!(body.strikes(Right));
    }

    #[test]
    fn a_weapon_move_lunges_standing_and_leaves_the_legs_to_a_gait_or_flight() {
        use crate::spell_vfx::Gesture;
        let struck = |x: f32, tick, on| {
            let mut sample = sample(Vec3::X * x, tick);
            let clip = ClipName::DaggerSlash;
            sample.gesture = Some(Gesture { tick: on, clip });
            sample
        };
        let mut body = kit(Clip::ALL.len());
        body.step(sample(Vec3::ZERO, 0));
        let playback = body.step(struck(0.0, 1, 1));
        assert_eq!(playback.clip, Clip::SlashRight);
        let pose = playback.swing.unwrap();
        assert!(pose.started && !pose.upper);
        assert_eq!(playback.seek, Some(pose.time));
        assert_eq!(playback.speed, 1.0);
        // It runs off: the legs are the gait's, the cut goes on over them.
        let playback = body.step(struck(0.1, 2, 1));
        assert_eq!(playback.clip, Clip::Right);
        let over = playback.swing.unwrap();
        assert!(over.upper && !over.started && over.time > pose.time);
        // Aloft as well.
        let mut airborne = struck(0.1, 3, 3);
        airborne.fighter.height = 100;
        airborne.fighter.vertical_velocity = JUMP_SPEED - GRAVITY;
        airborne.position.y = 0.1;
        let playback = body.step(airborne);
        assert_eq!(playback.clip, Clip::JumpStart);
        assert!(playback.swing.unwrap().upper);
        // A strike of a spell takes the body, and a swing landing right
        // behind it does not cut it short.
        let mut body = kit(Clip::ALL.len());
        body.step(sample(Vec3::ZERO, 0));
        body.step(struck(0.0, 1, 1));
        let mut spell = struck(0.0, 2, 2);
        spell.gesture = Some(Gesture {
            tick: 2,
            clip: ClipName::Attack,
        });
        let playback = body.step(spell);
        assert_eq!((playback.clip, playback.swing), (Clip::Attack, None));
        let playback = body.step(struck(0.0, 3, 3));
        assert_eq!((playback.clip, playback.swing), (Clip::Attack, None));
        // A reset drops it, and a file without the move strikes as before.
        let playback = body.step(sample(Vec3::ZERO, 0));
        assert_eq!((playback.clip, playback.swing), (Clip::Idle, None));
        let mut body = kit(Clip::KIT_COUNT);
        body.step(sample(Vec3::ZERO, 0));
        let playback = body.step(struck(0.0, 1, 1));
        assert_eq!((playback.clip, playback.swing), (Clip::Attack, None));
    }

    #[test]
    fn a_spell_with_a_performance_charges_then_releases_and_a_reset_drops_it() {
        for (spell, clip, charge, release) in [
            (
                "riftcaller_rift_bolt",
                ClipName::CastThrow,
                Clip::ThrowCharge,
                Clip::ThrowRelease,
            ),
            (
                "sundering_lance",
                ClipName::CastHeavy,
                Clip::HeavyCharge,
                Clip::HeavyRelease,
            ),
            (
                "fold_shut",
                ClipName::CastCrush,
                Clip::CrushCharge,
                Clip::CrushRelease,
            ),
        ] {
            let mut body = kit(Clip::ALL.len());
            body.step(sample(Vec3::ZERO, 0));
            let playback = body.step(casting(spell, Some(44), 1, None));
            assert_eq!((playback.clip, playback.seek), (charge, Some(0.0)));
            assert!(playback.performance_started);
            assert!(
                !body
                    .step(casting(spell, Some(43), 2, None))
                    .performance_started
            );
            // The completion's tick: at once the release, and only once.
            let playback = body.step(casting(spell, None, 3, Some((3, clip))));
            assert_eq!((playback.clip, playback.speed), (release, 1.0));
            assert!(playback.performance_started);
            let playback = body.step(casting(spell, None, 4, Some((3, clip))));
            assert!(playback.clip == release && !playback.performance_started);
            // A jump shows over it, as over any gesture.
            let mut airborne = casting(spell, None, 5, Some((3, clip)));
            airborne.fighter.height = 100;
            airborne.fighter.vertical_velocity = JUMP_SPEED - GRAVITY;
            airborne.position.y = 0.1;
            assert_eq!(body.step(airborne).clip, Clip::JumpStart);
            // A reset forgets it.
            assert_eq!(body.step(sample(Vec3::ZERO, 0)).clip, Clip::Idle);
            assert_eq!(body.step(sample(Vec3::ZERO, 1)).clip, Clip::Idle);
            // Interrupted: straight back to idle.
            body.step(casting(spell, Some(30), 2, None));
            assert_eq!(body.step(casting(spell, None, 3, None)).clip, Clip::Idle);
        }
        // Another spell's cast still plays the shared clip.
        let mut body = kit(Clip::ALL.len());
        body.step(sample(Vec3::ZERO, 0));
        let playback = body.step(casting("rift_bolt", Some(44), 1, None));
        assert_eq!(playback.clip, Clip::Cast);
    }

    #[test]
    fn a_held_character_plays_its_release_and_its_gesture_out_afterwards() {
        // How many frames a release, or a plain cast, shows when held for
        // `held` of them from the third on.
        let shown = |spell: &str, clip, held: u64| {
            let mut body = kit(Clip::ALL.len());
            body.step(sample(Vec3::ZERO, 0));
            let mut frames = 0;
            for tick in 1..200 {
                let mut frame = casting(spell, None, tick, Some((1, clip)));
                frame.held = (3..3 + held).contains(&tick);
                if body.step(frame).clip == Clip::Idle {
                    break;
                }
                frames += 1;
            }
            frames
        };
        for (spell, clip) in [
            ("sundering_lance", ClipName::CastHeavy),
            ("unthread", ClipName::Cast),
            ("unthread", ClipName::Attack),
        ] {
            let free = shown(spell, clip, 0);
            assert!(free > 10, "{clip:?}");
            assert_eq!(shown(spell, clip, 6), free + 6, "{clip:?}");
        }
    }

    #[test]
    fn a_character_without_the_performances_falls_back_to_the_cast_clip() {
        for mut body in [kit(Clip::KIT_COUNT), controller()] {
            body.step(sample(Vec3::ZERO, 0));
            let spell = "riftcaller_rift_bolt";
            let playback = body.step(casting(spell, Some(44), 1, None));
            assert_eq!((playback.clip, playback.speed), (Clip::Cast, CHANNEL_SPEED));
            let asked = Some((2, ClipName::CastThrow));
            let playback = body.step(casting(spell, None, 2, asked));
            assert_eq!((playback.clip, playback.speed), (Clip::Cast, CAST_SPEED));
            assert!(playback.cast_started);
        }
    }

    #[test]
    fn multiple_fighters_animate_independently_from_their_own_transforms() {
        let mut app = App::new();
        let (_, nodes_a) =
            AnimationGraph::from_clips(Clip::ALL.map(|_| Handle::<AnimationClip>::default()));
        let (_, nodes_b) =
            AnimationGraph::from_clips(Clip::ALL.map(|_| Handle::<AnimationClip>::default()));
        app.insert_resource(crate::character::CharacterModel::ready(
            &crate::character::QUATERNIUS_FEMALE,
        ))
        .init_resource::<Time>()
        .init_resource::<Time<Fixed>>()
        .insert_resource(crate::Practice::new(&arena_map::colosseum(), 1))
        .add_systems(Update, animate);

        let f0 = app
            .world_mut()
            .spawn((crate::FighterVisual(0), Transform::default()))
            .id();
        let f1 = app
            .world_mut()
            .spawn((crate::FighterVisual(1), Transform::default()))
            .id();
        let p0 = app
            .world_mut()
            .spawn((
                Controller::new_for(
                    0,
                    crate::character::QUATERNIUS_FEMALE.timing,
                    nodes_a.clone(),
                ),
                AnimationPlayer::default(),
                AnimationTransitions::new(),
            ))
            .id();
        let p1 = app
            .world_mut()
            .spawn((
                Controller::new_for(
                    1,
                    crate::character::QUATERNIUS_FEMALE.timing,
                    nodes_b.clone(),
                ),
                AnimationPlayer::default(),
                AnimationTransitions::new(),
            ))
            .id();
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs_f32(1.0 / 60.0));
        app.world_mut().run_schedule(Update);
        // Move ONLY actor 1 forward while actor 0 stays idle.
        app.world_mut()
            .get_mut::<Transform>(f1)
            .unwrap()
            .translation
            .z = -0.05;
        let _ = f0;
        app.world_mut().run_schedule(Update);
        assert_eq!(
            app.world()
                .get::<AnimationTransitions>(p0)
                .unwrap()
                .get_main_animation(),
            Some(nodes_a[Clip::Idle as usize])
        );
        assert_eq!(
            app.world()
                .get::<AnimationTransitions>(p1)
                .unwrap()
                .get_main_animation(),
            Some(nodes_b[Clip::Forward as usize])
        );
    }

    #[test]
    fn a_class_with_a_stance_stands_in_it_and_runs_with_its_weapons_steady() {
        use crate::{character::QUATERNIUS_FEMALE, held_weapon::Sheathed};
        use arena_sim::classes::Class;
        let nightblade = Class::from_id("nightblade").unwrap();
        for (class, sheathed, clips, stands, runs) in [
            (
                nightblade,
                false,
                Clip::ALL.len(),
                Clip::DaggerOut,
                Clip::DaggerRunForward,
            ),
            (
                nightblade,
                true,
                Clip::ALL.len(),
                Clip::DaggerAway,
                Clip::Forward,
            ),
            // A kit without the stances yet, and one without any clip of
            // its own, and a class that has no stance.
            (
                nightblade,
                false,
                Clip::PERFORM_COUNT,
                Clip::Idle,
                Clip::Forward,
            ),
            (
                nightblade,
                false,
                Clip::KIT_COUNT,
                Clip::Idle,
                Clip::Forward,
            ),
            (
                Class::Riftcaller,
                false,
                Clip::ALL.len(),
                Clip::Idle,
                Clip::Forward,
            ),
            // With its weapon on its back every class stands alike (ADR 0175).
            (
                Class::Riftcaller,
                true,
                Clip::ALL.len(),
                Clip::DaggerAway,
                Clip::Forward,
            ),
            (
                Class::Riftcaller,
                true,
                Clip::PERFORM_COUNT,
                Clip::Idle,
                Clip::Forward,
            ),
        ] {
            let mut app = App::new();
            let nodes: Vec<_> = (0..clips).map(AnimationNodeIndex::new).collect();
            let mut practice = crate::Practice::new(&arena_map::colosseum(), 1);
            practice.arena = Arena::seated(arena_map::colosseum().layout, &[class; 2]).unwrap();
            app.insert_resource(crate::character::CharacterModel::ready(&QUATERNIUS_FEMALE))
                .init_resource::<Time>()
                .init_resource::<Time<Fixed>>()
                .insert_resource(Sheathed(sheathed))
                .insert_resource(practice)
                .add_systems(Update, animate);
            let fighter = (crate::FighterVisual(0), Transform::default());
            let fighter = app.world_mut().spawn(fighter).id();
            let player = app
                .world_mut()
                .spawn((
                    Controller::new_for(0, QUATERNIUS_FEMALE.timing, nodes.clone()),
                    AnimationPlayer::default(),
                    AnimationTransitions::new(),
                ))
                .id();
            let mut z = 0.0;
            let mut plays = |app: &mut App, step: f32, clips: &[Clip]| {
                z -= step;
                let mut at = app.world_mut().get_mut::<Transform>(fighter).unwrap();
                at.translation.z = z;
                app.world_mut()
                    .resource_mut::<Time>()
                    .advance_by(Duration::from_secs_f32(1.0 / 60.0));
                app.world_mut().run_schedule(Update);
                let transitions = app.world().get::<AnimationTransitions>(player).unwrap();
                let main = transitions.get_main_animation();
                let found = clips
                    .iter()
                    .find(|clip| main == Some(nodes[**clip as usize]));
                *found.unwrap_or_else(|| panic!("{class:?} plays {main:?}, not {clips:?}"))
            };
            plays(&mut app, 0.0, &[stands]);
            plays(&mut app, 0.05, &[runs]);
            if stands != Clip::DaggerAway || class != nightblade {
                continue;
            }
            // Drawn on the run: the arms see to it, the legs run on, and the
            // run becomes the one with weapons, once.
            app.insert_resource(Sheathed(false));
            let over = nodes[Clip::DaggerDrawUpper as usize];
            let (mut seen, mut run) = (0, Clip::Forward);
            for _ in 0..70 {
                let either = [run, Clip::DaggerRunForward];
                run = plays(&mut app, 0.05, &either);
                let body = app.world().get::<AnimationPlayer>(player).unwrap();
                seen += usize::from(body.animation(over).is_some());
            }
            assert!((47..64).contains(&seen), "{seen}");
            assert_eq!(run, Clip::DaggerRunForward);
            let body = app.world().get::<Controller>(player).unwrap();
            assert_eq!(body.hands(), Some([true; 2]));
        }
    }

    /// The user's report of 2026-12-22: between ahead and the side the legs
    /// ran straight to the side, and she slid.
    #[test]
    fn the_legs_run_the_way_the_body_goes_whatever_clip_is_on() {
        let left_of_ahead = |degrees: f32| {
            let (left, ahead) = degrees.to_radians().sin_cos();
            Vec2::new(-left, -ahead) * 6.0
        };
        for (went, clip, legs) in [
            (0.0, Clip::Forward, 0.0),
            (20.0, Clip::Forward, 20.0),
            (45.0, Clip::Left, 45.0),
            (-45.0, Clip::Right, -45.0),
            (90.0, Clip::Left, 90.0),
            (-90.0, Clip::Right, -90.0),
            (105.0, Clip::Left, 105.0),
            // Backwards at a slant: the legs point away from where she goes.
            (135.0, Clip::Backward, -45.0),
            (-135.0, Clip::Backward, 45.0),
            (180.0, Clip::Backward, 0.0),
        ] {
            let velocity = left_of_ahead(went);
            let found = locomotion(velocity, Some(Clip::Idle), true);
            assert_eq!(found, clip, "{went}");
            let way = bearing(found, velocity).to_degrees();
            assert!((way - legs).abs() < 0.01, "{went}: {way}");
        }
        // A kit whose strafe is a shuffle slants to the side either way.
        let back = locomotion(left_of_ahead(135.0), Some(Clip::Idle), false);
        assert_eq!(back, Clip::Left);
        assert_eq!(bearing(Clip::JumpStart, left_of_ahead(90.0)), 0.0);
    }

    #[test]
    fn hips_that_turn_far_take_longer_to_blend() {
        use Clip::*;
        assert_eq!(turn_ms(Some(Forward), Left), Some(220));
        assert_eq!(turn_ms(Some(Right), Idle), Some(220));
        assert_eq!(turn_ms(Some(Left), Right), Some(280));
        assert_eq!(turn_ms(Some(Left), JumpStart), Some(130));
        for (from, to) in [(Forward, Backward), (Idle, Forward), (Left, Cast)] {
            assert_eq!(turn_ms(Some(from), to), None);
        }
        assert_eq!(turn_ms(None, Left), None);
    }

    #[test]
    fn the_share_of_hands_that_grip_by_themselves_is_the_stances_weight() {
        let body = kit(Clip::ALL.len());
        let mut player = AnimationPlayer::default();
        assert_eq!(body.grips(&player), 0.0);
        player.play(body.nodes[Clip::SlashRight as usize]);
        assert_eq!(body.grips(&player), 0.0);
        player
            .play(body.nodes[Clip::DaggerReady as usize])
            .set_weight(3.0);
        assert_eq!(body.grips(&player), 0.75);
        player.stop(body.nodes[Clip::SlashRight as usize]);
        assert_eq!(body.grips(&player), 1.0);
    }

    /// A Nightblade standing alone: the clip it plays and which hands hold
    /// their daggers, frame by frame.
    fn watched(
        sheathed: bool,
        engaged: impl Fn(usize) -> bool,
        strikes_at: Option<usize>,
    ) -> Vec<(Clip, [bool; 2])> {
        use crate::{character::QUATERNIUS_FEMALE, held_weapon::Sheathed};
        use arena_sim::{arena::Engaged, classes::Class};
        let nightblade = Class::from_id("nightblade").unwrap();
        let nodes: Vec<_> = (0..Clip::ALL.len()).map(AnimationNodeIndex::new).collect();
        let layout = arena_map::colosseum().layout;
        let seated = Arena::seated(layout.clone(), &[nightblade; 2]).unwrap();
        let mut app = App::new();
        app.insert_resource(crate::character::CharacterModel::ready(&QUATERNIUS_FEMALE))
            .init_resource::<Time>()
            .init_resource::<Time<Fixed>>()
            .insert_resource(Sheathed(sheathed))
            .insert_resource(crate::Practice::new(&arena_map::colosseum(), 1))
            .add_systems(Update, animate);
        app.world_mut()
            .spawn((crate::FighterVisual(0), Transform::default()));
        let player = app
            .world_mut()
            .spawn((
                Controller::new_for(0, QUATERNIUS_FEMALE.timing, nodes.clone()),
                AnimationPlayer::default(),
                AnimationTransitions::new(),
            ))
            .id();
        let mut seen = Vec::new();
        for frame in 0..240 {
            let mut fighters = seated.fighters().to_vec();
            fighters[0].engaged = engaged(frame).then_some(Engaged {
                actor: 1,
                chosen: true,
            });
            let tick = frame as u64;
            let mut practice = app.world_mut().resource_mut::<crate::Practice>();
            practice.arena = Arena::restore(layout.clone(), tick, fighters, None).unwrap();
            if strikes_at == Some(frame) {
                practice.vfx.ask(0, tick, ClipName::DaggerSlash);
            }
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(Duration::from_secs_f32(1.0 / 60.0));
            app.world_mut().run_schedule(Update);
            let transitions = app.world().get::<AnimationTransitions>(player).unwrap();
            let main = transitions.get_main_animation();
            let clip = Clip::ALL
                .into_iter()
                .find(|clip| main == Some(nodes[*clip as usize]));
            let hands = app.world().get::<Controller>(player).unwrap().hands();
            seen.push((clip.unwrap(), hands.unwrap()));
        }
        seen
    }

    fn in_order(seen: &[(Clip, [bool; 2])]) -> Vec<Clip> {
        let mut clips: Vec<_> = seen.iter().map(|(clip, _)| *clip).collect();
        clips.dedup();
        clips
    }

    #[test]
    fn an_enemy_engaged_brings_the_ready_stance_and_letting_go_the_players_own_choice() {
        let fight = |frame: usize| (10..100).contains(&frame);
        let seen = watched(false, fight, None);
        assert_eq!(
            in_order(&seen),
            [
                Clip::DaggerOut,
                Clip::DaggerToReady,
                Clip::DaggerReady,
                Clip::DaggerToOut,
                Clip::DaggerOut
            ]
        );
        assert!(seen.iter().all(|(_, hands)| *hands == [true; 2]));
        // Sheathed: drawn for the fight, and put back after it.
        let seen = watched(true, fight, None);
        assert_eq!(
            in_order(&seen),
            [
                Clip::DaggerAway,
                Clip::DaggerDrawReady,
                Clip::DaggerReady,
                Clip::DaggerToOut,
                Clip::DaggerStow,
                Clip::DaggerAway
            ]
        );
        assert_eq!((seen[0].1, seen[90].1), ([false; 2], [true; 2]));
        assert_eq!(seen.last().unwrap().1, [false; 2]);
    }

    #[test]
    fn a_strike_never_waits_for_the_weapons_to_be_drawn() {
        for frame in [10, 20, 40] {
            let seen = watched(true, |at| at >= 10, Some(frame));
            assert_eq!(seen[frame], (Clip::SlashRight, [true; 2]), "{frame}");
            // It ends in the ready stance, with nothing to make up for.
            let after: Vec<_> = in_order(&seen[frame..]);
            assert_eq!(after, [Clip::SlashRight, Clip::DaggerReady]);
        }
    }

    #[test]
    fn a_shade_stands_in_its_owners_stance_and_other_summons_do_not() {
        use crate::character::QUATERNIUS_FEMALE;
        use arena_sim::{classes::Class, spells::SummonId};
        let nightblade = Class::from_id("nightblade").unwrap();
        for (unit, clip) in [
            ("umbral_shade", Clip::DaggerOut),
            ("ghoul", Clip::Idle),
            ("rootbound_hound", Clip::Idle),
        ] {
            let mut practice = crate::Practice::new(&arena_map::colosseum(), 1);
            let layout = arena_map::colosseum().layout;
            let seated = Arena::seated(layout.clone(), &[nightblade; 2]).unwrap();
            let mut fighters = seated.fighters().to_vec();
            fighters.push(Combatant::summoned(
                SummonId::named(unit).unwrap(),
                0,
                nightblade,
                (fighters[0].position, 0),
                0,
            ));
            practice.arena = Arena::restore(layout, 0, fighters, None).unwrap();
            let nodes: Vec<_> = (0..Clip::ALL.len()).map(AnimationNodeIndex::new).collect();
            let mut app = App::new();
            // Its owner's weapons put away change nothing: it holds its own.
            app.insert_resource(crate::character::CharacterModel::ready(&QUATERNIUS_FEMALE))
                .init_resource::<Time>()
                .init_resource::<Time<Fixed>>()
                .insert_resource(held_weapon::Sheathed(true))
                .insert_resource(practice)
                .add_systems(Update, animate);
            app.world_mut()
                .spawn((crate::FighterVisual(2), Transform::default()));
            let player = app
                .world_mut()
                .spawn((
                    Controller::new_for(2, QUATERNIUS_FEMALE.timing, nodes.clone()),
                    AnimationPlayer::default(),
                    AnimationTransitions::new(),
                ))
                .id();
            app.world_mut().run_schedule(Update);
            let transitions = app.world().get::<AnimationTransitions>(player).unwrap();
            let playing = transitions.get_main_animation();
            assert_eq!(playing, Some(nodes[clip as usize]), "{unit}");
        }
    }
}
