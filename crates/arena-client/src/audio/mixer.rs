//! What to play, decided without knowing who plays it (ADR 0135): a frame of
//! what the player is shown goes in, commands for a player of sounds come
//! out. A browser carries them out today (`super::browser`); a native client
//! would do the same with its own library.
//!
//! A unit the viewer is not shown has no place here ([`Place`]), and without
//! one nothing of it starts and what plays of it stops (ADR 0112).
use arena_sim::anchors::AnchorKind;
use arena_sim::classes::Class;
use arena_sim::spells::{SpellEffect, SpellId};
use bevy::math::Vec3;

use super::sounds::{Cue, Kind, Of, Share, Sounds};

/// A moment of a spell that the visuals just drew (`spell_vfx`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Moment {
    /// `actor`'s cast of `spell` completed, or an instant was cast.
    Released { actor: usize, spell: SpellId },
    /// A blow of `spell` is seen to land on `unit`, struck by `from` when
    /// the viewer is shown who.
    Landed {
        unit: usize,
        from: Option<usize>,
        spell: SpellId,
    },
    /// A weapon swing of a player of `class` (its auto attack) is seen to
    /// land on `unit`, struck by `from` when the viewer is shown who.
    Struck {
        unit: usize,
        from: Option<usize>,
        class: Class,
    },
    /// `spell` of `by`, when the viewer is shown who, took `unit` from
    /// `at` at once, and it came out where it is.
    Passed {
        unit: usize,
        by: Option<usize>,
        spell: SpellId,
        at: Vec3,
    },
    /// An aura of `spell` was laid on `unit`, or is gone from it.
    Aura {
        edge: Edge,
        unit: usize,
        spell: SpellId,
    },
    /// A ground area of `spell` opened or ended about `at`, laid by `by`
    /// when the viewer is shown who: everyone sees the area itself.
    Ground {
        edge: Edge,
        by: Option<usize>,
        spell: SpellId,
        at: Vec3,
    },
    /// An anchor at `at`, which everyone sees too.
    Anchor {
        edge: AnchorEdge,
        by: Option<usize>,
        kind: AnchorKind,
        at: Vec3,
    },
    /// `unit` cast its stance `spell` off and took the other one.
    Swapped { unit: usize, spell: SpellId },
    /// The mark `from` left on `unit` with `spell` struck as its time was
    /// up.
    Tolled {
        unit: usize,
        from: Option<usize>,
        spell: SpellId,
    },
    /// The blow of `from`'s `spell` that landed on `unit` made an aura
    /// there hurt once more.
    Echoed {
        unit: usize,
        from: Option<usize>,
        spell: SpellId,
    },
    /// The wall `by` raised with `spell` about `at`, which everyone sees.
    Wall {
        edge: WallEdge,
        by: Option<usize>,
        spell: SpellId,
        at: Vec3,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Edge {
    Start,
    End,
    /// Gone without an ending of its own: with its owner, say.
    Cut,
}

/// What an anchor does: the spell is what it flares for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AnchorEdge {
    Open,
    Flare(SpellId),
    Crush(SpellId),
    Close,
}

/// What a raised wall does (ADR 0232).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WallEdge {
    Rise,
    /// Blows broke it.
    Break,
    /// Its time was up.
    Crumble,
}

/// Moments kept until the mixer takes them; past it the oldest goes.
const MOMENTS: usize = 128;

/// Notes `moment` for the mixer's next frame.
pub(crate) fn note(moments: &mut Vec<Moment>, moment: Moment) {
    if moments.len() >= MOMENTS {
        moments.remove(0);
    }
    moments.push(moment);
}

/// Where a unit is for this viewer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Place {
    Shown(Vec3),
    /// In stealth, unseen by this viewer (ADR 0112): never heard.
    Hidden,
    /// No longer there (a fallen summon, an empty slot): nothing new is
    /// heard of it, but a blow already heard rings out.
    Gone,
}

/// A cast under way by a shown unit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Cast {
    pub actor: usize,
    pub spell: SpellId,
    pub target: Option<usize>,
    /// Seconds until it completes.
    pub left: f32,
}

/// A projectile in flight between two shown units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Shot {
    pub actor: usize,
    pub target: usize,
    pub spell: SpellId,
    pub seed: u32,
    pub at: Vec3,
}

/// What the player is shown this frame. Reused, so it allocates only while
/// it grows.
#[derive(Debug, Default)]
pub(super) struct Frame {
    /// Seconds since the last frame, by the real clock.
    pub dt: f32,
    /// The unit whose ears these are: the player, or who a spectator follows.
    pub me: Option<usize>,
    /// Where loudness is measured from: what the camera looks at.
    pub ear: Vec3,
    /// The camera, for left and right.
    pub eye: Vec3,
    pub right: Vec3,
    /// By actor.
    pub places: Vec<Place>,
    pub casts: Vec<Cast>,
    pub shots: Vec<Shot>,
    pub moments: Vec<Moment>,
}

impl Frame {
    fn place(&self, unit: usize) -> Place {
        self.places.get(unit).copied().unwrap_or(Place::Gone)
    }

    fn shown(&self, unit: usize) -> Option<Vec3> {
        match self.place(unit) {
            Place::Shown(at) => Some(at),
            _ => None,
        }
    }
}

/// Numbers per command; those a kind does not use are 0.
pub(super) const COMMAND: usize = 9;
/// `[START, voice, sound, delay s, offset s, gain, pan, speed, fade-in s]`.
pub(super) const START: f32 = 1.0;
/// `[PLACE, voice, gain, pan]`.
pub(super) const PLACE: f32 = 2.0;
/// `[STOP, voice, fade s]`.
pub(super) const STOP: f32 = 3.0;
/// `[SILENCE, 0, fade s]`: every voice.
pub(super) const SILENCE: f32 = 4.0;

/// Voice numbers wrap here, well within what an `f32` holds exactly.
const VOICE_WRAP: u32 = 1 << 20;
/// Quieter than this is not worth a voice (-60 dB).
const INAUDIBLE: f32 = 0.001;
/// Seconds between a playing voice's changes of place, and the least change
/// worth sending.
const PLACE_EVERY: f32 = 0.05;
const PLACE_STEP: f32 = 0.01;
/// After a frame this long (s) the tab was away: what happened meanwhile is
/// past, not a burst of sound now.
pub(crate) const AWAY: f32 = 0.5;

/// One layer playing.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Voice {
    id: u32,
    /// The cue's play this layer belongs to; later plays have higher ones.
    group: u32,
    sound: u16,
    of: Of,
    kind: Kind,
    /// Whose sound it is: it stops when that unit hides. `None` for one of
    /// a place everyone sees.
    unit: Option<usize>,
    at: Vec3,
    near: f32,
    far: f32,
    importance: i32,
    /// Before distance.
    gain: f32,
    /// What was last sent.
    sent: (f32, f32),
    /// When it starts and ends by the mixer's clock, and where in the
    /// sound it starts.
    starts: f64,
    ends: f64,
    offset: f32,
}

/// What became of a lasting sound's play.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Play {
    /// Out of earshot so far, or run out with its cast still going: tried
    /// again each frame.
    Waiting,
    Playing(u32),
    /// Made way for something more important: not started again.
    Refused,
}

/// A cast or flight under way that has a sound.
#[derive(Clone, Copy, Debug)]
struct Lasting {
    actor: usize,
    /// The flight's other end and seed; `None` for a cast.
    flight: Option<(usize, u32)>,
    spell: SpellId,
    play: Play,
    /// Seconds the cast had left when last seen.
    left: f32,
    seen: bool,
}

enum Started {
    Playing(u32),
    Inaudible,
    Refused,
}

/// Whether `spell` is a stance that parries.
fn parries(spell: SpellId) -> bool {
    let turns = |effect: &&SpellEffect| matches!(effect, SpellEffect::Parry { .. });
    spell.spell().leaves().iter().any(turns)
}

/// Who a sound concerns.
fn share(sounds: &Sounds, me: Option<usize>, by: Option<usize>, at: Option<usize>) -> Share {
    if me.is_some() && by == me {
        sounds.mix.own
    } else if me.is_some() && at == me {
        sounds.mix.at_you
    } else {
        sounds.mix.others
    }
}

/// The level and the side (-1 left to 1 right) of a sound at `at`.
fn placed(sounds: &Sounds, frame: &Frame, at: Vec3, near: f32, far: f32) -> (f32, f32) {
    let (gain, side) = heard(frame.ear, (frame.eye, frame.right), at, near, far);
    (gain, side * sounds.mix.pan)
}

/// How loud `at` is at `ear` (0 to 1, all of it within `near`, nothing from
/// `far` on), and how far to one side of the camera (its place and its
/// right), -1 to 1.
pub(super) fn heard(
    ear: Vec3,
    (eye, right): (Vec3, Vec3),
    at: Vec3,
    near: f32,
    far: f32,
) -> (f32, f32) {
    let away = ((at.distance(ear) - near) / (far - near)).clamp(0.0, 1.0);
    let gain = (1.0 - away) * (1.0 - away);
    // By where it stands in view, so it sounds from where it is seen; close
    // to the camera the side fades out rather than flipping.
    let from_eye = at - eye;
    let side = from_eye.dot(right) / from_eye.length().max(1.0);
    (gain, side.clamp(-1.0, 1.0))
}

#[derive(Debug)]
pub(super) struct Mixer {
    voices: Vec<Voice>,
    lasting: Vec<Lasting>,
    /// The last cast seen of each actor and whom it was aimed at, for its
    /// release (no event says).
    aimed: Vec<Option<(SpellId, Option<usize>)>>,
    /// Each layer's last variation.
    last: Vec<Option<u16>>,
    next_voice: u32,
    next_group: u32,
    random: u32,
    clock: f64,
    since_placed: f32,
    commands: Vec<f32>,
}

impl Mixer {
    pub(super) fn new(sounds: &Sounds) -> Self {
        Self {
            voices: Vec::with_capacity(sounds.limits.voices),
            lasting: Vec::with_capacity(32),
            aimed: Vec::with_capacity(crate::MAX_ACTORS),
            last: vec![None; sounds.layers],
            next_voice: 0,
            next_group: 0,
            random: 0x9e37_79b9,
            clock: 0.0,
            since_placed: 0.0,
            commands: Vec::with_capacity(COMMAND * sounds.limits.voices * 2),
        }
    }

    /// One frame: the commands to carry out, [`COMMAND`] numbers each.
    pub(super) fn advance(&mut self, sounds: &Sounds, frame: &Frame) -> &[f32] {
        self.commands.clear();
        self.clock += f64::from(frame.dt);
        let clock = self.clock;
        self.voices.retain(|voice| voice.ends > clock);
        self.hide(sounds, frame);
        self.casts(sounds, frame);
        self.flights(sounds, frame);
        if frame.dt <= AWAY {
            for &moment in &frame.moments {
                self.moment(sounds, frame, moment);
            }
        }
        self.place(sounds, frame);
        &self.commands
    }

    /// Stops everything and forgets it: the world it was heard in is gone.
    pub(super) fn silence(&mut self, sounds: &Sounds) -> &[f32] {
        self.commands.clear();
        self.lasting.clear();
        self.aimed.clear();
        if !self.voices.is_empty() {
            self.voices.clear();
            self.command([SILENCE, 0.0, sounds.fades.world]);
        }
        &self.commands
    }

    fn command<const N: usize>(&mut self, numbers: [f32; N]) {
        const { assert!(N <= COMMAND) };
        self.commands.extend(numbers);
        self.commands.extend(std::iter::repeat_n(0.0, COMMAND - N));
    }

    /// In [-1, 1): decoration only.
    fn jitter(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        (self.random >> 8) as f32 / (1u32 << 23) as f32 - 1.0
    }

    /// Stops the voices of units that slipped into hiding, and forgets
    /// their casts and flights: coming out again starts anew.
    fn hide(&mut self, sounds: &Sounds, frame: &Frame) {
        let hidden = |unit: usize| frame.place(unit) == Place::Hidden;
        self.stop_where(sounds.fades.hide, |voice| voice.unit.is_some_and(hidden));
        for i in (0..self.lasting.len()).rev() {
            let lasting = self.lasting[i];
            if hidden(lasting.actor) || lasting.flight.is_some_and(|(target, _)| hidden(target)) {
                if let Play::Playing(group) = lasting.play {
                    self.stop_where(sounds.fades.hide, |voice| voice.group == group);
                }
                self.lasting.swap_remove(i);
            }
        }
    }

    fn stop_where(&mut self, fade: f32, stops: impl Fn(&Voice) -> bool) {
        let mut i = 0;
        while i < self.voices.len() {
            if stops(&self.voices[i]) {
                let voice = self.voices.swap_remove(i);
                self.command([STOP, voice.id as f32, fade]);
            } else {
                i += 1;
            }
        }
    }

    /// The charges: one per cast under way, ending as its cast does.
    fn casts(&mut self, sounds: &Sounds, frame: &Frame) {
        let released = |actor: usize, spell: SpellId| {
            frame.moments.contains(&Moment::Released { actor, spell })
        };
        for lasting in &mut self.lasting {
            lasting.seen = lasting.flight.is_some()
                || frame.casts.iter().any(|cast| {
                    cast.actor == lasting.actor
                        && cast.spell == lasting.spell
                        // The same spell again at once: a new charge.
                        && !(released(cast.actor, cast.spell) && cast.left > lasting.left)
                });
        }
        for i in (0..self.lasting.len()).rev() {
            let lasting = self.lasting[i];
            if lasting.seen {
                continue;
            }
            let finished =
                released(lasting.actor, lasting.spell) || lasting.left < sounds.fades.resync;
            let fade = if finished {
                sounds.fades.finish
            } else {
                sounds.fades.cancel
            };
            if let Play::Playing(group) = lasting.play {
                self.stop_where(fade, |voice| voice.group == group);
            }
            self.lasting.swap_remove(i);
        }
        for cast in &frame.casts {
            if self.aimed.len() <= cast.actor {
                self.aimed.resize(cast.actor + 1, None);
            }
            self.aimed[cast.actor] = Some((cast.spell, cast.target));
            let Some(cue) = sounds.cue(cast.spell, Kind::Charge) else {
                continue;
            };
            let Some(at) = frame.shown(cast.actor) else {
                continue;
            };
            let known = self.lasting.iter().position(|lasting| {
                lasting.flight.is_none()
                    && lasting.actor == cast.actor
                    && lasting.spell == cast.spell
            });
            let i = known.unwrap_or_else(|| {
                self.lasting.push(Lasting {
                    actor: cast.actor,
                    flight: None,
                    spell: cast.spell,
                    play: Play::Waiting,
                    left: cast.left,
                    seen: true,
                });
                self.lasting.len() - 1
            });
            self.lasting[i].left = cast.left;
            if let Play::Playing(group) = self.lasting[i].play {
                if self.follow_cast(sounds, group, cast.left, at) {
                    continue;
                }
                self.lasting[i].play = Play::Waiting;
            }
            // One about to end has nothing left to say.
            if self.lasting[i].play == Play::Waiting && cast.left > sounds.fades.resync {
                let who = share(sounds, frame.me, Some(cast.actor), cast.target);
                let started = self.start(
                    sounds,
                    frame,
                    (Of::Spell(cast.spell), Kind::Charge, cue),
                    (Some(cast.actor), at),
                    who,
                    Some(cast.left),
                );
                self.lasting[i].play = match started {
                    Started::Playing(group) => Play::Playing(group),
                    Started::Inaudible => Play::Waiting,
                    Started::Refused => Play::Refused,
                };
            }
        }
    }

    /// Keeps the charge `group` at its caster, and crosses it to where it
    /// ends with its cast when the two have drifted apart. False once none
    /// of it plays.
    fn follow_cast(&mut self, sounds: &Sounds, group: u32, left: f32, at: Vec3) -> bool {
        let mut playing = false;
        for i in 0..self.voices.len() {
            if self.voices[i].group != group {
                continue;
            }
            playing = true;
            self.voices[i].at = at;
            let voice = self.voices[i];
            let length = sounds.lengths[usize::from(voice.sound)];
            let is = voice.offset + (self.clock - voice.starts) as f32;
            let should = length - left;
            // A cast longer than its sound plays on until it can end with it.
            if should < 0.0 || (is - should).abs() <= sounds.fades.resync {
                continue;
            }
            let fade = sounds.fades.crossfade;
            self.command([STOP, voice.id as f32, fade]);
            let id = self.voice_id();
            self.voices[i] = Voice {
                id,
                starts: self.clock,
                ends: self.clock + f64::from(left),
                offset: should,
                ..voice
            };
            let (gain, pan) = voice.sent;
            self.command([
                START,
                id as f32,
                f32::from(voice.sound),
                0.0,
                should,
                gain,
                pan,
                1.0,
                fade,
            ]);
        }
        playing
    }

    /// The flights: one per projectile in the air, cut as it lands.
    fn flights(&mut self, sounds: &Sounds, frame: &Frame) {
        let matches = |lasting: &Lasting, shot: &Shot| {
            lasting.flight == Some((shot.target, shot.seed))
                && lasting.actor == shot.actor
                && lasting.spell == shot.spell
        };
        for i in (0..self.lasting.len()).rev() {
            let lasting = self.lasting[i];
            if lasting.flight.is_none() || frame.shots.iter().any(|shot| matches(&lasting, shot)) {
                continue;
            }
            if let Play::Playing(group) = lasting.play {
                self.stop_where(sounds.fades.finish, |voice| voice.group == group);
            }
            self.lasting.swap_remove(i);
        }
        for shot in &frame.shots {
            let Some(cue) = sounds.cue(shot.spell, Kind::Flight) else {
                continue;
            };
            if frame.shown(shot.actor).is_none() || frame.shown(shot.target).is_none() {
                continue;
            }
            if let Some(lasting) = self.lasting.iter().find(|held| matches(held, shot)) {
                if let Play::Playing(group) = lasting.play {
                    for voice in &mut self.voices {
                        if voice.group == group {
                            voice.at = shot.at;
                        }
                    }
                }
                continue;
            }
            let who = share(sounds, frame.me, Some(shot.actor), Some(shot.target));
            let started = self.start(
                sounds,
                frame,
                (Of::Spell(shot.spell), Kind::Flight, cue),
                (Some(shot.actor), shot.at),
                who,
                None,
            );
            self.lasting.push(Lasting {
                actor: shot.actor,
                flight: Some((shot.target, shot.seed)),
                spell: shot.spell,
                play: match started {
                    Started::Playing(group) => Play::Playing(group),
                    _ => Play::Refused,
                },
                left: 0.0,
                seen: true,
            });
        }
    }

    fn moment(&mut self, sounds: &Sounds, frame: &Frame, moment: Moment) {
        let me = frame.me;
        match moment {
            Moment::Released { actor, spell } => {
                let aimed = self.aimed.get(actor).copied().flatten();
                let target = aimed
                    .filter(|&(cast, _)| cast == spell)
                    .and_then(|(_, target)| target);
                let who = share(sounds, me, Some(actor), target);
                self.on_unit(sounds, frame, (spell, Kind::Release), actor, who);
                // Known for what it is whoever casts it, and whether or not
                // there was a cast to stop.
                if spell.spell().interrupt_lockout_ticks() > 0
                    && let Some(at) = frame.shown(actor)
                {
                    let which = (Of::Interrupt, Kind::Release);
                    self.sound(sounds, frame, which, (Some(actor), at), who);
                }
            }
            Moment::Landed { unit, from, spell } => {
                let who = share(sounds, me, from, Some(unit));
                self.on_unit(sounds, frame, (spell, Kind::Hit), unit, who);
                self.on_unit(sounds, frame, (spell, Kind::Aftermath), unit, who);
                // A stance lands no blow of its own: this is one it turned
                // (`spell_vfx::on_parried`).
                if parries(spell)
                    && let Some(at) = frame.shown(unit)
                {
                    let which = (Of::Parry, Kind::Hit);
                    self.sound(sounds, frame, which, (Some(unit), at), who);
                }
            }
            Moment::Struck { unit, from, class } => {
                if let Some(at) = frame.shown(unit) {
                    let who = share(sounds, me, from, Some(unit));
                    let which = (Of::Swing(class), Kind::Hit);
                    self.sound(sounds, frame, which, (Some(unit), at), who);
                }
            }
            Moment::Passed {
                unit,
                by,
                spell,
                at,
            } => {
                // Where it was is heard only of a unit that is shown now.
                if frame.shown(unit).is_none() {
                    return;
                }
                let who = share(sounds, me, by, Some(unit));
                let left = (Of::Spell(spell), Kind::Leave);
                self.sound(sounds, frame, left, (Some(unit), at), who);
                self.on_unit(sounds, frame, (spell, Kind::Arrive), unit, who);
            }
            Moment::Aura { edge, unit, spell } => {
                let kind = match edge {
                    Edge::Start => Kind::AuraStart,
                    Edge::End => Kind::AuraEnd,
                    Edge::Cut => return,
                };
                let who = share(sounds, me, Some(unit), None);
                self.on_unit(sounds, frame, (spell, kind), unit, who);
            }
            Moment::Ground {
                edge,
                by,
                spell,
                at,
            } => {
                let (of, who) = (Of::Spell(spell), share(sounds, me, by, None));
                let kind = match edge {
                    Edge::Start => Kind::GroundOpen,
                    Edge::End | Edge::Cut => {
                        // What still sounds of its opening goes with it.
                        self.stop_where(sounds.fades.cancel, |voice| {
                            (voice.of, voice.kind, voice.at) == (of, Kind::GroundOpen, at)
                        });
                        Kind::GroundEnd
                    }
                };
                if edge != Edge::Cut {
                    self.sound(sounds, frame, (of, kind), (None, at), who);
                }
            }
            Moment::Anchor { edge, by, kind, at } => {
                let which = match edge {
                    AnchorEdge::Open => (Of::Anchor(kind), Kind::Open),
                    AnchorEdge::Close => (Of::Anchor(kind), Kind::Close),
                    AnchorEdge::Flare(spell) => (Of::Spell(spell), Kind::Flare),
                    AnchorEdge::Crush(spell) => (Of::Spell(spell), Kind::Crush),
                };
                let who = share(sounds, me, by, None);
                self.sound(sounds, frame, which, (None, at), who);
            }
            Moment::Swapped { unit, spell } => {
                let who = share(sounds, me, Some(unit), None);
                self.on_unit(sounds, frame, (spell, Kind::StanceOff), unit, who);
            }
            Moment::Tolled { unit, from, spell } => {
                let who = share(sounds, me, from, Some(unit));
                self.on_unit(sounds, frame, (spell, Kind::Toll), unit, who);
            }
            Moment::Echoed { unit, from, spell } => {
                let who = share(sounds, me, from, Some(unit));
                self.on_unit(sounds, frame, (spell, Kind::Echo), unit, who);
            }
            Moment::Wall {
                edge,
                by,
                spell,
                at,
            } => {
                let kind = match edge {
                    WallEdge::Rise => Kind::WallRise,
                    WallEdge::Break => Kind::WallBreak,
                    WallEdge::Crumble => Kind::WallCrumble,
                };
                let who = share(sounds, me, by, None);
                self.sound(sounds, frame, (Of::Spell(spell), kind), (None, at), who);
            }
        }
    }

    /// Plays `spell`'s cue for `kind`, if it has one, at `unit`, if it is
    /// shown.
    fn on_unit(
        &mut self,
        sounds: &Sounds,
        frame: &Frame,
        (spell, kind): (SpellId, Kind),
        unit: usize,
        who: Share,
    ) {
        if let Some(at) = frame.shown(unit) {
            let which = (Of::Spell(spell), kind);
            self.sound(sounds, frame, which, (Some(unit), at), who);
        }
    }

    fn sound(
        &mut self,
        sounds: &Sounds,
        frame: &Frame,
        (of, kind): (Of, Kind),
        place: (Option<usize>, Vec3),
        who: Share,
    ) {
        if let Some(cue) = sounds.cue_of(of, kind) {
            self.start(sounds, frame, (of, kind, cue), place, who, None);
        }
    }

    fn voice_id(&mut self) -> u32 {
        self.next_voice = self.next_voice % VOICE_WRAP + 1;
        self.next_voice
    }

    /// Plays every layer of `cue` for `unit` at `at`; a charge (`left`
    /// seconds of its cast to go) joins its sounds where they end with it.
    fn start(
        &mut self,
        sounds: &Sounds,
        frame: &Frame,
        (of, kind, cue): (Of, Kind, &Cue),
        (unit, at): (Option<usize>, Vec3),
        who: Share,
        left: Option<f32>,
    ) -> Started {
        let (distance, pan) = placed(sounds, frame, at, cue.near, cue.far);
        if distance * who.gain < INAUDIBLE {
            return Started::Inaudible;
        }
        let importance = cue.priority + who.priority;
        if !self.make_room(sounds, (of, kind), cue, importance) {
            return Started::Refused;
        }
        self.next_group += 1;
        let group = self.next_group;
        for layer in &cue.layers {
            let sound = self.variation(&layer.sounds, layer.slot);
            let speed = 1.0 + self.jitter() * layer.pitch;
            let volume = 10f32.powf(self.jitter() * layer.volume_db / 20.0);
            let gain = layer.gain * who.gain * volume;
            let length = sounds.lengths[usize::from(sound)];
            let offset = left.map_or(0.0, |left| (length - left).max(0.0));
            let id = self.voice_id();
            let sent = (gain * distance, pan);
            let fade = if offset > 0.0 {
                sounds.fades.start
            } else {
                0.0
            };
            let starts = self.clock + f64::from(layer.delay);
            self.voices.push(Voice {
                id,
                group,
                sound,
                of,
                kind,
                unit,
                at,
                near: cue.near,
                far: cue.far,
                importance,
                gain,
                sent,
                starts,
                ends: starts + f64::from((length - offset) / speed),
                offset,
            });
            self.command([
                START,
                id as f32,
                f32::from(sound),
                layer.delay,
                offset,
                sent.0,
                sent.1,
                speed,
                fade,
            ]);
        }
        Started::Playing(group)
    }

    /// A sound of `choices` other than the layer's last, when there is one.
    fn variation(&mut self, choices: &[u16], slot: usize) -> u16 {
        let last = self.last[slot].and_then(|last| choices.iter().position(|&c| c == last));
        let roll = (self.jitter() + 1.0) * 0.5;
        let pick = match last {
            Some(last) if choices.len() > 1 => {
                let others = choices.len() - 1;
                let step = ((roll * others as f32) as usize).min(others - 1);
                (last + 1 + step) % choices.len()
            }
            _ => ((roll * choices.len() as f32) as usize).min(choices.len() - 1),
        };
        self.last[slot] = Some(choices[pick]);
        choices[pick]
    }

    /// Room for one more play of `cue`, stopping less (or no more)
    /// important ones; false when what plays matters more.
    fn make_room(
        &mut self,
        sounds: &Sounds,
        cue_of: (Of, Kind),
        cue: &Cue,
        importance: i32,
    ) -> bool {
        let same = |voice: &Voice| (voice.of, voice.kind) == cue_of;
        // Plays of this cue: their first layers.
        let mut plays = 0;
        for (i, voice) in self.voices.iter().enumerate() {
            if same(voice) && !self.voices[..i].iter().any(|v| v.group == voice.group) {
                plays += 1;
            }
        }
        if plays >= cue.voices {
            let Some(weakest) = self.weakest(same).filter(|w| w.importance <= importance) else {
                return false;
            };
            self.steal(sounds, weakest.group);
        }
        let limit = sounds.limits.voices;
        let held = self
            .voices
            .iter()
            .filter(|voice| voice.importance > importance)
            .count();
        if held + cue.layers.len() > limit {
            return false;
        }
        while self.voices.len() + cue.layers.len() > limit {
            let Some(weakest) = self.weakest(|_| true) else {
                return false;
            };
            self.steal(sounds, weakest.group);
        }
        true
    }

    /// The least important voice `of` those playing, then the quietest,
    /// then the oldest.
    fn weakest(&self, of: impl Fn(&Voice) -> bool) -> Option<Voice> {
        self.voices
            .iter()
            .filter(|voice| of(voice))
            .min_by(|a, b| {
                a.importance
                    .cmp(&b.importance)
                    .then(a.sent.0.total_cmp(&b.sent.0))
                    .then(a.group.cmp(&b.group))
            })
            .copied()
    }

    fn steal(&mut self, sounds: &Sounds, group: u32) {
        self.stop_where(sounds.fades.steal, |voice| voice.group == group);
        for lasting in &mut self.lasting {
            if lasting.play == Play::Playing(group) {
                lasting.play = Play::Refused;
            }
        }
    }

    /// Moves what plays as the camera and the units move.
    fn place(&mut self, sounds: &Sounds, frame: &Frame) {
        self.since_placed += frame.dt;
        if self.since_placed < PLACE_EVERY {
            return;
        }
        self.since_placed = 0.0;
        for i in 0..self.voices.len() {
            let voice = self.voices[i];
            let (distance, pan) = placed(sounds, frame, voice.at, voice.near, voice.far);
            let now = (voice.gain * distance, pan);
            if (now.0 - voice.sent.0).abs() < PLACE_STEP
                && (now.1 - voice.sent.1).abs() < PLACE_STEP
            {
                continue;
            }
            self.voices[i].sent = now;
            self.command([PLACE, voice.id as f32, now.0, now.1]);
        }
    }

    #[cfg(test)]
    pub(super) fn playing(&self) -> usize {
        self.voices.len()
    }
}
