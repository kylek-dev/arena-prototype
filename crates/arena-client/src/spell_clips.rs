//! Spells with a body performance of their own (ADR 0134): a charge, held
//! while the cast lasts, and a release that strikes as it completes.
//! Presentation only: which clip a spell asks for is its look's `clip`
//! (`assets/data/visuals.toml`), and when it plays follows the rules' own
//! casts and completions. `character_animation` drives the clips this picks.
use arena_sim::{TICKS_PER_SECOND, arena::ActiveCastState};

use crate::{armed_clips, character_animation::Clip, spell_vfx::registry::ClipName};

/// One performance and its authored times (s), as keyed in
/// `scripts/blender/cast_clip_keys.py`.
#[derive(Debug, PartialEq)]
pub(crate) struct SpellClip {
    pub name: ClipName,
    /// `None` for a strike that only instant spells and swings ask for.
    pub charge: Option<Clip>,
    pub release: Clip,
    /// The charge gathers until `hold.0`, then loops `hold` for any length:
    /// its two ends are the same pose.
    pub hold: (f32, f32),
    /// The release's strike pose: the projectile has just left the hand.
    pub strike: f32,
    /// The release has read by here: a caster who runs off, or casts
    /// again, leaves the recovery. One that plays over the gait
    /// (`armed_clips`) is not left for a run.
    pub free: f32,
    /// The release is back at Idle's first pose.
    pub length: f32,
}

pub(crate) const SPELL_CLIPS: [SpellClip; 11] = [
    SpellClip {
        name: ClipName::CastThrow,
        charge: Some(Clip::ThrowCharge),
        release: Clip::ThrowRelease,
        hold: (0.6, 1.8),
        strike: 0.067,
        free: 0.26,
        length: 0.7,
    },
    SpellClip {
        name: ClipName::CastHeavy,
        charge: Some(Clip::HeavyCharge),
        release: Clip::HeavyRelease,
        hold: (1.0, 2.6),
        strike: 0.067,
        free: 0.36,
        length: 1.15,
    },
    SpellClip {
        name: ClipName::CastCrush,
        charge: Some(Clip::CrushCharge),
        release: Clip::CrushRelease,
        hold: (0.45, 1.65),
        strike: 0.067,
        free: 0.32,
        length: 1.0,
    },
    strike(ClipName::DaggerRight, Clip::SlashRight, 0.56),
    strike(ClipName::DaggerLeft, Clip::SlashLeft, 0.56),
    strike(ClipName::DaggerBoth, Clip::SlashBoth, 0.62),
    strike(ClipName::DaggerFinisher, Clip::Finisher, 0.95),
    strike(ClipName::DaggerToss, Clip::Toss, 0.6),
    strike(ClipName::DaggerReel, Clip::Reel, 0.8),
    strike(ClipName::DaggerGuard, Clip::Guard, 0.9),
    SpellClip {
        charge: Some(Clip::CallCharge),
        hold: (0.4, 1.5),
        ..strike(ClipName::DaggerCall, Clip::CallRelease, 0.8)
    },
];

/// A dagger strike (`scripts/blender/dagger_clip_keys.py`): wound up on its
/// first frame.
const fn strike(name: ClipName, release: Clip, length: f32) -> SpellClip {
    SpellClip {
        name,
        charge: None,
        release,
        hold: (0.0, 0.0),
        strike: 0.067,
        free: 0.3,
        length,
    }
}

/// The performance `name` asks for; `None` for the shared strike and cast.
pub(crate) fn named(name: ClipName) -> Option<&'static SpellClip> {
    SPELL_CLIPS.iter().find(|clip| clip.name == name)
}

/// The share of a cast its charge may take to gather, so a hasted or late
/// one still reaches its hold before the release.
const GATHER_SHARE: f32 = 0.8;
/// A charge never gathers faster than this.
const FASTEST_GATHER: f32 = 2.5;

/// How fast a charge with `left` of `total` ticks to run gathers: as
/// authored, or just quickly enough to be held in time.
fn gather_speed(clip: &SpellClip, left: u32, total: u32) -> f32 {
    let budget = (left as f32 - (1.0 - GATHER_SHARE) * total as f32) / TICKS_PER_SECOND as f32;
    if budget <= 0.0 {
        FASTEST_GATHER
    } else {
        (clip.hold.0 / budget).clamp(1.0, FASTEST_GATHER)
    }
}

/// Where a charge at `time` goes on from: past its hold's end, the same
/// pose a loop earlier. `None` while it need not move.
pub(crate) fn held(clip: Clip, time: f32) -> Option<f32> {
    let (start, end) = SPELL_CLIPS
        .iter()
        .find(|spell| spell.charge == Some(clip))?
        .hold;
    (time >= end).then(|| start + (time - start).rem_euclid(end - start))
}

/// What a frame tells the performance.
pub(crate) struct Frame {
    pub dt: f32,
    /// The timed cast running and the clip its look asks for.
    pub cast: Option<(Option<ClipName>, ActiveCastState)>,
    /// The clip a look asked for this frame.
    pub asked: Option<ClipName>,
    /// Whether another gesture (a strike, a plain cast) starts this frame.
    pub other: bool,
    pub moving: bool,
}

/// The clip to play, at which speed, and whether it starts over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pose {
    pub clip: Clip,
    pub speed: f32,
    /// Where in the clip it is (s).
    pub time: f32,
    pub started: bool,
}

/// One character's performance: the release playing, else the charge held.
#[derive(Debug, Default)]
pub(crate) struct Performance {
    /// And its time so far (s).
    release: Option<(&'static SpellClip, f32)>,
    /// And its speed and clip time so far, until it is held.
    charge: Option<(&'static SpellClip, f32, f32)>,
}

impl Performance {
    /// Forgets it: a reset, or a character without these clips.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// This frame's pose, if a performance plays.
    pub fn step(&mut self, frame: &Frame) -> Option<Pose> {
        let mut started = false;
        if let Some(clip) = frame.asked.and_then(named) {
            self.release = Some((clip, 0.0));
            started = true;
        } else if frame.other {
            self.release = None;
        } else if let Some((clip, time)) = &mut self.release {
            *time += frame.dt;
            // Its recovery is planted: it cannot carry a moving body, and
            // the next cast's charge takes over from it.
            let runs = frame.moving && armed_clips::layer(clip.release).is_none();
            let leaves = (runs || frame.cast.is_some()) && *time >= clip.free;
            if *time >= clip.length || leaves {
                self.release = None;
            }
        }
        if let Some((clip, time)) = self.release {
            self.charge = None;
            return Some(Pose {
                clip: clip.release,
                speed: 1.0,
                time,
                started,
            });
        }
        let Some((clip, charge, cast)) = frame.cast.and_then(|(name, cast)| {
            let clip = name.and_then(named)?;
            Some((clip, clip.charge?, cast))
        }) else {
            self.charge = None;
            return None;
        };
        match &mut self.charge {
            Some((playing, speed, time)) if *playing == clip => {
                *time += frame.dt * *speed;
                if *time >= clip.hold.0 {
                    *speed = 1.0;
                }
            }
            _ => {
                let speed = gather_speed(clip, cast.remaining_ticks, cast.total_ticks);
                self.charge = Some((clip, speed, 0.0));
                started = true;
            }
        }
        self.charge.map(|(_, speed, time)| Pose {
            clip: charge,
            speed,
            time,
            started,
        })
    }
}

/// How long the change from one clip to another blends (ms), where either
/// is a performance's: a release snaps off the charge it continues; an
/// interrupted charge and a left recovery ease out.
pub(crate) fn blend_ms(from: Option<Clip>, to: Clip) -> Option<u64> {
    let charge = |clip| SPELL_CLIPS.iter().any(|spell| spell.charge == Some(clip));
    let release = |clip| SPELL_CLIPS.iter().any(|spell| spell.release == clip);
    if release(to) {
        Some(35)
    } else if charge(to) {
        Some(160)
    } else if from.is_some_and(charge) {
        Some(260)
    } else if from.is_some_and(release) {
        Some(180)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arena_sim::spells::SpellId;

    const DT: f32 = 1.0 / 60.0;

    fn cast(remaining_ticks: u32, total_ticks: u32) -> ActiveCastState {
        ActiveCastState {
            spell: SpellId::named("riftcaller_rift_bolt"),
            target: Some(1),
            point: None,
            remaining_ticks,
            total_ticks,
        }
    }

    fn quiet() -> Frame {
        Frame {
            dt: DT,
            cast: None,
            asked: None,
            other: false,
            moving: false,
        }
    }

    fn casting(name: ClipName, left: u32, total: u32) -> Frame {
        Frame {
            cast: Some((Some(name), cast(left, total))),
            ..quiet()
        }
    }

    fn asking(name: ClipName) -> Frame {
        Frame {
            asked: Some(name),
            ..quiet()
        }
    }

    /// The performances of timed casts, with their charges.
    fn charged() -> impl Iterator<Item = (&'static SpellClip, Clip)> {
        SPELL_CLIPS
            .iter()
            .filter_map(|clip| Some((clip, clip.charge?)))
    }

    #[test]
    fn a_strike_without_a_charge_leaves_a_timed_cast_to_the_shared_gesture() {
        assert_eq!(charged().count(), 4);
        let mut body = Performance::default();
        assert_eq!(body.step(&casting(ClipName::DaggerRight, 45, 45)), None);
        // Over the gait it is seen to its end, however far the body runs.
        let running = || Frame {
            moving: true,
            ..quiet()
        };
        body.step(&asking(ClipName::DaggerRight));
        let mut seen = 0.0;
        while let Some(pose) = body.step(&running()) {
            assert_eq!(pose.clip, Clip::SlashRight);
            seen += DT;
            assert!((pose.time - seen).abs() < 1e-4);
        }
        assert!(seen > 0.5, "{seen}");
    }

    #[test]
    fn a_charge_is_held_until_the_cast_ends_and_its_release_follows_once() {
        for (clip, charge) in charged() {
            let mut body = Performance::default();
            let pose = body.step(&casting(clip.name, 45, 45)).unwrap();
            assert_eq!((pose.clip, pose.started), (charge, true));
            // However long the cast lasts (pushback): never started over.
            for _ in 0..600 {
                let pose = body.step(&casting(clip.name, 20, 45)).unwrap();
                assert_eq!((pose.clip, pose.started), (charge, false));
            }
            let pose = body.step(&asking(clip.name)).unwrap();
            assert_eq!((pose.clip, pose.started), (clip.release, true));
            let mut played = 0.0;
            while let Some(pose) = body.step(&quiet()) {
                assert_eq!((pose.clip, pose.started), (clip.release, false));
                played += DT;
                assert!(played < clip.length);
            }
            assert!(played > clip.length - 2.0 * DT);
        }
    }

    #[test]
    fn an_interrupted_charge_leaves_no_release() {
        let mut body = Performance::default();
        body.step(&casting(ClipName::CastHeavy, 60, 60));
        assert_eq!(body.step(&quiet()), None);
        // Cast again: from the first gathering.
        assert!(
            body.step(&casting(ClipName::CastHeavy, 60, 60))
                .unwrap()
                .started
        );
    }

    #[test]
    fn a_release_is_seen_before_the_next_cast_or_a_run_takes_over() {
        for moving in [false, true] {
            let next = || Frame {
                moving,
                ..if moving {
                    quiet()
                } else {
                    casting(ClipName::CastThrow, 45, 45)
                }
            };
            let throw = named(ClipName::CastThrow).unwrap();
            let mut body = Performance::default();
            body.step(&asking(ClipName::CastThrow));
            let mut seen = 0.0;
            let after = loop {
                let pose = body.step(&next());
                if pose.is_none_or(|pose| pose.clip != throw.release) {
                    break pose;
                }
                seen += DT;
            };
            assert!((throw.strike..throw.length).contains(&seen), "{seen}");
            assert_eq!(
                after.map(|pose| pose.clip),
                throw.charge.filter(|_| !moving)
            );
        }
    }

    #[test]
    fn another_gesture_ends_a_release_and_other_casts_play_none() {
        let mut body = Performance::default();
        body.step(&asking(ClipName::CastCrush));
        let other = Frame {
            other: true,
            ..quiet()
        };
        assert_eq!(body.step(&other), None);
        assert_eq!(body.step(&casting(ClipName::Cast, 30, 30)), None);
        let unnamed = Frame {
            cast: Some((None, cast(30, 30))),
            ..quiet()
        };
        assert_eq!(body.step(&unnamed), None);
        assert_eq!(body.step(&asking(ClipName::Attack)), None);
    }

    #[test]
    fn a_short_or_late_cast_gathers_quicker_and_is_held_at_its_own_pace() {
        let heavy = named(ClipName::CastHeavy).unwrap();
        let ticks = |seconds: f32| (seconds * TICKS_PER_SECOND as f32) as u32;
        assert_eq!(gather_speed(heavy, ticks(2.0), ticks(2.0)), 1.0);
        assert!(gather_speed(heavy, ticks(1.0), ticks(1.0)) > 1.2);
        assert_eq!(gather_speed(heavy, 1, ticks(2.0)), FASTEST_GATHER);
        let mut body = Performance::default();
        let hasted = casting(ClipName::CastHeavy, ticks(1.0), ticks(1.0));
        let mut gathered = 0.0;
        while body.step(&hasted).unwrap().speed > 1.0 {
            gathered += DT;
        }
        assert!(gathered < 0.85, "{gathered}");
    }

    #[test]
    fn a_held_charge_loops_its_hold_only() {
        for (clip, charge) in charged() {
            let (start, end) = clip.hold;
            assert_eq!(held(charge, start * 0.5), None);
            assert_eq!(held(charge, end - 0.01), None);
            let wrapped = held(charge, end + 0.02).unwrap();
            assert!((wrapped - start - 0.02).abs() < 1e-4);
            assert_eq!(held(clip.release, end + 0.02), None);
        }
        assert_eq!(held(Clip::Idle, 99.0), None);
    }

    /// The authored library of each kit holds these clips, in `Clip` order
    /// after the kit's own, as long as this table says.
    #[test]
    fn the_authored_clips_match_this_table() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let mut kits = 0;
        for kit in std::fs::read_dir(root.join("characters/kits")).unwrap() {
            let id = kit.unwrap().file_name().into_string().unwrap();
            let read = |folder: &str| -> Option<serde_json::Value> {
                let path = root.join(format!("animations/{folder}/{id}.glb"));
                let data = std::fs::read(path).ok()?;
                let size = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
                Some(serde_json::from_slice(&data[20..20 + size]).unwrap())
            };
            // A kit without the libraries plays the shared clips instead.
            let (Some(casting), Some(daggers)) = (read("casting"), read("daggers")) else {
                continue;
            };
            kits += 1;
            let clips: Vec<_> = [&casting, &daggers]
                .iter()
                .flat_map(|doc| {
                    let clips = doc["animations"].as_array().unwrap();
                    clips.iter().map(move |clip| (*doc, clip))
                })
                .collect();
            assert_eq!(clips.len(), Clip::ALL.len() - Clip::KIT_COUNT, "{id}");
            let length = |clip: Clip| {
                let (doc, clip) = clips[clip as usize - Clip::KIT_COUNT];
                clip["samplers"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|sampler| {
                        let input = sampler["input"].as_u64().unwrap() as usize;
                        doc["accessors"][input]["max"][0].as_f64().unwrap() as f32
                    })
                    .fold(0.0, f32::max)
            };
            for spell in &SPELL_CLIPS {
                let name = |clip: Clip| clips[clip as usize - Clip::KIT_COUNT].1["name"].clone();
                let release = match spell.release {
                    Clip::ThrowRelease => "Cast_Throw_Release",
                    Clip::HeavyRelease => "Cast_Heavy_Release",
                    Clip::CrushRelease => "Cast_Crush_Release",
                    Clip::SlashRight => "Dagger_Slash_Right",
                    Clip::SlashLeft => "Dagger_Slash_Left",
                    Clip::SlashBoth => "Dagger_Slash_Both",
                    Clip::Finisher => "Dagger_Finisher",
                    Clip::Toss => "Dagger_Toss",
                    Clip::Reel => "Dagger_Reel",
                    Clip::Guard => "Dagger_Guard",
                    Clip::CallRelease => "Dagger_Call_Release",
                    other => panic!("{other:?} is no release"),
                };
                assert_eq!(name(spell.release), release, "{id}");
                // The library's own length, to the frame.
                assert!((length(spell.release) - spell.length).abs() < 0.018, "{id}");
                if let Some(charge) = spell.charge {
                    assert_eq!(name(charge), release.replace("Release", "Charge"), "{id}");
                    // A tail past the hold, so a slow frame never ends the clip.
                    assert!(length(charge) >= spell.hold.1 + 0.1, "{id}");
                }
                assert!(spell.strike <= 0.08 && spell.strike < spell.free);
            }
        }
        assert!(kits >= 2, "the human kits carry the casting clips");
    }

    /// The stance's gaits and jump keep the shared clips' lengths, which the
    /// controller seeks them by (`character::QUATERNIUS_FEMALE`).
    #[test]
    fn the_stances_clips_keep_the_shared_clips_times() {
        use crate::stances::{Posture, Stance};
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        for body in ["male", "female"] {
            let id = format!("meshy-human-{body}");
            let lengths = |path: String| -> Vec<f32> {
                let data = std::fs::read(root.join(path)).unwrap();
                let size = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
                let doc: serde_json::Value = serde_json::from_slice(&data[20..20 + size]).unwrap();
                let clips = doc["animations"].as_array().unwrap().iter();
                clips
                    .map(|clip| {
                        let samplers = clip["samplers"].as_array().unwrap().iter();
                        samplers
                            .map(|sampler| {
                                let input = sampler["input"].as_u64().unwrap() as usize;
                                doc["accessors"][input]["max"][0].as_f64().unwrap() as f32
                            })
                            .fold(0.0, f32::max)
                    })
                    .collect()
            };
            let shared = lengths(format!("characters/kits/{id}/{id}.glb"));
            let daggers = lengths(format!("animations/daggers/{id}.glb"));
            for clip in [
                Clip::Forward,
                Clip::Backward,
                Clip::Left,
                Clip::Right,
                Clip::Jump,
                Clip::JumpStart,
                Clip::JumpLand,
            ] {
                for posture in [Posture::Ready, Posture::Out] {
                    let armed = Stance::Daggers.clip(clip, posture);
                    let own = daggers[armed as usize - Clip::DaggerIdle as usize];
                    assert!((own - shared[clip as usize]).abs() < 1e-3, "{id} {clip:?}");
                }
            }
            // And the moves between its postures are as long as it says.
            for passage in Stance::Daggers.passages() {
                let own = daggers[passage.clip as usize - Clip::DaggerIdle as usize];
                assert!(
                    (own - passage.length).abs() < 0.018,
                    "{id} {passage:?} {own}"
                );
            }
        }
    }
}
