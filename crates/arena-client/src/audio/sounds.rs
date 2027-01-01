//! The spell sounds' registry (ADR 0135): `assets/data/sounds.toml` parsed,
//! checked and resolved into one [`Cues`] per spell. Presentation only, and
//! nothing here knows how a sound is played.
use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use arena_sim::anchors::{AnchorKind, flare_ticks};
use arena_sim::classes::Class;
use arena_sim::spells::{SpellEffect, SpellId};
use arena_sim::walls::rule_of;
use serde::Deserialize;

/// The registry the client ships, embedded at build time.
pub(super) const EMBEDDED: &str = include_str!("../../../../assets/data/sounds.toml");
const PATH: &str = "assets/data/sounds.toml";
pub(super) static SOUNDS: crate::live::Data<Sounds> =
    crate::live::Data::new(PATH, EMBEDDED, |text| {
        Sounds::parse(text).map_err(|errors| errors.join("\n"))
    });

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
    /// By ground anchor kind's id.
    #[serde(default)]
    anchors: BTreeMap<String, AnchorCuesFile>,
    /// A class's weapon, by class id.
    #[serde(default)]
    swings: BTreeMap<String, SwingCuesFile>,
    /// Every ability that interrupts, beside its own cues.
    interrupts: Option<InterruptCuesFile>,
    /// Every blow a parry stance turns.
    parries: Option<SwingCuesFile>,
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
    leave: Option<CueFile>,
    arrive: Option<CueFile>,
    aura_start: Option<CueFile>,
    aura_end: Option<CueFile>,
    ground_open: Option<CueFile>,
    ground_end: Option<CueFile>,
    flare: Option<CueFile>,
    crush: Option<CueFile>,
    stance_off: Option<CueFile>,
    toll: Option<CueFile>,
    echo: Option<CueFile>,
    wall_rise: Option<CueFile>,
    wall_break: Option<CueFile>,
    wall_crumble: Option<CueFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AnchorCuesFile {
    open: Option<CueFile>,
    close: Option<CueFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SwingCuesFile {
    hit: Option<CueFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InterruptCuesFile {
    release: Option<CueFile>,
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

/// Which moment a cue belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Charge,
    Release,
    Flight,
    Hit,
    Aftermath,
    /// A unit it teleports or swaps goes, and comes out.
    Leave,
    Arrive,
    /// Its aura is laid on a unit, and is gone from it.
    AuraStart,
    AuraEnd,
    /// Its ground area opens, and ends.
    GroundOpen,
    GroundEnd,
    /// The anchors it uses flare, and are crushed as it acts.
    Flare,
    Crush,
    /// Its stance is cast off, so the other one is taken.
    StanceOff,
    /// Its mark's time is up and its blow lands.
    Toll,
    /// Its blow made an aura on the one it struck hurt once more.
    Echo,
    /// Its wall comes out of the floor, is broken by blows, or falls as its
    /// time is up.
    WallRise,
    WallBreak,
    WallCrumble,
    /// An anchor opens, and shuts unflared: an anchor kind's own.
    Open,
    Close,
}

const KINDS: usize = Kind::Close as usize + 1;

/// What a cue belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Of {
    Spell(SpellId),
    Anchor(AnchorKind),
    /// The class's weapon: its auto attacks (ADR 0099).
    Swing(Class),
    /// Any ability that interrupts: one sound for them all.
    Interrupt,
    /// Any blow turned by a parry stance: one sound for them all.
    Parry,
}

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

/// A spell's, an anchor kind's or a weapon's cues, by [`Kind`].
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
    /// By spell index, by anchor kind, and by class.
    cues: Vec<Cues>,
    anchors: Vec<Cues>,
    swings: Vec<Cues>,
    interrupts: Cues,
    parries: Cues,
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

/// Whether `spell` leaves a mark that strikes as its time is up (ADR 0231).
pub(super) fn marks(spell: SpellId) -> bool {
    let mark = |effect: &&SpellEffect| matches!(effect, SpellEffect::Mark { .. });
    spell.spell().leaves().iter().any(mark)
}

/// Why `spell` can never have a moment of `kind`, if it cannot.
fn lacks(spell: SpellId, kind: Kind) -> Option<&'static str> {
    let def = spell.spell();
    let leaves = def.leaves();
    let lacking = match kind {
        Kind::Charge => (def.cast_ticks == 0, "has no cast time"),
        Kind::Leave | Kind::Arrive => {
            let moves = |effect: &&SpellEffect| {
                matches!(
                    effect,
                    SpellEffect::Teleport { .. }
                        | SpellEffect::TeleportTarget { .. }
                        | SpellEffect::Swap { .. }
                )
            };
            (
                !leaves.iter().any(moves),
                "neither teleports nor swaps anyone",
            )
        }
        Kind::AuraStart | Kind::AuraEnd => {
            let none = leaves.iter().all(|effect| effect.aura_duration().is_none());
            (none, "lays no aura")
        }
        // A marker alone ends as its blow lands (Vaulting Strike).
        Kind::GroundEnd => {
            let marks = def.area.as_ref().is_some_and(|area| area.lingers());
            (!marks, "has no lasting area")
        }
        Kind::GroundOpen => {
            let zone = def.area.as_ref().and_then(|area| area.zone.as_ref());
            (zone.is_none(), "has no lasting area")
        }
        Kind::Flare | Kind::Crush => (flare_ticks(spell) == 0, "makes no anchor flare"),
        Kind::StanceOff => (!crate::spell_vfx::swaps(spell), "is no stance"),
        Kind::Toll => (!marks(spell), "leaves no mark"),
        Kind::Echo => {
            let calls = |effect: &&SpellEffect| matches!(effect, SpellEffect::TickAura { .. });
            (!leaves.iter().any(calls), "makes no aura hurt once more")
        }
        Kind::WallRise | Kind::WallBreak | Kind::WallCrumble => {
            (rule_of(spell).is_none(), "raises no wall")
        }
        _ => (false, ""),
    };
    lacking.0.then_some(lacking.1)
}

/// Turns cues as written into checked ones, over the whole file.
struct Resolver<'a> {
    names: &'a [String],
    /// By name: whether some cue plays it.
    used: Vec<bool>,
    /// Layers so far.
    layers: usize,
    /// Layers a cue may have.
    most: i64,
}

impl Resolver<'_> {
    fn cues<const N: usize>(
        &mut self,
        checks: &mut Checks,
        key: &str,
        written: [(Kind, &str, Option<CueFile>); N],
    ) -> Cues {
        let mut cues = Cues::default();
        if written.iter().all(|(_, _, cue)| cue.is_none()) {
            checks.0.push(format!("{key} has no cue"));
        }
        for (kind, name, cue) in written {
            if let Some(cue) = cue {
                cues[kind as usize] = Some(self.cue(checks, &format!("{key}.{name}"), kind, cue));
            }
        }
        cues
    }

    fn cue(&mut self, checks: &mut Checks, key: &str, kind: Kind, cue: CueFile) -> Cue {
        checks.number(&format!("{key}.near"), cue.near, 0.0..=200.0);
        checks.number(&format!("{key}.far"), cue.far, 1.0..=400.0);
        if cue.far <= cue.near {
            checks.0.push(format!("{key}.far must be more than near"));
        }
        checks.count(&format!("{key}.priority"), cue.priority.into(), 0..=100);
        checks.count(&format!("{key}.voices"), cue.voices as i64, 1..=16);
        checks.count(
            &format!("{key}.layers"),
            cue.layers.len() as i64,
            1..=self.most,
        );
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
                match self.names.binary_search(&sound) {
                    Ok(at) => {
                        self.used[at] = true;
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
                slot: self.layers,
            });
            self.layers += 1;
        }
        Cue {
            near: cue.near,
            far: cue.far,
            priority: cue.priority,
            voices: cue.voices,
            layers: resolved,
        }
    }
}

impl Sounds {
    /// The shipped registry.
    pub(super) fn embedded() -> &'static Self {
        SOUNDS.get()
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
        let mut resolver = Resolver {
            used: vec![false; names.len()],
            names: &names,
            layers: 0,
            most: limits.voices.min(8) as i64,
        };
        let mut cues: Vec<Cues> = SpellId::all().iter().map(|_| Cues::default()).collect();
        for (id, written) in file.spells {
            let key = format!("spells.{id}");
            let Some(spell) = SpellId::from_key(&id) else {
                checks.0.push(format!("{key} is no ability's id"));
                continue;
            };
            let written = [
                (Kind::Charge, "charge", written.charge),
                (Kind::Release, "release", written.release),
                (Kind::Flight, "flight", written.flight),
                (Kind::Hit, "hit", written.hit),
                (Kind::Aftermath, "aftermath", written.aftermath),
                (Kind::Leave, "leave", written.leave),
                (Kind::Arrive, "arrive", written.arrive),
                (Kind::AuraStart, "aura_start", written.aura_start),
                (Kind::AuraEnd, "aura_end", written.aura_end),
                (Kind::GroundOpen, "ground_open", written.ground_open),
                (Kind::GroundEnd, "ground_end", written.ground_end),
                (Kind::Flare, "flare", written.flare),
                (Kind::Crush, "crush", written.crush),
                (Kind::StanceOff, "stance_off", written.stance_off),
                (Kind::Toll, "toll", written.toll),
                (Kind::Echo, "echo", written.echo),
                (Kind::WallRise, "wall_rise", written.wall_rise),
                (Kind::WallBreak, "wall_break", written.wall_break),
                (Kind::WallCrumble, "wall_crumble", written.wall_crumble),
            ];
            for (kind, name, _) in written.iter().filter(|(_, _, cue)| cue.is_some()) {
                if let Some(lacks) = lacks(spell, *kind) {
                    checks.0.push(format!("{key}.{name}: this ability {lacks}"));
                }
            }
            cues[spell.index()] = resolver.cues(&mut checks, &key, written);
        }
        let mut anchors: Vec<Cues> = (0..AnchorKind::count()).map(|_| Cues::default()).collect();
        for (id, written) in file.anchors {
            let key = format!("anchors.{id}");
            let Some(kind) = AnchorKind::named(&id) else {
                checks.0.push(format!("{key} is no anchor kind's id"));
                continue;
            };
            let written = [
                (Kind::Open, "open", written.open),
                (Kind::Close, "close", written.close),
            ];
            anchors[kind.index()] = resolver.cues(&mut checks, &key, written);
        }
        let mut swings: Vec<Cues> = Class::ALL.iter().map(|_| Cues::default()).collect();
        for (id, written) in file.swings {
            let key = format!("swings.{id}");
            let Some(class) = Class::from_id(&id) else {
                checks.0.push(format!("{key} is no class's id"));
                continue;
            };
            if arena_sim::spells::class_kit(class).auto_attack.is_none() {
                checks.0.push(format!("{key}: this class has no weapon"));
            }
            let written = [(Kind::Hit, "hit", written.hit)];
            swings[usize::from(class.index())] = resolver.cues(&mut checks, &key, written);
        }
        let interrupts = file.interrupts.map_or_else(Cues::default, |written| {
            let written = [(Kind::Release, "release", written.release)];
            resolver.cues(&mut checks, "interrupts", written)
        });
        let parries = file.parries.map_or_else(Cues::default, |written| {
            let written = [(Kind::Hit, "hit", written.hit)];
            resolver.cues(&mut checks, "parries", written)
        });
        let Resolver { used, layers, .. } = resolver;
        for (name, used) in names.iter().zip(used) {
            if !used {
                checks.0.push(format!("sounds.\"{name}\" is in no cue"));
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
            anchors,
            swings,
            interrupts,
            parries,
            layers,
        })
    }

    /// `spell`'s cue for `kind`, if it has one.
    pub(super) fn cue(&self, spell: SpellId, kind: Kind) -> Option<&Cue> {
        self.cue_of(Of::Spell(spell), kind)
    }

    pub(super) fn cue_of(&self, of: Of, kind: Kind) -> Option<&Cue> {
        let cues = match of {
            Of::Spell(spell) => self.cues.get(spell.index()),
            Of::Anchor(anchor) => self.anchors.get(anchor.index()),
            Of::Swing(class) => self.swings.get(usize::from(class.index())),
            Of::Interrupt => Some(&self.interrupts),
            Of::Parry => Some(&self.parries),
        };
        cues?[kind as usize].as_ref()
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
