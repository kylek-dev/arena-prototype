//! Weapon swings with a move of their own (ADR 0139): wound up before the
//! blow is due, so the cut lands on the rules' damage and its sound, and on
//! the upper body alone while the legs run or fly.
//! Presentation only: the rules decide every blow. A wind-up is a guess at
//! the next one; when it does not come, the body leaves it.
//! A body that has them cuts with both hands in turn while blow follows
//! blow (ADR 0145).
//! `character_animation` drives the clips this picks.
use arena_sim::{TICKS_PER_SECOND, arena::Combatant, data::CombatData, stealth::is_stealthed};
use bevy::prelude::*;

use crate::{
    animation_masks,
    character_animation::Clip,
    held_weapon::Hand,
    spell_clips,
    spell_vfx::registry::{ClipName, Registry},
};

/// One move and its times (s), as `MOVES` in
/// `scripts/blender/motion_clips.py` cut it.
#[derive(Debug, PartialEq)]
pub(crate) struct SwingClip {
    pub name: ClipName,
    pub hand: Hand,
    pub whole: Clip,
    /// The same from the waist up, without curves for the hips and legs.
    pub upper: Clip,
    /// The blade is on the target.
    pub strike: f32,
    /// From when to when the blade cuts, and so draws its wake.
    pub cut: (f32, f32),
    /// Back in the stance it began in, which it holds a little longer. One
    /// swing of its weapon, so one move runs into the next.
    pub length: f32,
}

/// The swings' own times, from `[swing]` in `assets/data/animation.toml`
/// (ADR 0162). All in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Timing {
    pub strike: f32,
    /// When a cut is spent and its body goes on to the next or home: until
    /// then [`SwingClip::leading`] and [`SwingClip::home`] are the same.
    pub turn: f32,
    pub cut: (f32, f32),
    pub length: f32,
    /// A blow without a wind-up (the first one) starts this long before it
    /// lands: a frame or two late, but the cut itself is seen whole.
    pub late: f32,
    /// How long the stance is held for the next wind-up.
    pub held: f32,
    /// How long a wound-up blow is waited for past its time.
    pub grace: f32,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct TimingFile {
    frames_per_second: f32,
    strike_frame: u32,
    turn_frame: u32,
    cut_seconds: [f32; 2],
    length_seconds: f32,
    late_seconds: f32,
    held_seconds: f32,
    grace_seconds: f32,
}

impl Timing {
    fn parse(text: &str) -> Result<Self, String> {
        let mut table: toml::Table = toml::from_str(text).map_err(|error| error.to_string())?;
        let file: TimingFile = table
            .remove("swing")
            .ok_or("no [swing] table")?
            .try_into()
            .map_err(|error: toml::de::Error| error.to_string())?;
        let frame = |frame: u32| frame as f32 / file.frames_per_second;
        let timing = Self {
            strike: frame(file.strike_frame),
            turn: frame(file.turn_frame),
            cut: (file.cut_seconds[0], file.cut_seconds[1]),
            length: file.length_seconds,
            late: file.late_seconds,
            held: file.held_seconds,
            grace: file.grace_seconds,
        };
        let t = timing;
        // In order through the swing: the cut holds the blow, the turn
        // comes after the cut and before the stance is held again.
        let ordered = file.frames_per_second > 0.0
            && 0.0 < t.late
            && t.late <= t.strike
            && t.cut.0 < t.strike
            && t.strike < t.cut.1
            && t.cut.1 < t.turn
            && t.turn < t.length - t.held
            && t.held > 0.0
            && t.grace >= 0.0;
        if !ordered {
            return Err(format!("[swing] times out of order: {t:?}"));
        }
        Ok(timing)
    }
}

const ANIMATION_TOML: &str = include_str!("../../../assets/data/animation.toml");

pub(crate) fn timing() -> &'static Timing {
    static TIMING: std::sync::OnceLock<Timing> = std::sync::OnceLock::new();
    TIMING.get_or_init(|| {
        Timing::parse(ANIMATION_TOML).expect("assets/data/animation.toml [swing] is valid")
    })
}

/// The moves: the right dagger (the guard, the cut, the guard again), the
/// pair's two cuts (between two blows there is no guard: each of these ends
/// in the other one's wind-up), and the left dagger, home to the guard.
pub(crate) fn swing_clips() -> &'static [SwingClip; 4] {
    static CLIPS: std::sync::OnceLock<[SwingClip; 4]> = std::sync::OnceLock::new();
    CLIPS.get_or_init(|| {
        let t = timing();
        let slash = SwingClip {
            name: ClipName::DaggerSlash,
            hand: Hand::Right,
            whole: Clip::SlashRight,
            upper: Clip::SlashRightUpper,
            strike: t.strike,
            cut: t.cut,
            length: t.length,
        };
        [
            SwingClip { ..slash },
            SwingClip {
                whole: Clip::PairRight,
                upper: Clip::PairRightUpper,
                ..slash
            },
            SwingClip {
                hand: Hand::Left,
                whole: Clip::PairLeft,
                upper: Clip::PairLeftUpper,
                ..slash
            },
            SwingClip {
                hand: Hand::Left,
                whole: Clip::SlashLeft,
                upper: Clip::SlashLeftUpper,
                ..slash
            },
        ]
    })
}

impl SwingClip {
    /// The same cut with its end leading into the other hand's.
    fn leading(&self) -> &'static Self {
        &swing_clips()[if self.hand == Hand::Right { 1 } else { 2 }]
    }

    /// The same cut with its end going back to the guard.
    fn home(&self) -> &'static Self {
        &swing_clips()[if self.hand == Hand::Right { 0 } else { 3 }]
    }

    /// The other hand's cut, if this one leads into it.
    fn next(&self) -> Option<&'static Self> {
        match self.whole {
            Clip::PairRight => Some(&swing_clips()[2]),
            Clip::PairLeft => Some(&swing_clips()[1]),
            _ => None,
        }
    }
}

/// The move `name` asks for, its first one; `None` for the shared gestures.
pub(crate) fn named(name: ClipName) -> Option<&'static SwingClip> {
    swing_clips().iter().find(|clip| clip.name == name)
}

/// The move of `actor`'s next weapon blow and the seconds until it lands
/// (a little below 0 when it is late), if it would land as things stand:
/// its last one was on tick `last`, and `overstep` of a tick has passed.
pub(crate) fn due(
    roster: &[Combatant],
    actor: usize,
    last: Option<u64>,
    tick: u64,
    overstep: f32,
) -> Option<(&'static SwingClip, f32)> {
    let fighter = roster.get(actor)?;
    let clip = Registry::embedded()
        .swing(fighter.class)?
        .parts
        .clip
        .and_then(named)?;
    let target = roster.get(fighter.engaged?.actor)?;
    let reach = i64::from(CombatData::embedded().rules().melee_reach_mm);
    let swings = fighter.unit.is_none()
        && fighter.health > 0
        && fighter.active_cast.is_none()
        && !fighter.auras.controls().blocks_swings()
        && !fighter.auras.immunity().stops_swings()
        && !is_stealthed(&fighter.auras)
        && target.health > 0
        && !target.auras.under_breakable_control()
        && fighter.position.distance_squared(target.position) <= reach * reach;
    if !swings {
        return None;
    }
    let since = tick.checked_sub(last?)? as f32 + overstep.clamp(0.0, 1.0);
    let every = fighter.class_kit().auto_attack?.swing_ticks as f32;
    let left = (every - since) / TICKS_PER_SECOND as f32;
    (left > -timing().grace).then_some((clip, left))
}

/// What a frame tells the move.
pub(crate) struct Frame {
    pub dt: f32,
    /// A weapon blow landed and asks for this move.
    pub blow: Option<&'static SwingClip>,
    /// The next one ([`due`]).
    pub due: Option<(&'static SwingClip, f32)>,
    /// The body has the cuts of both hands.
    pub pair: bool,
    /// A spell's gesture has the body.
    pub busy: bool,
    /// The legs are needed for a gait, a flight or a landing.
    pub legs: bool,
}

/// The move as it plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pose {
    pub swing: &'static SwingClip,
    /// How far into it (s).
    pub time: f32,
    /// Whether it starts this frame.
    pub started: bool,
    /// Over the gait, on the upper body.
    pub upper: bool,
}

impl Pose {
    /// Whether the blade cuts now.
    pub fn cuts(self) -> bool {
        (self.swing.cut.0..=self.swing.cut.1).contains(&self.time)
    }

    /// What it plays over a gait.
    pub fn over(self) -> Option<Over> {
        self.upper.then_some(Over {
            clip: self.swing.upper,
            time: self.time,
            started: self.started,
            speed: 1.0,
            masked: false,
        })
    }
}

/// A clip on the upper body while the legs play another: a weapon move, or
/// weapons drawn or put away on the run (`stances`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Over {
    pub clip: Clip,
    /// How far into it (s): one begun standing goes on where it was.
    pub time: f32,
    /// Whether it starts this frame.
    pub started: bool,
    /// How fast it plays: 1 but for a cast or strike over the run
    /// (`animation_masks`), which keeps its own speed.
    pub speed: f32,
    /// A cast or strike that has no upper clip of its own: its masked copy
    /// plays, held to `time`.
    pub masked: bool,
}

/// One character's weapon move.
#[derive(Debug, Default)]
pub(crate) struct Swinging(Option<Playing>);

#[derive(Debug)]
struct Playing {
    pose: Pose,
    landed: bool,
}

impl Swinging {
    /// Forgets it: a reset, or a character without these clips.
    pub fn clear(&mut self) {
        self.0 = None;
    }

    /// The pose of the last frame, if a weapon move plays.
    pub fn pose(&self) -> Option<Pose> {
        self.0.as_ref().map(|playing| playing.pose)
    }

    /// This frame's pose, if a weapon move plays.
    pub fn step(&mut self, frame: &Frame) -> Option<Pose> {
        if frame.busy {
            self.0 = None;
            return None;
        }
        // Out of a cut that leads on, the other hand's.
        let next = self.0.as_ref().and_then(|playing| {
            let pose = playing.pose;
            (pose.time + frame.dt >= timing().turn).then(|| pose.swing.next())?
        });
        let start = |swing: &'static SwingClip, time: f32, landed| {
            Some(Playing {
                pose: Pose {
                    swing: next.filter(|next| next.name == swing.name).unwrap_or(swing),
                    time,
                    started: true,
                    upper: frame.legs,
                },
                landed,
            })
        };
        if let Some(playing) = &mut self.0 {
            let turns = playing.pose.time < timing().turn;
            playing.pose.time += frame.dt;
            playing.pose.started = false;
            if frame.pair && turns && playing.pose.time >= timing().turn {
                let swing = playing.pose.swing;
                let goes_on = frame.due.is_some_and(|(due, _)| due.name == swing.name);
                playing.pose.swing = if goes_on {
                    swing.leading()
                } else {
                    swing.home()
                };
            }
            // Once the legs have left it, they never snap back into it.
            playing.pose.upper |= frame.legs;
        }
        let wound = self.0.as_ref().filter(|playing| !playing.landed);
        if let Some(swing) = frame.blow {
            if wound.is_some_and(|playing| playing.pose.swing.name == swing.name) {
                self.0.as_mut().expect("wound up").landed = true;
            } else {
                self.0 = start(swing, swing.strike - timing().late, true);
            }
        } else if wound.is_some() && frame.due.is_none() {
            // Out of reach, controlled or away: no blow comes.
            self.0 = None;
        }
        let resting = self.0.as_ref().is_none_or(|playing| {
            playing.landed && playing.pose.time >= playing.pose.swing.length - timing().held
        });
        if resting
            && let Some((swing, left)) = frame.due
            && (timing().late..=swing.strike).contains(&left)
        {
            self.0 = start(swing, swing.strike - left, false);
        }
        if let Some(playing) = &self.0
            && playing.pose.time >= playing.pose.swing.length + timing().held
        {
            self.0 = None;
        }
        self.pose()
    }
}

/// How long the change to a move `time` into it blends (ms): a wind-up is
/// eased into, a blow already landing is not.
pub(crate) fn blend_ms(from: Option<Clip>, to: Clip, time: f32) -> Option<u64> {
    let move_of = |clip| swing_clips().iter().find(|swing| swing.whole == clip);
    if let Some(swing) = move_of(to) {
        Some(if time + 0.15 > swing.strike { 45 } else { 130 })
    } else {
        from.and_then(move_of).map(|_| 180)
    }
}

/// How long a move over the gait takes to own the upper body, to give way to
/// another and to hand it back (s).
const RISE: f32 = 0.06;
const REPLACED: f32 = 0.06;
const FALL: f32 = 0.18;
/// A draw starts from arms that swing with the run, and nothing waits for
/// it.
const RISE_DRAWING: f32 = 0.16;
/// The share of the upper body it takes at most. The gait's weight is 1, so
/// a share `s` alone is a weight of `s / (1 - s)`.
const FULL: f32 = 0.995;

fn rise(begun: &Over) -> f32 {
    if begun.masked && begun.time <= 0.1 {
        // As fast as the whole clip comes in.
        let blend = spell_clips::blend_ms(None, begun.clip).unwrap_or(120);
        return blend as f32 / 1000.0;
    }
    let swings = swing_clips().iter().any(|swing| swing.upper == begun.clip);
    // One taken up half way finds the arms where it has them.
    if swings || begun.time > 0.1 {
        RISE
    } else {
        RISE_DRAWING
    }
}

/// One upper-body move being blended over a gait.
#[derive(Debug)]
struct Blend {
    node: AnimationNodeIndex,
    share: f32,
    /// How long its share takes to rise, and to fall when nothing follows.
    rise: f32,
    fall: f32,
    masked: bool,
}

/// The upper-body moves a character is blending over its gait.
#[derive(Debug, Default)]
pub(crate) struct Layer(Vec<Blend>);

impl Layer {
    /// Forgets them: their player was stopped.
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// Whether `node` is one of them.
    pub fn has(&self, node: AnimationNodeIndex) -> bool {
        self.0.iter().any(|blend| blend.node == node)
    }

    /// How much of the upper body they have.
    pub fn share(&self) -> f32 {
        let together: f32 = self.0.iter().map(|blend| blend.share).sum();
        together.min(1.0)
    }

    /// The masked casts and strikes among them, and their shares.
    pub fn masked(&self) -> impl Iterator<Item = (AnimationNodeIndex, f32)> + '_ {
        let masked = self.0.iter().filter(|blend| blend.masked);
        masked.map(|blend| (blend.node, blend.share))
    }

    #[cfg(test)]
    pub fn with_share(node: AnimationNodeIndex, share: f32) -> Self {
        Self(vec![Blend {
            node,
            share,
            rise: 1.0,
            fall: 1.0,
            masked: false,
        }])
    }

    /// Blends toward `wanted` over `dt`, or hands the upper body back;
    /// `held` stops it with the rest of the body.
    pub fn drive(
        &mut self,
        player: &mut AnimationPlayer,
        nodes: &[AnimationNodeIndex],
        wanted: Option<Over>,
        held: bool,
        dt: f32,
    ) {
        let wanted = wanted.and_then(|over| {
            let node = if over.masked {
                animation_masks::node(nodes, over.clip)
            } else {
                nodes.get(over.clip as usize).copied()
            };
            Some((node?, over))
        });
        let mut replaced = REPLACED;
        if let Some((node, over)) = wanted {
            let playing = self.has(node);
            if over.started || !playing {
                player.start(node).seek_to(over.time);
            } else if over.masked
                && let Some(active) = player.animation_mut(node)
            {
                // A held charge loops, and a finished clip does not move
                // again by itself.
                if active.is_finished() {
                    active.replay();
                }
                active.seek_to(over.time);
            }
            if !playing {
                let left = over
                    .masked
                    .then(|| spell_clips::blend_ms(Some(over.clip), Clip::Idle));
                self.0.push(Blend {
                    node,
                    share: 0.0,
                    rise: rise(&over),
                    fall: left.flatten().map_or(FALL, |ms| ms as f32 / 1000.0),
                    masked: over.masked,
                });
            }
            if over.masked {
                // What it follows goes as it comes.
                let mut blends = self.0.iter().filter(|blend| blend.node == node);
                replaced = blends.next().map_or(REPLACED, |blend| blend.rise);
            }
        }
        for blend in &mut self.0 {
            let change = match wanted {
                Some((wanted, _)) if wanted == blend.node => dt / blend.rise,
                Some(_) => -dt / replaced,
                None => -dt / blend.fall,
            };
            blend.share = (blend.share + change).clamp(0.0, 1.0);
        }
        // Together they leave the gait what is left: while one takes over
        // from another, the arms never fall back to the run.
        let left = 1.0 - self.share() * FULL;
        for blend in &self.0 {
            let speed = match wanted {
                _ if held => 0.0,
                Some((wanted, over)) if wanted == blend.node => over.speed,
                _ => 1.0,
            };
            if let Some(active) = player.animation_mut(blend.node) {
                active
                    .set_weight(blend.share * FULL / left)
                    .set_speed(speed);
            }
        }
        let kept = wanted.map(|(node, _)| node);
        self.0.retain(|blend| {
            let stays = blend.share > 0.0 || kept == Some(blend.node);
            if !stays {
                player.stop(blend.node);
            }
            stays
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Practice, apply_practice_events};
    use arena_sim::{
        arena::{ActorInput, Arena, Position},
        auto_attacks::Engaged,
        classes::Class,
        spells::SpellId,
    };

    fn slash() -> &'static SwingClip {
        &swing_clips()[0]
    }

    fn quiet(dt: f32) -> Frame {
        Frame {
            dt,
            blow: None,
            due: None,
            pair: false,
            busy: false,
            legs: false,
        }
    }

    /// A Nightblade engaged with an enemy `apart` mm before it.
    fn fight(apart: i32) -> Practice {
        let mut practice = Practice::new(&arena_map::colosseum(), 1);
        let layout = arena_map::colosseum().layout;
        let nightblade = Class::from_id("nightblade").unwrap();
        practice.arena = Arena::seated(layout.clone(), &[nightblade; 2]).unwrap();
        let mut fighters = practice.arena.fighters().to_vec();
        fighters[0].position = Position { x: 0, z: 0 };
        fighters[1].position = Position { x: 0, z: -apart };
        fighters[0].engaged = Some(Engaged {
            actor: 1,
            chosen: true,
        });
        practice.arena = Arena::restore(layout, 0, fighters, None).unwrap();
        practice
    }

    fn next(practice: &Practice, overstep: f32) -> Option<(&'static SwingClip, f32)> {
        due(
            practice.arena.fighters(),
            0,
            practice.vfx.swung(0),
            practice.arena.tick(),
            overstep,
        )
    }

    /// One rule tick; whether the Nightblade's weapon struck on it.
    fn tick(practice: &mut Practice) -> bool {
        let input = ActorInput {
            selected: Some(Some(1)),
            ..default()
        };
        let events = practice.arena.advance(&[input]);
        apply_practice_events(practice, events);
        practice.vfx.swung(0) == Some(practice.arena.tick())
    }

    #[test]
    fn the_cut_lands_on_the_rules_blow_however_fast_the_frames() {
        for frames in [1, 2, 5] {
            let mut practice = fight(1_500);
            let mut body = Swinging::default();
            let (mut blows, mut starts, mut gaps) = (0, 0, 0);
            for n in 0..TICKS_PER_SECOND * 10 {
                let struck = tick(&mut practice);
                for frame in 0..frames {
                    let pose = body.step(&Frame {
                        blow: (struck && frame == 0).then_some(slash()),
                        due: next(&practice, frame as f32 / frames as f32),
                        ..quiet(1.0 / (TICKS_PER_SECOND * frames) as f32)
                    });
                    starts += u32::from(pose.is_some_and(|pose| pose.started));
                    gaps += u32::from(pose.is_none() && blows > 0);
                    if struck && frame == 0 {
                        blows += 1;
                        let time = pose.expect("a blow plays its move").time;
                        let off = time - slash().strike;
                        // The first has no wind-up; the rest land on it.
                        let late = if blows == 1 { timing().late } else { 0.0 };
                        assert!((off + late).abs() < 0.04, "{frames} {n}: {off}");
                    }
                }
            }
            assert!((10..=11).contains(&blows), "{blows}");
            // Wound up once a blow, and never back to Idle in between.
            assert!(starts == blows || starts == blows + 1, "{starts}");
            assert_eq!(gaps, 0, "{frames}");
        }
    }

    /// The clip of each swing as it lands, and the last one before rest,
    /// of a fight whose enemy steps away right after blow number `blows`.
    fn fought(pair: bool, blows: usize) -> (Vec<Clip>, Clip) {
        let mut practice = fight(1_500);
        let mut body = Swinging::default();
        let (mut landed, mut last) = (Vec::new(), Clip::Idle);
        for n in 0..TICKS_PER_SECOND as usize * (blows + 2) {
            if landed.len() == blows {
                let mut fighters = practice.arena.fighters().to_vec();
                fighters[1].position.z = -9_000;
                let layout = arena_map::colosseum().layout;
                practice.arena =
                    Arena::restore(layout, practice.arena.tick(), fighters, None).unwrap();
            }
            let struck = tick(&mut practice);
            let pose = body.step(&Frame {
                blow: struck.then_some(slash()),
                due: next(&practice, 0.0),
                pair,
                ..quiet(1.0 / TICKS_PER_SECOND as f32)
            });
            let Some(pose) = pose else { continue };
            assert_eq!(pose.swing.name, ClipName::DaggerSlash);
            last = pose.swing.whole;
            if struck {
                let off = (pose.time - pose.swing.strike).abs();
                assert!(landed.is_empty() || off < 0.04, "{n}: {off}");
                landed.push(last);
            }
        }
        assert_eq!(body.pose(), None);
        (landed, last)
    }

    #[test]
    fn blow_after_blow_comes_from_the_other_hand_and_the_last_goes_home() {
        use Clip::{PairLeft, PairRight, SlashLeft, SlashRight};
        // The first comes from the guard, the others out of one another.
        let (landed, last) = fought(true, 4);
        assert_eq!(landed, [SlashRight, PairLeft, PairRight, PairLeft]);
        assert_eq!(last, SlashLeft);
        let (landed, last) = fought(true, 3);
        assert_eq!(landed, [SlashRight, PairLeft, PairRight]);
        assert_eq!(last, SlashRight);
        // A body without the pair cuts with its right hand alone.
        let (landed, last) = fought(false, 4);
        assert_eq!((landed, last), (vec![SlashRight; 4], SlashRight));
    }

    #[test]
    fn the_cuts_of_the_pair_are_the_same_until_they_part() {
        for swing in swing_clips() {
            assert_eq!(swing.leading().hand, swing.hand);
            assert_eq!(swing.home().hand, swing.hand);
            assert_eq!(swing.home().next(), None);
            let next = swing.leading().next().unwrap();
            assert!(next.hand != swing.hand && next.leading() == next);
            assert!(swing.cut.1 < timing().turn && timing().turn < swing.length - timing().held);
        }
    }

    #[test]
    fn one_cut_hands_the_running_arms_to_the_next_without_a_gap() {
        let nodes: Vec<_> = (0..Clip::ALL.len()).map(AnimationNodeIndex::new).collect();
        let mut player = AnimationPlayer::default();
        let mut layer = Layer::default();
        for (swing, frames) in [(1, 10), (2, 10)] {
            for frame in 0..frames {
                let over = Pose {
                    swing: &swing_clips()[swing],
                    time: 0.0,
                    started: frame == 0,
                    upper: true,
                };
                layer.drive(&mut player, &nodes, over.over(), false, 0.016);
                let total: f32 = player.playing_animations().map(|(_, a)| a.weight()).sum();
                assert!(swing == 1 || total > 100.0, "{frame}: {total}");
            }
        }
        assert_eq!(player.playing_animations().count(), 1);
    }

    #[test]
    fn nothing_is_wound_up_without_a_blow_to_come() {
        // Out of reach the timer runs out and no swing is due.
        let mut practice = fight(1_500);
        assert_eq!(next(&practice, 0.0), None, "no blow yet to count from");
        while !tick(&mut practice) {}
        let left = next(&practice, 0.0).unwrap().1;
        assert!((left - 1.0).abs() < 0.04, "{left}");
        let set = |practice: &mut Practice, change: &dyn Fn(&mut [Combatant])| {
            let mut fighters = practice.arena.fighters().to_vec();
            change(&mut fighters);
            due(
                &fighters,
                0,
                practice.vfx.swung(0),
                practice.arena.tick(),
                0.0,
            )
        };
        assert!(set(&mut practice, &|_| ()).is_some());
        assert_eq!(set(&mut practice, &|f| f[1].position.z = -9_000), None);
        assert_eq!(set(&mut practice, &|f| f[0].engaged = None), None);
        assert_eq!(set(&mut practice, &|f| f[1].health = 0), None);
        assert_eq!(set(&mut practice, &|f| f[0].health = 0), None);
        // A class whose swings play the shared strike has none.
        assert_eq!(
            set(&mut practice, &|f| f[0].class =
                Class::from_id("gladiator").unwrap()),
            None
        );
        // Long past its time, or before a new round's first: none.
        let roster = practice.arena.fighters();
        assert_eq!(due(roster, 0, Some(10), 60, 0.0), None);
        assert_eq!(due(roster, 0, Some(10), 5, 0.0), None);

        // The enemy steps away mid wind-up: the body leaves it at once. Once
        // the blow has landed the move plays out.
        let mut body = Swinging::default();
        let wound = Frame {
            due: Some((slash(), 0.3)),
            ..quiet(0.016)
        };
        let pose = body.step(&wound).unwrap();
        assert!(pose.started && (pose.time - (slash().strike - 0.3)).abs() < 1e-4);
        assert_eq!(body.step(&quiet(0.016)), None);
        let blow = Frame {
            blow: Some(slash()),
            ..quiet(0.016)
        };
        assert!(body.step(&blow).unwrap().started);
        let mut seen = 0.0;
        while body.step(&quiet(0.016)).is_some() {
            seen += 0.016;
        }
        assert!((0.7..0.9).contains(&seen), "{seen}");
    }

    #[test]
    fn a_spell_takes_the_body_and_running_legs_are_never_taken_back() {
        let mut body = Swinging::default();
        let blow = Frame {
            blow: Some(slash()),
            ..quiet(0.016)
        };
        assert!(!body.step(&blow).unwrap().upper);
        let runs = Frame {
            legs: true,
            ..quiet(0.016)
        };
        let pose = body.step(&runs).unwrap();
        assert!(pose.upper && !pose.started);
        assert!(body.step(&quiet(0.016)).unwrap().upper);
        let busy = Frame {
            busy: true,
            blow: Some(slash()),
            due: Some((slash(), 0.2)),
            ..quiet(0.016)
        };
        assert_eq!(body.step(&busy), None);
        // The next move stands again.
        assert!(!body.step(&blow).unwrap().upper);
    }

    #[test]
    fn a_move_over_the_gait_takes_the_upper_body_and_hands_it_back() {
        let nodes: Vec<_> = (0..Clip::ALL.len()).map(AnimationNodeIndex::new).collect();
        let upper = nodes[Clip::SlashRightUpper as usize];
        let mut player = AnimationPlayer::default();
        let mut layer = Layer::default();
        let pose = |started, upper| {
            Pose {
                swing: slash(),
                time: 0.2,
                started,
                upper,
            }
            .over()
        };
        // Standing, the whole-body clip plays alone.
        layer.drive(&mut player, &nodes, pose(true, false), false, 0.016);
        assert_eq!(player.playing_animations().count(), 0);
        for _ in 0..5 {
            layer.drive(&mut player, &nodes, pose(false, true), false, 0.016);
        }
        let active = player.animation(upper).unwrap();
        // Begun standing: it goes on where it was.
        assert_eq!((active.seek_time(), active.speed()), (0.2, 1.0));
        assert!(active.weight() > 100.0);
        layer.drive(&mut player, &nodes, pose(false, true), true, 0.016);
        assert_eq!(player.animation(upper).unwrap().speed(), 0.0);
        for _ in 0..13 {
            layer.drive(&mut player, &nodes, None, false, 0.016);
        }
        assert_eq!(player.playing_animations().count(), 0);
        // Arms drawing a weapon rise more slowly, unless they are half way;
        // a blow takes over from them within a few frames.
        let draw = nodes[Clip::DaggerDrawUpper as usize];
        for (time, owns) in [(0.0, false), (0.3, true)] {
            let over = Over {
                clip: Clip::DaggerDrawUpper,
                time,
                started: false,
                speed: 1.0,
                masked: false,
            };
            for _ in 0..4 {
                layer.drive(&mut player, &nodes, Some(over), false, 0.016);
            }
            let weight = player.animation(draw).unwrap().weight();
            assert_eq!(weight > 100.0, owns, "{weight}");
            for _ in 0..5 {
                layer.drive(&mut player, &nodes, pose(false, true), false, 0.016);
            }
            assert!(player.animation(draw).is_none());
            assert!(player.animation(upper).unwrap().weight() > 100.0);
            for _ in 0..13 {
                layer.drive(&mut player, &nodes, None, false, 0.016);
            }
        }
    }

    #[test]
    fn a_casting_fighter_winds_nothing_up() {
        let mut practice = fight(1_500);
        while !tick(&mut practice) {}
        let mut fighters = practice.arena.fighters().to_vec();
        fighters[0].active_cast = Some(arena_sim::arena::ActiveCastState {
            spell: SpellId::named("riftcaller_rift_bolt"),
            target: Some(1),
            point: None,
            remaining_ticks: 10,
            total_ticks: 20,
        });
        let last = practice.vfx.swung(0);
        assert_eq!(due(&fighters, 0, last, practice.arena.tick(), 0.0), None);
    }

    /// The times of `MOVES` in `scripts/blender/motion_clips.py`.
    /// The times moved from constants here into `animation.toml` (ADR
    /// 0162) unchanged, to the bit, so every cue lands where it did.
    #[test]
    fn the_shipped_times_are_the_ones_the_moves_were_cut_with() {
        let t = timing();
        assert_eq!(t.strike.to_bits(), (11.0_f32 / 30.0).to_bits());
        assert_eq!(t.turn.to_bits(), (18.0_f32 / 30.0).to_bits());
        assert_eq!(t.cut, (0.27, 0.38));
        assert_eq!((t.length, t.late, t.held, t.grace), (1.0, 0.067, 0.1, 0.1));
        for swing in swing_clips() {
            assert_eq!(
                (swing.strike, swing.cut, swing.length),
                (t.strike, t.cut, t.length)
            );
        }
    }

    #[test]
    fn swing_times_out_of_order_are_refused() {
        let broken = ANIMATION_TOML.replace("strike_frame = 11", "strike_frame = 13");
        assert!(Timing::parse(&broken).unwrap_err().contains("out of order"));
        let broken = ANIMATION_TOML.replace("turn_frame = 18", "turn_frame = 29");
        assert!(Timing::parse(&broken).is_err());
    }

    #[test]
    fn the_shipped_moves_match_this_table() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let nightblade = Class::from_id("nightblade").unwrap();
        let blades = Registry::embedded().swing(nightblade).unwrap();
        assert_eq!(blades.parts.clip.and_then(named), Some(slash()));
        let every = arena_sim::spells::class_kit(nightblade)
            .auto_attack
            .unwrap()
            .swing_ticks;
        assert_eq!(slash().length, every as f32 / TICKS_PER_SECOND as f32);
        // The blade cuts as it lands, and only then.
        assert!(slash().cut.0 < slash().strike && slash().strike < slash().cut.1);
        assert!(slash().cut.1 - slash().cut.0 < 0.2);
        let right = ["Dagger_Slash_Right", "Dagger_Slash_Right_Upper"];
        let pair = [
            "Dagger_Pair_Right",
            "Dagger_Pair_Right_Upper",
            "Dagger_Pair_Left",
            "Dagger_Pair_Left_Upper",
            "Dagger_Slash_Left",
            "Dagger_Slash_Left_Upper",
        ];
        for (file, names) in [
            ("weapons/meshy-human-male", &right[..]),
            ("weapons/meshy-human-female", &right[..]),
            ("pairs/meshy-human-female", &pair[..]),
        ] {
            let path = root.join(format!("animations/{file}.glb"));
            let data = std::fs::read(path).unwrap();
            let size = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
            let doc: serde_json::Value = serde_json::from_slice(&data[20..20 + size]).unwrap();
            let clips = doc["animations"].as_array().unwrap();
            assert_eq!(clips.len(), names.len());
            for (clip, name) in clips.iter().zip(names) {
                assert_eq!(clip["name"], *name);
                let end = clip["samplers"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|sampler| {
                        let input = sampler["input"].as_u64().unwrap() as usize;
                        doc["accessors"][input]["max"][0].as_f64().unwrap() as f32
                    })
                    .fold(0.0, f32::max);
                assert!(end >= slash().length + timing().held, "{end}");
            }
        }
    }
}
