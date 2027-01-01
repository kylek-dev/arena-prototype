//! Combat data (ADR 0091, ADR 0092): the global combat rules and every
//! class's health, resources, auto attack and abilities, read from the TOML
//! files in `assets/data`. The files are embedded at compile time, so the
//! server, the browser client, bots and tests all play by the same numbers
//! with no file I/O; they are parsed and validated once, on first use.
//! [`CombatData::from_sources`] loads other text (tests, later tools).
//!
//! Every number keeps the units it has in the file until the rules ask for
//! it: times are milliseconds that must be whole ticks, distances are
//! millimetres. The format and its validation are in `docs/ABILITIES.md`.

use std::sync::OnceLock;

use serde::Deserialize;

use crate::TICKS_PER_SECOND;
use crate::classes::{Class, Resource};
use std::collections::BTreeMap;

use crate::area::{Aim, Order, Side};
use crate::diminishing::DrKind;
use crate::spells::{Control, DamageCategory, Hindrance, MAX_RESOURCES, MAX_SPELLS, SpellId};

mod rules;
pub use rules::*;
mod class;
pub use class::*;
mod units;
pub use units::*;
mod ability;
pub use ability::*;
mod effect;
pub use effect::*;
mod check_rules;
pub use check_rules::*;
mod check_class;
use check_class::*;
mod check_icons;
pub use check_icons::*;
mod check_ability;
pub use check_ability::*;
mod check_conditions;
pub(crate) use check_conditions::*;
mod check_units;
use check_units::*;
mod check_references;
use check_references::*;
mod check_effect;
pub use check_effect::*;

/// A data file: where it lives (for error messages) and its text.
#[derive(Clone, Copy, Debug)]
pub struct Source<'a> {
    pub path: &'a str,
    pub text: &'a str,
}

/// The global combat rules file, embedded.
pub const COMBAT: Source<'static> = Source {
    path: "assets/data/combat.toml",
    text: include_str!("../../../assets/data/combat.toml"),
};

/// Every class file, embedded, in [`Class::ALL`] order (the order the data
/// version hashes them in, and the order that numbers their abilities).
pub const CLASSES: [Source<'static>; 11] = [
    Source {
        path: "assets/data/classes/gladiator.toml",
        text: include_str!("../../../assets/data/classes/gladiator.toml"),
    },
    Source {
        path: "assets/data/classes/nightblade.toml",
        text: include_str!("../../../assets/data/classes/nightblade.toml"),
    },
    Source {
        path: "assets/data/classes/sunwarden.toml",
        text: include_str!("../../../assets/data/classes/sunwarden.toml"),
    },
    Source {
        path: "assets/data/classes/necromancer.toml",
        text: include_str!("../../../assets/data/classes/necromancer.toml"),
    },
    Source {
        path: "assets/data/classes/plaguedoctor.toml",
        text: include_str!("../../../assets/data/classes/plaguedoctor.toml"),
    },
    Source {
        path: "assets/data/classes/riftcaller.toml",
        text: include_str!("../../../assets/data/classes/riftcaller.toml"),
    },
    Source {
        path: "assets/data/classes/wildkeeper.toml",
        text: include_str!("../../../assets/data/classes/wildkeeper.toml"),
    },
    Source {
        path: "assets/data/classes/bloodbinder.toml",
        text: include_str!("../../../assets/data/classes/bloodbinder.toml"),
    },
    Source {
        path: "assets/data/classes/tidesinger.toml",
        text: include_str!("../../../assets/data/classes/tidesinger.toml"),
    },
    Source {
        path: "assets/data/classes/test.toml",
        text: include_str!("../../../assets/data/classes/test.toml"),
    },
    Source {
        path: "assets/data/classes/test_melee.toml",
        text: include_str!("../../../assets/data/classes/test_melee.toml"),
    },
];

/// Largest health pool, resource maximum or effect amount a file may give
/// (ADR 0094). The rules hold health and resources as `u32` and add them
/// with saturating arithmetic; this bound keeps every value in data a
/// thousand times below `u32::MAX`, so sums of a tick's damage and healing
/// never come close to it.
pub const MAX_AMOUNT: u32 = 4_000_000;
/// Longest range an ability may have, in millimetres (`Spell::range` is a
/// `u16`).
const MAX_RANGE_MM: u32 = u16::MAX as u32;
/// Longest time any field may name: ten minutes.
pub const MAX_TIME_MS: u32 = 600_000;
/// Longest a resource rule may wait (ADR 0108): a decay's `after_ms`, a
/// beat's `window_ms` and `resources.out_of_combat_ms`. A fighter's holds
/// and beat travel in every snapshot, so a short bound keeps them two
/// bytes each.
pub const MAX_RESOURCE_WAIT_MS: u32 = 60_000;

/// [`check_time`], and no longer than [`MAX_RESOURCE_WAIT_MS`].
fn check_wait(ms: u32, at: &str, field: &str, errors: &mut Vec<String>) {
    check_time(ms, true, at, field, errors);
    if ms > MAX_RESOURCE_WAIT_MS {
        errors.push(format!(
            "{at}: `{field}` {ms} ms is longer than {MAX_RESOURCE_WAIT_MS} ms"
        ));
    }
}
/// Most abilities one class's kit may hold, included classes' counted
/// (ADR 0100): the sum of TEMPLATE.md's category maxima (8 damage or
/// healing, 9 control, 6 defensives, 4 mobility, 6 team utility), which keeps
/// a full hub world's snapshot within its frame (`arena-protocol`'s worst
/// case test).
pub const MAX_KIT_ABILITIES: usize = 33;
/// Most abilities a test fixture class's kit may hold (`fixture = true`,
/// ADR 0104): the mechanic fixtures of every Phase 1 slice live on
/// `test_melee`, which outgrew a roster kit; a fixture is never offered to
/// players or bots. The frame budget test counts kits this long. Raised
/// from 48 to 56 by the dispel fixtures (ADR 0105), to 68 by the
/// movement fixtures (ADR 0106), to 74 by the resource fixtures
/// (ADR 0108), to 80 by the summon fixtures (ADR 0110), to 90 by the
/// companion, relay and mirror fixtures (ADR 0111), to 94 by the
/// stealth fixtures (ADR 0112), to 101 by the link fixtures
/// (ADR 0113), to 112 by the proc fixtures (ADR 0114), and to 120 by the
/// channel fixtures (ADR 0115); the spreading (ADR 0116) and anchor
/// (ADR 0117) fixtures fill it; raised to 125 by the control behaviour
/// and aura rule fixtures (ADR 0118), to 128 by the shield-break
/// fixtures (ADR 0105, 2026-12-13), and to 131 by the Nightblade's
/// aura-giving, main-target and shadow-ward fixtures (ADR 0118, 0115 and
/// 0111, amended); raised to 172 by the class redesign's rule fixtures
/// (ADR 0231).
pub const MAX_FIXTURE_KIT_ABILITIES: usize = 172;

/// A default of `true` (a voluntary move is refused while rooted, ADR
/// 0106).
const fn yes() -> bool {
    true
}

/// A default of 100 percent (a `Proc` always fires).
const fn always() -> u32 {
    100
}

/// A default of 1 (a `Summon` raises one unit).
const fn one() -> u32 {
    1
}

/// Converts a validated time to ticks.
pub const fn ticks(ms: u32) -> u32 {
    (ms as u64 * TICKS_PER_SECOND / 1_000) as u32
}

const fn is_whole_ticks(ms: u32) -> bool {
    (ms as u64 * TICKS_PER_SECOND).is_multiple_of(1_000)
}

/// Every combat data file, parsed and validated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CombatData {
    rules: CombatRules,
    classes: Vec<ClassData>,
    /// Every class file's units (ADR 0110), in class file order: a unit's
    /// place is its [`crate::spells::SummonId`].
    units: Vec<UnitData>,
    /// Every class file's anchor kinds (ADR 0117), in class file order: a
    /// kind's place is its [`crate::anchors::AnchorKind`].
    anchors: Vec<AnchorData>,
    /// Where each [`SpellId`] is defined, in index order: (class index, or
    /// `None` for a shared ability of `combat.toml`, and ability index). The
    /// order of the class files, then of the abilities in each, then the
    /// shared abilities, assigns the indices (ADR 0093, ADR 0104).
    spells: Vec<(Option<usize>, usize)>,
    /// Every ability id and its [`SpellId`].
    keys: BTreeMap<String, SpellId>,
    /// Each class's kit, in class file order: the spells a fighter of the
    /// class may cast, the included classes' abilities first (ADR 0095).
    kits: Vec<Vec<SpellId>>,
    version: u64,
}

impl CombatData {
    /// The embedded data files, parsed and validated on first use.
    ///
    /// # Panics
    ///
    /// If the embedded files are invalid, naming every error; the crate's
    /// tests load them, so a build that passes its tests cannot panic here.
    pub fn embedded() -> &'static Self {
        static DATA: OnceLock<CombatData> = OnceLock::new();
        DATA.get_or_init(|| {
            Self::from_sources(COMBAT, &CLASSES).unwrap_or_else(|errors| {
                panic!("invalid embedded combat data:\n{}", errors.join("\n"))
            })
        })
    }

    /// Parses and validates `combat` (the global rules) and `classes` (one
    /// file per class). Every error names its file, and the class, ability
    /// and field it is about.
    pub fn from_sources(combat: Source<'_>, classes: &[Source<'_>]) -> Result<Self, Vec<String>> {
        let mut errors = Vec::new();
        let rules = match toml::from_str::<CombatRules>(combat.text) {
            Ok(mut rules) => {
                let reach = rules.melee_reach_mm;
                resolve_melee(&mut rules.shared_abilities, &mut [], reach);
                validate_rules(&rules, combat.path, &mut errors);
                Some(rules)
            }
            Err(error) => {
                errors.push(format!("{}: {}", combat.path, error.to_string().trim_end()));
                None
            }
        };
        let mut parsed = Vec::with_capacity(classes.len());
        for source in classes {
            match toml::from_str::<ClassData>(source.text) {
                Ok(mut class) => {
                    if let Some(rules) = &rules {
                        resolve_melee(&mut class.abilities, &mut class.units, rules.melee_reach_mm);
                    }
                    validate_class(&class, source.path, &mut errors);
                    parsed.push((source.path, class));
                }
                Err(error) => {
                    errors.push(format!("{}: {}", source.path, error.to_string().trim_end()))
                }
            }
        }
        for (index, (path, class)) in parsed.iter().enumerate() {
            if let Some((other, _)) = parsed[..index].iter().find(|(_, c)| c.id == class.id) {
                errors.push(format!(
                    "{path}: class `{}`: `id` is used twice (also in {other})",
                    class.id
                ));
            }
        }
        let class_paths: Vec<_> = classes.iter().map(|source| source.path).collect();
        let class_paths = class_paths.join(", ");
        let shared: &[AbilityData] = rules
            .as_ref()
            .map_or(&[], |rules| rules.shared_abilities.as_slice());
        let spells = index_spells(&parsed, (combat.path, shared), &mut errors);
        for (path, class) in &parsed {
            for ability in &class.abilities {
                let at = format!("{path}: class `{}` ability `{}`", class.id, ability.id);
                validate_ability(Some(class), ability, rules.as_ref(), &at, &mut errors);
            }
        }
        for ability in shared {
            let at = format!("{}: shared ability `{}`", combat.path, ability.id);
            validate_ability(None, ability, rules.as_ref(), &at, &mut errors);
        }
        validate_icons(&parsed, (combat.path, shared), &mut errors);
        let kits = spells.as_ref().map(|(spells, keys)| {
            build_kits(&parsed, shared, spells, keys, &class_paths, &mut errors)
        });
        if let Some((spells, keys)) = &spells {
            validate_units(&parsed, (shared, spells, keys), rules.as_ref(), &mut errors);
            validate_anchors(&parsed, (shared, spells, keys), &mut errors);
        }
        if let (Some((spells, keys)), Some(kits)) = (&spells, &kits) {
            validate_references(
                &parsed,
                (combat.path, shared),
                spells,
                keys,
                kits,
                rules.as_ref(),
                &mut errors,
            );
        }
        match (rules, spells, kits) {
            (Some(rules), Some((spells, keys)), Some(kits)) if errors.is_empty() => Ok(Self {
                rules,
                units: parsed
                    .iter()
                    .flat_map(|(_, class)| class.units.iter().cloned())
                    .collect(),
                anchors: parsed
                    .iter()
                    .flat_map(|(_, class)| class.anchors.iter().cloned())
                    .collect(),
                classes: parsed.into_iter().map(|(_, class)| class).collect(),
                spells,
                keys,
                kits,
                version: version(combat, classes),
            }),
            _ => Err(errors),
        }
    }

    /// Content hash of the files this data came from (FNV-1a 64 over each
    /// file's path and bytes, the rules first, then the classes in order).
    /// A match records it so its result and replay name the numbers played.
    pub const fn version(&self) -> u64 {
        self.version
    }

    /// [`Self::version`] as 16 hex digits, as logs and reports print it.
    pub fn version_hex(&self) -> String {
        format!("{:016x}", self.version)
    }

    pub const fn rules(&self) -> &CombatRules {
        &self.rules
    }

    pub fn classes(&self) -> &[ClassData] {
        &self.classes
    }

    /// Every unit of every class file (ADR 0110), in
    /// [`crate::spells::SummonId`] order.
    pub fn units(&self) -> &[UnitData] {
        &self.units
    }

    /// The place of the unit with this id among [`Self::units`].
    pub fn unit_index(&self, id: &str) -> Option<usize> {
        self.units.iter().position(|unit| unit.id == id)
    }

    /// Every anchor kind of every class file (ADR 0117), in
    /// [`crate::anchors::AnchorKind`] order.
    pub fn anchors(&self) -> &[AnchorData] {
        &self.anchors
    }

    /// The place of the anchor kind with this id among [`Self::anchors`].
    pub fn anchor_index(&self, id: &str) -> Option<usize> {
        self.anchors.iter().position(|anchor| anchor.id == id)
    }

    /// The class file with this id.
    pub fn class(&self, id: &str) -> Option<&ClassData> {
        self.classes.iter().find(|class| class.id == id)
    }

    /// The class file for one of the rules' classes, if there is one.
    pub fn class_of(&self, class: Class) -> Option<&ClassData> {
        self.class(class.id())
    }

    /// The kit of the class with this id: the spells its fighters may cast,
    /// in order, the included classes' abilities first (ADR 0095).
    pub fn kit(&self, id: &str) -> Option<&[SpellId]> {
        let index = self.classes.iter().position(|class| class.id == id)?;
        Some(&self.kits[index])
    }

    /// The kit of one of the rules' classes (empty if the data lacks it).
    pub fn kit_of(&self, class: Class) -> &[SpellId] {
        self.kit(class.id()).unwrap_or(&[])
    }

    /// Whether a seat may play `class`: the data defines it and marks it
    /// playable (ADR 0095).
    pub fn is_playable(&self, class: Class) -> bool {
        self.class_of(class).is_some_and(|class| class.playable)
    }

    /// Whether `class` is offered to players and bots everywhere outside
    /// custom matches (queued, ranked and challenge matches, hub worlds,
    /// practice): playable, not a test fixture (ADR 0099) and not
    /// custom-only (slice 4.1). The class picker lists only these outside
    /// a custom lobby, and bots pick only these.
    pub fn is_offered(&self, class: Class) -> bool {
        self.class_of(class)
            .is_some_and(|class| class.playable && !class.fixture && !class.custom_only)
    }

    /// Whether a player may choose `class` for a custom match: playable and
    /// not a test fixture, so a custom-only class (the test class) too.
    pub fn is_offered_in_custom(&self, class: Class) -> bool {
        self.class_of(class)
            .is_some_and(|class| class.playable && !class.fixture)
    }

    /// Whether `class` is kept for custom matches (`custom_only`, slice 4.1).
    pub fn is_custom_only(&self, class: Class) -> bool {
        self.class_of(class).is_some_and(|class| class.custom_only)
    }

    /// The ability `spell` is: one of a class file's, or a shared one of
    /// `combat.toml` (ADR 0104).
    ///
    /// # Panics
    ///
    /// If `spell` is not one of this data's spells.
    pub fn ability(&self, spell: SpellId) -> &AbilityData {
        match self.spells[spell.index()] {
            (Some(class), ability) => &self.classes[class].abilities[ability],
            (None, ability) => &self.rules.shared_abilities[ability],
        }
    }

    /// The class file that defines `spell`, or `None` for a shared ability
    /// every playable class has (ADR 0104).
    ///
    /// # Panics
    ///
    /// If `spell` is not one of this data's spells.
    pub fn owner(&self, spell: SpellId) -> Option<&ClassData> {
        self.spells[spell.index()]
            .0
            .map(|class| &self.classes[class])
    }

    /// The shared abilities every playable class's kit closes with
    /// (ADR 0104), in order.
    pub fn shared(&self) -> impl Iterator<Item = SpellId> + '_ {
        self.spells
            .iter()
            .enumerate()
            .filter(|(_, (owner, _))| owner.is_none())
            .map(|(index, _)| SpellId::new(index as u16))
    }

    /// How many abilities the class files define in all.
    pub fn spell_count(&self) -> usize {
        self.spells.len()
    }

    /// Every spell, in index order.
    pub fn spell_ids(&self) -> impl Iterator<Item = SpellId> {
        (0..self.spells.len() as u16).map(SpellId::new)
    }

    /// The spell whose ability id is `key`.
    pub fn spell_id(&self, key: &str) -> Option<SpellId> {
        self.keys.get(key).copied()
    }

    /// The school with id `key` (ADR 0107); `None` for "None" and for a
    /// name the data does not define.
    pub fn school(&self, key: &str) -> Option<crate::schools::School> {
        self.rules
            .schools
            .iter()
            .position(|school| school.id == key)
            .map(|index| crate::schools::School::new(index as u8))
    }

    /// `spell`'s school (ADR 0107), `None` for a schoolless ability.
    pub fn school_of(&self, spell: SpellId) -> Option<crate::schools::School> {
        self.school(&self.ability(spell).school)
    }
}

fn version(combat: Source<'_>, classes: &[Source<'_>]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for source in std::iter::once(&combat).chain(classes) {
        for &byte in source
            .path
            .as_bytes()
            .iter()
            .chain(&[0])
            .chain(source.text.as_bytes())
            .chain(&[0xff])
        {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}

/// Checks a time: in range, whole ticks, and above zero when `positive`.
fn check_time(ms: u32, positive: bool, at: &str, field: &str, errors: &mut Vec<String>) {
    if positive && ms == 0 {
        errors.push(format!("{at}: `{field}` must be above 0"));
    } else if ms > MAX_TIME_MS {
        errors.push(format!(
            "{at}: `{field}` {ms} ms is longer than {MAX_TIME_MS} ms"
        ));
    } else if !is_whole_ticks(ms) {
        errors.push(format!(
            "{at}: `{field}` {ms} ms is not a whole number of ticks (use multiples of 100 ms)"
        ));
    }
}

fn check_range(value: u32, min: u32, max: u32, at: &str, field: &str, errors: &mut Vec<String>) {
    if !(min..=max).contains(&value) {
        errors.push(format!(
            "{at}: `{field}` is {value}, must be {min} to {max}"
        ));
    }
}

#[cfg(test)]
mod tests;
