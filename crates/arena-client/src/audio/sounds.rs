//! The spell sounds' registry (ADR 0135): `assets/data/sounds.toml` parsed,
//! checked and resolved into one [`Cues`] per spell. Presentation only, and
//! nothing here knows how a sound is played.
use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::sync::OnceLock;

use arena_sim::spells::SpellId;
use serde::Deserialize;

/// The registry the client ships, embedded at build time.
pub(super) const EMBEDDED: &str = include_str!("../../../../assets/data/sounds.toml");
const PATH: &str = "assets/data/sounds.toml";

/// The file as written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    limits: Limits,
    mix: Mix,
    fades: FadesFile,
    master: Master,
    loading: Loading,
    sounds: BTreeMap<String, SoundFile>,
    /// By ability id.
    #[serde(default)]
    spells: BTreeMap<String, CuesFile>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Limits {
    /// Sounds playing at once, every layer counted.
    pub voices: usize,
}

/// How a spell's place and who it concerns change its sounds.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Mix {
    pub own: Share,
    pub at_you: Share,
    pub others: Share,
    /// How far to one side a sound may go, 0 to 1.
    pub pan: f32,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Share {
    pub gain: f32,
    pub priority: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FadesFile {
    start_ms: f32,
    finish_ms: f32,
    cancel_ms: f32,
    hide_ms: f32,
    steal_ms: f32,
    world_ms: f32,
    resync_ms: f32,
    crossfade_ms: f32,
}

/// The fades, in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Fades {
    pub start: f32,
    pub finish: f32,
    pub cancel: f32,
    pub hide: f32,
    pub steal: f32,
    pub world: f32,
    pub resync: f32,
    pub crossfade: f32,
}

/// The end of the chain, which the player of the sounds builds.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Master {
    pub drive: f32,
    pub ceiling: f32,
    pub limit_from: f32,
    pub limit_ratio: f32,
    pub limit_attack_ms: f32,
    pub limit_release_ms: f32,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Loading {
    pub settle_ms: f32,
    pub pause_ms: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SoundFile {
    length_ms: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CuesFile {
    charge: Option<CueFile>,
    release: Option<CueFile>,
    flight: Option<CueFile>,
    hit: Option<CueFile>,
    aftermath: Option<CueFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CueFile {
    near: f32,
    far: f32,
    priority: i32,
    voices: usize,
    layers: Vec<LayerFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LayerFile {
    sounds: Vec<String>,
    gain: f32,
    #[serde(default)]
    delay_ms: f32,
    #[serde(default)]
    pitch: f32,
    #[serde(default)]
    volume_db: f32,
}

/// Which moment of a spell a cue belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Charge,
    Release,
    Flight,
    Hit,
    Aftermath,
}

const KINDS: usize = 5;

/// One moment's sounds.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Cue {
    /// Full loudness within (m), and silent past.
    pub near: f32,
    pub far: f32,
    pub priority: i32,
    /// How many of this cue may play at once.
    pub voices: usize,
    pub layers: Vec<Layer>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Layer {
    /// The variations, as indices into [`Sounds::names`].
    pub sounds: Vec<u16>,
    pub gain: f32,
    /// Seconds after the cue.
    pub delay: f32,
    /// How far a play's speed may stray, as a share of it.
    pub pitch: f32,
    pub volume_db: f32,
    /// This layer's own place among every layer's, for its last variation.
    pub slot: usize,
}

/// A spell's cues, by [`Kind`].
type Cues = [Option<Cue>; KINDS];

/// The checked registry.
#[derive(Clone, Debug)]
pub(super) struct Sounds {
    pub limits: Limits,
    pub mix: Mix,
    pub fades: Fades,
    pub master: Master,
    pub loading: Loading,
    /// Every sound's name, and its length in seconds.
    pub names: Vec<String>,
    pub lengths: Vec<f32>,
    /// By spell index.
    cues: Vec<Cues>,
    /// How many layers there are in all.
    pub layers: usize,
}

/// Collects what is wrong, naming each key.
#[derive(Default)]
struct Checks(Vec<String>);

impl Checks {
    fn number(&mut self, key: &str, value: f32, range: RangeInclusive<f32>) {
        if !range.contains(&value) {
            let (from, to) = range.into_inner();
            self.0
                .push(format!("{key} must be {from} to {to}, not {value}"));
        }
    }

    fn count(&mut self, key: &str, value: i64, range: RangeInclusive<i64>) {
        if !range.contains(&value) {
            let (from, to) = range.into_inner();
            self.0
                .push(format!("{key} must be {from} to {to}, not {value}"));
        }
    }
}

/// Whether `name` is lowercase words joined by hyphens, in folders joined by
/// `/`: what the pack script also asks, so it never leaves its folder.
fn is_name(name: &str) -> bool {
    name.split(['/', '-']).all(|word| {
        !word.is_empty()
            && word
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    })
}

impl Sounds {
    /// The shipped registry.
    pub(super) fn embedded() -> &'static Self {
        static SOUNDS: OnceLock<Sounds> = OnceLock::new();
        SOUNDS.get_or_init(|| {
            Self::parse(EMBEDDED)
                .unwrap_or_else(|errors| panic!("{PATH} is invalid:\n{}", errors.join("\n")))
        })
    }

    /// `text` checked and resolved, or everything wrong with it.
    pub(super) fn parse(text: &str) -> Result<Self, Vec<String>> {
        let file: File = toml::from_str(text).map_err(|error| vec![error.to_string()])?;
        let mut checks = Checks::default();
        let File {
            limits,
            mix,
            fades,
            master,
            loading,
            ..
        } = file;
        checks.count("limits.voices", limits.voices as i64, 1..=128);
        for (who, share) in [
            ("own", mix.own),
            ("at_you", mix.at_you),
            ("others", mix.others),
        ] {
            checks.number(&format!("mix.{who}.gain"), share.gain, 0.0..=4.0);
            checks.count(
                &format!("mix.{who}.priority"),
                share.priority.into(),
                0..=100,
            );
        }
        checks.number("mix.pan", mix.pan, 0.0..=1.0);
        for (key, value) in [
            ("start_ms", fades.start_ms),
            ("finish_ms", fades.finish_ms),
            ("cancel_ms", fades.cancel_ms),
            ("hide_ms", fades.hide_ms),
            ("steal_ms", fades.steal_ms),
            ("world_ms", fades.world_ms),
            ("crossfade_ms", fades.crossfade_ms),
        ] {
            checks.number(&format!("fades.{key}"), value, 1.0..=1_000.0);
        }
        // Less than two ticks would cross back and forth on every snapshot.
        checks.number("fades.resync_ms", fades.resync_ms, 70.0..=1_000.0);
        checks.number("master.drive", master.drive, 0.1..=4.0);
        checks.number("master.ceiling", master.ceiling, 0.01..=1.0);
        checks.number("master.limit_from", master.limit_from, 0.1..=4.0);
        checks.number("master.limit_ratio", master.limit_ratio, 1.0..=20.0);
        checks.number(
            "master.limit_attack_ms",
            master.limit_attack_ms,
            0.0..=1_000.0,
        );
        checks.number(
            "master.limit_release_ms",
            master.limit_release_ms,
            0.0..=1_000.0,
        );
        checks.number("loading.settle_ms", loading.settle_ms, 0.0..=60_000.0);
        checks.number("loading.pause_ms", loading.pause_ms, 0.0..=10_000.0);

        for (name, sound) in &file.sounds {
            if !is_name(name) {
                checks.0.push(format!(
                    "sounds.\"{name}\" must be lowercase words joined by hyphens, in folders"
                ));
            }
            checks.number(
                &format!("sounds.\"{name}\".length_ms"),
                sound.length_ms,
                1.0..=20_000.0,
            );
        }
        let names: Vec<String> = file.sounds.keys().cloned().collect();
        let lengths = file
            .sounds
            .values()
            .map(|sound| sound.length_ms / 1_000.0)
            .collect();
        let mut used = vec![false; names.len()];
        let mut cues: Vec<Cues> = SpellId::all().iter().map(|_| Cues::default()).collect();
        let mut layers = 0;
        for (id, written) in file.spells {
            let key = format!("spells.{id}");
            let Some(spell) = SpellId::from_key(&id) else {
                checks.0.push(format!("{key} is no ability's id"));
                continue;
            };
            let CuesFile {
                charge,
                release,
                flight,
                hit,
                aftermath,
            } = written;
            let written = [
                (Kind::Charge, "charge", charge),
                (Kind::Release, "release", release),
                (Kind::Flight, "flight", flight),
                (Kind::Hit, "hit", hit),
                (Kind::Aftermath, "aftermath", aftermath),
            ];
            if written.iter().all(|(_, _, cue)| cue.is_none()) {
                checks.0.push(format!("{key} has no cue"));
            }
            for (kind, name, cue) in written {
                let Some(cue) = cue else { continue };
                if kind == Kind::Charge && spell.spell().cast_ticks == 0 {
                    checks
                        .0
                        .push(format!("{key}.charge: this ability has no cast time"));
                }
                let key = format!("{key}.{name}");
                checks.number(&format!("{key}.near"), cue.near, 0.0..=200.0);
                checks.number(&format!("{key}.far"), cue.far, 1.0..=400.0);
                if cue.far <= cue.near {
                    checks.0.push(format!("{key}.far must be more than near"));
                }
                checks.count(&format!("{key}.priority"), cue.priority.into(), 0..=100);
                checks.count(&format!("{key}.voices"), cue.voices as i64, 1..=16);
                let most = limits.voices.min(8) as i64;
                checks.count(&format!("{key}.layers"), cue.layers.len() as i64, 1..=most);
                let mut resolved = Vec::with_capacity(cue.layers.len());
                for (i, layer) in cue.layers.into_iter().enumerate() {
                    let key = format!("{key}.layers[{i}]");
                    checks.number(&format!("{key}.gain"), layer.gain, 0.0..=4.0);
                    checks.number(&format!("{key}.delay_ms"), layer.delay_ms, 0.0..=5_000.0);
                    checks.number(&format!("{key}.pitch"), layer.pitch, 0.0..=0.25);
                    checks.number(&format!("{key}.volume_db"), layer.volume_db, 0.0..=12.0);
                    if kind == Kind::Charge && (layer.pitch != 0.0 || layer.delay_ms != 0.0) {
                        checks.0.push(format!(
                            "{key} follows its cast, so it may have neither pitch nor delay_ms"
                        ));
                    }
                    checks.count(&format!("{key}.sounds"), layer.sounds.len() as i64, 1..=16);
                    let mut sounds = Vec::with_capacity(layer.sounds.len());
                    for sound in layer.sounds {
                        match names.binary_search(&sound) {
                            Ok(at) => {
                                used[at] = true;
                                sounds.push(at as u16);
                            }
                            Err(_) => checks
                                .0
                                .push(format!("{key}.sounds: no \"{sound}\" in [sounds]")),
                        }
                    }
                    resolved.push(Layer {
                        sounds,
                        gain: layer.gain,
                        delay: layer.delay_ms / 1_000.0,
                        pitch: layer.pitch,
                        volume_db: layer.volume_db,
                        slot: layers,
                    });
                    layers += 1;
                }
                cues[spell.index()][kind as usize] = Some(Cue {
                    near: cue.near,
                    far: cue.far,
                    priority: cue.priority,
                    voices: cue.voices,
                    layers: resolved,
                });
            }
        }
        for (name, used) in names.iter().zip(used) {
            if !used {
                checks.0.push(format!("sounds.\"{name}\" is in no spell"));
            }
        }
        if !checks.0.is_empty() {
            return Err(checks.0);
        }
        Ok(Self {
            limits,
            mix,
            fades: Fades {
                start: fades.start_ms / 1_000.0,
                finish: fades.finish_ms / 1_000.0,
                cancel: fades.cancel_ms / 1_000.0,
                hide: fades.hide_ms / 1_000.0,
                steal: fades.steal_ms / 1_000.0,
                world: fades.world_ms / 1_000.0,
                resync: fades.resync_ms / 1_000.0,
                crossfade: fades.crossfade_ms / 1_000.0,
            },
            master,
            loading,
            names,
            lengths,
            cues,
            layers,
        })
    }

    /// `spell`'s cue for `kind`, if it has one.
    pub(super) fn cue(&self, spell: SpellId, kind: Kind) -> Option<&Cue> {
        self.cues.get(spell.index())?[kind as usize].as_ref()
    }

    /// What the page needs before it can play anything: the sounds' names in
    /// the order the commands number them, the end of the chain and when to
    /// load (web/src/domain/audio.ts).
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub(super) fn setup_json(&self) -> String {
        let Master {
            drive,
            ceiling,
            limit_from,
            limit_ratio,
            limit_attack_ms,
            limit_release_ms,
        } = self.master;
        serde_json::json!({
            "sounds": self.names,
            "master": {
                "drive": drive,
                "ceiling": ceiling,
                "limitFrom": limit_from,
                "limitRatio": limit_ratio,
                "limitAttackMs": limit_attack_ms,
                "limitReleaseMs": limit_release_ms,
            },
            "loading": {
                "settleMs": self.loading.settle_ms,
                "pauseMs": self.loading.pause_ms,
            },
        })
        .to_string()
    }
}
