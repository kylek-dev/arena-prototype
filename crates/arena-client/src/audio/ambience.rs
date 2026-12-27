//! The hub's own sounds (ADR 0199): the wind, loops at the things that make
//! them, and steps. `assets/data/ambience.toml` says what sounds and where;
//! [`Ambience`] decides what plays, and the page plays it on a volume of its
//! own (web/src/runtime/ambience.ts).
//!
//! Steps are heard in the hub only: whether they may be in a fight is a
//! question of the rules (stealth). A body the viewer is not shown is not
//! heard here either (ADR 0112). An arena map with a scene has its weather
//! ([`arena`]).
mod arena;

use std::collections::BTreeMap;
use std::sync::OnceLock;

use bevy::prelude::*;
use serde::Deserialize;

use super::mixer::heard;
use crate::arena_scene::{Front, Scene};
use crate::character::CharacterModel;
use crate::character_animation::{Clip, Controller, Legs};
use crate::{FighterVisual, Orbit, Practice, hub::Hub, startup};

const EMBEDDED: &str = include_str!("../../../../assets/data/ambience.toml");
const PATH: &str = "assets/data/ambience.toml";
const TOWN_JSON: &str = include_str!("../../../../assets/hub/town.json");

/// The commands for the page (web/src/domain/ambience.ts), so many numbers
/// each: which, the voice, the sound, its gain, its side, how far into the
/// loop it starts (0 to 1) or how fast the step is, and the fade (s).
const SIZE: usize = 7;
const LOOP: f32 = 1.0;
const PLACE: f32 = 2.0;
const STOP: f32 = 3.0;
const STEP: f32 = 4.0;
const SILENCE: f32 = 5.0;

/// How often what plays is placed again (s), and the least change told.
const PLACE_EVERY: f32 = 0.1;
const PLACE_STEP: f32 = 0.0002;
/// How much nearer (m) another thing must be to take a playing one's voice.
const KEEPS: f32 = 1.5;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    stored_db: f32,
    loop_pad_ms: f32,
    sounds: toml::Table,
    limits: Limits,
    fades: Fades,
    loading: Loading,
    wind: WindFile,
    emitters: Vec<EmitterFile>,
    steps: StepsFile,
    arenas: BTreeMap<String, arena::ArenaFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SoundFile {
    length_ms: f32,
    #[serde(default, rename = "loop")]
    looped: bool,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Limits {
    loops: usize,
    steps: usize,
    players: usize,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Fades {
    start_ms: f32,
    stop_ms: f32,
    world_ms: f32,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Loading {
    settle_ms: f32,
    pause_ms: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WindFile {
    bed: String,
    bed_db: f32,
    gust: String,
    gust_db: f32,
    calm: [f32; 2],
    rise: [f32; 2],
    hold: [f32; 2],
    fall: [f32; 2],
    strength: [f32; 2],
    pan: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EmitterFile {
    sound: String,
    names: Vec<String>,
    #[serde(default)]
    offset: [f32; 3],
    level_db: f32,
    near: f32,
    far: f32,
    voices: usize,
    #[serde(default)]
    wind: f32,
    #[serde(default)]
    shelter: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StepsFile {
    own_db: f32,
    others_db: f32,
    near: f32,
    far: f32,
    pitch: f32,
    volume_db: f32,
    slow_db: f32,
    full_speed: f32,
    land_db: f32,
    land_speed: f32,
    forward: [f32; 2],
    side: [f32; 2],
    backward: [f32; 2],
    surfaces: BTreeMap<String, Vec<String>>,
    ground: GroundFile,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GroundFile {
    floor: String,
    areas: BTreeMap<String, String>,
}

struct Kind {
    sound: u16,
    names: Vec<String>,
    offset: Vec3,
    gain: f32,
    near: f32,
    far: f32,
    voices: usize,
    wind: f32,
    shelter: f32,
}

/// The data, checked and numbered.
struct Data {
    file: File,
    /// By number: the name, its length (s) and whether it loops.
    sounds: Vec<(String, f32, bool)>,
    bed: (u16, f32),
    gust: (u16, f32),
    kinds: Vec<Kind>,
    /// The steps of each surface, and which one is underfoot where: the
    /// first of `areas` ([min x, min z, max x, max z]) that holds a place.
    surfaces: Vec<Vec<u16>>,
    floor: usize,
    areas: Vec<([f32; 4], usize)>,
    arenas: Vec<arena::Arena>,
}

fn factor(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

impl Data {
    fn embedded() -> &'static Self {
        static DATA: OnceLock<Data> = OnceLock::new();
        DATA.get_or_init(|| {
            Self::parse(EMBEDDED, TOWN_JSON).unwrap_or_else(|why| panic!("{PATH}: {why}"))
        })
    }

    fn parse(text: &str, town: &str) -> Result<Self, String> {
        let file: File = toml::from_str(text).map_err(|error| error.to_string())?;
        let mut sounds = Vec::new();
        for (name, sound) in &file.sounds {
            let sound: SoundFile = sound
                .clone()
                .try_into()
                .map_err(|error| format!("{name}: {error}"))?;
            let longest = 2.0 * file.loop_pad_ms;
            if sound.length_ms <= if sound.looped { longest } else { 0.0 } {
                return Err(format!("{name}: length_ms is too short"));
            }
            sounds.push((name.clone(), sound.length_ms / 1000.0, sound.looped));
        }
        let find = |name: &str, looped: bool| {
            sounds
                .iter()
                .position(|sound| sound.0 == name && sound.2 == looped)
                .map(|i| i as u16)
                .ok_or(format!("{name} is not one of [sounds], loop = {looped}"))
        };
        let gain = |db: f32| factor(db - file.stored_db);
        let wind = &file.wind;
        for [least, most] in [wind.calm, wind.rise, wind.hold, wind.fall, wind.strength] {
            if !(0.0..=most).contains(&least) {
                return Err("wind: a range is [least, most]".into());
            }
        }
        let steps = &file.steps;
        for (near, far) in file
            .emitters
            .iter()
            .map(|emitter| (emitter.near, emitter.far))
            .chain([(steps.near, steps.far)])
        {
            if !(0.0..far).contains(&near) {
                return Err("near is less than far".into());
            }
        }
        let share = |value: f32| (0.0..=1.0).contains(&value);
        if ![steps.forward, steps.side, steps.backward]
            .iter()
            .flatten()
            .all(|&at| share(at))
            || !file
                .emitters
                .iter()
                .all(|emitter| share(emitter.wind) && share(emitter.shelter))
            || !share(wind.pan)
        {
            return Err("a share is between 0 and 1".into());
        }
        let kinds = file
            .emitters
            .iter()
            .map(|emitter| {
                Ok(Kind {
                    sound: find(&emitter.sound, true)?,
                    names: emitter.names.clone(),
                    offset: emitter.offset.into(),
                    gain: gain(emitter.level_db),
                    near: emitter.near,
                    far: emitter.far,
                    voices: emitter.voices,
                    wind: emitter.wind,
                    shelter: emitter.shelter,
                })
            })
            .collect::<Result<_, String>>()?;
        let mut surfaces = Vec::new();
        for names in steps.surfaces.values() {
            if names.is_empty() {
                return Err("a surface has steps".into());
            }
            surfaces.push(
                names
                    .iter()
                    .map(|name| find(name, false))
                    .collect::<Result<Vec<_>, _>>()?,
            );
        }
        let surface = |name: &String| {
            steps
                .surfaces
                .keys()
                .position(|key| key == name)
                .ok_or(format!("no surface {name}"))
        };
        for name in steps.ground.areas.values() {
            surface(name)?;
        }
        // Areas the town does not have (any more) are no fault here.
        let town: serde_json::Value =
            serde_json::from_str(town).map_err(|error| format!("town.json: {error}"))?;
        let mut areas = Vec::new();
        for area in town["areas"].as_array().into_iter().flatten() {
            let named = area["name"]
                .as_str()
                .and_then(|name| steps.ground.areas.get(name));
            if let Some(name) = named {
                let rect: [f32; 4] = serde_json::from_value(area["rect"].clone())
                    .map_err(|error| format!("town.json: {error}"))?;
                areas.push((rect, surface(name)?));
            }
        }
        Ok(Self {
            bed: (find(&wind.bed, true)?, gain(wind.bed_db)),
            gust: (find(&wind.gust, true)?, gain(wind.gust_db)),
            kinds,
            surfaces,
            floor: surface(&steps.ground.floor)?,
            areas,
            arenas: arena::Arena::read(&file.arenas, find, gain)?,
            sounds,
            file,
        })
    }

    /// The sounds of each place, by number: the hub's, then each arena's.
    /// The page readies a place's when it is first asked for one of them.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    fn places(&self) -> Vec<Vec<u16>> {
        let arenas: Vec<Vec<u16>> = self.arenas.iter().map(|a| a.sounds().collect()).collect();
        let hub = (0..self.sounds.len() as u16)
            .filter(|sound| !arenas.iter().flatten().any(|other| other == sound))
            .collect();
        std::iter::once(hub).chain(arenas).collect()
    }

    /// What the page is told once.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    fn setup_json(&self) -> String {
        serde_json::json!({
            "sounds": self.sounds.iter().map(|sound| &sound.0).collect::<Vec<_>>(),
            "places": self.places(),
            "loopPadMs": self.file.loop_pad_ms,
            "loading": {
                "settleMs": self.file.loading.settle_ms,
                "pauseMs": self.file.loading.pause_ms,
            },
        })
        .to_string()
    }

    /// The kind of emitter a thing called `name` is.
    fn kind(&self, name: &str) -> Option<usize> {
        let fits = |wanted: &String| match wanted.strip_suffix('*') {
            Some(start) => name.starts_with(start),
            None => name == wanted,
        };
        self.kinds
            .iter()
            .position(|kind| kind.names.iter().any(fits))
    }

    fn underfoot(&self, at: Vec3) -> &[u16] {
        let surface = self
            .areas
            .iter()
            .find(|([x0, z0, x1, z1], _)| {
                (*x0..=*x1).contains(&at.x) && (*z0..=*z1).contains(&at.z)
            })
            .map_or(self.floor, |area| area.1);
        &self.surfaces[surface]
    }
}

/// A thing that sounds: which of the data's emitters.
#[derive(Component)]
struct Emitter(usize);

/// A body that is seen: its feet, and what its legs do.
#[derive(Clone, Copy, Debug)]
struct Body {
    actor: usize,
    at: Vec3,
    airborne: bool,
    gait: Option<(Clip, f32)>,
}

/// What is there this frame.
#[derive(Default)]
struct Frame {
    dt: f32,
    ear: Vec3,
    /// The camera's place and its right.
    eye: (Vec3, Vec3),
    /// Each thing's own number, its kind and its place.
    things: Vec<(u64, usize, Vec3)>,
    bodies: Vec<Body>,
}

struct Voice {
    id: u32,
    /// The thing it is at; `None` for the wind's.
    thing: Option<(u64, usize)>,
    sent: (f32, f32),
}

/// The wind: calm, then a gust that rises, holds and falls.
struct Gusts {
    /// Seconds into this calm and gust, and how long each part of it is.
    since: f32,
    parts: [f32; 4],
    strength: f32,
}

impl Gusts {
    fn level(&self) -> f32 {
        let [calm, rise, hold, fall] = self.parts;
        let t = self.since - calm;
        let share = if t < rise {
            t / rise.max(0.01)
        } else {
            1.0 - (t - rise - hold) / fall.max(0.01)
        };
        let share = share.clamp(0.0, 1.0);
        self.strength * share * share * (3.0 - 2.0 * share)
    }
}

#[derive(Clone, Copy)]
struct Walk {
    at: Vec3,
    airborne: bool,
    gait: Option<(Clip, f32)>,
}

/// What plays of the hub, or of an arena's weather.
struct Ambience {
    data: &'static Data,
    /// Whether anything was started since the last silence.
    sounds: bool,
    voices: Vec<Voice>,
    wind: [Option<Voice>; 2],
    gusts: Gusts,
    walks: BTreeMap<usize, Walk>,
    /// When each step that sounds is over, by `clock`.
    steps: Vec<f64>,
    clock: f64,
    last_step: Option<u16>,
    since_placed: f32,
    next: u32,
    random: u32,
    commands: Vec<f32>,
    going: arena::Going,
}

impl Ambience {
    fn new(data: &'static Data) -> Self {
        Self {
            data,
            sounds: false,
            voices: Vec::new(),
            wind: [None, None],
            gusts: Gusts {
                since: 0.0,
                parts: [4.0, 3.0, 1.0, 5.0],
                strength: 0.7,
            },
            walks: BTreeMap::new(),
            steps: Vec::new(),
            clock: 0.0,
            last_step: None,
            since_placed: 0.0,
            next: 0,
            random: 0x9e37_79b9,
            commands: Vec::new(),
            going: arena::Going::default(),
        }
    }

    /// In [0, 1): decoration only.
    fn roll(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        (self.random >> 8) as f32 / (1u32 << 24) as f32
    }

    fn within(&mut self, [least, most]: [f32; 2]) -> f32 {
        least + (most - least) * self.roll()
    }

    fn command(&mut self, numbers: [f32; SIZE]) {
        self.commands.extend(numbers);
    }

    /// Ends it all: the place is gone, or behind a loading screen.
    fn silence(&mut self) -> &[f32] {
        self.commands.clear();
        if std::mem::take(&mut self.sounds) {
            let fade = self.data.file.fades.world_ms / 1000.0;
            self.command([SILENCE, 0.0, 0.0, 0.0, 0.0, 0.0, fade]);
        }
        self.voices.clear();
        self.wind = [None, None];
        self.walks.clear();
        self.steps.clear();
        self.going = arena::Going::default();
        &self.commands
    }

    fn advance(&mut self, frame: &Frame) -> &[f32] {
        self.commands.clear();
        self.clock += f64::from(frame.dt);
        self.gust(frame.dt);
        self.since_placed += frame.dt;
        if !self.sounds || self.since_placed >= PLACE_EVERY {
            self.since_placed = 0.0;
            self.sounds = true;
            self.place(frame);
        }
        self.walk(frame);
        &self.commands
    }

    fn gust(&mut self, dt: f32) {
        self.gusts.since += dt;
        if self.gusts.since > self.gusts.parts.iter().sum() {
            let wind = &self.data.file.wind;
            self.gusts = Gusts {
                since: 0.0,
                parts: [wind.calm, wind.rise, wind.hold, wind.fall].map(|range| self.within(range)),
                strength: self.within(wind.strength),
            };
        }
    }

    fn start(&mut self, sound: u16, thing: Option<(u64, usize)>, sent: (f32, f32)) -> Voice {
        self.next = self.next % 0x00ff_ffff + 1;
        let (id, into) = (self.next, self.roll());
        let fade = self.data.file.fades.start_ms / 1000.0;
        self.command([
            LOOP,
            id as f32,
            f32::from(sound),
            sent.0,
            sent.1,
            into,
            fade,
        ]);
        Voice { id, thing, sent }
    }

    fn put(&mut self, voice: &mut Voice, now: (f32, f32)) {
        if (now.0 - voice.sent.0).abs() < PLACE_STEP && (now.1 - voice.sent.1).abs() < 0.02 {
            return;
        }
        voice.sent = now;
        self.command([PLACE, voice.id as f32, 0.0, now.0, now.1, 0.0, 0.0]);
    }

    /// Starts, stops and places the loops: of each kind its nearest things.
    fn place(&mut self, frame: &Frame) {
        let data = self.data;
        let gust = self.gusts.level();
        let mut open = 1.0f32;
        let mut wanted: Vec<(u64, usize, f32, (f32, f32))> = Vec::new();
        for (number, kind) in data.kinds.iter().enumerate() {
            let mut near: Vec<_> = frame
                .things
                .iter()
                .filter(|thing| thing.1 == number)
                .filter_map(|&(thing, _, at)| {
                    let (level, side) = heard(frame.ear, frame.eye, at, kind.near, kind.far);
                    let plays = self.voices.iter().any(|v| v.thing == Some((thing, number)));
                    let away = at.distance(frame.ear) - if plays { KEEPS } else { 0.0 };
                    (level > 0.0).then_some((thing, away, level, side))
                })
                .collect();
            near.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
            if let Some(nearest) = near.first() {
                open *= 1.0 - kind.shelter * nearest.2;
            }
            let share = 1.0 - kind.wind + kind.wind * gust;
            wanted.extend(
                near.iter()
                    .take(kind.voices)
                    .map(|&(thing, away, level, side)| {
                        let gain = kind.gain * level * share;
                        (thing, number, away, (gain, side * data.file.wind.pan))
                    }),
            );
        }
        // The furthest go first when there are too many.
        wanted.sort_by(|a, b| a.2.total_cmp(&b.2).then(a.0.cmp(&b.0)));
        wanted.truncate(data.file.limits.loops.saturating_sub(2));
        let stop = data.file.fades.stop_ms / 1000.0;
        for mut voice in std::mem::take(&mut self.voices) {
            let still = wanted.iter().position(|w| voice.thing == Some((w.0, w.1)));
            if let Some(i) = still {
                let now = wanted.swap_remove(i).3;
                self.put(&mut voice, now);
                self.voices.push(voice);
            } else {
                self.command([STOP, voice.id as f32, 0.0, 0.0, 0.0, 0.0, stop]);
            }
        }
        for (thing, number, _, sent) in wanted {
            let voice = self.start(data.kinds[number].sound, Some((thing, number)), sent);
            self.voices.push(voice);
        }
        let layers = [
            (data.bed.0, data.bed.1 * (0.75 + 0.25 * gust)),
            (data.gust.0, data.gust.1 * gust),
        ];
        for (i, (sound, gain)) in layers.into_iter().enumerate() {
            let now = (gain * open, 0.0);
            let mut voice = match self.wind[i].take() {
                Some(voice) => voice,
                None => self.start(sound, None, now),
            };
            self.put(&mut voice, now);
            self.wind[i] = Some(voice);
        }
    }

    /// The steps whose feet came down in this frame.
    fn walk(&mut self, frame: &Frame) {
        let data = self.data;
        let steps = &data.file.steps;
        self.steps.retain(|over| *over > self.clock);
        let mut others: Vec<_> = frame.bodies.iter().filter(|body| body.actor != 0).collect();
        others.sort_by(|a, b| {
            let away = |body: &Body| body.at.distance_squared(frame.ear);
            away(a).total_cmp(&away(b)).then(a.actor.cmp(&b.actor))
        });
        let audible: Vec<usize> = others
            .iter()
            .take(data.file.limits.players)
            .map(|body| body.actor)
            .chain([0])
            .collect();
        let mut walks = BTreeMap::new();
        for body in &frame.bodies {
            let now = Walk {
                at: body.at,
                airborne: body.airborne,
                gait: body.gait,
            };
            walks.insert(body.actor, now);
            let Some(last) = self.walks.get(&body.actor).copied() else {
                continue;
            };
            let moved = (body.at - last.at).with_y(0.0).length();
            if moved > 3.0 || !audible.contains(&body.actor) {
                continue;
            }
            let landed = last.airborne && !body.airborne;
            if !landed && !(contact(steps, last, now) && !body.airborne) {
                continue;
            }
            let level = if body.actor == 0 {
                steps.own_db
            } else {
                steps.others_db
            };
            let brisk = (moved / frame.dt.max(0.001) / steps.full_speed).clamp(0.0, 1.0);
            let more = if landed {
                steps.land_db
            } else {
                steps.slow_db * (1.0 - brisk)
            };
            let (loud, side) = heard(frame.ear, frame.eye, body.at, steps.near, steps.far);
            let loud = if body.actor == 0 { 1.0 } else { loud };
            let stray = (self.roll() * 2.0 - 1.0) * steps.volume_db;
            let gain = loud * factor(level + more + stray - data.file.stored_db);
            // The last voice is kept for the player's own feet.
            let room = data.file.limits.steps - usize::from(body.actor != 0);
            if loud < 0.01 || self.steps.len() >= room {
                continue;
            }
            let speed = 1.0 + (self.roll() * 2.0 - 1.0) * steps.pitch;
            let speed = speed * if landed { steps.land_speed } else { 1.0 };
            let sound = self.step_of(data.underfoot(body.at));
            let length = data.sounds[usize::from(sound)].1 / speed;
            self.steps.push(self.clock + f64::from(length));
            self.command([
                STEP,
                0.0,
                f32::from(sound),
                gain,
                side * data.file.wind.pan,
                speed,
                0.0,
            ]);
        }
        self.walks = walks;
    }

    /// One of `choices` other than the last step heard.
    fn step_of(&mut self, choices: &[u16]) -> u16 {
        let last = choices.iter().position(|c| Some(*c) == self.last_step);
        let count = choices.len();
        let pick = match last {
            Some(last) if count > 1 => {
                (last + 1 + (self.roll() * (count - 1) as f32) as usize) % count
            }
            _ => (self.roll() * count as f32) as usize,
        };
        self.last_step = Some(choices[pick]);
        choices[pick]
    }
}

/// Whether a foot came down between two frames of a body's legs, for what
/// else a step stirs (the rings in an arena's water).
pub(crate) fn footfall(last: &Legs, now: &Legs) -> bool {
    let walk = |legs: &Legs| Walk {
        at: Vec3::ZERO,
        airborne: legs.airborne,
        gait: legs.gait,
    };
    let steps = &Data::embedded().file.steps;
    !now.airborne && (last.airborne || contact(steps, walk(last), walk(now)))
}

/// Whether a foot came down between two frames of one gait.
fn contact(steps: &StepsFile, last: Walk, now: Walk) -> bool {
    let (Some((from, before)), Some((clip, after))) = (last.gait, now.gait) else {
        return false;
    };
    let feet = match clip {
        Clip::Forward => steps.forward,
        Clip::Left | Clip::Right => steps.side,
        Clip::Backward => steps.backward,
        _ => return false,
    };
    // A change of gait may take its time over (the forward and the side run
    // share one) or start another.
    let went = (after - before).rem_euclid(1.0);
    (from == clip || (from != Clip::Idle && went < 0.3))
        && feet
            .iter()
            .any(|foot| (foot - before).rem_euclid(1.0) < went)
}

pub(super) fn build(app: &mut App) {
    app.add_systems(
        PostUpdate,
        (bind, play).chain().after(crate::spell_vfx::draw),
    );
}

/// Finds the things that sound as they appear.
fn bind(mut commands: Commands, named: Query<(Entity, &Name), Added<Name>>) {
    for (entity, name) in &named {
        if let Some(kind) = Data::embedded().kind(name) {
            commands.entity(entity).insert(Emitter(kind));
        }
    }
}

struct Player {
    ambience: Ambience,
    frame: Frame,
    /// What was around at the last frame: the hub, a scene (by its address)
    /// or neither.
    around: (bool, Option<usize>),
}

impl FromWorld for Player {
    fn from_world(_: &mut World) -> Self {
        output::setup(Data::embedded());
        Self {
            ambience: Ambience::new(Data::embedded()),
            frame: Frame::default(),
            around: (false, None),
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn play(
    (hub, front): (Res<Hub>, Res<Front>),
    startup: Res<startup::State>,
    practice: Res<Practice>,
    orbit: Res<Orbit>,
    time: Res<Time<Real>>,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    things: Query<(Entity, &Emitter, &GlobalTransform)>,
    visuals: Query<(&FighterVisual, &GlobalTransform)>,
    model: Res<CharacterModel>,
    legs: Query<(&Controller, &AnimationPlayer)>,
    mut player: Local<Player>,
) {
    let Player {
        ambience,
        frame,
        around,
    } = &mut *player;
    let covered = startup.watching();
    let in_hub = hub.active() && !covered;
    let scene = front.0.filter(|_| !covered && !hub.active());
    // Another place: the last one's sounds go first.
    let now = (
        in_hub,
        scene.map(|scene| std::ptr::from_ref::<Scene>(scene).addr()),
    );
    if std::mem::replace(around, now) != now {
        output::play(ambience.silence());
    }
    if let Some(scene) = scene {
        let tick = practice.arena.tick();
        output::play(ambience.storm(scene, time.delta_secs(), tick));
        return;
    }
    let (true, Ok(camera)) = (in_hub, cameras.single()) else {
        output::play(ambience.silence());
        return;
    };
    frame.dt = time.delta_secs();
    frame.ear = orbit.focus;
    frame.eye = (camera.translation(), camera.right().into());
    frame.things.clear();
    frame
        .things
        .extend(things.iter().map(|(entity, emitter, at)| {
            let offset = ambience.data.kinds[emitter.0].offset;
            (entity.to_bits(), emitter.0, at.transform_point(offset))
        }));
    frame.bodies.clear();
    for (controller, player) in &legs {
        let legs = controller.legs(&model.nodes, player);
        let seen = practice.shows(legs.actor) && !practice.hidden(legs.actor);
        let place = visuals.iter().find(|(visual, _)| visual.0 == legs.actor);
        if let (true, Some((_, at))) = (seen, place) {
            frame.bodies.push(Body {
                actor: legs.actor,
                at: at.translation(),
                airborne: legs.airborne,
                gait: legs.gait,
            });
        }
    }
    output::play(ambience.advance(frame));
}

/// As `super::output`, for the page's ambience.
#[cfg(target_arch = "wasm32")]
mod output {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen(
        inline_js = "export function arena_ambience_setup(json) { globalThis.arenaShell?.onAmbienceSetup?.(JSON.parse(json)); } export function arena_ambience(commands) { globalThis.arenaShell?.onAmbience?.(commands); }"
    )]
    extern "C" {
        fn arena_ambience_setup(json: &str);
        /// A view of the engine's memory, read before it returns.
        fn arena_ambience(commands: &[f32]);
    }

    pub(super) fn setup(data: &super::Data) {
        arena_ambience_setup(&data.setup_json());
    }

    pub(super) fn play(commands: &[f32]) {
        if !commands.is_empty() {
            arena_ambience(commands);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod output {
    pub(super) fn setup(_: &super::Data) {}
    pub(super) fn play(_: &[f32]) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn number(name: &str) -> f32 {
        let sounds = &Data::embedded().sounds;
        sounds.iter().position(|sound| sound.0 == name).unwrap() as f32
    }

    fn kind(name: &str) -> usize {
        Data::embedded().kind(name).unwrap()
    }

    fn runs(actor: usize, x: f32, phase: f32) -> Body {
        Body {
            actor,
            at: Vec3::new(x, 0.0, 0.0),
            airborne: false,
            gait: Some((Clip::Forward, phase.fract())),
        }
    }

    fn frame(things: Vec<(u64, usize, Vec3)>, bodies: Vec<Body>) -> Frame {
        Frame {
            dt: DT,
            eye: (Vec3::new(0.0, 5.0, 8.0), Vec3::X),
            things,
            bodies,
            ..default()
        }
    }

    fn sent(commands: &[f32], which: f32) -> Vec<[f32; SIZE]> {
        commands
            .chunks(SIZE)
            .filter(|command| command[0] == which)
            .map(|command| command.try_into().unwrap())
            .collect()
    }

    #[test]
    fn the_data_holds_together() {
        let data = Data::embedded();
        // At least six steps on every surface, each its own.
        for surface in &data.surfaces {
            assert!(surface.len() >= 6);
            assert!((1..surface.len()).all(|i| !surface[..i].contains(&surface[i])));
        }
        // No two loops are of one length: they never come round together.
        let mut loops: Vec<_> = data.sounds.iter().filter(|s| s.2).map(|s| s.1).collect();
        loops.sort_by(f32::total_cmp);
        assert!(loops.windows(2).all(|pair| pair[1] - pair[0] > 0.5));
        assert!(loops[0] >= 15.0);
        let setup: serde_json::Value = serde_json::from_str(&data.setup_json()).unwrap();
        assert_eq!(
            setup["sounds"][number("ambience/wind") as usize],
            "ambience/wind"
        );
    }

    #[test]
    fn every_sound_is_of_one_place() {
        let data = Data::embedded();
        let mut all: Vec<_> = data.places().concat();
        all.sort_unstable();
        assert!(all.iter().copied().eq(0..data.sounds.len() as u16));
        let hub = &data.places()[0];
        assert!(
            data.surfaces
                .iter()
                .flatten()
                .all(|step| hub.contains(step))
        );
        assert!(hub.contains(&data.bed.0));
    }

    #[test]
    fn things_are_known_by_name() {
        let data = Data::embedded();
        assert_eq!(data.kind("fx-fire.001"), data.kind("fx-fire"));
        assert_ne!(data.kind("Hub fountain water"), data.kind("Hub maple-tree"));
        for other in ["fx-candle.003", "Hub fire", "Hub tree-bed", "pelvis"] {
            assert_eq!(data.kind(other), None, "{other}");
        }
    }

    #[test]
    fn the_nearest_of_a_kind_play_and_go_when_left() {
        let mut ambience = Ambience::new(Data::embedded());
        let fire = kind("fx-fire");
        let fires: Vec<_> = (0..8)
            .map(|i| (i, fire, Vec3::X * (2.0 + i as f32)))
            .collect();
        let started = sent(ambience.advance(&frame(fires.clone(), vec![])), LOOP);
        // Three fires, and the wind's two.
        assert_eq!(started.len(), 5);
        let burning: Vec<_> = started
            .iter()
            .filter(|c| c[2] == number("ambience/fire"))
            .collect();
        assert_eq!(burning.len(), Data::embedded().kinds[fire].voices);
        assert!(burning.windows(2).all(|pair| pair[0][3] > pair[1][3]));
        assert!(
            burning.iter().all(|c| c[4] > 0.0),
            "they stand to the right"
        );
        // Away from them all, they stop; the wind goes on.
        let mut far = frame(fires, vec![]);
        (far.ear, far.dt) = (Vec3::X * -40.0, 0.2);
        let commands = ambience.advance(&far).to_vec();
        assert_eq!(sent(&commands, STOP).len(), 3);
        assert_eq!(sent(&commands, LOOP).len(), 0);
    }

    #[test]
    fn never_more_loops_than_the_limit() {
        let data = Data::embedded();
        let mut ambience = Ambience::new(data);
        let things = (0..60)
            .map(|i| (i, i as usize % data.kinds.len(), Vec3::ZERO))
            .collect();
        let loops = sent(ambience.advance(&frame(things, vec![])), LOOP).len();
        assert_eq!(loops, data.file.limits.loops.min(loops));
        assert!(loops > 6);
    }

    #[test]
    fn gusts_come_and_go_and_the_church_keeps_them_out() {
        let mut ambience = Ambience::new(Data::embedded());
        let quiet = frame(vec![], vec![]);
        let mut levels = Vec::new();
        for _ in 0..60 * 120 {
            ambience.advance(&quiet);
            levels.push(ambience.wind[1].as_ref().unwrap().sent.0);
        }
        let most = levels.iter().copied().fold(0.0, f32::max);
        assert!(most > 0.3 * ambience.data.gust.1);
        assert!(levels.iter().filter(|level| **level < 0.05 * most).count() > 600);
        // Never a jump the ear would catch.
        assert!(levels.windows(2).all(|p| (p[1] - p[0]).abs() < 0.15 * most));

        let bed = |things| {
            let mut ambience = Ambience::new(Data::embedded());
            ambience.advance(&frame(things, vec![]));
            ambience.wind[0].as_ref().unwrap().sent.0
        };
        let church = vec![(1, kind("Hub black-minster"), Vec3::ZERO)];
        assert!(bed(church) < 0.5 * bed(vec![]));
    }

    #[test]
    fn feet_are_heard_as_they_come_down() {
        let mut ambience = Ambience::new(Data::embedded());
        let mut steps = Vec::new();
        // Four rounds of the gait: two steps each.
        for i in 0..=240 {
            let t = i as f32 / 60.0;
            let step = ambience.advance(&frame(vec![], vec![runs(0, t * 7.0, t)]));
            steps.extend(sent(step, STEP));
        }
        assert_eq!(steps.len(), 8);
        assert!(steps.windows(2).all(|pair| pair[0][2] != pair[1][2]));
        // Standing, none.
        for i in 240..480 {
            let t = i as f32 / 60.0;
            let mut body = runs(0, 0.0, t);
            body.gait = Some((Clip::Idle, t.fract()));
            let commands = ambience.advance(&frame(vec![], vec![body]));
            assert!(sent(commands, STEP).is_empty());
        }
    }

    #[test]
    fn a_landing_is_heard_once() {
        let mut ambience = Ambience::new(Data::embedded());
        let mut heard = 0;
        for i in 0..60 {
            let mut body = runs(0, 0.0, 0.5);
            (body.airborne, body.gait) = (i < 30, None);
            heard += sent(ambience.advance(&frame(vec![], vec![body])), STEP).len();
        }
        assert_eq!(heard, 1);
    }

    #[test]
    fn others_are_softer_and_only_the_nearest_are_heard() {
        let data = Data::embedded();
        let mut ambience = Ambience::new(data);
        let crowd = |phase| {
            let bodies = (0..12).map(|i| runs(i, i as f32 * 0.5, phase)).collect();
            frame(vec![], bodies)
        };
        ambience.advance(&crowd(0.40));
        let steps = sent(ambience.advance(&crowd(0.45)), STEP);
        assert_eq!(steps.len(), 1 + data.file.limits.players);
        assert!(steps[1..].iter().all(|step| step[3] < steps[0][3]));
    }

    #[test]
    fn dirt_is_where_the_town_says() {
        let town = r#"{"areas":[{"name":"yard","rect":[-38,-4,-18,14]},
                                {"name":"overlook","rect":[18,-2,33,14]}]}"#;
        let data = Data::parse(EMBEDDED, town).unwrap();
        let named = |x, z| {
            let step = data.underfoot(Vec3::new(x, 0.0, z))[0];
            data.sounds[usize::from(step)].0.clone()
        };
        assert_eq!(named(-20.0, 0.0), "ambience/dirt-1");
        assert_eq!(named(0.0, 0.0), "ambience/stone-1");
        assert_eq!(named(20.0, 0.0), "ambience/stone-1");
    }

    #[test]
    fn it_all_goes_with_the_hub_and_only_once() {
        let mut ambience = Ambience::new(Data::embedded());
        assert!(ambience.silence().is_empty(), "nothing ever played");
        ambience.advance(&frame(vec![], vec![runs(0, 0.0, 0.0)]));
        assert_eq!(sent(ambience.silence(), SILENCE).len(), 1);
        assert!(ambience.silence().is_empty());
        // Back in the hub it starts again.
        assert_eq!(
            sent(ambience.advance(&frame(vec![], vec![])), LOOP).len(),
            2
        );
    }
}
