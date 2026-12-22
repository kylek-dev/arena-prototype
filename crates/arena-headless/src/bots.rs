//! Bot priority lists in data (ADR 0126): for each class, an ordered list of
//! rules naming an ability of its kit, whom it is used on and when, read
//! from the TOML files in `assets/data/bots/`. The policy
//! ([`crate::policy::decide`]) walks the list every tick and uses the first
//! rule whose ability is ready and whose conditions hold. The files are
//! embedded at compile time and validated once, on first use, against the
//! embedded combat data. The format and its vocabulary are in
//! `docs/BOTS.md`.
//!
//! Bot data is not combat data: it never changes the rules or their data
//! version, and the server never reads it.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use arena_sim::TICKS_PER_SECOND;
use arena_sim::anchors::AnchorKind;
use arena_sim::arena::{CastAction, Combatant, Position};
use arena_sim::auras::AuraEffect;
use arena_sim::classes::{Class, Resource};
use arena_sim::conditions::{UnitView, holds_in};
use arena_sim::data::{CombatData, Source};
use arena_sim::spells::{Control, SpellId, SpellTarget, SummonId, class_kit};
use serde::Deserialize;

use crate::policy::Rng;

/// Every bot file, embedded. A class with no file of its own plays the
/// list of the first class it `includes` (the melee fixture plays the test
/// class's); every class a seat may play must have one or the other.
pub const BOT_FILES: [Source<'static>; 10] = [
    Source {
        path: "assets/data/bots/gladiator.toml",
        text: include_str!("../../../assets/data/bots/gladiator.toml"),
    },
    Source {
        path: "assets/data/bots/nightblade.toml",
        text: include_str!("../../../assets/data/bots/nightblade.toml"),
    },
    Source {
        path: "assets/data/bots/plaguedoctor.toml",
        text: include_str!("../../../assets/data/bots/plaguedoctor.toml"),
    },
    Source {
        path: "assets/data/bots/sunwarden.toml",
        text: include_str!("../../../assets/data/bots/sunwarden.toml"),
    },
    Source {
        path: "assets/data/bots/necromancer.toml",
        text: include_str!("../../../assets/data/bots/necromancer.toml"),
    },
    Source {
        path: "assets/data/bots/bloodbinder.toml",
        text: include_str!("../../../assets/data/bots/bloodbinder.toml"),
    },
    Source {
        path: "assets/data/bots/tidesinger.toml",
        text: include_str!("../../../assets/data/bots/tidesinger.toml"),
    },
    Source {
        path: "assets/data/bots/test.toml",
        text: include_str!("../../../assets/data/bots/test.toml"),
    },
    Source {
        path: "assets/data/bots/riftcaller.toml",
        text: include_str!("../../../assets/data/bots/riftcaller.toml"),
    },
    Source {
        path: "assets/data/bots/wildkeeper.toml",
        text: include_str!("../../../assets/data/bots/wildkeeper.toml"),
    },
];

/// Most rules one list may hold.
pub const MAX_RULES: usize = 64;
/// Most conditions one rule may hold.
pub const MAX_CONDITIONS: usize = 8;
/// Longest wait a condition may name (`at_least_ms`).
pub const MAX_WAIT_MS: u32 = 60_000;
/// Longest distance a condition may name, in millimetres (a spell's range
/// is a `u16`).
pub const MAX_DISTANCE_MM: u32 = u16::MAX as u32;
/// Most enemies an `EnemiesWithin` may ask for (a full team).
pub const MAX_ENEMIES: u32 = arena_sim::map::MAX_TEAM as u32;

/// One bot file (`assets/data/bots/<class>.toml`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BotFile {
    /// The class it plays (a [`Class::id`]).
    pub class: String,
    /// How near the middle of the floor a bot with nobody in sight stops
    /// walking to it, in millimetres (1 to [`MAX_DISTANCE_MM`]).
    pub search_arrive_mm: u32,
    /// Its rules, highest priority first.
    pub rules: Vec<RuleData>,
}

/// One rule of a list, as written: an ability to use, or a hold.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleData {
    /// The ability it uses: an id in the class's kit. Exactly one of
    /// `ability` and `hold`.
    #[serde(default)]
    pub ability: Option<String>,
    /// A hold: when its conditions hold, no later rule fires this tick and
    /// the bot presses no attack input (it still moves). For an immunity
    /// that a hostile action ends, or a stealth kept for an ambush.
    #[serde(default)]
    pub hold: bool,
    /// Whom it is used on. Default: `Self` for an ability aimed at oneself
    /// or a friend, else `Target`.
    #[serde(default)]
    pub on: Option<On>,
    /// Conditions that must all hold, besides the ability being usable.
    #[serde(default)]
    pub when: Vec<ConditionData>,
    /// Once everything else holds, the chance in percent that the rule
    /// fires this tick (1 to 100; default 100). A failed roll passes to the
    /// next rule.
    #[serde(default)]
    pub chance_percent: Option<u32>,
    /// Opt in to closing in: while the rule's ability is usable and every
    /// condition holds but the target it chases is out of the ability's
    /// range, the bot closes to 80% of that range rather than its basic
    /// spell's (Heartseize's 20 m from a caster's 24 m). Only on a rule
    /// aimed at the target (`on = "Target"`, the default for an enemy
    /// ability). Default false.
    #[serde(default)]
    pub close_in: bool,
}

/// Whom a rule's ability is used on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum On {
    /// The enemy the bot chases (players first, then summons).
    Target,
    /// The bot itself (self and friendly abilities).
    #[serde(rename = "Self")]
    Me,
    /// Each enemy, player or summon, in roster order: the first that
    /// meets the conditions and is in range.
    AnyEnemy,
    /// Each enemy player other than the bot's target, nearest first.
    OtherEnemy,
    /// Each enemy summon or companion, nearest first.
    EnemyUnit,
    /// Each allied player other than the bot, the most hurt (lowest share
    /// of its pool) first, then the nearest.
    Ally,
}

/// A condition as written (`when = [{ type = "...", ... }]`). "Target"
/// conditions read the rule's target: the enemy the rule aims at, or for a
/// rule on oneself the enemy the bot chases (they fail without one).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum ConditionData {
    /// The bot holds at least `amount` of `resource`.
    ResourceAtLeast { resource: String, amount: u32 },
    /// The bot holds less than `amount` of `resource`.
    ResourceBelow { resource: String, amount: u32 },
    /// The bot's health is below `percent` of its pool.
    HealthBelow { percent: u32 },
    /// The bot's health is above `percent` of its pool.
    HealthAbove { percent: u32 },
    /// The target's health is below `percent` of its pool.
    TargetHealthBelow { percent: u32 },
    /// The target's health is above `percent` of its pool.
    TargetHealthAbove { percent: u32 },
    /// The target has been casting or channelling for at least
    /// `at_least_ms` (a reaction time; 0: any cast).
    TargetCasting {
        #[serde(default)]
        at_least_ms: u32,
    },
    /// The target is within `mm`, or within the range of the ability
    /// `range_of` (exactly one of the two).
    TargetWithin {
        #[serde(default)]
        mm: Option<u32>,
        #[serde(default)]
        range_of: Option<String>,
    },
    /// The target is farther than `mm`, or than the range of `range_of`.
    TargetBeyond {
        #[serde(default)]
        mm: Option<u32>,
        #[serde(default)]
        range_of: Option<String>,
    },
    /// The bot bears an aura of `ability` (from anyone).
    HasAura { ability: String },
    /// The bot bears no aura of `ability`.
    LacksAura { ability: String },
    /// The target bears an aura of `ability`; with `own` (the default)
    /// only one the bot left.
    TargetHasAura {
        ability: String,
        #[serde(default = "own_by_default")]
        own: bool,
    },
    /// The target bears no such aura.
    TargetLacksAura {
        ability: String,
        #[serde(default = "own_by_default")]
        own: bool,
    },
    /// The target is under `control` (`Stun`, `Incapacitate`, `Fear`,
    /// `Silence`, `Root` or `Disarm`).
    TargetControlled { control: Control },
    /// The target is stunned, incapacitated or feared.
    TargetLostControl,
    /// The target is neither stunned, incapacitated nor feared.
    TargetFree,
    /// The target bears an absorb shield.
    TargetShielded,
    /// The target is rooted or slowed (Chainsweep's larger gain).
    TargetSnared,
    /// The bot bears an effect the rule's own cleanse takes (its types and
    /// categories, from the ability's data): Burn Clean's damage over
    /// time. The rule's ability must cleanse.
    Afflicted,
    /// The target (an ally, for an `Ally` rule) bears such an effect.
    TargetAfflicted,
    /// The target bears a buff the rule's own purge takes (its types and
    /// tiers, from the ability's data): Rend the Ward's shield or Magic
    /// buff. The rule's ability must purge.
    TargetPurgeable,
    /// None of what the rule's ability does to its target is refused by
    /// the target's immunities, read from the ability's data: its damage
    /// (all damage or its categories), its debuffs (crowd control, roots
    /// and slows, every harmful effect) and its knockbacks, pulls and
    /// teleports. Numbroot Dart's slow on a target immune to slows. The
    /// rule's ability must do one of these.
    TargetNotImmune,
    /// The bot is rooted or slowed.
    Snared,
    /// The bot has been stunned, incapacitated or feared for at least
    /// `at_least_ms` since it first saw it (Break Free).
    LostControlFor { at_least_ms: u32 },
    /// The rule's ability holds at least `count` charges.
    ChargesAtLeast { count: u32 },
    /// The ability `ability` of the bot's kit is off cooldown.
    Ready { ability: String },
    /// The ability `ability` of the bot's kit is cooling down.
    Cooling { ability: String },
    /// At least `at_least` enemies (players or summons) stand within
    /// `within_mm` of the bot, or within the reach of the ability
    /// `range_of` (exactly one of the two): its range, or for one with none
    /// (a `Self` area) its area's reach, a circle's or cone's radius or a
    /// line's length; with `marked_with`, only the rule's target and
    /// enemies bearing the bot's own aura of one of those abilities count.
    EnemiesWithin {
        #[serde(default)]
        within_mm: Option<u32>,
        #[serde(default)]
        range_of: Option<String>,
        at_least: u32,
        #[serde(default)]
        marked_with: Vec<String>,
    },
    /// An enemy summon or companion stands within `within_mm`.
    EnemyUnitWithin { within_mm: u32 },
    /// The bot has at least `count` living summons of `unit` (a unit of
    /// its class's `[[units]]`): "I have at least two Ghouls".
    SummonsAtLeast { unit: String, count: u32 },
    /// One of the bot's living `unit`s stands within `within_mm` of the
    /// rule's target, centre to centre: "a Ghoul beside the target"
    /// (Clutching Dead's longer stun, Carrion Bloom's burst).
    SummonNearTarget { unit: String, within_mm: u32 },
    /// The bot holds at least `count` idle anchors of `anchor` (a kind of
    /// its class's `[[anchors]]`): "two Tears out".
    AnchorsAtLeast { anchor: String, count: u32 },
    /// It holds fewer than `count` (1 to the kind's highest cap): "room
    /// for another Tear".
    AnchorsBelow { anchor: String, count: u32 },
    /// At least `at_least` enemies it may target (players or summons)
    /// stand within `within_mm` of one of its idle anchors of `anchor`:
    /// "an enemy beside a Tear" (Seam Collapse).
    EnemyNearAnchor {
        anchor: String,
        within_mm: u32,
        #[serde(default = "one")]
        at_least: u32,
    },
    /// One of its idle anchors of `anchor` stands within `within_mm` of
    /// the rule's target, centre to centre (Misplace's Tear near the
    /// target).
    AnchorNearTarget { anchor: String, within_mm: u32 },
    /// The bot's companion stands under `order` (ADR 0111): `Heel` (no
    /// order), `Guard` of the rule's target (an ally, or the bot itself on
    /// a `Self` rule) or `Harry` of the rule's target (an enemy). Fails
    /// with no companion standing.
    CompanionOrder { order: CompanionOrderData },
    /// The bot's companion stands, but not under that order (at the rule's
    /// target for `Guard` and `Harry`): "the hound is not guarding this
    /// ally yet".
    CompanionOrderNot { order: CompanionOrderData },
    /// No enemy player that is free (not stunned, incapacitated or feared)
    /// stands within `within_mm` of the bot: a timed cast here is not cut
    /// short by a melee's interrupt (the Wildkeeper's heals and Drowsing
    /// Pollen wait for a control or distance).
    NoFreeEnemyWithin { within_mm: u32 },
    /// The bot is in combat (it dealt or took damage within
    /// `resources.out_of_combat_ms`, ADR 0112).
    InCombat,
    /// The bot is out of combat.
    OutOfCombat,
    /// The bot has a bond partner: a living unit bearing its
    /// `one_per_caster` link (ADR 0113: Kinbond; Threadwalk's target).
    HasBond,
    /// It has none (Kinbond is not out).
    LacksBond,
    /// It has a bond partner standing farther than `mm` from it
    /// (Threadwalk to a partner who ran off).
    PartnerBeyond { mm: u32 },
    /// The rule's ability would complete on the beat (ADR 0108, the
    /// Tidesinger's Call and Response): it is on the global cooldown with
    /// a school, and the bot's beat runs in another school with longer
    /// left than the ability's cast. The rule's ability must keep the beat
    /// and the class must have one.
    OnBeat,
    /// Each crowd control the rule's ability leaves would land on the
    /// target at `at_least_percent` (1–100) of its full duration or more
    /// under the target's diminishing returns (ADR 0098): not into an
    /// immunity, nor a duration halved. The rule's ability must control.
    TargetDrAllows { at_least_percent: u32 },
}

/// A companion's order, as bot conditions name it (ADR 0111: Send the
/// Hound's Heel, Guard and Harry).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum CompanionOrderData {
    Heel,
    Guard,
    Harry,
}

const fn own_by_default() -> bool {
    true
}

const fn one() -> u32 {
    1
}

/// A resolved rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    /// The ability it uses; `None` for a hold.
    pub ability: Option<SpellId>,
    pub on: On,
    pub when: Vec<Condition>,
    /// 1 to 100.
    pub chance_percent: u32,
    /// Close in to 80% of the ability's range when only range keeps the
    /// rule from firing ([`close_in_reach`]).
    pub close_in: bool,
}

/// A resolved condition: ids as [`SpellId`]s, times in ticks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Condition {
    ResourceAtLeast(Resource, u32),
    ResourceBelow(Resource, u32),
    HealthBelow(u32),
    HealthAbove(u32),
    TargetHealthBelow(u32),
    TargetHealthAbove(u32),
    TargetCasting {
        ticks: u32,
    },
    TargetWithin {
        mm: u32,
    },
    TargetBeyond {
        mm: u32,
    },
    HasAura(SpellId),
    LacksAura(SpellId),
    TargetHasAura {
        spell: SpellId,
        own: bool,
    },
    TargetLacksAura {
        spell: SpellId,
        own: bool,
    },
    TargetControlled(Control),
    TargetLostControl,
    TargetFree,
    TargetShielded,
    TargetSnared,
    Afflicted,
    TargetAfflicted,
    TargetPurgeable,
    TargetNotImmune,
    Snared,
    LostControlFor {
        ticks: u64,
    },
    ChargesAtLeast(u32),
    Ready(SpellId),
    Cooling(SpellId),
    EnemiesWithin {
        within_mm: u32,
        at_least: u32,
        marked_with: Vec<SpellId>,
        /// Counted around the bot's companion of this kind, not the bot:
        /// `range_of` an area the companion carries (Bristling Howl).
        around: Option<SummonId>,
    },
    EnemyUnitWithin {
        within_mm: u32,
    },
    SummonsAtLeast {
        kind: SummonId,
        count: u32,
    },
    SummonNearTarget {
        kind: SummonId,
        within_mm: u32,
    },
    AnchorsAtLeast {
        kind: AnchorKind,
        count: u32,
    },
    AnchorsBelow {
        kind: AnchorKind,
        count: u32,
    },
    EnemyNearAnchor {
        kind: AnchorKind,
        within_mm: u32,
        at_least: u32,
    },
    AnchorNearTarget {
        kind: AnchorKind,
        within_mm: u32,
    },
    CompanionOrder(CompanionOrderData),
    CompanionOrderNot(CompanionOrderData),
    NoFreeEnemyWithin {
        within_mm: u32,
    },
    InCombat,
    OutOfCombat,
    HasBond,
    LacksBond,
    PartnerBeyond {
        mm: u32,
    },
    OnBeat,
    TargetDrAllows {
        at_least_percent: u32,
    },
}

/// Every class's resolved list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BotData {
    lists: BTreeMap<Class, Vec<Rule>>,
    /// Each list's `search_arrive_mm`.
    search_arrive_mm: BTreeMap<Class, u32>,
}

/// Milliseconds to the nearest tick: bot reaction times need not be whole
/// ticks (667 ms is 20 ticks at 30 Hz).
/// How far `spell` reaches: its range, or for one with none (a `Self`
/// area) its area's radius (a circle's or cone's) or length (a line's).
fn reach_of(spell: SpellId) -> u32 {
    let spell = spell.spell();
    // A relayed self area's range is how far its companion may stand (ADR
    // 0111: Bristling Howl's 40 m); its reach is the area's, around the
    // companion ([`carried_by`]).
    if spell.range > 0 && carried_by(spell).is_none() {
        return u32::from(spell.range);
    }
    match spell.area.as_ref().map(|area| area.shape) {
        Some(
            arena_sim::area::Shape::Circle { radius, .. }
            | arena_sim::area::Shape::Cone { radius, .. },
        ) => radius,
        Some(arena_sim::area::Shape::Line { length, .. }) => length,
        _ => 0,
    }
}

/// The companion a `Self` ability's area sits on (ADR 0111): an `Always`
/// relay's unit.
fn carried_by(spell: &arena_sim::spells::Spell) -> Option<SummonId> {
    spell
        .relay
        .filter(|relay| {
            relay.mode == arena_sim::data::RelayMode::Always
                && spell.target == SpellTarget::SelfTarget
                && spell.area.is_some()
        })
        .map(|relay| relay.summon)
}

pub fn ms_to_ticks(ms: u32) -> u32 {
    ((u64::from(ms) * TICKS_PER_SECOND + 500) / 1_000) as u32
}

impl BotData {
    /// The embedded bot files, validated against the embedded combat data.
    ///
    /// # Panics
    ///
    /// If they are invalid: `cargo test` checks them.
    pub fn embedded() -> &'static Self {
        static DATA: OnceLock<BotData> = OnceLock::new();
        DATA.get_or_init(|| {
            Self::from_sources(&BOT_FILES).unwrap_or_else(|errors| {
                panic!("invalid embedded bot data:\n{}", errors.join("\n"))
            })
        })
    }

    /// Parses and validates bot files against the embedded combat data.
    /// Every error names its file, rule and field.
    pub fn from_sources(sources: &[Source<'_>]) -> Result<Self, Vec<String>> {
        let mut errors = Vec::new();
        let mut lists = BTreeMap::new();
        let mut search_arrive_mm = BTreeMap::new();
        for source in sources {
            let file = match toml::from_str::<BotFile>(source.text) {
                Ok(file) => file,
                Err(error) => {
                    errors.push(format!("{}: {}", source.path, error.to_string().trim_end()));
                    continue;
                }
            };
            let Some(class) = Class::from_id(&file.class) else {
                errors.push(format!("{}: unknown class `{}`", source.path, file.class));
                continue;
            };
            if lists.contains_key(&class) {
                errors.push(format!(
                    "{}: class `{}` has a bot list already",
                    source.path, file.class
                ));
                continue;
            }
            if !class_kit(class).playable {
                errors.push(format!(
                    "{}: class `{}` cannot be played yet (`playable = false`); its bots wait for its kit",
                    source.path, file.class
                ));
                continue;
            }
            let rules = resolve_list(class, &file, source.path, &mut errors);
            if !(1..=MAX_DISTANCE_MM).contains(&file.search_arrive_mm) {
                errors.push(format!(
                    "{}: `search_arrive_mm` is {}, must be 1 to {MAX_DISTANCE_MM}",
                    source.path, file.search_arrive_mm
                ));
            }
            lists.insert(class, rules);
            search_arrive_mm.insert(class, file.search_arrive_mm);
        }
        let data = Self {
            lists,
            search_arrive_mm,
        };
        // Every class a seat may play has a list, its own or an included
        // class's.
        for class in Class::ALL {
            if class_kit(class).playable && data.rules_for(class).is_empty() {
                errors.push(format!(
                    "class `{}` is playable but has no bot list (add assets/data/bots/{}.toml)",
                    class.id(),
                    class.id()
                ));
            }
        }
        if errors.is_empty() {
            Ok(data)
        } else {
            Err(errors)
        }
    }

    /// The class whose list `class` plays: its own, else the first
    /// included class's.
    fn list_of(&self, class: Class) -> Option<Class> {
        if self.lists.contains_key(&class) {
            return Some(class);
        }
        CombatData::embedded()
            .class_of(class)
            .and_then(|file| file.includes.first())
            .and_then(|id| Class::from_id(id))
            .filter(|included| self.lists.contains_key(included))
    }

    /// `class`'s rules: its own list, else the first included class's.
    pub fn rules_for(&self, class: Class) -> &[Rule] {
        self.list_of(class)
            .and_then(|list| self.lists.get(&list))
            .map_or(&[], Vec::as_slice)
    }

    /// How near the middle of the floor `class`'s bots stop when nobody is
    /// in sight (its list's `search_arrive_mm`); `None` without a list.
    pub fn search_arrive_mm(&self, class: Class) -> Option<u32> {
        self.list_of(class)
            .and_then(|list| self.search_arrive_mm.get(&list).copied())
    }
}

fn resolve_list(class: Class, file: &BotFile, path: &str, errors: &mut Vec<String>) -> Vec<Rule> {
    let kit = class_kit(class);
    if file.rules.is_empty() {
        errors.push(format!("{path}: `rules` is empty"));
    }
    if file.rules.len() > MAX_RULES {
        errors.push(format!(
            "{path}: {} rules, at most {MAX_RULES}",
            file.rules.len()
        ));
    }
    let in_kit = |id: &str, at: &str, field: &str, errors: &mut Vec<String>| -> Option<SpellId> {
        match SpellId::from_key(id) {
            None => {
                errors.push(format!("{at}: `{field}`: unknown ability `{id}`"));
                None
            }
            Some(spell) if !kit.knows(spell) => {
                errors.push(format!(
                    "{at}: `{field}`: `{id}` is not in the `{}` kit",
                    class.id()
                ));
                None
            }
            Some(spell) => Some(spell),
        }
    };
    let known = |id: &str, at: &str, field: &str, errors: &mut Vec<String>| -> Option<SpellId> {
        let spell = SpellId::from_key(id);
        if spell.is_none() {
            errors.push(format!("{at}: `{field}`: unknown ability `{id}`"));
        }
        spell
    };
    let mut rules = Vec::new();
    for (index, data) in file.rules.iter().enumerate() {
        let name = data.ability.as_deref().unwrap_or("hold");
        let at = format!("{path}: rule {} (`{name}`)", index + 1);
        let (ability, on) = match (&data.ability, data.hold) {
            (Some(_), true) | (None, false) => {
                errors.push(format!("{at}: exactly one of `ability` and `hold = true`"));
                continue;
            }
            (None, true) => {
                if data.on.is_some() || data.chance_percent.is_some() {
                    errors.push(format!("{at}: a hold takes no `on` or `chance_percent`"));
                }
                (None, On::Me)
            }
            (Some(id), false) => {
                let Some(ability) = in_kit(id, &at, "ability", errors) else {
                    continue;
                };
                let on = resolve_on(ability, data.on, &at, errors);
                (Some(ability), on)
            }
        };
        if data.close_in && (ability.is_none() || on != On::Target) {
            errors.push(format!(
                "{at}: `close_in` needs an ability aimed at the target (`on = \"Target\"`)"
            ));
        }
        let chance_percent = data.chance_percent.unwrap_or(100);
        if !(1..=100).contains(&chance_percent) {
            errors.push(format!(
                "{at}: `chance_percent` is {chance_percent}, must be 1 to 100"
            ));
        }
        if data.when.len() > MAX_CONDITIONS {
            errors.push(format!(
                "{at}: {} conditions, at most {MAX_CONDITIONS}",
                data.when.len()
            ));
        }
        let mut when = Vec::new();
        for (number, condition) in data.when.iter().enumerate() {
            let at = format!("{at}, condition {}", number + 1);
            if let Some(condition) =
                resolve_condition(class, ability, condition, &at, errors, &in_kit, &known)
            {
                when.push(condition);
            }
        }
        rules.push(Rule {
            ability,
            on,
            when,
            chance_percent,
            close_in: data.close_in,
        });
    }
    rules
}

/// Whom a rule of `ability` aims at: `on` as written, or the default for
/// the ability's target; an error if it does not fit.
fn resolve_on(ability: SpellId, on: Option<On>, at: &str, errors: &mut Vec<String>) -> On {
    let target = ability.spell().target;
    // An ability aimed at the bond partner (Threadwalk) is used on it
    // alone: `Ally`, whose candidate is the partner ([`pick`]).
    if ability.spell().bond_partner {
        let on = on.unwrap_or(On::Ally);
        if on != On::Ally {
            errors.push(format!(
                "{at}: `on = {on:?}` does not fit an ability aimed at the bond partner (`Ally`)"
            ));
        }
        return on;
    }
    let aims_at_self = matches!(
        target,
        SpellTarget::SelfTarget | SpellTarget::Friendly | SpellTarget::NoTarget
    );
    let on = on.unwrap_or(if aims_at_self { On::Me } else { On::Target });
    let fits = match on {
        // A ground ability on oneself lands at the bot's feet.
        On::Me => {
            aims_at_self || matches!(target, SpellTarget::EnemyOrFriendly | SpellTarget::Ground)
        }
        On::Ally => matches!(
            target,
            SpellTarget::Friendly
                | SpellTarget::FriendlyNotSelf
                | SpellTarget::Ground
                | SpellTarget::EnemyOrFriendly
                | SpellTarget::EnemyOrFriendlyNotSelf
        ),
        _ => matches!(
            target,
            SpellTarget::Enemy
                | SpellTarget::Ground
                | SpellTarget::EnemyOrFriendly
                | SpellTarget::EnemyOrFriendlyNotSelf
        ),
    };
    if !fits {
        errors.push(format!(
            "{at}: `on = {on:?}` does not fit an ability aimed at {target:?}"
        ));
    }
    on
}

type Lookup<'a> = dyn Fn(&str, &str, &str, &mut Vec<String>) -> Option<SpellId> + 'a;

fn resolve_condition(
    class: Class,
    ability: Option<SpellId>,
    data: &ConditionData,
    at: &str,
    errors: &mut Vec<String>,
    in_kit: &Lookup<'_>,
    known: &Lookup<'_>,
) -> Option<Condition> {
    let percent = |value: u32, low: u32, high: u32, errors: &mut Vec<String>| {
        if !(low..=high).contains(&value) {
            errors.push(format!(
                "{at}: `percent` is {value}, must be {low} to {high}"
            ));
        }
        value
    };
    let resource = |id: &str, amount: u32, errors: &mut Vec<String>| -> Option<(Resource, u32)> {
        let Some(resource) = Resource::from_name(id) else {
            errors.push(format!("{at}: `resource`: unknown resource `{id}`"));
            return None;
        };
        let Some(kit) = class_kit(class).resource(resource) else {
            errors.push(format!(
                "{at}: `resource`: the `{}` class has no {id}",
                class.id()
            ));
            return None;
        };
        if amount == 0 || amount > kit.max {
            errors.push(format!(
                "{at}: `amount` is {amount}, must be 1 to {id}'s maximum {}",
                kit.max
            ));
        }
        Some((resource, amount))
    };
    let distance =
        |mm: Option<u32>, range_of: &Option<String>, errors: &mut Vec<String>| match (mm, range_of)
        {
            (Some(mm), None) => {
                if !(1..=MAX_DISTANCE_MM).contains(&mm) {
                    errors.push(format!(
                        "{at}: `mm` is {mm}, must be 1 to {MAX_DISTANCE_MM}"
                    ));
                }
                Some(mm)
            }
            (None, Some(id)) => {
                known(id, at, "range_of", errors).map(|spell| u32::from(spell.spell().range))
            }
            _ => {
                errors.push(format!("{at}: exactly one of `mm` and `range_of`"));
                None
            }
        };
    let wait = |ms: u32, errors: &mut Vec<String>| {
        if ms > MAX_WAIT_MS {
            errors.push(format!(
                "{at}: `at_least_ms` is {ms}, at most {MAX_WAIT_MS}"
            ));
        }
        ms_to_ticks(ms)
    };
    let within = |mm: u32, errors: &mut Vec<String>| {
        if !(1..=MAX_DISTANCE_MM).contains(&mm) {
            errors.push(format!(
                "{at}: `within_mm` is {mm}, must be 1 to {MAX_DISTANCE_MM}"
            ));
        }
        mm
    };
    Some(match data {
        ConditionData::ResourceAtLeast {
            resource: id,
            amount,
        } => {
            let (resource, amount) = resource(id, *amount, errors)?;
            Condition::ResourceAtLeast(resource, amount)
        }
        ConditionData::ResourceBelow {
            resource: id,
            amount,
        } => {
            let (resource, amount) = resource(id, *amount, errors)?;
            Condition::ResourceBelow(resource, amount)
        }
        ConditionData::HealthBelow { percent: p } => {
            Condition::HealthBelow(percent(*p, 1, 100, errors))
        }
        ConditionData::HealthAbove { percent: p } => {
            Condition::HealthAbove(percent(*p, 0, 99, errors))
        }
        ConditionData::TargetHealthBelow { percent: p } => {
            Condition::TargetHealthBelow(percent(*p, 1, 100, errors))
        }
        ConditionData::TargetHealthAbove { percent: p } => {
            Condition::TargetHealthAbove(percent(*p, 0, 99, errors))
        }
        ConditionData::TargetCasting { at_least_ms } => Condition::TargetCasting {
            ticks: wait(*at_least_ms, errors),
        },
        ConditionData::TargetWithin { mm, range_of } => Condition::TargetWithin {
            mm: distance(*mm, range_of, errors)?,
        },
        ConditionData::TargetBeyond { mm, range_of } => Condition::TargetBeyond {
            mm: distance(*mm, range_of, errors)?,
        },
        ConditionData::HasAura { ability } => {
            Condition::HasAura(known(ability, at, "ability", errors)?)
        }
        ConditionData::LacksAura { ability } => {
            Condition::LacksAura(known(ability, at, "ability", errors)?)
        }
        ConditionData::TargetHasAura { ability, own } => Condition::TargetHasAura {
            spell: known(ability, at, "ability", errors)?,
            own: *own,
        },
        ConditionData::TargetLacksAura { ability, own } => Condition::TargetLacksAura {
            spell: known(ability, at, "ability", errors)?,
            own: *own,
        },
        ConditionData::TargetControlled { control } => Condition::TargetControlled(*control),
        ConditionData::TargetLostControl => Condition::TargetLostControl,
        ConditionData::TargetFree => Condition::TargetFree,
        ConditionData::TargetShielded => Condition::TargetShielded,
        ConditionData::TargetSnared => Condition::TargetSnared,
        ConditionData::Afflicted | ConditionData::TargetAfflicted => {
            if ability.and_then(cleanse_of).is_none() {
                errors.push(format!(
                    "{at}: `Afflicted` and `TargetAfflicted` need a rule whose ability cleanses"
                ));
            }
            if matches!(data, ConditionData::Afflicted) {
                Condition::Afflicted
            } else {
                Condition::TargetAfflicted
            }
        }
        ConditionData::TargetPurgeable => {
            if ability.and_then(purge_of).is_none() {
                errors.push(format!(
                    "{at}: `TargetPurgeable` needs a rule whose ability purges"
                ));
            }
            Condition::TargetPurgeable
        }
        ConditionData::TargetNotImmune => {
            if !ability.is_some_and(refusable) {
                errors.push(format!(
                    "{at}: `TargetNotImmune` needs a rule whose ability harms its target"
                ));
            }
            Condition::TargetNotImmune
        }
        ConditionData::Snared => Condition::Snared,
        ConditionData::LostControlFor { at_least_ms } => {
            if *at_least_ms == 0 {
                errors.push(format!("{at}: `at_least_ms` must be above 0"));
            }
            Condition::LostControlFor {
                ticks: u64::from(wait(*at_least_ms, errors)),
            }
        }
        ConditionData::ChargesAtLeast { count } => {
            let charges = ability.map_or(0, |ability| ability.spell().charges);
            if *count == 0 || *count > charges {
                errors.push(format!(
                    "{at}: `count` is {count}, must be 1 to the ability's {charges} charges"
                ));
            }
            Condition::ChargesAtLeast(*count)
        }
        ConditionData::Ready { ability } => {
            Condition::Ready(in_kit(ability, at, "ability", errors)?)
        }
        ConditionData::Cooling { ability } => {
            Condition::Cooling(in_kit(ability, at, "ability", errors)?)
        }
        ConditionData::EnemiesWithin {
            within_mm,
            range_of,
            at_least,
            marked_with,
        } => {
            let (reach, around) = match (within_mm, range_of) {
                (Some(mm), None) => (within(*mm, errors), None),
                (None, Some(id)) => known(id, at, "range_of", errors).map_or((0, None), |spell| {
                    (reach_of(spell), carried_by(spell.spell()))
                }),
                _ => {
                    errors.push(format!("{at}: exactly one of `within_mm` and `range_of`"));
                    (0, None)
                }
            };
            if !(1..=MAX_ENEMIES).contains(at_least) {
                errors.push(format!(
                    "{at}: `at_least` is {at_least}, must be 1 to {MAX_ENEMIES}"
                ));
            }
            let marked: Vec<SpellId> = marked_with
                .iter()
                .filter_map(|id| known(id, at, "marked_with", errors))
                .collect();
            Condition::EnemiesWithin {
                within_mm: reach,
                at_least: *at_least,
                marked_with: marked,
                around,
            }
        }
        ConditionData::EnemyUnitWithin { within_mm } => Condition::EnemyUnitWithin {
            within_mm: within(*within_mm, errors),
        },
        ConditionData::SummonsAtLeast { unit, count } => {
            let kind = own_unit(class, unit, at, errors)?;
            let most = most_units(kind);
            if *count == 0 || *count > most {
                errors.push(format!(
                    "{at}: `count` is {count}, must be 1 to the {} most `{unit}` can be ({most})",
                    class.id()
                ));
            }
            Condition::SummonsAtLeast {
                kind,
                count: *count,
            }
        }
        ConditionData::SummonNearTarget { unit, within_mm } => Condition::SummonNearTarget {
            kind: own_unit(class, unit, at, errors)?,
            within_mm: within(*within_mm, errors),
        },
        ConditionData::AnchorsAtLeast { anchor, count } => {
            let kind = own_anchor(class, anchor, at, errors)?;
            anchor_count(kind, *count, anchor, at, errors);
            Condition::AnchorsAtLeast {
                kind,
                count: *count,
            }
        }
        ConditionData::AnchorsBelow { anchor, count } => {
            let kind = own_anchor(class, anchor, at, errors)?;
            anchor_count(kind, *count, anchor, at, errors);
            Condition::AnchorsBelow {
                kind,
                count: *count,
            }
        }
        ConditionData::EnemyNearAnchor {
            anchor,
            within_mm,
            at_least,
        } => {
            if !(1..=MAX_ENEMIES).contains(at_least) {
                errors.push(format!(
                    "{at}: `at_least` is {at_least}, must be 1 to {MAX_ENEMIES}"
                ));
            }
            Condition::EnemyNearAnchor {
                kind: own_anchor(class, anchor, at, errors)?,
                within_mm: within(*within_mm, errors),
                at_least: *at_least,
            }
        }
        ConditionData::AnchorNearTarget { anchor, within_mm } => Condition::AnchorNearTarget {
            kind: own_anchor(class, anchor, at, errors)?,
            within_mm: within(*within_mm, errors),
        },
        ConditionData::CompanionOrder { order } | ConditionData::CompanionOrderNot { order } => {
            let has_companion = CombatData::embedded()
                .class_of(class)
                .is_some_and(|file| file.units.iter().any(|unit| unit.companion.is_some()));
            if !has_companion {
                errors.push(format!("{at}: the `{}` class has no companion", class.id()));
            }
            if matches!(data, ConditionData::CompanionOrder { .. }) {
                Condition::CompanionOrder(*order)
            } else {
                Condition::CompanionOrderNot(*order)
            }
        }
        ConditionData::NoFreeEnemyWithin { within_mm } => Condition::NoFreeEnemyWithin {
            within_mm: within(*within_mm, errors),
        },
        ConditionData::InCombat => Condition::InCombat,
        ConditionData::OutOfCombat => Condition::OutOfCombat,
        ConditionData::HasBond => Condition::HasBond,
        ConditionData::LacksBond => Condition::LacksBond,
        ConditionData::OnBeat => {
            let keeps = ability.is_some_and(|ability| {
                let def = ability.spell();
                def.school.is_some()
                    && def.gcd != arena_sim::spells::GcdType::OffGcd
                    && arena_sim::spells::class_kit(class).beat_window > 0
            });
            if !keeps {
                errors.push(format!(
                    "{at}: `OnBeat` needs a rule whose ability keeps the beat (on the global cooldown, with a school, in a class with a beat)"
                ));
            }
            Condition::OnBeat
        }
        ConditionData::TargetDrAllows { at_least_percent } => {
            if !ability.is_some_and(|ability| controls_of(ability).next().is_some()) {
                errors.push(format!(
                    "{at}: `TargetDrAllows` needs a rule whose ability leaves a crowd control"
                ));
            }
            Condition::TargetDrAllows {
                at_least_percent: percent(*at_least_percent, 1, 100, errors),
            }
        }
        ConditionData::PartnerBeyond { mm } => Condition::PartnerBeyond {
            mm: distance(Some(*mm), &None, errors)?,
        },
    })
}

/// The anchor kind `id` of `class`'s own `[[anchors]]`, or an error.
fn own_anchor(class: Class, id: &str, at: &str, errors: &mut Vec<String>) -> Option<AnchorKind> {
    let own = CombatData::embedded()
        .class_of(class)
        .is_some_and(|file| file.anchors.iter().any(|anchor| anchor.id == id));
    match AnchorKind::named(id) {
        Some(kind) if own => Some(kind),
        Some(_) => {
            errors.push(format!(
                "{at}: `anchor`: `{id}` is not an anchor of the `{}` class",
                class.id()
            ));
            None
        }
        None => {
            errors.push(format!("{at}: `anchor`: unknown anchor `{id}`"));
            None
        }
    }
}

/// Checks an anchor count: 1 to the most of `kind` one owner can hold.
fn anchor_count(kind: AnchorKind, count: u32, id: &str, at: &str, errors: &mut Vec<String>) {
    let most = kind.kit().max_cap();
    if count == 0 || count as usize > most {
        errors.push(format!(
            "{at}: `count` is {count}, must be 1 to the most `{id}` anchors one owner holds ({most})"
        ));
    }
}

/// The unit `id` of `class`'s own `[[units]]`, or an error.
fn own_unit(class: Class, id: &str, at: &str, errors: &mut Vec<String>) -> Option<SummonId> {
    let own = CombatData::embedded()
        .class_of(class)
        .is_some_and(|file| file.units.iter().any(|unit| unit.id == id));
    match SummonId::named(id) {
        Some(kind) if own => Some(kind),
        Some(_) => {
            errors.push(format!(
                "{at}: `unit`: `{id}` is not a unit of the `{}` class",
                class.id()
            ));
            None
        }
        None => {
            errors.push(format!("{at}: `unit`: unknown unit `{id}`"));
            None
        }
    }
}

/// The most of `kind` one owner can have: its cap with every raise.
fn most_units(kind: SummonId) -> u32 {
    let unit = kind.unit();
    unit.cap + unit.cap_raised_by.iter().map(|(_, add)| add).sum::<u32>()
}

/// What the rules may read when one bot decides: the authoritative state
/// as the tick began, whom it chases and how long it has lost control.
#[derive(Clone, Copy, Debug)]
pub struct View<'a> {
    pub actor: usize,
    pub tick: u64,
    pub fighters: &'a [Combatant],
    /// The enemy the bot chases, if any.
    pub target: Option<usize>,
    /// Ticks since the bot first saw itself lose control, while it has.
    pub lost_control_ticks: Option<u64>,
    /// The map, for line of sight: a rule never aims at a unit a pillar
    /// hides ([`pick`]). `None`: everyone is in sight.
    pub sight: Option<&'a arena_sim::map::Layout>,
}

impl View<'_> {
    fn me(&self) -> &Combatant {
        &self.fighters[self.actor]
    }

    /// The bot's bond partner (ADR 0113), as the server finds it.
    pub fn bond_partner(&self) -> Option<usize> {
        arena_sim::links::bond_partner(self.fighters, self.actor)
    }

    /// Whether the bot may aim at `index`: a standing enemy it can see
    /// that enemies may target (ADR 0104, ADR 0112).
    pub fn targetable(&self, index: usize) -> bool {
        let me = self.me();
        self.fighters.get(index).is_some_and(|fighter| {
            index % 2 != self.actor % 2
                && fighter.health > 0
                && !fighter.untargetable()
                && !arena_sim::stealth::hidden_from(me, fighter)
        })
    }

    /// The bot's living summons of `kind`.
    fn owned(&self, kind: SummonId) -> impl Iterator<Item = usize> + '_ {
        (0..self.fighters.len()).filter(move |&index| {
            let fighter = &self.fighters[index];
            fighter.health > 0
                && fighter
                    .unit
                    .is_some_and(|unit| unit.owner == self.actor && unit.kind == kind)
        })
    }

    /// The bot's standing companion (ADR 0111), if any.
    fn companion(&self) -> Option<usize> {
        (0..self.fighters.len()).find(|&index| {
            let fighter = &self.fighters[index];
            fighter.health > 0
                && fighter
                    .unit
                    .is_some_and(|unit| unit.owner == self.actor && unit.kind.unit().is_companion())
        })
    }

    /// Whether the bot's companion stands under `order`, at `subject` for
    /// a guard or a harry; `None` with no companion standing.
    fn companion_order(&self, order: CompanionOrderData, subject: Option<usize>) -> Option<bool> {
        use arena_sim::summons::Order;
        let companion = self.companion()?;
        let unit = self.fighters[companion].unit?;
        Some(match (order, unit.order_at(self.tick)) {
            (CompanionOrderData::Heel, Order::Free) => true,
            (CompanionOrderData::Guard, Order::Guard { ally }) => Some(ally) == subject,
            (CompanionOrderData::Harry, Order::Attack { target }) => Some(target) == subject,
            _ => false,
        })
    }

    /// Where the bot's idle anchors of `kind` stand (a flaring one is
    /// already spent).
    fn anchors(&self, kind: AnchorKind) -> impl Iterator<Item = Position> + '_ {
        self.me()
            .anchors
            .iter()
            .filter(move |anchor| anchor.kind == kind && anchor.flare.is_none())
            .map(|anchor| anchor.centre)
    }

    fn distance_squared(&self, index: usize) -> i64 {
        self.me()
            .position
            .distance_squared(self.fighters[index].position)
    }

    /// The enemies a rule's `on` names, in the order they are tried.
    fn candidates(&self, on: On) -> Vec<usize> {
        let enemies = || (0..self.fighters.len()).filter(|&index| self.targetable(index));
        let nearest = |mut list: Vec<usize>| {
            list.sort_by_key(|&index| (self.distance_squared(index), index));
            list
        };
        match on {
            On::Me => vec![self.actor],
            On::Target => self.target.into_iter().collect(),
            On::AnyEnemy => enemies().collect(),
            On::OtherEnemy => nearest(
                enemies()
                    .filter(|&index| {
                        Some(index) != self.target && self.fighters[index].unit.is_none()
                    })
                    .collect(),
            ),
            On::EnemyUnit => nearest(
                enemies()
                    .filter(|&index| self.fighters[index].unit.is_some())
                    .collect(),
            ),
            On::Ally => {
                let mut allies: Vec<usize> = (0..self.fighters.len())
                    .filter(|&index| {
                        let ally = &self.fighters[index];
                        index != self.actor
                            && index % 2 == self.actor % 2
                            && ally.health > 0
                            && ally.unit.is_none()
                    })
                    .collect();
                allies.sort_by_key(|&index| {
                    let ally = &self.fighters[index];
                    let share =
                        u64::from(ally.health) * 1_000 / u64::from(ally.max_health().max(1));
                    (share, self.distance_squared(index), index)
                });
                allies
            }
        }
    }
}

/// Whether the bot could use `spell` now, judged from its own state alone:
/// in its kit, off cooldown, affordable (a spender's least spend too), off
/// the global cooldown unless it ignores it, not stopped by a control, a
/// lockout or its own motion, and for a timed cast that must stand still,
/// on the ground and not being thrown (a knockback or pull counts as
/// moving).
pub fn usable(me: &Combatant, spell: SpellId) -> bool {
    let def = me.spell(spell);
    me.knows(spell)
        && me.cooldown_remaining(spell) == 0
        && def
            .resource_costs
            .iter()
            .all(|cost| me.resource(cost.resource) >= cost.amount)
        && def
            .spend_all
            .is_none_or(|(resource, least)| me.resource(resource) >= least)
        // A health cost the bot cannot pay and live (ADR 0108: refused).
        && (def.health_cost == 0 || def.health_cost < me.health)
        && (def.gcd == arena_sim::spells::GcdType::OffGcd || me.gcd_remaining == 0)
        && !me.auras.controls().against(spell).blocks(spell)
        && !me.lockouts.blocks(spell.spell())
        && me.movement_gate(spell).is_ok()
        && (def.cast_ticks == 0
            || def.can_cast_while_moving
            || (me.height == 0 && me.motion.is_none()))
}

fn unit_view(index: usize, fighter: &Combatant) -> UnitView<'_> {
    UnitView {
        id: index,
        health: fighter.health,
        max_health: fighter.max_health(),
        auras: &fighter.auras,
    }
}

fn below(health: u32, max: u32, percent: u32) -> bool {
    u64::from(health) * 100 < u64::from(max) * u64::from(percent)
}

fn above(health: u32, max: u32, percent: u32) -> bool {
    u64::from(health) * 100 > u64::from(max) * u64::from(percent)
}

/// The cleanse rule of `ability`, if it cleanses.
fn cleanse_of(ability: SpellId) -> Option<&'static arena_sim::dispel::CleanseRule> {
    ability
        .spell()
        .leaves()
        .into_iter()
        .find_map(|effect| match effect {
            arena_sim::spells::SpellEffect::Cleanse { rule, .. } => Some(rule),
            _ => None,
        })
}

fn purge_of(ability: SpellId) -> Option<&'static arena_sim::dispel::PurgeRule> {
    ability
        .spell()
        .leaves()
        .into_iter()
        .find_map(|effect| match effect {
            arena_sim::spells::SpellEffect::Purge { rule, .. } => Some(rule),
            _ => None,
        })
}

/// Whether `fighter` bears a buff `ability`'s purge takes (ADR 0105).
fn purgeable(fighter: &Combatant, ability: SpellId) -> bool {
    purge_of(ability).is_some_and(|rule| !rule.pick(&fighter.auras, |_| 0).is_empty())
}

/// Whether `fighter` bears an effect one of `ability`'s cleanses takes, by
/// their own types and categories (ADR 0105): Purging Salts' second
/// cleanse takes a root or slow.
fn afflicted(fighter: &Combatant, ability: SpellId) -> bool {
    ability
        .spell()
        .leaves()
        .into_iter()
        .filter_map(|effect| match effect {
            arena_sim::spells::SpellEffect::Cleanse { rule, .. } => Some(rule),
            _ => None,
        })
        .any(|rule| fighter.auras.iter().any(|aura| rule.takes(aura)))
}

/// Whether an immunity could refuse any of what `ability` does to an
/// enemy: damage, a debuff or a move ([`immune_to`]).
fn refusable(ability: SpellId) -> bool {
    use arena_sim::spells::SpellEffect;
    ability
        .spell()
        .leaves()
        .into_iter()
        .enumerate()
        .any(|(index, effect)| {
            matches!(
                effect,
                SpellEffect::Damage { .. }
                    | SpellEffect::DamageOverTime { .. }
                    | SpellEffect::Knockback { .. }
                    | SpellEffect::Pull { .. }
                    | SpellEffect::TeleportTarget { .. }
            ) || u8::try_from(index)
                .ok()
                .and_then(|index| arena_sim::auras::aura_spec(ability, index))
                .is_some_and(|spec| spec.polarity == arena_sim::spells::Polarity::Debuff)
        })
}

/// Whether `fighter`'s immunities refuse any of what `ability` does to it:
/// its damage, a debuff it leaves or a move (ADR 0104, ADR 0106).
fn immune_to(fighter: &Combatant, ability: SpellId) -> bool {
    use arena_sim::spells::SpellEffect;
    let immunity = fighter.auras.immunity();
    ability
        .spell()
        .leaves()
        .into_iter()
        .enumerate()
        .any(|(index, effect)| {
            let refused = match effect {
                SpellEffect::Damage { categories, .. }
                | SpellEffect::DamageOverTime { categories, .. } => {
                    immunity.refuses_damage(categories)
                }
                SpellEffect::Knockback { .. }
                | SpellEffect::Pull { .. }
                | SpellEffect::TeleportTarget { .. } => immunity.refuses_displacement(),
                _ => false,
            };
            refused
                || u8::try_from(index)
                    .ok()
                    .and_then(|index| arena_sim::auras::aura_spec(ability, index))
                    .is_some_and(|spec| immunity.refuses(spec))
        })
}

fn own_aura(fighter: &Combatant, spell: SpellId, caster: Option<usize>) -> bool {
    arena_sim::conditions::has_aura(&fighter.auras, spell, caster)
}

/// Whether `condition` holds for the bot with the rule's target `subject`.
pub fn holds(
    condition: &Condition,
    view: &View<'_>,
    ability: Option<SpellId>,
    subject: Option<usize>,
) -> bool {
    let me = view.me();
    let them = subject.and_then(|index| view.fighters.get(index));
    let target = |test: &dyn Fn(&Combatant) -> bool| them.is_some_and(test);
    let within = |index: usize, mm: u32| view.distance_squared(index) <= i64::from(mm).pow(2);
    match condition {
        Condition::ResourceAtLeast(resource, amount) => me.resource(*resource) >= *amount,
        Condition::ResourceBelow(resource, amount) => me.resource(*resource) < *amount,
        Condition::HealthBelow(percent) => below(me.health, me.max_health(), *percent),
        Condition::HealthAbove(percent) => above(me.health, me.max_health(), *percent),
        Condition::TargetHealthBelow(percent) => {
            target(&|them| below(them.health, them.max_health(), *percent))
        }
        Condition::TargetHealthAbove(percent) => {
            target(&|them| above(them.health, them.max_health(), *percent))
        }
        Condition::TargetCasting { ticks } => target(&|them| {
            them.active_cast
                .is_some_and(|cast| cast.total_ticks.saturating_sub(cast.remaining_ticks) >= *ticks)
        }),
        Condition::TargetWithin { mm } => subject.is_some_and(|index| within(index, *mm)),
        Condition::TargetBeyond { mm } => subject.is_some_and(|index| !within(index, *mm)),
        Condition::HasAura(spell) => own_aura(me, *spell, None),
        Condition::LacksAura(spell) => !own_aura(me, *spell, None),
        Condition::TargetHasAura { spell, own } => {
            target(&|them| own_aura(them, *spell, own.then_some(view.actor)))
        }
        Condition::TargetLacksAura { spell, own } => {
            target(&|them| !own_aura(them, *spell, own.then_some(view.actor)))
        }
        Condition::TargetControlled(control) => target(&|them| them.auras.controls().has(*control)),
        Condition::TargetLostControl => target(&|them| them.auras.controls().lost_control()),
        Condition::TargetFree => target(&|them| !them.auras.controls().lost_control()),
        Condition::TargetShielded => target(&|them| {
            them.auras.iter().any(|aura| {
                aura.spec()
                    .is_some_and(|spec| matches!(spec.effect, AuraEffect::Shield))
            })
        }),
        Condition::TargetSnared => target(&|them| them.auras.snared()),
        Condition::Afflicted => ability.is_some_and(|ability| afflicted(me, ability)),
        Condition::TargetAfflicted => {
            ability.is_some_and(|ability| target(&|them| afflicted(them, ability)))
        }
        Condition::TargetPurgeable => {
            ability.is_some_and(|ability| target(&|them| purgeable(them, ability)))
        }
        Condition::TargetNotImmune => {
            ability.is_some_and(|ability| target(&|them| !immune_to(them, ability)))
        }
        Condition::Snared => {
            me.auras.controls().has(Control::Root)
                || me.auras.iter().any(|aura| {
                    aura.spec().is_some_and(
                        |spec| matches!(spec.effect, AuraEffect::MovementSpeed(p) if p < 0),
                    )
                })
        }
        Condition::LostControlFor { ticks } => {
            view.lost_control_ticks.is_some_and(|held| held >= *ticks)
        }
        Condition::ChargesAtLeast(count) => {
            ability.is_some_and(|ability| me.charges(ability) >= *count)
        }
        Condition::Ready(spell) => me.knows(*spell) && me.cooldown_remaining(*spell) == 0,
        Condition::Cooling(spell) => me.knows(*spell) && me.cooldown_remaining(*spell) > 0,
        Condition::EnemiesWithin {
            within_mm,
            at_least,
            marked_with,
            around,
        } => {
            // Around the bot, or the companion its area sits on (none
            // standing: nobody is near it).
            let centre = match around {
                Some(kind) => match view.owned(*kind).next() {
                    Some(unit) => view.fighters[unit].position,
                    None => return false,
                },
                None => me.position,
            };
            let near = |index: usize| {
                centre.distance_squared(view.fighters[index].position)
                    <= i64::from(*within_mm).pow(2)
            };
            let counted = (0..view.fighters.len())
                .filter(|&index| view.targetable(index) && near(index))
                .filter(|&index| {
                    marked_with.is_empty()
                        || Some(index) == subject
                        || marked_with
                            .iter()
                            .any(|&spell| own_aura(&view.fighters[index], spell, Some(view.actor)))
                })
                .count();
            counted >= *at_least as usize
        }
        Condition::EnemyUnitWithin { within_mm } => (0..view.fighters.len()).any(|index| {
            view.targetable(index)
                && view.fighters[index].unit.is_some()
                && within(index, *within_mm)
        }),
        Condition::SummonsAtLeast { kind, count } => view.owned(*kind).count() >= *count as usize,
        Condition::SummonNearTarget { kind, within_mm } => them.is_some_and(|them| {
            view.owned(*kind).any(|unit| {
                view.fighters[unit].position.distance_squared(them.position)
                    <= i64::from(*within_mm).pow(2)
            })
        }),
        Condition::AnchorsAtLeast { kind, count } => view.anchors(*kind).count() >= *count as usize,
        Condition::AnchorsBelow { kind, count } => view.anchors(*kind).count() < *count as usize,
        Condition::EnemyNearAnchor {
            kind,
            within_mm,
            at_least,
        } => {
            let near = (0..view.fighters.len())
                .filter(|&index| view.targetable(index))
                .filter(|&index| {
                    let at = view.fighters[index].position;
                    view.anchors(*kind)
                        .any(|anchor| anchor.distance_squared(at) <= i64::from(*within_mm).pow(2))
                })
                .count();
            near >= *at_least as usize
        }
        Condition::AnchorNearTarget { kind, within_mm } => them.is_some_and(|them| {
            view.anchors(*kind).any(|anchor| {
                anchor.distance_squared(them.position) <= i64::from(*within_mm).pow(2)
            })
        }),
        Condition::CompanionOrder(order) => view.companion_order(*order, subject) == Some(true),
        Condition::CompanionOrderNot(order) => view.companion_order(*order, subject) == Some(false),
        Condition::NoFreeEnemyWithin { within_mm } => !(0..view.fighters.len()).any(|index| {
            let enemy = &view.fighters[index];
            index % 2 != view.actor % 2
                && enemy.health > 0
                && enemy.unit.is_none()
                && !enemy.auras.controls().lost_control()
                && within(index, *within_mm)
        }),
        Condition::InCombat => me.tempo.in_combat(),
        Condition::OutOfCombat => !me.tempo.in_combat(),
        Condition::HasBond => view.bond_partner().is_some(),
        Condition::LacksBond => view.bond_partner().is_none(),
        Condition::PartnerBeyond { mm } => view
            .bond_partner()
            .is_some_and(|partner| !within(partner, *mm)),
        Condition::OnBeat => ability.is_some_and(|ability| on_beat(me, ability)),
        Condition::TargetDrAllows { at_least_percent } => ability
            .is_some_and(|ability| target(&|them| dr_allows(them, ability, *at_least_percent))),
    }
}

/// The crowd controls `ability` leaves on its target.
fn controls_of(ability: SpellId) -> impl Iterator<Item = Control> {
    ability
        .spell()
        .leaves()
        .into_iter()
        .filter_map(|effect| match effect {
            arena_sim::spells::SpellEffect::CrowdControl { control, .. } => Some(*control),
            _ => None,
        })
}

/// Whether each crowd control `ability` leaves would land on `them` at
/// `at_least_percent` of its duration or more under their diminishing
/// returns (ADR 0098).
fn dr_allows(them: &Combatant, ability: SpellId, at_least_percent: u32) -> bool {
    use arena_sim::diminishing::DrOutcome;
    let rules = &CombatData::embedded().rules().diminishing_returns;
    controls_of(ability).all(|control| {
        matches!(
            them.diminishing.outcome(rules.kinds.of(control), rules),
            DrOutcome::Lands(percent) if percent >= at_least_percent
        )
    })
}

/// Whether `spell`, used now, would complete on `me`'s beat (ADR 0108):
/// a spell on the global cooldown with a school, while a beat of another
/// school runs with more ticks left than its cast takes.
fn on_beat(me: &Combatant, spell: SpellId) -> bool {
    let def = spell.spell();
    def.gcd != arena_sim::spells::GcdType::OffGcd
        && def.school.is_some_and(|school| {
            me.tempo
                .beat
                .is_some_and(|beat| beat.school != school && beat.ticks_left > def.cast_ticks)
        })
}

/// Whether `spell` at `index` passes the server's line of sight (always
/// without a map): from the bot, or from the companion a relayed spell
/// goes through; an area around one of its summons (Carrion Bloom) is the
/// summon's to reach ([`arena_sim::arena::sees_for`]).
fn in_sight(view: &View<'_>, spell: SpellId, index: usize) -> bool {
    view.sight.is_none_or(|layout| {
        arena_sim::arena::sees_for(view.fighters, layout, view.actor, index, spell)
    })
}

/// Whether `index` stands within `spell`'s range of the bot (and beyond
/// its minimum), as the server measures it (ADR 0111): an `Always`
/// relay's from its companion in control, a `Fallback` one's from the bot
/// or, past that, from the companion within the relay's own range.
fn in_range(view: &View<'_>, spell: SpellId, index: usize) -> bool {
    let def = spell.spell();
    let from_me = || {
        let distance = view.distance_squared(index);
        distance <= i64::from(def.range).pow(2) && distance >= i64::from(def.min_range).pow(2)
    };
    let Some(relay) = def.relay else {
        return from_me();
    };
    let companion = arena_sim::arena::relay_companion(view.fighters, view.actor, relay);
    let from_companion = |range: u32| {
        companion.is_some_and(|companion| {
            companion == index
                || view.fighters[companion]
                    .position
                    .distance_squared(view.fighters[index].position)
                    <= i64::from(range).pow(2)
        })
    };
    match relay.mode {
        _ if index == view.actor => from_me(),
        arena_sim::data::RelayMode::Always => from_companion(u32::from(def.range)),
        arena_sim::data::RelayMode::Fallback => from_me() || from_companion(relay.range),
    }
}

/// How near the bot closes on the target it chases for a `close_in` rule
/// (millimetres): 80% of the ability's range of the first such rule whose
/// ability is usable, whose own cast conditions and `when` hold for the
/// target, and which only its range keeps from firing (the target beyond
/// it, in sight). `None` when no such rule waits: the bot keeps its usual
/// distance. Draws nothing (a rule's chance is not rolled).
pub fn close_in_reach(rules: &[Rule], view: &View<'_>) -> Option<u32> {
    let me = view.me();
    let target = view.target?;
    rules.iter().find_map(|rule| {
        let ability = rule.ability.filter(|_| rule.close_in)?;
        let def = ability.spell();
        let waits = usable(me, ability)
            && !in_range(view, ability, target)
            && view.distance_squared(target) >= i64::from(def.min_range).pow(2)
            && in_sight(view, ability, target)
            && def.conditions.iter().all(|condition| {
                holds_in(
                    condition,
                    unit_view(view.actor, me),
                    Some(unit_view(target, &view.fighters[target])),
                    Some(view.fighters),
                )
            })
            && rule
                .when
                .iter()
                .all(|condition| holds(condition, view, Some(ability), Some(target)));
        waits.then(|| u32::from(def.range) * 4 / 5)
    })
}

/// What the first rule that fires asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// Use an ability.
    Act(CastAction),
    /// A hold: nothing this tick, not even the attack input.
    Hold,
}

/// The action of the first rule of `rules` that fires, `None` for none or
/// a hold ([`pick`]).
pub fn choose(rules: &[Rule], view: &View<'_>, rng: &mut Rng) -> Option<CastAction> {
    match pick(rules, view, rng)? {
        Choice::Act(action) => Some(action),
        Choice::Hold => None,
    }
}

/// The first rule of `rules` that fires: a hold whose conditions all hold,
/// or an ability usable with a target in range and in sight that passes the ability's
/// own cast conditions, every rule condition met and its chance rolled.
/// `rng` is drawn only for a rule with a chance below 100 that got that
/// far.
pub fn pick(rules: &[Rule], view: &View<'_>, rng: &mut Rng) -> Option<Choice> {
    let me = view.me();
    for rule in rules {
        let Some(ability) = rule.ability else {
            if rule
                .when
                .iter()
                .all(|condition| holds(condition, view, None, view.target))
            {
                return Some(Choice::Hold);
            }
            continue;
        };
        // An `Always` relay needs its companion standing in control (and
        // on a self ability within its range): refused otherwise. A toggle
        // in its own stealth (ADR 0146: the Veil) would end it, never cast
        // it again: a rule never presses it then.
        if !usable(me, ability)
            || me.toggles_off(view.actor, ability)
            || arena_sim::arena::companion_refusal(view.fighters, view.actor, ability).is_some()
        {
            continue;
        }
        let def = ability.spell();
        // An ability aimed at the bond partner (Threadwalk) goes to it
        // whatever the cast names, so the partner is its one candidate,
        // in range and in sight as the server judges it (ADR 0113).
        let candidates = if def.bond_partner {
            view.bond_partner().into_iter().collect()
        } else {
            view.candidates(rule.on)
        };
        for candidate in candidates {
            let at_other = rule.on != On::Me;
            // Out of range or out of sight the server would refuse it
            // every tick (a timed cast standing for it never walks back
            // into sight), so the rule passes to the next candidate.
            if at_other
                && !(in_range(view, ability, candidate) && in_sight(view, ability, candidate))
            {
                continue;
            }
            let subject = if at_other {
                Some(candidate)
            } else {
                view.target
            };
            let gate_target = if at_other {
                Some(unit_view(candidate, &view.fighters[candidate]))
            } else {
                Some(unit_view(view.actor, me))
            };
            if !def.conditions.iter().all(|condition| {
                holds_in(
                    condition,
                    unit_view(view.actor, me),
                    gate_target,
                    Some(view.fighters),
                )
            }) {
                continue;
            }
            if !rule
                .when
                .iter()
                .all(|condition| holds(condition, view, Some(ability), subject))
            {
                continue;
            }
            if rule.chance_percent < 100 && rng.unit() >= f64::from(rule.chance_percent) / 100.0 {
                break;
            }
            return Some(Choice::Act(action(ability, def.target, candidate, view)));
        }
    }
    None
}

fn action(spell: SpellId, target: SpellTarget, candidate: usize, view: &View<'_>) -> CastAction {
    match target {
        SpellTarget::Ground => CastAction::CastAt {
            spell,
            point: Position {
                x: view.fighters[candidate].position.x,
                z: view.fighters[candidate].position.z,
            },
        },
        _ => CastAction::Cast {
            spell,
            target: Some(candidate),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arena_sim::auras::{Aura, Auras};

    /// The shipped files with one replaced or added.
    fn with(file: Source<'_>) -> Result<BotData, Vec<String>> {
        let mut sources: Vec<Source<'_>> = BOT_FILES
            .iter()
            .copied()
            .filter(|shipped| shipped.path != file.path)
            .collect();
        sources.push(file);
        BotData::from_sources(&sources)
    }

    fn errors_of(text: &str) -> Vec<String> {
        with(Source {
            path: "assets/data/bots/gladiator.toml",
            text,
        })
        .expect_err("refused")
    }

    fn assert_refused(text: &str, needle: &str) {
        let errors = errors_of(text);
        assert!(
            errors.iter().any(|error| error.contains(needle)),
            "no `{needle}` in {errors:#?}"
        );
    }

    #[test]
    fn the_shipped_bot_files_load() {
        let data = BotData::embedded();
        assert!(!data.rules_for(Class::Gladiator).is_empty());
        assert!(!data.rules_for(Class::PlagueDoctor).is_empty());
        // The test class has its own (the shared kit's), and the melee
        // fixture plays the class it includes.
        assert!(!data.rules_for(Class::Test).is_empty());
        assert_ne!(
            data.rules_for(Class::Test),
            data.rules_for(Class::PlagueDoctor)
        );
        assert_eq!(
            data.rules_for(Class::TestMelee),
            data.rules_for(Class::Test)
        );
        assert!(!data.rules_for(Class::Nightblade).is_empty());
        assert!(!data.rules_for(Class::Sunwarden).is_empty());
        assert!(!data.rules_for(Class::Necromancer).is_empty());
        // Every roster class is playable now (the Wildkeeper, the
        // Bloodbinder and the Tidesinger the last), and each has a list.
        for class in Class::ALL {
            assert!(!data.rules_for(class).is_empty(), "{class:?}");
        }
    }

    /// `EnemiesWithin` reads an ability's reach with `range_of`: its range,
    /// or a `Self` area's radius (Broadside's cone, Millwheel's circle).
    #[test]
    fn enemies_within_reads_an_ability_s_reach() {
        let reach = |rules: &[Rule], ability: &str| {
            rules
                .iter()
                .filter(|rule| rule.ability == Some(SpellId::named(ability)))
                .flat_map(|rule| &rule.when)
                .find_map(|condition| match condition {
                    Condition::EnemiesWithin { within_mm, .. } => Some(*within_mm),
                    _ => None,
                })
        };
        let radius = |ability: &str| match SpellId::named(ability)
            .spell()
            .area
            .as_ref()
            .map(|a| a.shape)
        {
            Some(arena_sim::area::Shape::Circle { radius, .. })
            | Some(arena_sim::area::Shape::Cone { radius, .. }) => radius,
            other => panic!("{ability}: {other:?}"),
        };
        let rules = BotData::embedded().rules_for(Class::Gladiator);
        assert_eq!(reach(rules, "broadside"), Some(radius("broadside")));
        assert_eq!(reach(rules, "millwheel"), Some(radius("millwheel")));
        let rule = |when: &str| {
            format!(
                "class = \"gladiator\"\nsearch_arrive_mm = 500\n[[rules]]\nability = \"broadside\"\nwhen = [{when}]\n"
            )
        };
        assert_refused(
            &rule(
                "{ type = \"EnemiesWithin\", within_mm = 3000, range_of = \"broadside\", at_least = 1 }",
            ),
            "exactly one of `within_mm` and `range_of`",
        );
        assert_refused(
            &rule("{ type = \"EnemiesWithin\", at_least = 1 }"),
            "exactly one of `within_mm` and `range_of`",
        );
    }

    #[test]
    fn bot_files_are_validated() {
        let rule = |body: &str| {
            format!("class = \"gladiator\"\nsearch_arrive_mm = 500\n[[rules]]\n{body}\n")
        };
        assert_refused(
            &rule("ability = \"no_such_thing\""),
            "unknown ability `no_such_thing`",
        );
        assert_refused(
            &rule("ability = \"quell\""),
            "is not in the `gladiator` kit",
        );
        assert_refused(
            &rule("ability = \"sweeping_cut\"\nwhen = [{ type = \"HealthBelow\", percent = 0 }]"),
            "`percent` is 0, must be 1 to 100",
        );
        assert_refused(
            &rule(
                "ability = \"sweeping_cut\"\nwhen = [{ type = \"TargetHealthAbove\", percent = 100 }]",
            ),
            "`percent` is 100, must be 0 to 99",
        );
        assert_refused(
            &rule("ability = \"sweeping_cut\"\nchance_percent = 0"),
            "`chance_percent` is 0",
        );
        assert_refused(
            &rule(
                "ability = \"sweeping_cut\"\nwhen = [{ type = \"ResourceAtLeast\", resource = \"Momentum\", amount = 101 }]",
            ),
            "must be 1 to Momentum's maximum 100",
        );
        assert_refused(
            &rule(
                "ability = \"sweeping_cut\"\nwhen = [{ type = \"ResourceAtLeast\", resource = \"Mana\", amount = 10 }]",
            ),
            "the `gladiator` class has no Mana",
        );
        assert_refused(
            &rule(
                "ability = \"sweeping_cut\"\nwhen = [{ type = \"TargetWithin\", mm = 3000, range_of = \"headlong\" }]",
            ),
            "exactly one of `mm` and `range_of`",
        );
        assert_refused(
            &rule(
                "ability = \"sweeping_cut\"\nwhen = [{ type = \"LostControlFor\", at_least_ms = 0 }]",
            ),
            "`at_least_ms` must be above 0",
        );
        assert_refused(
            &rule(
                "ability = \"sweeping_cut\"\nwhen = [{ type = \"TargetCasting\", at_least_ms = 90000 }]",
            ),
            "at most 60000",
        );
        assert_refused(
            &rule("ability = \"sweeping_cut\"\nwhen = [{ type = \"ChargesAtLeast\", count = 1 }]"),
            "the ability's 0 charges",
        );
        assert_refused(
            &rule(
                "ability = \"sweeping_cut\"\nwhen = [{ type = \"EnemiesWithin\", within_mm = 4000, at_least = 0 }]",
            ),
            "`at_least` is 0",
        );
        assert_refused(
            &rule("ability = \"sweeping_cut\"\nwhen = [{ type = \"Ready\", ability = \"mend\" }]"),
            "`mend` is not in the `gladiator` kit",
        );
        assert_refused(
            &rule("ability = \"grit\"\non = \"Target\""),
            "does not fit an ability aimed at SelfTarget",
        );
        assert_refused(
            &rule("ability = \"sweeping_cut\"\non = \"Self\""),
            "does not fit an ability aimed at Enemy",
        );
        assert_refused(
            &rule("ability = \"sweeping_cut\"\nwhen = [{ type = \"Sometimes\" }]"),
            "unknown variant `Sometimes`",
        );
        assert_refused(
            &rule("ability = \"sweeping_cut\"\nprority = 3"),
            "unknown field",
        );
        assert_refused(
            "class = \"gladiator\"\nsearch_arrive_mm = 500\nrules = []\n",
            "`rules` is empty",
        );
        assert_refused(
            "class = \"gladiator\"\nsearch_arrive_mm = 0\n[[rules]]\nability = \"sweeping_cut\"\n",
            "`search_arrive_mm` is 0, must be 1 to 65535",
        );
        assert_refused(
            "class = \"gladiator\"\n[[rules]]\nability = \"sweeping_cut\"\n",
            "missing field `search_arrive_mm`",
        );
        assert_refused(
            "class = \"paladin\"\nsearch_arrive_mm = 500\nrules = []\n",
            "unknown class `paladin`",
        );
        // A class nobody may play yet would have no bots ("cannot be played
        // yet"); every roster class is playable since the Wildkeeper, the
        // Bloodbinder and the Tidesinger, so no shipped class shows it.
        // Every playable class needs a list.
        let errors = BotData::from_sources(&BOT_FILES[1..]).expect_err("refused");
        assert!(
            errors
                .iter()
                .any(|error| error.contains("class `gladiator` is playable but has no bot list")),
            "{errors:#?}"
        );
    }

    #[test]
    fn reaction_times_round_to_the_nearest_tick() {
        assert_eq!(ms_to_ticks(667), 20);
        assert_eq!(ms_to_ticks(467), 14);
        assert_eq!(ms_to_ticks(0), 0);
        assert_eq!(ms_to_ticks(1_000), TICKS_PER_SECOND as u32);
    }

    fn gladiator(x: i32, z: i32) -> Combatant {
        Combatant::of_class(Class::Gladiator, Position { x, z }, 0)
    }

    fn list(text: &str) -> Vec<Rule> {
        let data = with(Source {
            path: "assets/data/bots/gladiator.toml",
            text: &format!("class = \"gladiator\"\nsearch_arrive_mm = 500\n{text}"),
        })
        .unwrap();
        data.rules_for(Class::Gladiator).to_vec()
    }

    fn view(fighters: &[Combatant], target: Option<usize>) -> View<'_> {
        View {
            actor: 0,
            tick: 1,
            fighters,
            target,
            lost_control_ticks: None,
            sight: None,
        }
    }

    fn cast(spell: &str, target: usize) -> Option<CastAction> {
        Some(CastAction::Cast {
            spell: SpellId::named(spell),
            target: Some(target),
        })
    }

    /// Resource, range and order: the first rule that fires wins; a rule
    /// whose ability is not ready or affordable, or whose target is out of
    /// its range, passes to the next.
    #[test]
    fn the_first_usable_rule_fires() {
        let rules = list(
            "[[rules]]\nability = \"crowd_pleaser\"\nwhen = [{ type = \"ResourceAtLeast\", resource = \"Momentum\", amount = 40 }]\n\
             [[rules]]\nability = \"sweeping_cut\"\n",
        );
        let mut rng = Rng::new(1);
        let mut me = gladiator(0, 0);
        let enemy = gladiator(0, -1_500);
        // No Momentum: the builder.
        let fighters = [me.clone(), enemy.clone()];
        assert_eq!(
            choose(&rules, &view(&fighters, Some(1)), &mut rng),
            cast("sweeping_cut", 1)
        );
        // Enough for the spender (whose own cost needs 40 anyway).
        me.set_resource(Resource::Momentum, 40);
        let fighters = [me.clone(), enemy.clone()];
        assert_eq!(
            choose(&rules, &view(&fighters, Some(1)), &mut rng),
            cast("crowd_pleaser", 1)
        );
        // On its cooldown: the builder again.
        me.cooldowns[SpellId::named("crowd_pleaser").index()] = 30;
        let fighters = [me.clone(), enemy.clone()];
        assert_eq!(
            choose(&rules, &view(&fighters, Some(1)), &mut rng),
            cast("sweeping_cut", 1)
        );
        // Out of reach: nothing.
        let fighters = [me.clone(), gladiator(0, -9_000)];
        assert_eq!(choose(&rules, &view(&fighters, Some(1)), &mut rng), None);
        // Under the global cooldown: nothing on it.
        me.gcd_remaining = 5;
        let fighters = [me, enemy];
        assert_eq!(choose(&rules, &view(&fighters, Some(1)), &mut rng), None);
    }

    /// The ability's own cast conditions hold too: Decapitate only above
    /// 80% or below 20% of the target's health.
    #[test]
    fn an_abilitys_own_conditions_gate_its_rule() {
        let rules = list("[[rules]]\nability = \"decapitate\"\n");
        let mut rng = Rng::new(1);
        let mut me = gladiator(0, 0);
        me.set_resource(Resource::Momentum, 100);
        let mut enemy = gladiator(0, -1_500);
        let pool = enemy.max_health();
        for (percent, fires) in [(100, true), (50, false), (10, true)] {
            enemy.health = pool * percent / 100;
            let fighters = [me.clone(), enemy.clone()];
            assert_eq!(
                choose(&rules, &view(&fighters, Some(1)), &mut rng).is_some(),
                fires,
                "{percent}%"
            );
        }
    }

    /// `Afflicted` reads the rule's own cleanse, from its data: Burn Clean
    /// takes a Poison or Shadow damage over time, not a Radiant one (Magic,
    /// another cleanse's) nor a Magic root; a rule whose ability does not
    /// cleanse is refused.
    #[test]
    fn afflicted_reads_the_rules_own_cleanse() {
        let burn_clean = SpellId::named("burn_clean");
        let bearing = |key: &str| {
            let spell = SpellId::named(key);
            let effect = (0..8)
                .find(|&effect| arena_sim::auras::aura_spec(spell, effect).is_some())
                .unwrap();
            let mut me = Combatant::of_class(Class::Sunwarden, Position { x: 0, z: 0 }, 0);
            me.auras = Auras::from_list(&[Aura {
                spell,
                effect,
                caster: 1,
                remaining_ticks: 60,
                amount: 0,
            }])
            .unwrap();
            me
        };
        for (key, taken) in [
            ("blight", true),
            ("hollow_rend", true),
            ("slagburn", false),
            ("thornbind", false),
        ] {
            let me = bearing(key);
            let ally = bearing(key);
            let fighters = [me, ally];
            let v = view(&fighters, Some(1));
            assert_eq!(
                holds(&Condition::Afflicted, &v, Some(burn_clean), None),
                taken,
                "{key}"
            );
            assert_eq!(
                holds(&Condition::TargetAfflicted, &v, Some(burn_clean), Some(1)),
                taken,
                "{key}"
            );
        }
        assert_refused(
            "class = \"gladiator\"\nsearch_arrive_mm = 500\n[[rules]]\nability = \"grit\"\nwhen = [{ type = \"Afflicted\" }]\n",
            "need a rule whose ability cleanses",
        );
    }

    /// Health thresholds read the bot or its target; auras, controls and
    /// casts read the rule's target.
    #[test]
    fn conditions_read_health_auras_controls_and_casts() {
        let me = gladiator(0, 0);
        let mut enemy = gladiator(0, -1_500);
        let fighters = [me.clone(), enemy.clone()];
        let v = view(&fighters, Some(1));
        let spell = SpellId::named("sweeping_cut");
        let check = |condition: Condition, v: &View<'_>| holds(&condition, v, Some(spell), Some(1));
        assert!(check(Condition::HealthAbove(99), &v));
        assert!(!check(Condition::HealthBelow(100), &v));
        assert!(check(Condition::TargetHealthAbove(99), &v));
        assert!(check(Condition::TargetFree, &v));
        assert!(!check(Condition::TargetLostControl, &v));
        assert!(!check(Condition::TargetCasting { ticks: 0 }, &v));
        assert!(check(Condition::TargetWithin { mm: 2_000 }, &v));
        assert!(check(Condition::TargetBeyond { mm: 1_000 }, &v));
        assert!(check(Condition::Ready(SpellId::named("headlong")), &v));
        assert!(!check(Condition::Cooling(SpellId::named("headlong")), &v));
        // Stunned by the bot's Skull Ringer, slowed by its Heel Cutter.
        let ringer = SpellId::named("skull_ringer");
        let cutter = SpellId::named("heel_cutter");
        let effect_of = |spell: SpellId, wanted: &dyn Fn(AuraEffect) -> bool| {
            (0..8)
                .find(|&effect| {
                    arena_sim::auras::aura_spec(spell, effect)
                        .is_some_and(|spec| wanted(spec.effect))
                })
                .unwrap()
        };
        let stun = effect_of(ringer, &|effect| {
            matches!(effect, AuraEffect::Control(Control::Stun))
        });
        let slow = effect_of(cutter, &|effect| {
            matches!(effect, AuraEffect::MovementSpeed(_))
        });
        let aura = |spell, effect| Aura {
            spell,
            effect,
            caster: 0,
            remaining_ticks: 60,
            amount: 0,
        };
        enemy.auras = Auras::from_list(&[aura(ringer, stun), aura(cutter, slow)]).unwrap();
        enemy.active_cast = Some(arena_sim::arena::ActiveCastState {
            spell: SpellId::named("millwheel"),
            target: Some(0),
            point: None,
            remaining_ticks: 60,
            total_ticks: 90,
        });
        let fighters = [me.clone(), enemy.clone()];
        let v = view(&fighters, Some(1));
        assert!(check(Condition::TargetLostControl, &v));
        assert!(check(Condition::TargetControlled(Control::Stun), &v));
        assert!(!check(Condition::TargetFree, &v));
        assert!(check(
            Condition::TargetHasAura {
                spell: cutter,
                own: true
            },
            &v
        ));
        assert!(!check(
            Condition::TargetLacksAura {
                spell: cutter,
                own: false
            },
            &v
        ));
        assert!(check(Condition::TargetCasting { ticks: 30 }, &v));
        assert!(!check(Condition::TargetCasting { ticks: 31 }, &v));
        // The marked enemy counts for Millwheel's reach.
        assert!(check(
            Condition::EnemiesWithin {
                within_mm: 4_000,
                at_least: 1,
                marked_with: vec![cutter],
                around: None,
            },
            &v
        ));
        assert!(!check(
            Condition::EnemiesWithin {
                within_mm: 4_000,
                at_least: 2,
                marked_with: vec![cutter],
                around: None,
            },
            &v
        ));
        // The bot slowed itself: snared.
        let mut slowed = me;
        slowed.auras = Auras::from_list(&[aura(cutter, slow)]).unwrap();
        let fighters = [slowed, enemy];
        assert!(check(Condition::Snared, &view(&fighters, Some(1))));
        // How long control has held comes from the bot's memory.
        let mut v = view(&fighters, Some(1));
        v.lost_control_ticks = Some(19);
        assert!(!check(Condition::LostControlFor { ticks: 20 }, &v));
        v.lost_control_ticks = Some(20);
        assert!(check(Condition::LostControlFor { ticks: 20 }, &v));
    }

    /// Whom a rule aims at: an interrupt at any casting enemy, a self
    /// ability at the bot, a ground ability at its target's feet, and a
    /// summon only when a rule names one.
    #[test]
    fn rules_aim_at_their_targets() {
        let rules = list(
            "[[rules]]\nability = \"pommel_crack\"\non = \"AnyEnemy\"\nwhen = [{ type = \"TargetCasting\", at_least_ms = 467 }]\n\
             [[rules]]\nability = \"grit\"\nwhen = [{ type = \"HealthBelow\", percent = 50 }]\n\
             [[rules]]\nability = \"vaulting_strike\"\nwhen = [{ type = \"TargetBeyond\", range_of = \"sweeping_cut\" }]\n\
             [[rules]]\nability = \"sweeping_cut\"\non = \"EnemyUnit\"\n",
        );
        let mut rng = Rng::new(1);
        let mut me = gladiator(0, 0);
        // A casting enemy that is not the target, past the reaction time.
        let target = gladiator(0, -10_000);
        let mut caster = gladiator(1_000, 0);
        caster.active_cast = Some(arena_sim::arena::ActiveCastState {
            spell: SpellId::named("millwheel"),
            target: Some(0),
            point: None,
            remaining_ticks: 60,
            total_ticks: 90,
        });
        let fighters = [me.clone(), target.clone(), gladiator(0, 0), caster];
        assert_eq!(
            choose(&rules, &view(&fighters, Some(1)), &mut rng),
            cast("pommel_crack", 3)
        );
        // Low on health: on itself.
        me.health = me.max_health() / 3;
        let fighters = [me.clone(), target.clone()];
        assert_eq!(
            choose(&rules, &view(&fighters, Some(1)), &mut rng),
            cast("grit", 0)
        );
        // Healthy, its target 10 m off: a leap to its feet.
        me.health = me.max_health();
        let fighters = [me.clone(), target];
        assert_eq!(
            choose(&rules, &view(&fighters, Some(1)), &mut rng),
            Some(CastAction::CastAt {
                spell: SpellId::named("vaulting_strike"),
                point: Position { x: 0, z: -10_000 },
            })
        );
        // Without a target, the target rules pass and only self ones may
        // fire.
        let fighters = [me.clone(), gladiator(0, -10_000)];
        assert_eq!(choose(&rules, &view(&fighters, None), &mut rng), None);
    }

    /// A chance rolls once the rest holds; a failed roll passes on.
    #[test]
    fn a_chance_rolls_last() {
        let rules = list(
            "[[rules]]\nability = \"sweeping_cut\"\nchance_percent = 50\n\
             [[rules]]\nability = \"heel_cutter\"\nwhen = [{ type = \"ResourceAtLeast\", resource = \"Momentum\", amount = 10 }]\n",
        );
        let mut me = gladiator(0, 0);
        me.set_resource(Resource::Momentum, 10);
        let fighters = [me, gladiator(0, -1_500)];
        let mut rng = Rng::new(3);
        let picks: Vec<_> = (0..64)
            .map(|_| choose(&rules, &view(&fighters, Some(1)), &mut rng))
            .collect();
        assert!(picks.contains(&cast("sweeping_cut", 1)));
        assert!(picks.contains(&cast("heel_cutter", 1)));
        // Out of range, no roll is drawn.
        let far = [gladiator(0, 0), gladiator(0, -9_000)];
        let mut a = Rng::new(3);
        let b = a.clone();
        assert_eq!(choose(&rules, &view(&far, Some(1)), &mut a), None);
        assert_eq!(a.next_u64(), b.clone().next_u64());
    }

    /// The Necromancer's army conditions (Phase 3 step c): how many living
    /// Ghouls the bot has, and whether one stands beside the rule's target;
    /// another owner's and a dead one do not count.
    #[test]
    fn summon_conditions_count_the_bots_own_living_units() {
        let ghoul = SummonId::named("ghoul").unwrap();
        let rising = |owner: usize, x: i32, z: i32| {
            Combatant::summoned(ghoul, owner, Class::Necromancer, (Position { x, z }, 0), 0)
        };
        let me = Combatant::of_class(Class::Necromancer, Position { x: 0, z: 0 }, 0);
        let enemy = gladiator(0, -10_000);
        let mut dead = rising(0, 0, -10_500);
        dead.health = 0;
        // One beside the bot, an enemy's beside the target, a dead one
        // beside the target.
        let fighters = [
            me.clone(),
            enemy.clone(),
            rising(0, 0, -1_000),
            rising(1, 0, -9_000),
            dead,
        ];
        let v = view(&fighters, Some(1));
        let check = |condition: Condition, v: &View<'_>| holds(&condition, v, None, Some(1));
        let at_least = |count| Condition::SummonsAtLeast { kind: ghoul, count };
        let near = |within_mm| Condition::SummonNearTarget {
            kind: ghoul,
            within_mm,
        };
        assert!(check(at_least(1), &v));
        assert!(!check(at_least(2), &v));
        assert!(!check(near(3_000), &v), "only the bot's living Ghouls");
        assert!(check(near(9_000), &v));
        // A second one of its own, living, beside the target.
        let mut fighters = fighters.to_vec();
        fighters.push(rising(0, 2_000, -10_000));
        let v = view(&fighters, Some(1));
        assert!(check(at_least(2), &v));
        assert!(check(near(2_000), &v));
        assert!(!check(near(1_999), &v));
        // Without a target, nothing is beside it.
        assert!(!holds(&near(9_000), &v, None, None));
        // The file form resolves.
        let rules = necromancer_list(
            "[[rules]]\nability = \"clutching_dead\"\nwhen = [{ type = \"SummonNearTarget\", unit = \"ghoul\", within_mm = 3_000 }, { type = \"SummonsAtLeast\", unit = \"ghoul\", count = 2 }]\n",
        );
        assert_eq!(rules[0].when, vec![near(3_000), at_least(2)]);
    }

    /// Rend the Ward's rule reads its own purge: the target must bear a
    /// buff it takes (a Magic one here, Gravetide); an undispellable buff
    /// (Sealed Phylactery) or none does not count. A rule whose ability
    /// does not purge is refused.
    #[test]
    fn target_purgeable_reads_the_rules_own_purge() {
        use arena_sim::auras::{Aura, Auras};
        let rend = SpellId::named("rend_the_ward");
        let me = Combatant::of_class(Class::Necromancer, Position { x: 0, z: 0 }, 0);
        let mut enemy = Combatant::of_class(Class::Necromancer, Position { x: 0, z: -10_000 }, 0);
        let aura = |key: &str| Aura {
            spell: SpellId::named(key),
            effect: 0,
            caster: 1,
            remaining_ticks: 60,
            amount: 0,
        };
        let check = |fighters: &[Combatant]| {
            holds(
                &Condition::TargetPurgeable,
                &view(fighters, Some(1)),
                Some(rend),
                Some(1),
            )
        };
        assert!(!check(&[me.clone(), enemy.clone()]), "nothing to take");
        enemy.auras = Auras::from_list(&[aura("sealed_phylactery")]).unwrap();
        assert!(!check(&[me.clone(), enemy.clone()]), "undispellable");
        enemy.auras = Auras::from_list(&[aura("gravetide")]).unwrap();
        assert!(check(&[me.clone(), enemy.clone()]));
        // Resolved from the file form; refused on an ability that purges
        // nothing.
        let rules = necromancer_list(
            "[[rules]]\nability = \"rend_the_ward\"\nwhen = [{ type = \"TargetPurgeable\" }]\n",
        );
        assert_eq!(rules[0].when, vec![Condition::TargetPurgeable]);
        let errors = with(Source {
            path: "assets/data/bots/necromancer.toml",
            text: "class = \"necromancer\"\nsearch_arrive_mm = 500\n[[rules]]\nability = \"pallid_bolt\"\nwhen = [{ type = \"TargetPurgeable\" }]\n",
        })
        .expect_err("refused");
        assert!(
            errors
                .iter()
                .any(|error| error.contains("`TargetPurgeable` needs a rule whose ability purges")),
            "{errors:#?}"
        );
    }

    /// `TargetNotImmune` reads the rule's own ability: Numbroot Dart's
    /// slow is refused by Quicksilver Tonic's immunity to roots and slows,
    /// so the rule passes (it would fire into it every global cooldown);
    /// Mithridate's Poison immunity refuses Toxic Dart's damage but not
    /// Numbroot's Nature. A rule whose ability harms nobody is refused.
    #[test]
    fn target_not_immune_reads_the_rules_own_ability() {
        let me = Combatant::of_class(Class::PlagueDoctor, Position { x: 0, z: 0 }, 0);
        let mut enemy = Combatant::of_class(Class::Gladiator, Position { x: 0, z: -8_000 }, 1);
        let check = |fighters: &[Combatant], key: &str| {
            holds(
                &Condition::TargetNotImmune,
                &view(fighters, Some(1)),
                Some(SpellId::named(key)),
                Some(1),
            )
        };
        let immune = |key: &str| {
            let mut aura = aura_of(key, &|effect| matches!(effect, AuraEffect::Immunity(_)));
            aura.caster = 1;
            aura
        };
        assert!(check(&[me.clone(), enemy.clone()], "numbroot_dart"));
        assert!(check(&[me.clone(), enemy.clone()], "toxic_dart"));
        enemy.auras = Auras::from_list(&[immune("quicksilver_tonic")]).unwrap();
        assert!(
            !check(&[me.clone(), enemy.clone()], "numbroot_dart"),
            "slows"
        );
        assert!(check(&[me.clone(), enemy.clone()], "toxic_dart"), "no slow");
        enemy.auras = Auras::from_list(&[immune("mithridate")]).unwrap();
        assert!(!check(&[me.clone(), enemy.clone()], "toxic_dart"), "Poison");
        assert!(
            check(&[me.clone(), enemy.clone()], "numbroot_dart"),
            "Nature"
        );
        // Moves: an immunity to knockbacks and pulls refuses Broadside's
        // knockback and Chain Haul's pull; one to roots and slows still
        // lets Broadside's knockback through.
        enemy.auras = Auras::from_list(&[immune("test_hollow")]).unwrap();
        assert!(
            !check(&[me.clone(), enemy.clone()], "broadside"),
            "knockback"
        );
        assert!(!check(&[me.clone(), enemy.clone()], "chain_haul"), "pull");
        assert!(check(&[me.clone(), enemy.clone()], "numbroot_dart"));
        enemy.auras = Auras::from_list(&[immune("quicksilver_tonic")]).unwrap();
        assert!(check(&[me.clone(), enemy.clone()], "broadside"));
        // Without a target it never holds.
        assert!(!holds(
            &Condition::TargetNotImmune,
            &view(&[me.clone(), enemy], None),
            Some(SpellId::named("numbroot_dart")),
            None,
        ));
        // The file form resolves; an ability that harms nobody is refused.
        let list = |text: &str| {
            with(Source {
                path: "assets/data/bots/plaguedoctor.toml",
                text: &format!(
                    "class = \"plaguedoctor\"\nsearch_arrive_mm = 500\n[[rules]]\n{text}"
                ),
            })
        };
        let data =
            list("ability = \"numbroot_dart\"\nwhen = [{ type = \"TargetNotImmune\" }]\n").unwrap();
        assert_eq!(
            data.rules_for(Class::PlagueDoctor)[0].when,
            vec![Condition::TargetNotImmune]
        );
        let errors = list("ability = \"waxed_coat\"\nwhen = [{ type = \"TargetNotImmune\" }]\n")
            .expect_err("refused");
        assert!(
            errors
                .iter()
                .any(|error| error.contains("`TargetNotImmune` needs a rule whose ability harms")),
            "{errors:#?}"
        );
    }

    /// A rule never aims at a unit a pillar hides (the server would refuse
    /// it every tick, and a timed cast stood for it): it passes to the
    /// next candidate, or the next rule; without a map everyone is in
    /// sight.
    #[test]
    fn rules_pass_by_a_target_out_of_sight() {
        use arena_sim::map::{Layout, Pillar};
        let layout = Layout {
            half_x: 40_000,
            half_z: 40_000,
            pillars: vec![Pillar {
                center: Position { x: 0, z: -10_000 },
                half_x: 2_000,
                half_z: 2_000,
            }],
            ..Layout::default()
        };
        let me = Combatant::of_class(Class::PlagueDoctor, Position { x: 0, z: 0 }, 0);
        let behind = Combatant::of_class(Class::Gladiator, Position { x: 0, z: -20_000 }, 0);
        let beside = Combatant::of_class(
            Class::Gladiator,
            Position {
                x: 10_000,
                z: -20_000,
            },
            0,
        );
        let data = with(Source {
            path: "assets/data/bots/plaguedoctor.toml",
            text: "class = \"plaguedoctor\"\nsearch_arrive_mm = 500\n[[rules]]\nability = \"slumber_phial\"\n[[rules]]\nability = \"toxic_dart\"\non = \"AnyEnemy\"\n",
        })
        .unwrap();
        let rules = data.rules_for(Class::PlagueDoctor);
        let ally = Combatant::of_class(Class::PlagueDoctor, Position { x: 5_000, z: 0 }, 0);
        let fighters = [me, behind, ally, beside];
        let decide = |sight: Option<&Layout>| {
            let v = View {
                sight,
                ..view(&fighters, Some(1))
            };
            choose(rules, &v, &mut Rng::new(1))
        };
        assert_eq!(decide(None), cast("slumber_phial", 1), "no map");
        assert_eq!(
            decide(Some(&layout)),
            cast("toxic_dart", 3),
            "the one in sight"
        );
        // Carrion Bloom bursts from the Ghoul beside the target, which is
        // the Ghoul's to reach: the pillar between the bot and the target
        // does not stop it, as it stops Pallid Bolt.
        let ghoul = SummonId::named("ghoul").unwrap();
        let fighters = [
            Combatant::of_class(Class::Necromancer, Position { x: 0, z: 0 }, 0),
            Combatant::of_class(Class::Gladiator, Position { x: 0, z: -20_000 }, 0),
            Combatant::summoned(
                ghoul,
                0,
                Class::Necromancer,
                (Position { x: 0, z: -18_500 }, 0),
                0,
            ),
        ];
        let v = View {
            sight: Some(&layout),
            ..view(&fighters, Some(1))
        };
        let rules = necromancer_list(
            "[[rules]]\nability = \"carrion_bloom\"\n[[rules]]\nability = \"pallid_bolt\"\n",
        );
        assert_eq!(
            choose(&rules, &v, &mut Rng::new(1)),
            cast("carrion_bloom", 1)
        );
        let rules = necromancer_list("[[rules]]\nability = \"pallid_bolt\"\n");
        assert_eq!(choose(&rules, &v, &mut Rng::new(1)), None, "hidden");
    }

    #[test]
    fn summon_conditions_are_validated() {
        let rule = |when: &str| {
            format!(
                "class = \"necromancer\"\nsearch_arrive_mm = 500\n[[rules]]\nability = \"carrion_bloom\"\nwhen = [{when}]\n"
            )
        };
        let refused = |text: &str, needle: &str| {
            let errors = with(Source {
                path: "assets/data/bots/necromancer.toml",
                text,
            })
            .expect_err("refused");
            assert!(
                errors.iter().any(|error| error.contains(needle)),
                "no `{needle}` in {errors:#?}"
            );
        };
        refused(
            &rule("{ type = \"SummonsAtLeast\", unit = \"skeleton\", count = 1 }"),
            "unknown unit `skeleton`",
        );
        refused(
            &rule("{ type = \"SummonsAtLeast\", unit = \"ghoul\", count = 0 }"),
            "`count` is 0",
        );
        // The cap with Gravetide's raise is the most there can be.
        let most = {
            let unit = SummonId::named("ghoul").unwrap().unit();
            unit.cap + unit.cap_raised_by.iter().map(|(_, add)| add).sum::<u32>()
        };
        refused(
            &rule(&format!(
                "{{ type = \"SummonsAtLeast\", unit = \"ghoul\", count = {} }}",
                most + 1
            )),
            &format!("`count` is {}", most + 1),
        );
        refused(
            &rule("{ type = \"SummonNearTarget\", unit = \"ghoul\", within_mm = 0 }"),
            "`within_mm` is 0",
        );
        // Another class's unit is not the bot's.
        assert_refused(
            "class = \"gladiator\"\nsearch_arrive_mm = 500\n[[rules]]\nability = \"broadside\"\nwhen = [{ type = \"SummonsAtLeast\", unit = \"ghoul\", count = 1 }]\n",
            "`ghoul` is not a unit of the `gladiator` class",
        );
    }

    /// The Riftcaller's Tear conditions (Phase 3 step c): how many idle
    /// Tears the bot holds, whether an enemy stands beside one, and
    /// whether one stands near the rule's target; a flaring Tear and
    /// another owner's do not count.
    /// The Riftcaller's Sundering Lance (a 2 s cast) waits while a free
    /// melee stands within its interrupt's reach (8 m): into a control or
    /// from farther it is cast; a free melee beside it gets the filler.
    /// Measured 2026-12-14: Lances started on a free melee in Seamrend
    /// completed 4 times in 21.
    #[test]
    fn the_riftcaller_lances_only_what_cannot_interrupt_it() {
        let mut me = Combatant::of_class(Class::Riftcaller, Position { x: 0, z: 0 }, 0);
        me.set_resource(Resource::from_name("Flux").unwrap(), 100);
        let lance = SpellId::named("sundering_lance");
        for &spell in &class_kit(Class::Riftcaller).spells {
            if spell != lance {
                me.cooldowns[spell.index()] = 3_000;
            }
        }
        me.auras.apply(Aura {
            spell: SpellId::named("seamrend"),
            effect: 0,
            caster: 0,
            remaining_ticks: 300,
            amount: 0,
        });
        let rules = BotData::embedded().rules_for(Class::Riftcaller);
        let mut rng = Rng::new(1);
        let mut choose_at = |z: i32, stunned: bool| {
            let mut enemy = Combatant::of_class(Class::Sunwarden, Position { x: 0, z }, 0);
            if stunned {
                let fold = SpellId::named("pocket_fold");
                enemy.auras.apply(Aura {
                    spell: fold,
                    effect: 0,
                    caster: 0,
                    remaining_ticks: 90,
                    amount: 0,
                });
            }
            let fighters = [me.clone(), enemy];
            choose(rules, &view(&fighters, Some(1)), &mut rng)
        };
        assert_eq!(choose_at(-4_000, false), None);
        assert_eq!(choose_at(-4_000, true), cast("sundering_lance", 1));
        assert_eq!(choose_at(-10_000, false), cast("sundering_lance", 1));
    }

    #[test]
    fn anchor_conditions_count_the_bots_own_idle_tears() {
        use arena_sim::anchors::{Anchor, Flare};
        let tear = AnchorKind::named("tear").unwrap();
        let placed = |x: i32, z: i32| Anchor {
            kind: tear,
            centre: Position { x, z },
            remaining_ticks: 100,
            flare: None,
        };
        let mut me = Combatant::of_class(Class::Riftcaller, Position { x: 0, z: 0 }, 0);
        let mut flaring = placed(0, -10_000);
        flaring.flare = Some(Flare {
            spell: SpellId::named("seam_collapse"),
            remaining_ticks: 6,
        });
        // One Tear 6 m behind the bot, one flaring on the target.
        me.anchors = vec![placed(0, 6_000), flaring];
        let mut other = Combatant::of_class(Class::Riftcaller, Position { x: 0, z: -20_000 }, 0);
        // An enemy Riftcaller's Tear beside the target counts for nobody.
        other.anchors = vec![placed(0, -10_500)];
        let enemy = gladiator(0, -10_000);
        let fighters = [
            me.clone(),
            enemy.clone(),
            Combatant::of_class(Class::Test, Position { x: 50_000, z: 0 }, 0),
            other,
        ];
        let v = view(&fighters, Some(1));
        let check = |condition: Condition, v: &View<'_>| holds(&condition, v, None, Some(1));
        let at_least = |count| Condition::AnchorsAtLeast { kind: tear, count };
        let below = |count| Condition::AnchorsBelow { kind: tear, count };
        assert!(check(at_least(1), &v));
        assert!(!check(at_least(2), &v), "a flaring Tear is spent");
        assert!(check(below(2), &v));
        assert!(!check(below(1), &v));
        let near_target = |within_mm| Condition::AnchorNearTarget {
            kind: tear,
            within_mm,
        };
        // The idle Tear is 16 m from the target.
        assert!(check(near_target(16_000), &v));
        assert!(!check(near_target(15_000), &v));
        let enemy_near = |within_mm, at_least| Condition::EnemyNearAnchor {
            kind: tear,
            within_mm,
            at_least,
        };
        assert!(!check(enemy_near(5_000, 1), &v));
        // The enemy walks up beside the bot's Tear.
        let mut close = enemy;
        close.position = Position { x: 1_000, z: 6_500 };
        let fighters = [me.clone(), close, fighters[2].clone(), fighters[3].clone()];
        let v = view(&fighters, Some(1));
        assert!(check(enemy_near(5_000, 1), &v));
        assert!(!check(enemy_near(5_000, 2), &v));
        assert!(!check(enemy_near(1_000, 1), &v));
        // With no Tear, none holds.
        let mut bare = me;
        bare.anchors.clear();
        let fighters = [bare, fighters[1].clone()];
        let v = view(&fighters, Some(1));
        assert!(check(below(1), &v));
        assert!(!check(at_least(1), &v));
        assert!(!check(enemy_near(65_000, 1), &v));
        assert!(!check(near_target(65_000), &v));
    }

    #[test]
    fn anchor_conditions_are_validated() {
        let rule = |when: &str| {
            format!(
                "class = \"riftcaller\"\nsearch_arrive_mm = 500\n[[rules]]\nability = \"seam_collapse\"\nwhen = [{when}]\n"
            )
        };
        let refused = |text: &str, needle: &str| {
            let errors = with(Source {
                path: "assets/data/bots/riftcaller.toml",
                text,
            })
            .expect_err("refused");
            assert!(
                errors.iter().any(|error| error.contains(needle)),
                "no `{needle}` in {errors:#?}"
            );
        };
        refused(
            &rule("{ type = \"AnchorsAtLeast\", anchor = \"portal\", count = 1 }"),
            "unknown anchor `portal`",
        );
        refused(
            &rule("{ type = \"AnchorsBelow\", anchor = \"tear\", count = 0 }"),
            "`count` is 0",
        );
        // Seamrend's raise is the most there can be.
        let most = AnchorKind::named("tear").unwrap().kit().max_cap();
        refused(
            &rule(&format!(
                "{{ type = \"AnchorsAtLeast\", anchor = \"tear\", count = {} }}",
                most + 1
            )),
            &format!("`count` is {}", most + 1),
        );
        refused(
            &rule("{ type = \"EnemyNearAnchor\", anchor = \"tear\", within_mm = 0 }"),
            "`within_mm` is 0",
        );
        refused(
            &rule(
                "{ type = \"EnemyNearAnchor\", anchor = \"tear\", within_mm = 5_000, at_least = 0 }",
            ),
            "`at_least` is 0",
        );
        refused(
            &rule("{ type = \"AnchorNearTarget\", anchor = \"tear\", within_mm = 0 }"),
            "`within_mm` is 0",
        );
        // The fixture's kind is no Riftcaller's, and no other class's bots
        // read Tears.
        refused(
            &rule("{ type = \"AnchorsAtLeast\", anchor = \"test_tear\", count = 1 }"),
            "`test_tear` is not an anchor of the `riftcaller` class",
        );
        assert_refused(
            "class = \"gladiator\"\nsearch_arrive_mm = 500\n[[rules]]\nability = \"broadside\"\nwhen = [{ type = \"AnchorsAtLeast\", anchor = \"tear\", count = 1 }]\n",
            "`tear` is not an anchor of the `gladiator` class",
        );
        // A good one loads, at least one enemy by default.
        let data = with(Source {
            path: "assets/data/bots/riftcaller.toml",
            text: &rule("{ type = \"EnemyNearAnchor\", anchor = \"tear\", within_mm = 5_000 }"),
        })
        .unwrap();
        assert_eq!(
            data.rules_for(Class::Riftcaller)[0].when,
            vec![Condition::EnemyNearAnchor {
                kind: AnchorKind::named("tear").unwrap(),
                within_mm: 5_000,
                at_least: 1,
            }]
        );
    }

    fn necromancer_list(text: &str) -> Vec<Rule> {
        let data = with(Source {
            path: "assets/data/bots/necromancer.toml",
            text: &format!("class = \"necromancer\"\nsearch_arrive_mm = 500\n{text}"),
        })
        .unwrap();
        data.rules_for(Class::Necromancer).to_vec()
    }

    fn tidesinger_list(text: &str) -> Vec<Rule> {
        let data = with(Source {
            path: "assets/data/bots/tidesinger.toml",
            text: &format!("class = \"tidesinger\"\nsearch_arrive_mm = 500\n{text}"),
        })
        .unwrap();
        data.rules_for(Class::Tidesinger).to_vec()
    }

    fn nightblade(x: i32, z: i32) -> Combatant {
        Combatant::of_class(Class::Nightblade, Position { x, z }, 0)
    }

    fn nightblade_list(text: &str) -> Vec<Rule> {
        let data = with(Source {
            path: "assets/data/bots/nightblade.toml",
            text: &format!("class = \"nightblade\"\nsearch_arrive_mm = 500\n{text}"),
        })
        .unwrap();
        data.rules_for(Class::Nightblade).to_vec()
    }

    fn nightblade_errors(text: &str) -> Vec<String> {
        with(Source {
            path: "assets/data/bots/nightblade.toml",
            text: &format!("class = \"nightblade\"\nsearch_arrive_mm = 500\n{text}"),
        })
        .expect_err("refused")
    }

    /// `spell`'s first aura effect that `wanted` accepts, borne by a unit
    /// from caster 0.
    fn aura_of(spell: &str, wanted: &dyn Fn(AuraEffect) -> bool) -> Aura {
        let spell = SpellId::named(spell);
        let effect = (0..8)
            .find(|&effect| {
                arena_sim::auras::aura_spec(spell, effect).is_some_and(|spec| wanted(spec.effect))
            })
            .unwrap();
        Aura {
            spell,
            effect,
            caster: 0,
            remaining_ticks: 90,
            amount: 90,
        }
    }

    /// Holds, `Ally` and a ground ability on oneself are validated: a rule
    /// is an ability or a hold, a hold takes no target or chance, and
    /// `Ally` fits only abilities aimed at friends or the ground.
    #[test]
    fn holds_and_ally_rules_are_validated() {
        let refused = |text: &str, needle: &str| {
            let errors = nightblade_errors(text);
            assert!(
                errors.iter().any(|error| error.contains(needle)),
                "no `{needle}` in {errors:#?}"
            );
        };
        refused(
            "[[rules]]\nability = \"twinfang_cut\"\nhold = true\n",
            "exactly one of `ability` and `hold = true`",
        );
        refused(
            "[[rules]]\nwhen = [{ type = \"InCombat\" }]\n",
            "exactly one of `ability` and `hold = true`",
        );
        refused(
            "[[rules]]\nhold = true\non = \"Target\"\n",
            "a hold takes no `on` or `chance_percent`",
        );
        refused(
            "[[rules]]\nhold = true\nchance_percent = 50\n",
            "a hold takes no `on` or `chance_percent`",
        );
        refused(
            "[[rules]]\nability = \"twinfang_cut\"\non = \"Ally\"\n",
            "does not fit an ability aimed at Enemy",
        );
        refused(
            "[[rules]]\nability = \"shade_pact\"\n",
            "does not fit an ability aimed at FriendlyNotSelf",
        );
        refused(
            "[[rules]]\nhold = true\nwhen = [{ type = \"ChargesAtLeast\", count = 1 }]\n",
            "the ability's 0 charges",
        );
        let rules = nightblade_list(
            "[[rules]]\nhold = true\nwhen = [{ type = \"OutOfCombat\" }]\n\
             [[rules]]\nability = \"shade_pact\"\non = \"Ally\"\n\
             [[rules]]\nability = \"pall_of_night\"\non = \"Self\"\n\
             [[rules]]\nability = \"shadeslip\"\non = \"Ally\"\n",
        );
        assert_eq!(rules[0].ability, None);
        assert_eq!(rules[0].on, On::Me);
        assert_eq!(rules[1].on, On::Ally);
        assert_eq!(rules[2].on, On::Me);
    }

    /// A hold that fires stops the list: no later rule, and `choose` says
    /// nothing; when its conditions fail, the list goes on.
    #[test]
    fn a_hold_stops_the_list() {
        let rules = nightblade_list(
            "[[rules]]\nhold = true\nwhen = [{ type = \"HasAura\", ability = \"draw_the_veil\" }]\n\
             [[rules]]\nability = \"twinfang_cut\"\n",
        );
        let mut rng = Rng::new(1);
        let mut me = nightblade(0, 0);
        let enemy = nightblade(0, -1_500);
        let fighters = [me.clone(), enemy.clone()];
        assert_eq!(
            pick(&rules, &view(&fighters, Some(1)), &mut rng),
            cast("twinfang_cut", 1).map(Choice::Act)
        );
        me.auras = Auras::from_list(&[aura_of("draw_the_veil", &|effect| {
            matches!(effect, AuraEffect::Stealth(_))
        })])
        .unwrap();
        let fighters = [me, enemy];
        assert_eq!(
            pick(&rules, &view(&fighters, Some(1)), &mut rng),
            Some(Choice::Hold)
        );
        assert_eq!(choose(&rules, &view(&fighters, Some(1)), &mut rng), None);
    }

    /// A rule for the Veil never fires in the bot's own Veil (ADR 0146):
    /// a press there would leave it, not draw it again.
    #[test]
    fn a_toggle_is_never_pressed_in_its_own_stealth() {
        let rules = nightblade_list("[[rules]]\nability = \"draw_the_veil\"\n");
        let mut rng = Rng::new(1);
        let mut me = nightblade(0, 0);
        let enemy = nightblade(0, -1_500);
        let fighters = [me.clone(), enemy.clone()];
        assert!(matches!(
            pick(&rules, &view(&fighters, Some(1)), &mut rng),
            Some(Choice::Act(CastAction::Cast { spell, .. })) if spell == SpellId::named("draw_the_veil")
        ));
        me.auras = Auras::from_list(&[aura_of("draw_the_veil", &|effect| {
            matches!(effect, AuraEffect::Stealth(_))
        })])
        .unwrap();
        assert!(me.toggles_off(0, SpellId::named("draw_the_veil")));
        let fighters = [me, enemy];
        assert_eq!(pick(&rules, &view(&fighters, Some(1)), &mut rng), None);
    }

    /// `Ally` tries the most hurt ally first, never the bot or an enemy; a
    /// ground ability lands at the ally's feet, or on `Self` at the bot's.
    #[test]
    fn ally_rules_aim_at_the_most_hurt_ally() {
        let rules = nightblade_list(
            "[[rules]]\nability = \"shade_pact\"\non = \"Ally\"\nwhen = [{ type = \"TargetHealthBelow\", percent = 60 }]\n\
             [[rules]]\nability = \"pall_of_night\"\non = \"Ally\"\nwhen = [{ type = \"TargetHealthBelow\", percent = 80 }]\n\
             [[rules]]\nability = \"pall_of_night\"\non = \"Self\"\nwhen = [{ type = \"HealthBelow\", percent = 50 }]\n",
        );
        let mut rng = Rng::new(1);
        let hurt = |x: i32, percent: u32| {
            let mut unit = nightblade(x, 0);
            unit.health = unit.max_health() * percent / 100;
            unit
        };
        // Allies are 2 and 4 (even seats); enemy 1 is the most hurt of all.
        let fighters = [
            hurt(0, 100),
            hurt(1_000, 10),
            hurt(3_000, 70),
            hurt(1_000, 100),
            hurt(5_000, 50),
        ];
        assert_eq!(
            choose(&rules, &view(&fighters, Some(1)), &mut rng),
            cast("shade_pact", 4)
        );
        // Neither ally below 60%: Pall of Night at the more hurt one's feet.
        let fighters = [
            hurt(0, 100),
            hurt(1_000, 10),
            hurt(3_000, 70),
            hurt(1_000, 100),
            hurt(5_000, 75),
        ];
        assert_eq!(
            choose(&rules, &view(&fighters, Some(1)), &mut rng),
            Some(CastAction::CastAt {
                spell: SpellId::named("pall_of_night"),
                point: Position { x: 3_000, z: 0 },
            })
        );
        // Alone and hurt: at its own feet.
        let fighters = [hurt(2_000, 40), hurt(1_000, 100)];
        assert_eq!(
            choose(&rules, &view(&fighters, Some(1)), &mut rng),
            Some(CastAction::CastAt {
                spell: SpellId::named("pall_of_night"),
                point: Position { x: 2_000, z: 0 },
            })
        );
    }

    /// In and out of combat read the bot's own combat timer; a spender is
    /// usable only with its least spend.
    #[test]
    fn combat_and_least_spends_are_read() {
        let mut me = nightblade(0, 0);
        let fighters = [me.clone(), nightblade(0, -1_500)];
        let v = view(&fighters, Some(1));
        assert!(holds(&Condition::OutOfCombat, &v, None, Some(1)));
        assert!(!holds(&Condition::InCombat, &v, None, Some(1)));
        me.tempo.combat = 30;
        let fighters = [me.clone(), nightblade(0, -1_500)];
        let v = view(&fighters, Some(1));
        assert!(holds(&Condition::InCombat, &v, None, Some(1)));
        assert!(!holds(&Condition::OutOfCombat, &v, None, Some(1)));
        let dread = Resource::from_name("Dread").unwrap();
        let hiltfall = SpellId::named("hiltfall");
        me.set_resource(dread, 39);
        assert!(!usable(&me, hiltfall));
        me.set_resource(dread, 40);
        assert!(usable(&me, hiltfall));
    }

    /// `OnBeat` reads the bot's beat (the Tidesinger's Call and Response):
    /// after a Song spell a Tide spell is on the beat and another Song
    /// spell is not, until the window runs out; a cast longer than what is
    /// left is not; a rule whose ability cannot keep the beat (off the
    /// global cooldown) is refused.
    #[test]
    fn on_beat_reads_the_bots_beat() {
        use arena_sim::arena::{Arena, ArenaCommand};
        let seats = [Class::Tidesinger, Class::Test];
        let mut arena = Arena::trial(arena_map::colosseum().layout, &seats).unwrap();
        fn v(arena: &Arena) -> View<'_> {
            View {
                actor: 0,
                tick: arena.tick(),
                fighters: arena.fighters(),
                target: Some(1),
                lost_control_ticks: None,
                sight: None,
            }
        }
        let check = |key: &str, v: &View<'_>| {
            holds(&Condition::OnBeat, v, Some(SpellId::named(key)), Some(1))
        };
        assert!(!check("saltlash", &v(&arena)), "no beat yet");
        let events = arena.step(&[ArenaCommand::Cast {
            actor: 0,
            spell: SpellId::named("lilting_rill"),
            target: Some(0),
        }]);
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, arena_sim::arena::ArenaEvent::Rejected { .. })),
            "{events:?}"
        );
        assert!(check("saltlash", &v(&arena)));
        assert!(check("mounting_swell", &v(&arena)), "a 2 s cast fits");
        assert!(!check("lilting_rill", &v(&arena)), "the same school");
        let left = arena.fighters()[0].tempo.beat.unwrap().ticks_left;
        for _ in 0..left - SpellId::named("mounting_swell").spell().cast_ticks {
            arena.step(&[]);
        }
        assert!(check("saltlash", &v(&arena)), "an instant still fits");
        assert!(
            !check("mounting_swell", &v(&arena)),
            "the cast would end late"
        );
        for _ in 0..TICKS_PER_SECOND * 3 {
            arena.step(&[]);
        }
        assert!(!check("saltlash", &v(&arena)), "the window ran out");
        let errors = with(Source {
            path: "assets/data/bots/tidesinger.toml",
            text: "class = \"tidesinger\"\nsearch_arrive_mm = 500\n[[rules]]\nability = \"drowned_note\"\nwhen = [{ type = \"OnBeat\" }]\n",
        })
        .expect_err("refused");
        assert!(
            errors
                .iter()
                .any(|error| error.contains("`OnBeat` needs a rule whose ability keeps the beat")),
            "{errors:#?}"
        );
    }

    /// `TargetDrAllows` reads the target's diminishing returns for the
    /// rule's own control (Shoalsleep Air's incapacitate): a fresh target
    /// takes it whole, a second one within the window at the next step,
    /// and past the last step none; another kind's counter does not count.
    /// A rule whose ability leaves no control is refused.
    #[test]
    fn target_dr_allows_reads_the_rules_own_control() {
        use arena_sim::diminishing::{DrEntry, DrKind};
        let me = Combatant::of_class(Class::Tidesinger, Position { x: 0, z: 0 }, 0);
        let mut enemy = Combatant::of_class(Class::Gladiator, Position { x: 0, z: -8_000 }, 1);
        let sleep = SpellId::named("shoalsleep_air");
        let check = |fighters: &[Combatant], at_least_percent: u32| {
            holds(
                &Condition::TargetDrAllows { at_least_percent },
                &view(fighters, Some(1)),
                Some(sleep),
                Some(1),
            )
        };
        let rules = &CombatData::embedded().rules().diminishing_returns;
        let kind = rules.kinds.of(Control::Incapacitate);
        assert!(check(&[me.clone(), enemy.clone()], 100), "fresh");
        let other = DrKind::ALL
            .into_iter()
            .find(|other| *other != kind)
            .unwrap();
        enemy.diminishing.set(
            other,
            DrEntry {
                applications: 1,
                ticks_left: 30,
            },
        );
        assert!(check(&[me.clone(), enemy.clone()], 100), "another kind");
        enemy.diminishing.set(
            kind,
            DrEntry {
                applications: 1,
                ticks_left: 30,
            },
        );
        let second = rules.steps_percent[1];
        assert!(second < 100);
        assert!(!check(&[me.clone(), enemy.clone()], 100));
        assert_eq!(check(&[me.clone(), enemy.clone()], second), second > 0);
        let last = rules.steps_percent.len() as u8;
        enemy.diminishing.set(
            kind,
            DrEntry {
                applications: last,
                ticks_left: 30,
            },
        );
        assert!(!check(&[me.clone(), enemy.clone()], 1), "immune");
        let rules = tidesinger_list(
            "[[rules]]\nability = \"shoalsleep_air\"\nwhen = [{ type = \"TargetDrAllows\", at_least_percent = 50 }]\n",
        );
        assert_eq!(
            rules[0].when,
            vec![Condition::TargetDrAllows {
                at_least_percent: 50
            }]
        );
        let errors = with(Source {
            path: "assets/data/bots/tidesinger.toml",
            text: "class = \"tidesinger\"\nsearch_arrive_mm = 500\n[[rules]]\nability = \"saltlash\"\nwhen = [{ type = \"TargetDrAllows\", at_least_percent = 50 }]\n",
        })
        .expect_err("refused");
        assert!(
            errors.iter().any(|error| error
                .contains("`TargetDrAllows` needs a rule whose ability leaves a crowd control")),
            "{errors:#?}"
        );
    }

    /// The bond conditions read the bot's own Kinbond (the Bloodbinder's
    /// Threadwalk rules): `HasBond` and `LacksBond` whether a living ally
    /// bears it, `PartnerBeyond` how far that ally stands; a rule of an
    /// ability aimed at the bond partner aims at that ally alone, and no
    /// `on` but `Ally` fits it.
    #[test]
    fn bond_conditions_read_the_bots_kinbond() {
        use arena_sim::arena::{Arena, ArenaCommand};
        let seats = [Class::Bloodbinder, Class::Test, Class::Test, Class::Test];
        let mut arena = Arena::trial(arena_map::colosseum().layout, &seats).unwrap();
        fn v(arena: &Arena) -> View<'_> {
            View {
                actor: 0,
                tick: arena.tick(),
                fighters: arena.fighters(),
                target: Some(1),
                lost_control_ticks: None,
                sight: None,
            }
        }
        let check = |condition: Condition, v: &View<'_>| holds(&condition, v, None, Some(1));
        assert!(!check(Condition::HasBond, &v(&arena)));
        assert!(check(Condition::LacksBond, &v(&arena)));
        assert!(!check(Condition::PartnerBeyond { mm: 0 }, &v(&arena)));
        let events = arena.step(&[ArenaCommand::Cast {
            actor: 0,
            spell: SpellId::named("kinbond"),
            target: Some(2),
        }]);
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, arena_sim::arena::ArenaEvent::Rejected { .. })),
            "{events:?}"
        );
        let fighters = arena.fighters();
        let apart =
            (fighters[0].position.distance_squared(fighters[2].position) as f64).sqrt() as u32;
        assert!(check(Condition::HasBond, &v(&arena)));
        assert!(!check(Condition::LacksBond, &v(&arena)));
        assert!(check(
            Condition::PartnerBeyond { mm: apart - 1 },
            &v(&arena)
        ));
        assert!(!check(
            Condition::PartnerBeyond { mm: apart + 1 },
            &v(&arena)
        ));
        // Threadwalk's rule aims at the partner.
        let rules = with(Source {
            path: "assets/data/bots/bloodbinder.toml",
            text: "class = \"bloodbinder\"\nsearch_arrive_mm = 500\n[[rules]]\nability = \"threadwalk\"\n",
        })
        .unwrap()
        .rules_for(Class::Bloodbinder)
        .to_vec();
        assert_eq!(
            choose(&rules, &v(&arena), &mut Rng::new(1)),
            cast("threadwalk", 2)
        );
        let errors = with(Source {
            path: "assets/data/bots/bloodbinder.toml",
            text: "class = \"bloodbinder\"\nsearch_arrive_mm = 500\n[[rules]]\nability = \"threadwalk\"\non = \"AnyEnemy\"\n",
        })
        .expect_err("refused");
        assert!(
            errors.iter().any(|error| error.contains("bond partner")),
            "{errors:#?}"
        );
    }

    /// A health cost the bot would die paying makes its ability unusable
    /// (Lifeprice's spells, ADR 0108).
    #[test]
    fn a_health_cost_it_cannot_pay_and_live_is_not_usable() {
        let offering = SpellId::named("quickened_pulse");
        let cost = offering.spell().health_cost;
        assert!(cost > 0);
        let mut me = Combatant::of_class(Class::Bloodbinder, Position { x: 0, z: 0 }, 0);
        me.health = cost;
        assert!(!usable(&me, offering));
        me.health = cost + 1;
        assert!(usable(&me, offering));
    }

    /// `close_in`: a rule that only its range keeps from firing brings the
    /// bot to 80% of that range; with a condition failing, or without the
    /// opt-in, it does not; and it fits only a rule aimed at the target.
    #[test]
    fn a_close_in_rule_waiting_on_range_sets_the_chase_distance() {
        let file = |rule: &str| {
            with(Source {
                path: "assets/data/bots/bloodbinder.toml",
                text: &format!(
                    "class = \"bloodbinder\"\nsearch_arrive_mm = 500\n[[rules]]\nability = \"heartseize\"\n{rule}"
                ),
            })
        };
        let rules = |rule: &str| file(rule).unwrap().rules_for(Class::Bloodbinder).to_vec();
        let mut me = Combatant::of_class(Class::Bloodbinder, Position { x: 0, z: 0 }, 0);
        me.set_resource(Resource::Blood, 100);
        let enemy = |z: i32| gladiator(0, z);
        let range = u32::from(SpellId::named("heartseize").spell().range);
        // 24 m off, beyond Heartseize's 20 m: close to 16 m.
        let fighters = [me.clone(), enemy(-24_000)];
        let closing = rules("close_in = true\n");
        assert_eq!(
            close_in_reach(&closing, &view(&fighters, Some(1))),
            Some(range * 4 / 5)
        );
        // Without the opt-in, or with a condition failing: no change.
        assert_eq!(close_in_reach(&rules(""), &view(&fighters, Some(1))), None);
        let gated =
            rules("close_in = true\nwhen = [{ type = \"TargetHealthBelow\", percent = 50 }]\n");
        assert_eq!(close_in_reach(&gated, &view(&fighters, Some(1))), None);
        // In range it fires as usual: nothing to close for.
        let fighters = [me.clone(), enemy(-10_000)];
        assert_eq!(close_in_reach(&closing, &view(&fighters, Some(1))), None);
        // Unaffordable: no change.
        me.set_resource(Resource::Blood, 0);
        let fighters = [me, enemy(-24_000)];
        assert_eq!(close_in_reach(&closing, &view(&fighters, Some(1))), None);
        // Only on a rule aimed at the target.
        let errors = with(Source {
            path: "assets/data/bots/bloodbinder.toml",
            text: "class = \"bloodbinder\"\nsearch_arrive_mm = 500\n[[rules]]\nability = \"heartseize\"\non = \"AnyEnemy\"\nclose_in = true\n",
        })
        .expect_err("refused");
        assert!(
            errors
                .iter()
                .any(|error| error.contains("`close_in` needs")),
            "{errors:#?}"
        );
    }

    fn wildkeeper(x: i32, z: i32) -> Combatant {
        Combatant::of_class(Class::Wildkeeper, Position { x, z }, 0)
    }

    fn hound_at(x: i32, z: i32, order: arena_sim::summons::Order) -> Combatant {
        let kind = SummonId::named("rootbound_hound").unwrap();
        let mut hound = Combatant::summoned(kind, 0, Class::Wildkeeper, (Position { x, z }, 0), 0);
        let unit = hound.unit.as_mut().unwrap();
        unit.order = order;
        unit.order_until = u64::MAX;
        hound
    }

    fn wildkeeper_list(text: &str) -> Vec<Rule> {
        let data = with(Source {
            path: "assets/data/bots/wildkeeper.toml",
            text: &format!("class = \"wildkeeper\"\nsearch_arrive_mm = 500\n{text}"),
        })
        .unwrap();
        data.rules_for(Class::Wildkeeper).to_vec()
    }

    /// The Wildkeeper's hound conditions (Phase 3 step c): its order, at
    /// the rule's target for Guard and Harry; with no hound standing
    /// neither the order nor its absence holds. A class with no companion
    /// may not name them.
    #[test]
    fn companion_order_conditions_read_the_hounds_order() {
        use arena_sim::summons::Order;
        let fighters = |order: Order| {
            [
                wildkeeper(0, 0),
                gladiator(0, -10_000),
                wildkeeper(2_000, 0),
                gladiator(0, -12_000),
                hound_at(1_000, -1_000, order),
            ]
        };
        let check = |condition: Condition, fighters: &[Combatant], subject: Option<usize>| {
            holds(&condition, &view(fighters, Some(1)), None, subject)
        };
        let order = |order| Condition::CompanionOrder(order);
        let not = |order| Condition::CompanionOrderNot(order);
        let harrying = fighters(Order::Attack { target: 1 });
        assert!(check(order(CompanionOrderData::Harry), &harrying, Some(1)));
        assert!(!check(order(CompanionOrderData::Harry), &harrying, Some(3)));
        assert!(check(not(CompanionOrderData::Harry), &harrying, Some(3)));
        assert!(check(not(CompanionOrderData::Heel), &harrying, Some(1)));
        let guarding = fighters(Order::Guard { ally: 2 });
        assert!(check(order(CompanionOrderData::Guard), &guarding, Some(2)));
        assert!(check(not(CompanionOrderData::Guard), &guarding, Some(0)));
        let heeling = fighters(Order::Free);
        assert!(check(order(CompanionOrderData::Heel), &heeling, Some(0)));
        // A dead hound: neither.
        let mut down = fighters(Order::Free);
        down[4].health = 0;
        assert!(!check(order(CompanionOrderData::Heel), &down, Some(0)));
        assert!(!check(not(CompanionOrderData::Heel), &down, Some(0)));
        // The file form resolves; a class with no companion is refused.
        let rules = wildkeeper_list(
            "[[rules]]\nability = \"send_the_hound\"\nwhen = [{ type = \"CompanionOrder\", order = \"Heel\" }, { type = \"CompanionOrderNot\", order = \"Guard\" }]\n",
        );
        assert_eq!(
            rules[0].when,
            vec![
                order(CompanionOrderData::Heel),
                not(CompanionOrderData::Guard)
            ]
        );
        assert_refused(
            "class = \"gladiator\"\nsearch_arrive_mm = 500\n[[rules]]\nability = \"broadside\"\nwhen = [{ type = \"CompanionOrder\", order = \"Heel\" }]\n",
            "the `gladiator` class has no companion",
        );
    }

    /// `NoFreeEnemyWithin`: no enemy player within reach that is free to
    /// act (a stunned one, a far one and the bot's ally do not count), so a
    /// timed cast is not cut short.
    #[test]
    fn no_free_enemy_within_ignores_controlled_and_far_enemies() {
        let condition = Condition::NoFreeEnemyWithin { within_mm: 10_000 };
        let check =
            |fighters: &[Combatant]| holds(&condition, &view(fighters, Some(1)), None, None);
        let near = [wildkeeper(0, 0), gladiator(0, -5_000), wildkeeper(1_000, 0)];
        assert!(!check(&near));
        let mut stunned = near.clone();
        stunned[1].auras = Auras::from_list(&[aura_of("bowl_over", &|effect| {
            matches!(effect, AuraEffect::Control(Control::Stun))
        })])
        .unwrap();
        assert!(check(&stunned));
        let far = [
            wildkeeper(0, 0),
            gladiator(0, -15_000),
            wildkeeper(1_000, 0),
        ];
        assert!(check(&far));
    }

    /// A relayed ability is in range as the server measures it (ADR 0111):
    /// an `Always` relay's from the hound (Bowl Over at an enemy far from
    /// the keeper, beside the hound), a `Fallback` one's from the keeper or
    /// the hound within the relay's range (Seedbloom). A relayed self area
    /// (Bristling Howl) counts enemies around the hound.
    #[test]
    fn relayed_abilities_are_measured_from_the_hound() {
        use arena_sim::summons::Order;
        let bowl = SpellId::named("bowl_over");
        let bloom = SpellId::named("seedbloom");
        // The enemy 50 m off, the hound 5 m from it.
        let by_it = [
            wildkeeper(0, 0),
            gladiator(0, -50_000),
            wildkeeper(0, -48_000),
            gladiator(0, -60_000),
            hound_at(0, -45_000, Order::Free),
        ];
        let v = view(&by_it, Some(1));
        assert!(in_range(&v, bowl, 1));
        assert!(in_range(&v, bloom, 2), "the ally by the hound");
        // The hound back at the keeper's side.
        let mut home = by_it.clone();
        home[4].position = Position { x: 1_000, z: 0 };
        let v = view(&home, Some(1));
        assert!(!in_range(&v, bowl, 1));
        assert!(!in_range(&v, bloom, 2));
        // Bristling Howl's enemies are counted around the hound.
        let rules = wildkeeper_list(
            "[[rules]]\nability = \"bristling_howl\"\nwhen = [{ type = \"EnemiesWithin\", range_of = \"bristling_howl\", at_least = 1 }]\n",
        );
        let reach = reach_of(SpellId::named("bristling_howl"));
        assert!(reach < u32::from(SpellId::named("bristling_howl").spell().range));
        assert!(matches!(
            rules[0].when[0],
            Condition::EnemiesWithin { within_mm, around: Some(_), .. } if within_mm == reach
        ));
        assert!(holds(
            &rules[0].when[0],
            &view(&by_it, Some(1)),
            None,
            Some(1)
        ));
        assert!(!holds(
            &rules[0].when[0],
            &view(&home, Some(1)),
            None,
            Some(1)
        ));
    }
}
