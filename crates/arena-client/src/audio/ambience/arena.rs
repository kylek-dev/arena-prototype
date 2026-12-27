//! The weather and the bell of an arena map with a scene of its own: loops
//! that never stop, far thunder now and then, and a toll by the match's own
//! ticks. The same all over the floor, whoever stands where: it tells a
//! player nothing. No steps: those could give a hidden player away.
use std::collections::BTreeMap;

use serde::Deserialize;

use super::{Ambience, STEP, factor};
use crate::arena_scene::{Scene, flood::TOLL_EVERY};

/// Ticks between two frames past which the time between is not made up for,
/// and a clock gone back this far is another round's.
const JUMP: u64 = 2 * arena_sim::TICKS_PER_SECOND;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ArenaFile {
    beds: Vec<BedFile>,
    thunder: ThunderFile,
    toll: BedFile,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BedFile {
    sound: String,
    level_db: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ThunderFile {
    sounds: Vec<String>,
    level_db: f32,
    every: [f32; 2],
    pan: f32,
    pitch: f32,
    softer_db: f32,
}

/// One map's sounds, checked and numbered: each a sound and its gain.
pub(super) struct Arena {
    map: String,
    beds: Vec<(u16, f32)>,
    toll: (u16, f32),
    thunder: Vec<u16>,
    thunder_gain: f32,
    every: [f32; 2],
    pan: f32,
    pitch: f32,
    softer_db: f32,
}

impl Arena {
    /// `find` numbers a sound that loops or does not, `gain` turns a level
    /// into a gain.
    pub(super) fn read(
        files: &BTreeMap<String, ArenaFile>,
        find: impl Fn(&str, bool) -> Result<u16, String>,
        gain: impl Fn(f32) -> f32,
    ) -> Result<Vec<Self>, String> {
        let arena = |(map, file): (&String, &ArenaFile)| {
            if Scene::of(map).is_none() {
                return Err(format!("arenas: {map} has no scene"));
            }
            let thunder = &file.thunder;
            if thunder.sounds.is_empty()
                || !(1.0..=thunder.every[1]).contains(&thunder.every[0])
                || !(0.0..=1.0).contains(&thunder.pan)
                || !(0.0..0.5).contains(&thunder.pitch)
            {
                return Err(format!("arenas: {map}'s thunder is out of range"));
            }
            let sounds = thunder.sounds.iter().map(|name| find(name, false));
            let beds = file
                .beds
                .iter()
                .map(|bed| Ok((find(&bed.sound, true)?, gain(bed.level_db))));
            Ok(Self {
                map: map.clone(),
                beds: beds.collect::<Result<_, String>>()?,
                toll: (find(&file.toll.sound, false)?, gain(file.toll.level_db)),
                thunder: sounds.collect::<Result<_, _>>()?,
                thunder_gain: gain(thunder.level_db),
                every: thunder.every,
                pan: thunder.pan,
                pitch: thunder.pitch,
                softer_db: thunder.softer_db,
            })
        };
        files.iter().map(arena).collect()
    }

    /// Whether this is what `scene` sounds like.
    pub(super) fn is(&self, scene: &'static Scene) -> bool {
        Scene::of(&self.map).is_some_and(|mine| std::ptr::eq(mine, scene))
    }

    /// Every sound it uses.
    pub(super) fn sounds(&self) -> impl Iterator<Item = u16> + '_ {
        let beds = self.beds.iter().map(|bed| bed.0);
        beds.chain(self.thunder.iter().copied())
            .chain([self.toll.0])
    }
}

/// Where an arena's sounds have got to, from one silence to the next.
#[derive(Default)]
pub(super) struct Going {
    /// Seconds until it thunders.
    thunder: Option<f32>,
    /// The last frame's tick, and how many tolls that is into the match.
    toll: Option<(u64, u64)>,
}

impl Going {
    /// Whether the bell tolls in this frame. A clock that steps back a little
    /// (prediction) does not ring it again.
    fn tolls(&mut self, tick: u64) -> bool {
        let now = tick / TOLL_EVERY;
        let (last, tolled) = match self.toll {
            Some((last, tolled)) if tick + JUMP >= last => (last, tolled),
            _ => (tick, now),
        };
        self.toll = Some((tick, now.max(tolled)));
        now > tolled && tick - last <= JUMP
    }
}

impl Ambience {
    /// A frame of `scene`, `tick` ticks into its match.
    pub(super) fn storm(&mut self, scene: &'static Scene, dt: f32, tick: u64) -> &[f32] {
        self.commands.clear();
        let data = self.data;
        let Some(arena) = data.arenas.iter().find(|arena| arena.is(scene)) else {
            return &self.commands;
        };
        if !std::mem::replace(&mut self.sounds, true) {
            for &(sound, gain) in &arena.beds {
                let voice = self.start(sound, None, (gain, 0.0));
                self.voices.push(voice);
            }
        }
        let wait = match self.going.thunder {
            Some(wait) => wait - dt,
            None => self.within(arena.every),
        };
        self.going.thunder = Some(wait);
        if wait <= 0.0 {
            self.going.thunder = Some(self.within(arena.every));
            let sound = self.step_of(&arena.thunder);
            let gain = arena.thunder_gain * factor(-arena.softer_db * self.roll());
            let side = (self.roll() * 2.0 - 1.0) * arena.pan;
            let speed = 1.0 + (self.roll() * 2.0 - 1.0) * arena.pitch;
            self.command([STEP, 0.0, f32::from(sound), gain, side, speed, 0.0]);
        }
        if self.going.tolls(tick) {
            let (sound, gain) = arena.toll;
            self.command([STEP, 0.0, f32::from(sound), gain, 0.0, 1.0, 0.0]);
        }
        &self.commands
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Data, LOOP, SILENCE, SIZE};
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn cathedral() -> &'static Scene {
        Scene::of("drowned-cathedral").unwrap()
    }

    fn count(commands: &[f32], which: f32, sound: Option<u16>) -> usize {
        let is = |c: &&[f32]| c[0] == which && sound.is_none_or(|sound| c[2] == f32::from(sound));
        commands.chunks(SIZE).filter(is).count()
    }

    #[test]
    fn a_fight_hears_weather_and_never_a_step() {
        let data = Data::embedded();
        let arena = &data.arenas[0];
        assert!(arena.is(cathedral()));
        let mut heard = Vec::new();
        let mut ambience = Ambience::new(data);
        // Ten minutes.
        for frame in 0..36_000u64 {
            heard.extend_from_slice(ambience.storm(cathedral(), DT, frame / 2));
        }
        assert_eq!(count(&heard, LOOP, None), arena.beds.len());
        assert_eq!(
            count(&heard, STEP, Some(arena.toll.0)),
            (17_999 / TOLL_EVERY) as usize
        );
        let thunder: usize = arena
            .thunder
            .iter()
            .map(|&sound| count(&heard, STEP, Some(sound)))
            .sum();
        assert!((4..=12).contains(&thunder), "{thunder}");
        for sound in heard.chunks(SIZE).map(|c| c[2] as u16) {
            assert!(arena.sounds().any(|own| own == sound));
            assert!(!data.surfaces.iter().flatten().any(|&step| step == sound));
        }
    }

    #[test]
    fn everyone_hears_the_toll_on_the_same_tick() {
        let toll = Data::embedded().arenas[0].toll.0;
        // Whatever the frame rate, and whenever they came.
        for (from, step) in [(0, 1), (1000, 3), (TOLL_EVERY - 30, 7)] {
            let mut ambience = Ambience::new(Data::embedded());
            let mut rung = Vec::new();
            let mut tick = from;
            while tick < 2 * TOLL_EVERY + 100 {
                let commands = ambience.storm(cathedral(), DT, tick);
                if count(commands, STEP, Some(toll)) > 0 {
                    rung.push(tick);
                }
                tick += step;
            }
            assert_eq!(rung.len(), 2, "from {from}");
            for (tick, due) in rung.into_iter().zip([TOLL_EVERY, 2 * TOLL_EVERY]) {
                assert!((due..due + step).contains(&tick));
            }
        }
    }

    #[test]
    fn a_clock_that_jumps_or_steps_back_rings_nothing_twice() {
        let mut going = Going::default();
        assert!(!going.tolls(0), "not as the match begins");
        assert!(!going.tolls(TOLL_EVERY + 5), "nor for time that was missed");
        let mut going = Going::default();
        let ticks = [2, 1, 0, 1, 2].map(|k| TOLL_EVERY - 1 + k);
        assert!(!going.tolls(TOLL_EVERY - 1));
        let rung = ticks.map(|tick| going.tolls(tick));
        assert_eq!(rung, [true, false, false, false, false]);
        // The next round has its own.
        assert!(!going.tolls(10));
        assert!(!going.tolls(TOLL_EVERY - 1));
        assert!(going.tolls(TOLL_EVERY));
    }

    #[test]
    fn it_is_quieter_than_the_quietest_spell() {
        // Measured (ambience.toml): the quietest cue is at -47 for one's own
        // and -50 for another's, close by. Rain and water swell a little
        // over their levels, so there is room.
        let data = Data::embedded();
        let arena = &data.arenas[0];
        let most = factor(-53.0 - data.file.stored_db);
        let beds = arena.beds.iter().map(|bed| bed.1);
        for gain in beds.chain([arena.thunder_gain]) {
            assert!(gain < most);
        }
        // The bell is to be heard (the user, 2026-12-27), but over no cue of
        // one's own.
        assert!(arena.toll.1 <= factor(-47.0 - data.file.stored_db) * 1.001);
    }

    #[test]
    fn it_ends_with_the_map() {
        let mut ambience = Ambience::new(Data::embedded());
        ambience.storm(cathedral(), DT, 5);
        assert_eq!(count(ambience.silence(), SILENCE, None), 1);
        assert!(ambience.silence().is_empty());
        let again = ambience.storm(cathedral(), DT, 9);
        assert_eq!(count(again, LOOP, None), 2);
    }
}
