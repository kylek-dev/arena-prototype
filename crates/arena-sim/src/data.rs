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
/// 0111, amended).
pub const MAX_FIXTURE_KIT_ABILITIES: usize = 131;

/// `combat.toml`: rules every class plays by.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CombatRules {
    /// Global cooldown before haste.
    pub gcd_ms: u32,
    /// How close a melee fighter must stand to swing.
    pub melee_reach_mm: u32,
    /// The arc in front of a fighter its melee blows land in (ADR 0167),
    /// 1 to 180. Default 180, its front half.
    #[serde(default = "front_half")]
    pub melee_arc_degrees: u32,
    /// How fast a fighter walks backwards, in percent of the speed it would
    /// have (ADR 0174), 1 to 100. Default 100, no slower.
    #[serde(default = "unslowed")]
    pub backward_percent: u32,
    /// The arc behind a fighter in which a step counts as backwards, 1 to
    /// 180. Default 126.
    #[serde(default = "backward_arc")]
    pub backward_arc_degrees: u32,
    /// Longest cast buffer (ADR 0058).
    pub cast_buffer_ms: u32,
    pub haste: HasteRules,
    pub modifier_limits: ModifierLimits,
    pub crit: CritRules,
    /// Stat points (ADR 0168). Default none: no points to spend.
    #[serde(default)]
    pub stats: StatRules,
    pub resilience: ResilienceRules,
    pub diminishing_returns: DiminishingReturns,
    /// How each crowd control category behaves unless an ability says
    /// otherwise (ADR 0118, the user's decision 2026-12-12).
    pub controls: ControlDefaults,
    pub area_caps: AreaCaps,
    pub shields: ShieldRules,
    /// Resource timing and modifier limits (ADR 0108).
    pub resources: ResourceRules,
    /// Health out of combat (ADR 0191). Default none.
    #[serde(default)]
    pub health_regen: HealthRegenRules,
    /// Summoned units (ADR 0110): their reference health and how many a
    /// team may have at once.
    pub summons: SummonRules,
    /// Links (ADR 0113): how much of one blow redirects may move.
    pub links: LinkRules,
    /// The round's preparation phase (ADR 0119, the user's decision
    /// 2026-12-12).
    pub round: RoundRules,
    /// Hub worlds' practice posts (ADR 0075 amended 2026-12-15: healing
    /// dummies).
    pub hub: HubRules,
    /// The spell schools (ADR 0107): an interrupt locks the school of the
    /// cast it stops. Every ability names one, or `"None"`. At most
    /// [`crate::schools::MAX_SCHOOLS`]; their order gives their indices.
    pub schools: Vec<SchoolData>,
    /// Abilities every playable class has, defined once (ADR 0104):
    /// TEMPLATE.md's shared Break Free. Each closes every playable class's
    /// kit, after its own abilities; their spell indices follow every class
    /// file's. They cost nothing (`resource = "None"`). Default none.
    #[serde(default)]
    pub shared_abilities: Vec<AbilityData>,
}

/// One spell school of `combat.toml` (ADR 0107).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SchoolData {
    /// Its name, as abilities' `school` names it (one capitalised word).
    pub id: String,
    /// Its abilities are physical or martial for dispels (ADR 0105): their
    /// effects are never dispellable (`None`, or `Bleed`). Default `false`.
    #[serde(default)]
    pub physical: bool,
    /// A silence does not stop its abilities (ADR 0107, decided
    /// 2026-12-12: Martial), as it never stops weapon blows. Default
    /// `false`.
    #[serde(default)]
    pub silence_exempt: bool,
    /// An interrupt that stops one of its casts locks it out (ADR 0107).
    /// `false` (the Sunwarden's Weapon, decided 2026-12-12: Disarm covers
    /// weapon blows): the cast still stops, but nothing is locked. Default
    /// `true`.
    #[serde(default = "yes")]
    pub lockable: bool,
}

/// Resource rules every class plays by (ADR 0108, `[resources]` in
/// `combat.toml`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResourceRules {
    /// A fighter is out of combat once it has neither dealt damage to an
    /// enemy nor taken damage from one for this long: a resource whose
    /// decay waits `when = "OutOfCombat"` decays only then.
    pub out_of_combat_ms: u32,
    /// Gain and regeneration modifiers (`ResourceRates` auras) on one
    /// resource sum, then clamp to this range, in percent (-100 stops it).
    pub min_rate_percent: i32,
    pub max_rate_percent: i32,
}

/// Health a player's fighter regains out of combat (ADR 0191,
/// `[health_regen]` in `combat.toml`): a share of its maximum health a
/// second, landing in even steps. Default none.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HealthRegenRules {
    /// Permille of maximum health a second in a match.
    pub match_permille: u32,
    /// The same in hub worlds and local practice.
    pub world_permille: u32,
    /// Time between two steps, whole ticks and at most a second.
    pub every_ms: u32,
}

impl HealthRegenRules {
    /// What one step restores of `max_health` at `permille` a second.
    pub fn step(&self, max_health: u32, permille: u32) -> u32 {
        let step =
            u64::from(max_health) * u64::from(permille) * u64::from(self.every_ms) / 1_000_000;
        u32::try_from(step).unwrap_or(u32::MAX)
    }
}

/// Summoned units (ADR 0110, `[summons]` in `combat.toml`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SummonRules {
    /// The reference health pool a unit's `health_percent` is a share of
    /// (ADR 0091: the pool kit percentages are written against; class
    /// pools may differ, decided 2026-12-12).
    pub reference_health: u32,
    /// Most living summons one team of a match has at once: a summon past
    /// it replaces its owner's oldest, or does not rise. With two teams and
    /// the players it bounds a match's roster (`arena::MAX_MATCH_ROSTER`)
    /// and so the snapshot frame; in a hub world it is each player's limit
    /// (ADR 0110 amended 2026-12-15).
    pub max_per_team: u32,
}

/// Absorb shields (ADR 0103): how much one unit may hold and which shield a
/// blow drains first.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShieldRules {
    /// Most absorb one unit holds from all its shields together, in percent
    /// of its maximum health: a shield landing beyond it holds only the
    /// room left.
    pub max_absorb_percent: u32,
    /// Which shield a blow drains first.
    pub consume_order: ConsumeOrder,
}

/// Hub worlds' practice posts (`[hub]` in `combat.toml`; ADR 0075 amended
/// 2026-12-15, the user's request).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HubRules {
    /// How long a healing dummy stays at full health before it drops back
    /// to 1 (whole ticks, at most [`MAX_RESOURCE_WAIT_MS`]).
    pub healing_dummy_reset_ms: u32,
    /// Time from one of the tank dummy's swings to the next (whole ticks,
    /// positive, at most [`MAX_RESOURCE_WAIT_MS`]; the user's request of
    /// 2026-12-21).
    pub tank_dummy_swing_ms: u32,
    /// Physical damage of one of its swings before modifiers (1 to
    /// [`MAX_TANK_DUMMY_DAMAGE`]).
    pub tank_dummy_damage: u32,
    /// How near an enemy must stand for it to swing, in mm (1 to
    /// [`MAX_TANK_DUMMY_REACH_MM`]).
    pub tank_dummy_reach_mm: u32,
}
/// Most of a blow's damage a leeching `Damage` may heal its caster, in
/// percent.
pub const MAX_LEECH_PERCENT: u32 = 300;
/// Most damage one of the tank dummy's swings may deal.
pub const MAX_TANK_DUMMY_DAMAGE: u32 = 100_000;
/// Farthest the tank dummy may reach, in mm.
pub const MAX_TANK_DUMMY_REACH_MM: u32 = 40_000;
impl HubRules {
    /// [`Self::healing_dummy_reset_ms`] in ticks.
    pub fn healing_dummy_reset_ticks(&self) -> u64 {
        u64::from(ticks(self.healing_dummy_reset_ms))
    }

    /// [`Self::tank_dummy_swing_ms`] in ticks (at least 1).
    pub fn tank_dummy_swing_ticks(&self) -> u32 {
        ticks(self.tank_dummy_swing_ms).max(1)
    }
}

/// Links (ADR 0113, `[links]` in `combat.toml`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinkRules {
    /// The most of one blow that every redirect and guard on its target
    /// together move to other units, in percent (1–100): past it, the
    /// later ones (links in aura order, then guards) move less.
    pub max_redirect_percent: u32,
}

/// The round's preparation phase (ADR 0119, `[round]` in `combat.toml`,
/// the user's decision 2026-12-12): before each round the teams wait
/// behind their start rooms' closed gates, casting only friendly spells,
/// and cooldowns and resources reset as the gates open.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoundRules {
    /// How long the phase lasts, at most [`MAX_PREPARATION_MS`]; 0 has
    /// none. A world server plays it unless told otherwise.
    pub preparation_ms: u32,
    /// The shortest full duration with which an aura cast in the phase
    /// carries into the round (the user's decision 2026-12-13: long buffs
    /// only), at most [`MAX_CARRY_MIN_MS`]. Untimed auras (bonds, stealth)
    /// carry; shields and heals over time never do.
    pub preparation_carry_min_ms: u32,
}
impl RoundRules {
    /// The phase's length in ticks.
    pub const fn preparation_ticks(&self) -> u64 {
        ticks(self.preparation_ms) as u64
    }

    /// [`Self::preparation_carry_min_ms`] in ticks.
    pub const fn carry_min_ticks(&self) -> u32 {
        ticks(self.preparation_carry_min_ms)
    }
}

/// Longest preparation phase the data may ask for (ADR 0119): a minute,
/// the wire's bound ([`crate::arena::MAX_PREPARATION_TICKS`]).
pub const MAX_PREPARATION_MS: u32 = 60_000;
/// Longest `round.preparation_carry_min_ms` (ADR 0119): ten minutes.
pub const MAX_CARRY_MIN_MS: u32 = 600_000;

/// A link's leash (ADR 0113): it breaks when its bearer and caster stay
/// farther apart than `range_mm` for `break_ms` (Kinbond: 40 m, 3 s).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeashData {
    pub range_mm: u32,
    pub break_ms: u32,
}

/// When a redirect takes its share of a blow (ADR 0113).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
pub enum RedirectStage {
    /// From the blow before the struck unit's damage-taken modifiers and
    /// shields (Kinbond): the receiver's own modifiers apply to its share.
    #[default]
    BeforeReductions,
    /// From what the blow does to the struck unit after its damage-taken
    /// modifiers, before its shields: the receiver's own modifiers apply
    /// again to its share.
    AfterReductions,
}

/// Who a redirect moves damage to (ADR 0113).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
pub enum RedirectTo {
    /// The link's caster (Kinbond, Shade Pact).
    #[default]
    Caster,
    /// The caster's companion, while it stands (Stand Over).
    Companion,
}

/// A share of every blow on a link's bearer moved to another unit (ADR
/// 0113, M50).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RedirectData {
    /// 1–100.
    pub percent: u32,
    #[serde(default)]
    pub stage: RedirectStage,
    #[serde(default)]
    pub to: RedirectTo,
}

/// A unit guarding an ally takes a share of every blow on it (ADR 0113,
/// M50: Guard, Grave Wardens): `percent` of each blow, split evenly among
/// the owner's units of the kind guarding that ally within `range_mm` of
/// it (one still running to it takes none).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuardData {
    /// 1–100.
    pub percent: u32,
    /// 1 to the longest range.
    pub range_mm: u32,
    #[serde(default)]
    pub stage: RedirectStage,
}

/// What a `SwapHealth` trades (ADR 0113).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
pub enum SwapMode {
    /// Current health values (Exchanged Hearts), each clamped to the
    /// receiver's maximum.
    #[default]
    Values,
    /// Shares of each one's maximum health.
    Percent,
}

/// The most a gain rule grants in one tick for health lost to one ability
/// (ADR 0113: Exchanged Hearts' "at most 30").
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GainCapData {
    pub ability: String,
    pub max: u32,
}

/// The order a blow drains a unit's shields in (ADR 0103); ties go to the
/// shield that landed first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum ConsumeOrder {
    /// The shield that landed first (a refreshed shield keeps its place).
    Oldest,
    /// The shield that landed last.
    Newest,
    /// The shield holding the least.
    Smallest,
    /// The shield with the least time left.
    SoonestToExpire,
}

/// How haste shortens the global cooldown: every full `step_percent` of
/// haste removes `step_ms`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HasteRules {
    pub step_percent: u32,
    pub step_ms: u32,
}

/// Where summed auras clamp (ADR 0064), in percent.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModifierLimits {
    /// Slowest walking speed from slows, in percent of normal.
    pub min_speed_percent: i32,
    /// Fastest walking speed, in percent of normal.
    pub max_speed_percent: i32,
    /// Lowest summed damage-done or damage-taken modifier.
    pub min_damage_percent: i32,
    /// Highest summed damage-done or damage-taken modifier.
    pub max_damage_percent: i32,
    /// Lowest healing-done or healing-taken modifier (ADR 0103).
    pub min_healing_percent: i32,
    /// Highest healing-done or healing-taken modifier (ADR 0103).
    pub max_healing_percent: i32,
}

/// Critical strikes (ADR 0098): off unless `enabled`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CritRules {
    /// Whether direct spell damage can strike critically in matches.
    pub enabled: bool,
    /// Chance in percent that a direct damage effect strikes critically.
    pub chance_percent: u32,
    /// A critical strike deals this percentage of the normal damage.
    pub damage_percent: u32,
}

/// Stat points (ADR 0168): the budget every player spreads over cast speed,
/// critical strikes, defense and Ruin, and what one point of each gives.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatRules {
    /// Points every player may spend, whatever their class.
    pub points: u32,
    /// The build of a player who chose none.
    pub default_build: crate::stats::StatPoints,
    /// Faster casts and global cooldown per point, in permille.
    pub cast_speed_permille: u32,
    /// Critical strike chance per point, in permille.
    pub crit_permille: u32,
    /// Less damage taken per point, in permille.
    pub defense_permille: u32,
    /// More damage dealt per point, in permille (Ruin, ADR 0165).
    pub ruin_permille: u32,
}

/// Resilience (ADR 0098): off unless `enabled`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResilienceRules {
    /// Whether resilience can reduce direct spell damage in matches.
    pub enabled: bool,
    /// Most damage one proc prevents, in percent.
    pub reduction_percent: u8,
    /// Chance in percent that resilience reduces a hit.
    pub proc_chance_percent: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiminishingReturns {
    /// Duration of each successive application within the window, in
    /// percent; later applications use the last step.
    pub steps_percent: Vec<u32>,
    /// The window resets this long after the last application.
    pub reset_window_ms: u32,
    /// The DR kind each crowd control counts towards (ADR 0098).
    pub kinds: ControlKinds,
}

/// The DR kind of each crowd control: controls given the same kind share
/// one counter on a target. [`DrKind::Displacement`] is for knockbacks,
/// pulls and teleports, never a control.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlKinds {
    pub stun: DrKind,
    pub incapacitate: DrKind,
    pub fear: DrKind,
    pub silence: DrKind,
    pub root: DrKind,
    pub disarm: DrKind,
}
impl ControlKinds {
    /// The DR kind `control` counts towards.
    pub const fn of(&self, control: Control) -> DrKind {
        match control {
            Control::Stun => self.stun,
            Control::Incapacitate => self.incapacitate,
            Control::Fear => self.fear,
            Control::Silence => self.silence,
            Control::Root => self.root,
            Control::Disarm => self.disarm,
        }
    }
}

/// How each crowd control category behaves by default (ADR 0118):
/// `[controls.<category>]` in `combat.toml`. An `ApplyCC` may override any
/// part; its category still decides its diminishing returns and what it
/// stops.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlDefaults {
    pub stun: ControlBehaviourData,
    pub incapacitate: ControlBehaviourData,
    pub fear: ControlBehaviourData,
    pub silence: ControlBehaviourData,
    pub root: ControlBehaviourData,
    pub disarm: ControlBehaviourData,
}
impl ControlDefaults {
    /// The defaults of `control`'s category.
    pub const fn of(&self, control: Control) -> &ControlBehaviourData {
        match control {
            Control::Stun => &self.stun,
            Control::Incapacitate => &self.incapacitate,
            Control::Fear => &self.fear,
            Control::Silence => &self.silence,
            Control::Root => &self.root,
            Control::Disarm => &self.disarm,
        }
    }

    /// How a `control` with no overrides behaves: its category's defaults.
    pub fn default_rules(&self, control: Control) -> crate::spells::ControlRules {
        self.of(control).rules(None, None, None, false)
    }

    /// How `effect` (an `ApplyCC`) behaves: its category's defaults with
    /// its own overrides. Default rules for any other effect.
    pub fn resolve(&self, effect: &EffectData) -> crate::spells::ControlRules {
        let EffectData::ApplyCC {
            category,
            motion,
            flee_from,
            breaks,
            ref immune,
            cure_own_periodic,
            ..
        } = *effect
        else {
            return self.default_rules(Control::Stun);
        };
        self.of(category)
            .rules(motion, breaks, immune.as_ref(), cure_own_periodic)
            .with_flee(flee_from)
    }
}

/// One category's control behaviour (ADR 0118), or an ability's override
/// of part of it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlBehaviourData {
    /// `Still`, `Flee` (from the caster) or `Free`.
    pub motion: crate::spells::Motion,
    pub breaks: BreaksData,
    /// Damage over time (a `Periodic` pulse) breaks it only once it has
    /// struck this share of its bearer's maximum health, not as a blow
    /// (the user's decision 2026-12-21): with `AnyDamage` a direct blow
    /// still breaks it at once; with a `Threshold` a pulse counts toward
    /// that threshold `percent / periodic_percent` times over, so pulses
    /// alone break it at this share. 0 (the default): a pulse counts as a
    /// blow. Ignored when it `Never` breaks.
    #[serde(default)]
    pub periodic_percent: u32,
    /// What the held unit is immune to while held. Default nothing.
    #[serde(default)]
    pub immune: Option<HeldImmunityData>,
}
impl ControlBehaviourData {
    fn rules(
        &self,
        motion: Option<crate::spells::Motion>,
        breaks: Option<BreaksData>,
        immune: Option<&HeldImmunityData>,
        cure_own_periodic: bool,
    ) -> crate::spells::ControlRules {
        crate::spells::ControlRules {
            motion: motion.unwrap_or(self.motion),
            flee_from: crate::spells::FleeFrom::Caster,
            breaks: breaks.unwrap_or(self.breaks).rules(),
            periodic_percent: self.periodic_percent.min(100) as u8,
            immunity: immune
                .or(self.immune.as_ref())
                .map_or_else(crate::auras::Immunity::default, HeldImmunityData::immunity),
            cure_own_periodic,
        }
    }
}
impl crate::spells::ControlRules {
    fn with_flee(mut self, from: Option<crate::spells::FleeFrom>) -> Self {
        self.flee_from = from.unwrap_or_default();
        self
    }
}

/// When damage breaks a control (ADR 0118): `{ type = "Never" }`,
/// `{ type = "AnyDamage" }`, or `{ type = "Threshold", percent, grace_ms }`
/// (once its bearer has taken `percent` of its maximum health in blows
/// struck after the first `grace_ms`, damage over time included, a shield
/// taking them or not).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum BreaksData {
    Never,
    AnyDamage,
    Threshold { percent: u32, grace_ms: u32 },
}
impl BreaksData {
    /// In ticks (`percent` validated to 1–100).
    pub const fn rules(self) -> crate::spells::Breaks {
        match self {
            Self::Never => crate::spells::Breaks::Never,
            Self::AnyDamage => crate::spells::Breaks::AnyDamage,
            Self::Threshold { percent, grace_ms } => crate::spells::Breaks::Threshold {
                percent: if percent > 100 { 100 } else { percent as u8 },
                grace_ticks: ticks(grace_ms),
            },
        }
    }
}

/// What a held unit is immune to while a control holds it (ADR 0118):
/// the parts of an `Immunity` that make sense on a held unit.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeldImmunityData {
    /// `Damage`, `Harmful`, `Control`, `RootsAndSlows`, `Displacement`.
    #[serde(default)]
    pub to: Vec<ImmuneTo>,
    /// Immune to damage of this one category (not with `Damage`).
    #[serde(default)]
    pub category: Option<DamageCategory>,
    /// Enemies (the control's caster included) cannot target it, and
    /// their areas pass it by.
    #[serde(default)]
    pub untargetable: bool,
    /// Damage over time on it neither pulses nor runs down.
    #[serde(default)]
    pub pause_periodic: bool,
}
impl HeldImmunityData {
    pub fn immunity(&self) -> crate::auras::Immunity {
        crate::auras::Immunity {
            damage: self.to.contains(&ImmuneTo::Damage),
            categories: self.category.map_or(0, DamageCategory::bit),
            harmful: self.to.contains(&ImmuneTo::Harmful),
            control: self.to.contains(&ImmuneTo::Control),
            roots_and_slows: self.to.contains(&ImmuneTo::RootsAndSlows),
            displacement: self.to.contains(&ImmuneTo::Displacement),
            untargetable: self.untargetable,
            pause_periodic: self.pause_periodic,
            ..crate::auras::Immunity::default()
        }
    }
}

/// Limits on area abilities (TEMPLATE.md "Area effects", ADR 0100).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AreaCaps {
    /// Most enemies one area damage ability hits.
    pub damage: u8,
    /// Most enemies one area crowd control ability affects.
    pub crowd_control: u8,
    /// Most allies one area heal reaches, the healer included.
    pub heal: u8,
    /// Shortest cooldown of an area damage ability (no spammable area
    /// damage).
    pub min_damage_cooldown_ms: u32,
}

/// A class's one role (ADR 0091).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Melee,
    Caster,
    Healer,
}

/// One class file.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClassData {
    /// A [`Class::id`].
    pub id: String,
    /// Display name.
    pub name: String,
    pub role: Role,
    /// Whether a seat may play the class (ADR 0095). A class whose kit is
    /// not built yet says `playable = false`; only such a class may have no
    /// abilities. Default `true`.
    #[serde(default = "playable_by_default")]
    pub playable: bool,
    /// A test fixture (ADR 0099): a playable class for tests, the headless
    /// runner and custom matches that the class picker does not list and
    /// bots never pick. Not the default class. Default `false`.
    #[serde(default)]
    pub fixture: bool,
    /// Kept for custom matches (slice 4.1 of the class kits plan, ADR 0095
    /// amendment): a playable class that custom lobbies (and development
    /// matches) seat but queued, ranked and challenge matches, hub worlds,
    /// practice and bots never offer. The test class says so. Not the
    /// player default. Default `false`.
    #[serde(default)]
    pub custom_only: bool,
    /// Classes whose abilities open this class's kit, in order, defined
    /// once in their own files (ADR 0095). An included class may not
    /// include others. Default none.
    #[serde(default)]
    pub includes: Vec<String>,
    /// Only the included classes' abilities carrying one of these tags
    /// join the kit, and their passives do not (`test_melee` takes the
    /// test class's shared arena kit, `shared_kit`, without its test
    /// spells). Default none: every included ability and passive.
    #[serde(default)]
    pub include_tags: Vec<String>,
    /// Class colour: a swatch id in `docs/palette.json`.
    pub colour: String,
    /// The class emblem's painted icon (ADR 0120, amended for emblems): an
    /// icon id, prepared like an ability's, that the class picker and the
    /// class guide show beside the class's name (the name alone until it is
    /// prepared). Optional: a class gets its emblem with its icons (step d
    /// of its kit in the class kits plan). Unique among every icon of the
    /// data.
    #[serde(default)]
    pub emblem: Option<String>,
    /// Health of a fighter of this class: each class has its own pool, a
    /// balance lever (the user's decision, 2026-12-12; values set in Phase
    /// 3a), 1 to `MAX_AMOUNT`.
    pub health_pool: u32,
    /// One sentence on who the class is, for the class picker (ADR 0097):
    /// the first sentence of the class file's Identity section.
    pub summary: String,
    /// The in-game class guide (ADR 0124): short text shortened from the
    /// class file's sections, complete on every playable class.
    pub guide: GuideData,
    pub resources: Vec<ResourceData>,
    pub auto_attack: AutoAttackData,
    /// What the attack input does for the class (ADR 0125, the user's
    /// decision 2026-12-13): a class with a weapon starts its swings
    /// (`{ weapon = true }`), a caster casts its basic spell
    /// (`{ spell = "pulse" }`). Required on a playable class.
    #[serde(default)]
    pub attack: Option<AttackData>,
    /// Passive modifiers every fighter of the class has (ADR 0098), with
    /// those of the classes it `includes` first. Default none.
    #[serde(default)]
    pub passives: Vec<PassiveData>,
    pub abilities: Vec<AbilityData>,
    /// The units the class's abilities summon (ADR 0110), ids unique among
    /// every class file's units. Default none.
    #[serde(default)]
    pub units: Vec<UnitData>,
    /// The ground anchors the class's abilities open (ADR 0117), ids unique
    /// among every class file's anchors. Default none.
    #[serde(default)]
    pub anchors: Vec<AnchorData>,
}

/// A kind of ground anchor (ADR 0117, `[[anchors]]` in a class file): the
/// Riftcaller's Tears.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnchorData {
    /// Stable id, unique among every class file's anchors.
    pub id: String,
    /// Display name.
    pub name: String,
    /// How long one lasts, whole ticks, at most
    /// [`crate::anchors::MAX_ANCHOR_LIFETIME_MS`].
    pub lifetime_ms: u32,
    /// Most of the kind one owner holds at once; one more closes the
    /// oldest.
    pub cap: u32,
    /// Raises `cap` while the owner bears an aura of an ability
    /// (Seamrend). Default none.
    #[serde(default)]
    pub cap_raised_by: Vec<CapRaiseData>,
    /// Its look on the client: a visual id (placeholder until its art).
    pub model: String,
}

/// What an ability does with its caster's anchors (ADR 0117, `anchor`):
/// it finds the caster's idle anchors of `kind` within `within_mm` of the
/// caster or the target, uses the newest or all of them, and with
/// `consume` closes those it used.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnchorUseData {
    /// An anchor kind's id.
    pub kind: String,
    /// The newest found (default) or every one.
    #[serde(default)]
    pub pick: crate::anchors::AnchorPick,
    /// Only anchors within this of `from`; default 0, any distance.
    #[serde(default)]
    pub within_mm: u32,
    /// The caster (default) or the target.
    #[serde(default)]
    pub from: crate::anchors::AnchorFrom,
    /// Closes the anchors used. Default false.
    #[serde(default)]
    pub consume: bool,
    /// Refuses the cast (`NoAnchor`) when none is found. Default true.
    #[serde(default = "required_by_default")]
    pub required: bool,
}

/// A unit an ability summons (ADR 0110, `[[units]]` in a class file).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitData {
    /// Stable id, unique among every class file's units.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Its health pool in percent of `summons.reference_health`.
    pub health_percent: u32,
    /// Damage it takes changed by this percent (negative is damage
    /// reduction), before auras, within `modifier_limits`. Default 0.
    #[serde(default)]
    pub damage_taken_percent: i32,
    /// Its walking speed in percent of a fighter's, before auras.
    pub speed_percent: u32,
    /// How long it lasts before it dissolves.
    pub lifetime_ms: u32,
    /// Most of this unit one owner has at once; one more replaces the
    /// oldest.
    pub cap: u32,
    /// Raises `cap` while the owner bears an aura of an ability (Gravetide).
    /// Default none.
    #[serde(default)]
    pub cap_raised_by: Vec<CapRaiseData>,
    /// Farthest it strays from its owner: an enemy beyond this from the
    /// owner is not its target (an `Attack` order excepted), and with none
    /// it walks back.
    pub leash_mm: u32,
    /// How close it stays to its owner (or a guarded ally) when it has no
    /// target.
    pub follow_mm: u32,
    /// Its look on the client: a visual id (placeholder until slice 2.x
    /// gives it a model).
    pub model: String,
    /// Its spell school (`[[schools]]`, or `"None"`): the school its blows
    /// count as.
    pub school: String,
    pub attack: UnitAttackData,
    /// A persistent companion (ADR 0111, M44): one per owner, with no
    /// lifetime (`lifetime_ms = 0`) and a cap of 1, raised by a
    /// `Companion` passive at round start, it regrows beside its owner
    /// `regrow_ms` after it is killed. Default none.
    #[serde(default)]
    pub companion: Option<CompanionData>,
    /// No one, enemy or ally, can target it, and areas pass it by (ADR
    /// 0111, M42: a shade). Default `false`.
    #[serde(default)]
    pub untargetable: bool,
    /// A mirror (ADR 0111, M42): it stands by the unit it rose beside and
    /// repeats its owner's damage of `abilities` on that unit at
    /// `percent`, as `categories` in its own school; it fades when that
    /// unit is farther than its `leash_mm` from the owner. A mirror walks
    /// and swings nowhere. Default none.
    #[serde(default)]
    pub mirror: Option<MirrorData>,
    /// While ordered to guard an ally (ADR 0113, M50), it takes a share of
    /// every blow on that ally. Default none.
    #[serde(default)]
    pub guard: Option<GuardData>,
}

/// A companion's own rules (ADR 0111, M44).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompanionData {
    /// Time from its death until it regrows beside its owner.
    pub regrow_ms: u32,
    /// Damage it takes from area abilities (and their zones) changed by
    /// this percent, instead of `damage_taken_percent`. Default 0.
    #[serde(default)]
    pub area_taken_percent: i32,
}

/// A mirror's rules (ADR 0111, M42).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MirrorData {
    /// Its copy's share of each mirrored blow, in percent (1–100).
    pub percent: u32,
    /// The owner's abilities whose damage it repeats.
    pub abilities: Vec<String>,
    /// Its copies' damage categories.
    pub categories: DamageCategories,
}

/// A unit's own swing (ADR 0110), like a weapon's (ADR 0099).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitAttackData {
    /// How close it must stand to swing; `"melee"` is the rules'
    /// `melee_reach_mm` (the user's decision 2026-12-14: summons fight at
    /// melee reach too).
    #[serde(deserialize_with = "range_or_melee")]
    pub reach_mm: u32,
    /// Time between swings.
    pub swing_ms: u32,
    /// Damage per swing before modifiers.
    pub damage: u32,
    /// Its damage categories (one or two, e.g. `Pet`).
    pub categories: DamageCategories,
}

/// While the owner bears an aura of `ability`, a unit's cap is `add`
/// higher (ADR 0110).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapRaiseData {
    pub ability: String,
    pub add: u32,
}

/// What an ability does with its caster's summons (ADR 0110, M46): needs
/// `at_least` of `unit` alive, and spends (consumes) up to `consume` of
/// them, nearest the caster first, or every one with `consume_all`. Their
/// count scales the ability's `PerSummon` shields.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SummonUseData {
    pub unit: String,
    /// A cast with fewer is refused (`NoSummons`). Default 0.
    #[serde(default)]
    pub at_least: u32,
    /// Most consumed. Default 0: none.
    #[serde(default)]
    pub consume: u32,
    /// Consume every one (not with `consume`). Default `false`.
    #[serde(default)]
    pub consume_all: bool,
    /// Its effects on the caster land on each of the caster's living
    /// `unit`s too (Funeral March: "your Ghouls get the same buff"). Only
    /// on a `Self` ability without an area. Default `false`.
    #[serde(default)]
    pub share: bool,
}

/// What each unit a `Summon` raises costs its caster (ADR 0110): `amount`
/// of `resource`, a resource of the caster's class, paid as it rises; one
/// the caster cannot pay for does not rise.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SummonCostData {
    pub resource: String,
    pub amount: u32,
}

/// Where a `Summon` raises its units (ADR 0110).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum SummonAt {
    /// Beside the caster (the default).
    #[default]
    Caster,
    /// Beside the unit the effect reaches: with an area, one per unit hit.
    Target,
    /// At a ground spell's point.
    Point,
}

/// What a `CommandSummons` orders (ADR 0110, M43; ADR 0111).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum OrderKind {
    /// Attack the ability's enemy target.
    Attack,
    /// Stay by the ability's friendly target and strike enemies in reach.
    Guard,
    /// Hold the ability's enemy target (ADR 0111: Clutching Dead's
    /// grappling Ghoul): stand still beside it and strike nothing.
    Hold,
    /// By the target (ADR 0111: Send the Hound): `Attack` an enemy
    /// (Harry), `Guard` an ally (Guard), and on the caster end every order
    /// (Heel).
    ByTarget,
}

/// Where a relayed ability resolves from (ADR 0111, M45).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
pub enum RelayMode {
    /// Always from the companion: its range (the ability's `range_mm`)
    /// and sight to the target, its place as an area's centre; refused
    /// (`NoCompanion`) while the companion is down or has lost control (a
    /// hound command).
    #[default]
    Always,
    /// From the caster when the caster reaches and sees the target, else
    /// from the companion within `range_mm` and in its sight, while it
    /// stands in control (Through the Hound); an area around the caster
    /// sits on a companion in control, else on the caster (Pack Oath).
    Fallback,
}

/// An ability relayed through the caster's companion (ADR 0111, M45).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RelayData {
    /// A companion unit (`[[units]]` with `companion`).
    pub unit: String,
    /// `Always` (default) or `Fallback`.
    #[serde(default)]
    pub mode: RelayMode,
    /// `Fallback` only: how far from the companion the target may be.
    #[serde(default)]
    pub range_mm: u32,
}

/// Who a `Leap` moves (ADR 0111).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
pub enum Mover {
    /// The caster (the default).
    #[default]
    Caster,
    /// The caster's companion (the ability's `relay` unit): Bowl Over,
    /// Stand Over.
    Companion,
}

/// Who the caster swaps places with (ADR 0111).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
pub enum SwapWith {
    /// Its target (the default).
    #[default]
    Target,
    /// Its companion (the ability's `relay` unit): Trade Ground.
    Companion,
}

/// A passive: always on for every fighter of its class (ADR 0098).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PassiveData {
    /// Stable id, unique among the passives of all class files.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Its painted icon (ADR 0120, amended for passives), in the icon id's
    /// form (`data::is_icon_id`) and unique among every icon of the data:
    /// shown beside the passive in the class guide. Required on every
    /// passive of a playable roster class, optional on the test classes'.
    #[serde(default)]
    pub icon_id: Option<String>,
    /// What it does, in the words the page shows beside it (ADR 0121 as
    /// amended; presentation only, the rules never read it). Plain text
    /// without placeholders: a test holds its numbers to the data. Optional
    /// for one that only bears a passive ability of its own name (Brimming):
    /// the page shows that ability's tooltip.
    #[serde(default)]
    pub text: Option<String>,
    /// One to four modifiers; none only on a `kit_rule`.
    pub effects: Vec<PassiveEffectData>,
    /// A rule its kit's abilities carry, with no modifier of its own (the
    /// Wildkeeper's Through the Hound: the `relay` of its four heals). It
    /// lists no effects; without the flag an empty list is refused, so a
    /// passive that lost its effects by mistake still fails to load.
    #[serde(default)]
    pub kit_rule: bool,
}

/// What a passive changes.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum PassiveEffectData {
    /// Damage of `ability` (an ability of the class's kit), direct and over
    /// time, raised by `percent`.
    SpellDamage { ability: String, percent: u32 },
    /// Damage of every ability of the kit that deals `category`, raised by
    /// `percent`.
    CategoryDamage {
        category: DamageCategory,
        percent: u32,
    },
    /// `ability` (of the class's kit) may be cast while moving.
    CastWhileMoving { ability: String },
    /// The global cooldown is `percent` of normal (one per class).
    GlobalCooldown { percent: u32 },
    /// Healing done changed by `percent` (default 0), plus a bonus that
    /// grows with the fighter's missing health (ADR 0103).
    HealingDone {
        #[serde(default)]
        percent: i32,
        #[serde(default)]
        missing_health: Option<MissingHealthData>,
        /// Only while the fighter's companion is dead, waiting to regrow
        /// (ADR 0114: the Wildkeeper's heals while the hound is down).
        /// Default always.
        #[serde(default)]
        companion_down: bool,
    },
    /// The fighter always bears the `Proc` effects of `ability`, a
    /// `passive` ability of the class whose procs have no `duration_ms`
    /// (ADR 0114, M55: Sun Tithe, Hollow Brand's refresh, Harry's bite).
    Proc { ability: String },
    /// `resource` (of the class) is granted by a gain rule (ADR 0108):
    /// Spectacle, Restless Space, Call and Response.
    ResourceGain { resource: String, gain: GainData },
    /// While `resource` (of the class) is at `at_least` or more, the
    /// fighter bears the auras of `ability`, a `passive` ability of the
    /// class (ADR 0108): White Heat, Brimming.
    Threshold {
        resource: String,
        at_least: u32,
        ability: String,
    },
    /// The fighter always has one `unit`, a companion (ADR 0111, M44):
    /// raised at round start, regrowing after it is killed. One per
    /// class.
    Companion { unit: String },
    /// An ambush (ADR 0112, M48: the instant hostile ability that breaks
    /// the fighter's stealth) deals `percent` more damage. Its resource
    /// bonus is a `ResourceGain` with trigger `OnAmbush`.
    AmbushDamage { percent: u32 },
    /// No parry stance takes an ambush's weapon blows (ADR 0112, ADR 0104;
    /// the Nightblade, the user's decision 2026-12-14).
    AmbushUnparried,
    /// The fighter's spells deal `percent` more damage (direct and over
    /// time) of `category` (any without one) to a unit bearing the
    /// fighter's own auras of every ability in `auras` (abilities of its
    /// kit, each leaving an aura, listed once): the PlagueDoctor's
    /// Virulent Load, +10% Poison damage to an enemy carrying both its
    /// strains (decided 2026-12-14, proposed while the user slept).
    TargetAurasDamage {
        auras: Vec<String>,
        percent: u32,
        #[serde(default)]
        category: Option<DamageCategory>,
    },
}

/// A modifier bonus that grows with the bearer's missing health (ADR 0103):
/// `percent` for every full `every_percent` of its health missing, at most
/// `max_percent`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MissingHealthData {
    pub every_percent: u32,
    pub percent: u32,
    pub max_percent: u32,
}

/// Longest class `summary`: one sentence for the class picker.
pub const MAX_SUMMARY_CHARS: usize = 200;

/// A class's in-game guide (ADR 0124, `[guide]` in a class file): who it
/// is, its resource and how it plays, shortened for the screen from the
/// class file in `docs/classes/` (its Identity, Resource, Gameplay loop and
/// Strengths, weaknesses and counterplay sections), never new design. A
/// playable class fills every part; a class whose kit is not built yet may
/// leave parts empty until its Phase 3 data slice fills them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuideData {
    /// The class's role in one or two sentences: where it fights and what
    /// it is best at.
    #[serde(default)]
    pub role: String,
    /// Its resources: how each is gained and spent, and whether it decays.
    #[serde(default)]
    pub resource: String,
    /// How to play: the opener.
    #[serde(default)]
    pub opener: String,
    /// How to play: the burst window.
    #[serde(default)]
    pub burst: String,
    /// How to play: the defensive trade.
    #[serde(default)]
    pub defensive: String,
    /// How to play: the reset between windows.
    #[serde(default)]
    pub reset: String,
    /// What it is strong against, one short point each.
    #[serde(default)]
    pub strengths: Vec<String>,
    /// What it is weak against.
    #[serde(default)]
    pub weaknesses: Vec<String>,
    /// How to beat it: what an opponent reads and answers.
    #[serde(default)]
    pub counterplay: Vec<String>,
    /// The text was checked against the abilities this file gives the class
    /// (Phase 3 step f). Until then it describes the kit planned in the
    /// class file, and the screen says so. Only a playable class may say
    /// `true`. Default `false`.
    #[serde(default)]
    pub checked: bool,
}

impl GuideData {
    /// The text parts by their data names, in the screen's order.
    pub fn texts(&self) -> [(&'static str, &str); 6] {
        [
            ("role", &self.role),
            ("resource", &self.resource),
            ("opener", &self.opener),
            ("burst", &self.burst),
            ("defensive", &self.defensive),
            ("reset", &self.reset),
        ]
    }

    /// The lists of points by their data names, in the screen's order.
    pub fn lists(&self) -> [(&'static str, &[String]); 3] {
        [
            ("strengths", &self.strengths),
            ("weaknesses", &self.weaknesses),
            ("counterplay", &self.counterplay),
        ]
    }
}

/// Longest text part of a class guide (role, resource and each step of how
/// to play): a few lines in the guide window (ADR 0124).
pub const MAX_GUIDE_TEXT_CHARS: usize = 240;
/// Longest point of a guide's strengths, weaknesses and counterplay.
pub const MAX_GUIDE_POINT_CHARS: usize = 100;
/// Most points in each of a guide's lists.
pub const MAX_GUIDE_POINTS: usize = 4;

const fn playable_by_default() -> bool {
    true
}

const fn required_by_default() -> bool {
    true
}

/// One of a class's resources.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResourceData {
    /// A resource name ([`Resource::name`]).
    pub id: String,
    pub max: u32,
    /// What a fighter holds as each round starts.
    pub start: u32,
    /// Passive regeneration, if any.
    #[serde(default)]
    pub regen: Option<Rate>,
    /// Its regeneration out of combat, in place of `regen` (ADR 0191).
    /// Default the same.
    #[serde(default)]
    pub regen_out_of_combat: Option<Rate>,
    /// Passive decay towards 0, if any (ADR 0094), at once or only after a
    /// pause (ADR 0108).
    #[serde(default)]
    pub decay: Option<DecayData>,
    /// Events that grant the resource (ADR 0108; `OnSwing` since slice
    /// 1.2, ADR 0099). Default none.
    #[serde(default)]
    pub gains: Vec<GainData>,
}

/// `amount` every `every_ms`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rate {
    pub amount: u32,
    pub every_ms: u32,
}

/// A resource's decay (ADR 0094, ADR 0108): `amount` every `every_ms`
/// (on the ticks that are multiples of it), at all times (`when =
/// "Always"`, the default) or only once its fighter has gone without
/// something for a while: `after_ms` without a gain of it (`NoGain`),
/// without dealing damage to an enemy (`NoDamageDealt`) or without
/// completing a spell (`NoSpellCompleted`), or out of combat
/// (`OutOfCombat`: `combat.toml`'s `resources.out_of_combat_ms` without
/// dealing or taking damage).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DecayData {
    pub amount: u32,
    pub every_ms: u32,
    #[serde(default)]
    pub when: DecayWhen,
    /// The pause, for `NoGain`, `NoDamageDealt` and `NoSpellCompleted`.
    #[serde(default)]
    pub after_ms: Option<u32>,
}

/// When a resource decays (ADR 0108).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum DecayWhen {
    /// At all times.
    #[default]
    Always,
    /// `after_ms` after the last gain of the resource.
    NoGain,
    /// `after_ms` after the fighter last dealt damage to an enemy.
    NoDamageDealt,
    /// `after_ms` after the fighter last completed a spell.
    NoSpellCompleted,
    /// While the fighter is out of combat (`resources.out_of_combat_ms`).
    OutOfCombat,
}

/// A rule that grants a resource when something happens (ADR 0108): on a
/// class resource (the resource is that one) or in a passive.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GainData {
    pub trigger: GainTrigger,
    /// Granted each time it fires (per `every_percent` where that applies).
    pub amount: u32,
    /// Only events of these abilities count (the spell that caused them).
    /// Default all.
    #[serde(default)]
    pub abilities: Vec<String>,
    /// The most one cast grants by this rule (per ability use: one spell's
    /// events in one tick). Default no cap.
    #[serde(default)]
    pub max_per_cast: Option<u32>,
    /// `amount` for each full `every_percent` of health (the fighter's own,
    /// or the hurt ally's) lost: `OnHealthLost`, `OnAllyDamagedNearby`,
    /// and optionally `OnDamageTaken`.
    #[serde(default)]
    pub every_percent: Option<u32>,
    /// How near the hurt ally stands (`OnAllyDamagedNearby`).
    #[serde(default)]
    pub range_mm: Option<u32>,
    /// Only every `every_pulse`-th pulse of the aura counts (`OnDotTick`,
    /// `OnHealTick`). Default every pulse.
    #[serde(default)]
    pub every_pulse: Option<u32>,
    /// How long a beat lasts (`OnBeat`).
    #[serde(default)]
    pub window_ms: Option<u32>,
    /// Only while the fighter bears an aura of this ability (Grit,
    /// Slagskin). Default always.
    #[serde(default)]
    pub while_aura: Option<String>,
    /// Only while the fighter bears no aura of this ability (Soulwither's
    /// every second pulse, outside Gravetide). Default always.
    #[serde(default)]
    pub unless_aura: Option<String>,
    /// `OnHealthLost` only (ADR 0113): the most this rule grants in one
    /// tick for health lost to each named ability (Exchanged Hearts' swap,
    /// at most 30 Blood). Default no cap.
    #[serde(default)]
    pub caps: Vec<GainCapData>,
    /// The most this rule grants in one second of the match clock, after
    /// rate modifiers (ADR 0114: the Sunwarden's 5 Zeal a second). At most
    /// one capped rule per resource. Default no cap.
    #[serde(default)]
    pub per_second: Option<u32>,
    /// `OnDamageTaken`, `OnSwingTaken` and `OnWeaponBlowTaken` only (ADR
    /// 0114): only blows from a unit bearing the fighter's aura of this
    /// ability count (Champion's Challenge). Default any dealer.
    #[serde(default)]
    pub from_aura: Option<String>,
}

/// What grants a resource (ADR 0108). "The fighter" is the one whose
/// class or passive holds the rule; "enemy" and "ally" are its.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum GainTrigger {
    /// Each of the fighter's weapon swings (ADR 0099).
    OnSwing,
    /// Each enemy weapon swing that strikes the fighter (a parried swing,
    /// or one an immunity meets, does not): the Gladiator's "struck by
    /// enemy weapon blows".
    OnSwingTaken,
    /// Each enemy one of the fighter's abilities strikes (once per enemy
    /// per cast, shields or not): an area's "per enemy hit".
    OnHit,
    /// Each weapon blow of the fighter's that strikes an enemy: a weapon
    /// effect of an ability (swings are `OnSwing`'s), once per ability and
    /// enemy a tick.
    OnWeaponBlowDealt,
    /// Each enemy ability's weapon blow that strikes the fighter (swings
    /// are `OnSwingTaken`'s).
    OnWeaponBlowTaken,
    /// Each blow the fighter parries.
    OnParry,
    /// Each crowd control the fighter lands on an enemy (not one resisted).
    OnControlLanded,
    /// Each enemy cast the fighter interrupts.
    OnInterrupt,
    /// Each enemy blow that strikes the fighter (direct, over time or
    /// swing), or with `every_percent` per share of health it costs.
    OnDamageTaken,
    /// An ally (not the fighter) within `range_mm` losing health to an
    /// enemy: `amount` per full `every_percent` of its health.
    OnAllyDamagedNearby,
    /// Each pulse of the fighter's damage over time on an enemy.
    OnDotTick,
    /// Each pulse of the fighter's healing over time that restores health.
    OnHealTick,
    /// Each unit one tick of the fighter's ground zone strikes.
    OnZoneTick,
    /// Each aura the fighter's purge or cleanse takes.
    OnDispel,
    /// Each enemy the fighter's ability moves (one that does not move
    /// counts nothing).
    OnUnitMoved,
    /// `amount` per full `every_percent` of the fighter's health lost, for
    /// any reason: damage and health costs (Lifeprice).
    OnHealthLost,
    /// Each spell the fighter completes (an instant when cast, a timed
    /// spell when its cast ends).
    OnSpellCompleted,
    /// An on-GCD spell of the fighter completing within `window_ms` of one
    /// of another school (Call and Response).
    OnBeat,
    /// Each swing of one of the fighter's summons that strikes an enemy
    /// (ADR 0110): a Ghoul's claw.
    OnPetHit,
    /// Each of the fighter's summons an enemy kills (ADR 0110); one that
    /// dissolves, is replaced or consumed counts nothing.
    OnPetDeath,
    /// Each jump of one of the fighter's strains to a new host (ADR 0116):
    /// `abilities` names the strains that count.
    OnStrainJump,
    /// Each ambush of the fighter's (ADR 0112): the instant hostile
    /// ability that breaks its stealth.
    OnAmbush,
    /// Each spell the fighter casts at an enemy from behind it (ADR 0112:
    /// its rear half, as the cast resolves). With a spend-all finisher it
    /// lands after the spend, a refund.
    OnSpellFromBehind,
}
/// A class's weapon swings (TEMPLATE.md "Auto attacks"; played since slice
/// 1.2, ADR 0099).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AutoAttackData {
    pub weapon: Weapon,
    /// Time between swings; required with a weapon, absent without one.
    #[serde(default)]
    pub swing_ms: Option<u32>,
    /// Damage per swing; required with a weapon, absent without one.
    #[serde(default)]
    pub damage: Option<u32>,
}

/// The attack input of a class (ADR 0125, `attack` in a class file):
/// exactly one of `weapon = true` (a class with a weapon: the input engages
/// the target and its swings run, ADR 0099) or `spell` (a class without
/// one: the input casts that ability of its kit at the target).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttackData {
    #[serde(default)]
    pub weapon: bool,
    #[serde(default)]
    pub spell: Option<String>,
    /// The weapon attack's painted icon for the action bar (ADR 0120's
    /// pipeline: `assets/icons/spells/<icon_id>-{128,256}.webp`), only with
    /// `weapon = true`; until it is prepared the bar shows a symbol. A
    /// basic spell's icon is its own.
    #[serde(default)]
    pub icon_id: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Weapon {
    /// No auto attacks (casters and healers).
    None,
    OneHanded,
    TwoHanded,
}

/// Who an ability may target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum TargetType {
    Enemy,
    /// A friend or oneself.
    Friendly,
    /// A friend, never oneself (ADR 0100).
    FriendlyNotSelf,
    /// An enemy or a friend (ADR 0106): Chainvault. Effects that are only
    /// harmful or only helpful are refused on it; its moves count
    /// diminishing returns on an enemy alone.
    EnemyOrFriendly,
    /// An enemy or a friend, never oneself (ADR 0106): Shadeslip.
    EnemyOrFriendlyNotSelf,
    #[serde(rename = "Self")]
    SelfTarget,
    /// A point on the floor (ADR 0101): the cast names it, the server
    /// checks it, and the ability's `AtPoint` area reaches the units there.
    Ground,
    /// The caster's bond partner (ADR 0113: Threadwalk): the unit bearing
    /// the caster's `one_per_caster` link, whatever the cast names; refused
    /// `NoBond` without one. Range and sight are checked to it as for a
    /// friend.
    BondPartner,
}

/// An ability's area (ADR 0100): the shape it reaches, whose units, how
/// many, in what order and which ones.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AreaData {
    pub shape: ShapeData,
    /// Enemies, allies (the caster included) or both.
    pub affects: Side,
    /// Most units it affects, within the global `area_caps`.
    pub max_targets: u32,
    /// Which units come first: nearest to the centre (default) or lowest
    /// health first.
    #[serde(default)]
    pub order: Order,
    /// Conditions each unit must meet, read with the unit as the target.
    #[serde(default)]
    pub filters: Vec<ConditionData>,
    /// A telegraph (M10, ADR 0102): the area acts `delay_ms` after the
    /// cast lands, on the units inside it then, while a marker shows where.
    /// Default 0: it acts at once.
    #[serde(default)]
    pub delay_ms: u32,
    /// The marker's last `warn_ms` before it acts are its warning phase
    /// (clients draw it hotter). Default 0: no warning phase.
    #[serde(default)]
    pub warn_ms: u32,
    /// A lasting ground zone (M11, ADR 0102) the area leaves once it has
    /// acted. Default none.
    #[serde(default)]
    pub zone: Option<ZoneData>,
}

/// A lasting zone (ADR 0102): the area's circle stays for `duration_ms`,
/// holding at most the area's `max_targets` units of its side at a time
/// (its slots), and each rule acts on the units holding a slot.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoneData {
    pub duration_ms: u32,
    /// How often `Tick` rules act, from the zone's start; needed with a
    /// `Tick` rule and a whole part of `duration_ms`.
    #[serde(default)]
    pub interval_ms: u32,
    /// Who holds the slots when more units stand inside than the cap:
    /// `Nearest` (default) re-picks the nearest every tick, `FirstIn` keeps
    /// the first to enter until they leave.
    #[serde(default)]
    pub slots: crate::zones::SlotOrder,
    /// A `Both` area only: `max_targets` caps each side apart, so up to
    /// that many allies and that many enemies hold slots at once (Bent
    /// Haven's 3 and 3). Default `false`: one cap over both sides.
    #[serde(default)]
    pub per_side: bool,
    /// What the zone does, and when.
    pub rules: Vec<ZoneRuleData>,
}

/// One zone rule (ADR 0102): `effects` on the units of `affects` holding a
/// slot, `when` the trigger fires.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoneRuleData {
    pub when: crate::zones::Trigger,
    /// Narrows the area's side for this rule (`Enemies` or `Allies` in a
    /// `Both` area). Default: the area's side.
    #[serde(default)]
    pub affects: Option<Side>,
    /// `Inside` only: the aura stays its `duration_ms` after the unit
    /// leaves or the zone ends, instead of ending at once. Default `false`.
    #[serde(default)]
    pub linger: bool,
    /// `Inside` only: the rule acts on the unit the zone is centred on (a
    /// relayed ring's companion, or an `AroundSummon` zone's summon) while
    /// the zone sits on it, instead of on the units holding its slots,
    /// which the anchor never is (the Wildkeeper's Pack Oath: the hound
    /// takes 30% less damage under its ring, decided 2026-12-14, proposed).
    /// Default `false`.
    #[serde(default)]
    pub on_anchor: bool,
    /// Plain effects (no `Conditional` or `Interrupt`); an `Inside` rule's
    /// are auras that modify (movement speed, damage done or taken).
    pub effects: Vec<EffectData>,
}

/// An area's shape; distances in millimetres.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum ShapeData {
    /// Units within `radius_mm` of the caster.
    AroundCaster { radius_mm: u32 },
    /// Units within `radius_mm` of the target, the target first.
    AroundTarget { radius_mm: u32 },
    /// Units within `radius_mm` of the ground point a `Ground` ability is
    /// cast at (ADR 0101).
    AtPoint { radius_mm: u32 },
    /// Units within `radius_mm` of the caster and `angle_degrees` wide
    /// (1–180) around the aim.
    Cone {
        radius_mm: u32,
        angle_degrees: u32,
        aim: Aim,
    },
    /// Units in a `length_mm` × `width_mm` rectangle from the caster along
    /// the aim.
    Line {
        length_mm: u32,
        width_mm: u32,
        aim: Aim,
    },
    /// The target, then each next unit nearest the last within
    /// `jump_radius_mm`, none twice, up to `max_targets`.
    Chain { jump_radius_mm: u32 },
    /// Units within `radius_mm` of the caster's living `unit` nearest the
    /// target, within the ability's `range_mm` of the caster (ADR 0111:
    /// Carrion Bloom). A telegraph or zone follows that unit and ends if
    /// it falls; with `consume`, the unit is spent as the area acts.
    AroundSummon {
        unit: String,
        radius_mm: u32,
        #[serde(default)]
        consume: bool,
    },
    /// Units within `radius_mm` of each anchor the ability's `anchor` rule
    /// finds (ADR 0117: Seam Collapse), a unit near two only by the
    /// nearest, nearest first across them all. With a `delay_ms` the
    /// anchors flare, then the area acts.
    AroundAnchors { radius_mm: u32 },
}

/// Whether an ability triggers the global cooldown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Gcd {
    /// The global cooldown from `combat.toml`, after haste.
    Normal,
    /// No global cooldown.
    Off,
    /// Its own global cooldown of `gcd_ms`.
    Custom,
}

/// One ability of a class file.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AbilityData {
    /// Stable id, unique across all class files.
    pub id: String,
    /// Display name.
    pub name: String,
    pub target_type: TargetType,
    /// A resource of the class that defines the ability (and of every class
    /// that includes it), or `None` with a cost of 0.
    pub resource: String,
    pub resource_cost: u32,
    /// Paid in the caster's own health (ADR 0108, Lifeprice): checked when
    /// the cast starts and again when it completes, charged on completion,
    /// never lethal (a cast it would kill is refused), and never reduced by
    /// shields or damage modifiers. Against the reference pool, as amounts
    /// are. Default 0.
    #[serde(default)]
    pub health_cost: u32,
    /// With a `health_cost`: its heals still reach its caster, and its
    /// zone gives the caster a place (an exception to Lifeprice, which
    /// keeps a heal paid in health off its caster: Crimson Font, the
    /// user's request of 2026-12-21). Default false.
    #[serde(default)]
    pub heals_caster: bool,
    /// A finisher (ADR 0108): needs at least `min` of `resource` (of the
    /// class) and spends all of it, on top of any `resource_cost`; its
    /// effects' `per_spent` grow with the amount spent. Default none.
    #[serde(default)]
    pub spend_all: Option<SpendAllData>,
    /// Not cast: the auras a `Threshold` passive puts on its fighter
    /// (ADR 0108). A passive ability is `Self`, instant, off the global
    /// cooldown, free, and only leaves auras. Default `false`.
    #[serde(default)]
    pub passive: bool,
    /// 0 is instant.
    pub cast_time_ms: u32,
    pub cooldown_ms: u32,
    pub gcd: Gcd,
    /// Only with `gcd = "Custom"`.
    #[serde(default)]
    pub gcd_ms: Option<u32>,
    /// 0 for `Self` abilities. `"melee"` in the file is the rules'
    /// `melee_reach_mm`, put in its place as the data loads (the user's
    /// decision 2026-12-14: one number tunes every melee blow's reach).
    #[serde(deserialize_with = "range_or_melee")]
    pub range_mm: u32,
    /// The nearest a target or a ground point may be (ADR 0106): a charge
    /// or a leap that needs a run-up. Default 0, no minimum; below
    /// `range_mm`, never on a `Self` ability.
    #[serde(default)]
    pub min_range_mm: u32,
    /// Whether the caster must face its target (ADR 0167), within the
    /// rules' `melee_arc_degrees`. Always so with `range_mm = "melee"` on
    /// an enemy; default `false` otherwise. Only on `Enemy` abilities.
    #[serde(default)]
    pub must_face: bool,
    pub cast_while_moving: bool,
    /// Its spell school (ADR 0107): one of `combat.toml`'s `[[schools]]`,
    /// or `"None"` for an ability no interrupt locks out (Break Free, and
    /// the defensives and mobility a kit keeps out of every school).
    /// Required.
    pub school: String,
    /// A weapon blow (ADR 0099): a disarm stops it and a silence does not;
    /// every other ability is stopped by a silence and not by a disarm.
    /// Separate from the damage categories. Default `false`.
    #[serde(default)]
    pub weapon: bool,
    /// What does not stop it (ADR 0104, ADR 0107): any of the crowd
    /// controls `Stun`, `Incapacitate`, `Fear` and `Silence`, and `Lockout`:
    /// usable while any school is locked, its own included (only an ability
    /// with a school may name it; a schoolless one is never locked out).
    /// Default none: every control and its school's lockout stop it.
    #[serde(default)]
    pub usable_while: Vec<Hindrance>,
    /// The dispel type of every aura it leaves (ADR 0105): `Magic`,
    /// `Poison`, `Curse`, `Bleed`, or `None` (nothing dispels them).
    /// Every lasting aura has a type: this, or its effect's own `dispel`
    /// (a buff `Magic` or `None`); the loader refuses an aura without one.
    #[serde(default)]
    pub dispel: Option<crate::dispel::DispelType>,
    /// Cast gates (ADR 0098): every one must hold when the cast starts and
    /// again when a timed cast completes. Default none.
    #[serde(default)]
    pub conditions: Vec<ConditionData>,
    /// Applied in order, to the target or, with an `area`, to each unit
    /// the area picks.
    pub effects: Vec<EffectData>,
    /// The units the effects reach instead of the target alone (ADR 0100).
    /// Default none.
    #[serde(default)]
    pub area: Option<AreaData>,
    /// Its spell visual (ADR 0122; presentation only, the rules never read
    /// it): a key of the client's visuals registry
    /// (`assets/data/visuals.toml`), in the icon id's form (lowercase words
    /// joined by hyphens, at most [`MAX_VFX_ID_CHARS`]). Several abilities
    /// may share one. Default none: the client draws its school's default
    /// look.
    #[serde(default)]
    pub vfx_id: Option<String>,
    /// Its painted icon (ADR 0120; presentation only, the rules never read
    /// it): lowercase words joined by hyphens, at most [`MAX_ICON_ID_CHARS`],
    /// one ability's alone. The icon pipeline paints
    /// `assets/icons/source/<class>/<icon_id>.png` (or `.jpg`) into
    /// `assets/icons/spells/<icon_id>-{128,256}.webp`. Required on every
    /// ability of a playable roster class and on every shared ability;
    /// optional on the test classes', which show a text symbol without one.
    #[serde(default)]
    pub icon_id: Option<String>,
    /// Its tooltip text (ADR 0121; presentation only, the rules never read
    /// it): plain words with `{placeholders}` the page fills from this
    /// ability's numbers (`{damage}`, `{duration.2}`, `{area}`, the list in
    /// [`crate::tooltip::PLACEHOLDERS`]). The loader refuses an unknown
    /// placeholder, one naming an effect the ability lacks, or a value the
    /// ability does not have. Default none: the page describes the ability
    /// from its effects.
    #[serde(default)]
    pub tooltip: Option<String>,
    /// Needs, or spends, the caster's own summons (ADR 0110). Default
    /// none.
    #[serde(default)]
    pub summons: Option<SummonUseData>,
    /// Resolves from the caster's companion (ADR 0111, M45): its place,
    /// range and sight. Default none.
    #[serde(default)]
    pub relay: Option<RelayData>,
    /// Using it never breaks the caster's stealth, nor does its damage
    /// (ADR 0112): Shroud the Eyes, Shadeslip, Moonrun. Default false.
    #[serde(default)]
    pub keeps_stealth: bool,
    /// Its auras are on one unit at a time per caster (ADR 0118, M63:
    /// Bloodless Swoon): one landing ends the caster's others elsewhere.
    /// Default false.
    #[serde(default)]
    pub one_target: bool,
    /// Instant while its caster is stealthed (ADR 0112: Shroud the Eyes
    /// from the Veil); a timed ability. Default false.
    #[serde(default)]
    pub instant_in_stealth: bool,
    /// Its cooldown when cast in combat (ADR 0112: Draw the Veil, none out
    /// of combat, 120 s in it); an instant ability. Default `cooldown_ms`
    /// always.
    #[serde(default)]
    pub combat_cooldown_ms: Option<u32>,
    /// Its bearer may never cancel its auras (ADR 0146): a buff of it
    /// stays until it ends by the rules. Default false: its buffs may be
    /// cancelled by the unit that bears them.
    #[serde(default)]
    pub no_cancel: bool,
    /// Pressed again while its caster bears its stealth, it ends that
    /// stealth (ADR 0146: Draw the Veil). Default none.
    #[serde(default)]
    pub toggle: Option<ToggleData>,
    /// Labels an ability modifier may name instead of ids (ADR 0114, M56):
    /// lowercase words, at most [`MAX_TAGS`]. Default none.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Charges (ADR 0114, M58): it holds this many uses (2 to
    /// [`MAX_CHARGES`]), each spent use recharging for `cooldown_ms`, one
    /// after another. Default none: one use and a plain cooldown.
    #[serde(default)]
    pub charges: Option<u32>,
    /// Casting it starts the cooldown of each of `abilities` (of the same
    /// kit) for at least `ms` (ADR 0114, M58: a shared cooldown). Default
    /// none.
    #[serde(default)]
    pub shared_cooldown: Option<SharedCooldownData>,
    /// When its enemy target dies within `within_ms` of the cast landing,
    /// the resource its cast cost is given back (ADR 0114, M58: Fold
    /// Shut). Default none.
    #[serde(default)]
    pub refund_on_kill: Option<RefundData>,
    /// One cast at a unit bearing the caster's aura of this ability ignores
    /// this ability's cooldown, once per such aura (ADR 0114, M58: Shade
    /// Pact's Shadeslip). An instant ability cast at a unit. Default none.
    #[serde(default)]
    pub free_at_aura: Option<String>,
    /// A channel (ADR 0115, M59): `cast_time_ms` is its length, over which
    /// its `effects` act in even pulses and, only if it runs its full
    /// length, its `on_complete` effects once. Default none: a plain cast.
    #[serde(default)]
    pub channel: Option<ChannelData>,
    /// A spreading strain (ADR 0116, M60: Catching Fever): the debuffs
    /// this ability leaves on an enemy copy themselves, every `every_ms`,
    /// to the nearest other enemy within `radius_mm` of a carrier, in its
    /// line of sight, with the carrier's time left, while fewer than
    /// `max_hosts` enemies bear them. Default none.
    #[serde(default)]
    pub spread: Option<SpreadData>,
    /// Uses the caster's ground anchors (ADR 0117, M62: Stepthrough,
    /// Misplace, Seam Collapse). Default none.
    #[serde(default)]
    pub anchor: Option<AnchorUseData>,
}

/// How a strain spreads (ADR 0116, M60). Every `every_ms` of the match
/// clock each enemy bearing the caster's debuffs of the ability (a
/// carrier) passes a copy of them, with its time left, to the nearest
/// enemy within `radius_mm` of it and in its sight that bears none of them,
/// while fewer than `max_hosts` enemies bear them. Copies spread in turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpreadData {
    /// The pulse, whole ticks.
    pub every_ms: u32,
    /// How far from a carrier a jump reaches.
    pub radius_mm: u32,
    /// The most enemies bearing the strain from one caster after a jump
    /// (2 to `area_caps.damage`): jumps stop at it; no modifier raises it.
    pub max_hosts: u32,
    /// The most time a copy keeps (Wasting Ague's 5 s), on top of each
    /// aura's own `spread_max_ms`. Default the carrier's time left.
    #[serde(default)]
    pub copy_max_ms: Option<u32>,
}

/// A modifier's change to the spreading of the abilities it names
/// (ADR 0116: Plague Bell's faster, wider Catching Fever).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpreadModifyData {
    /// A shorter pulse; the shortest of the rule's and its modifiers'
    /// holds. Default unchanged.
    #[serde(default)]
    pub every_ms: Option<u32>,
    /// A longer reach; the longest holds. Default unchanged.
    #[serde(default)]
    pub radius_mm: Option<u32>,
}

/// A channelled ability's rules (ADR 0115, M59). Its costs, cooldown and
/// global cooldown are paid as it starts; its `effects` (with its `area`,
/// placed anew each pulse) act `pulses` times, evenly over `cast_time_ms`,
/// the last as it ends; `on_complete` acts after the last pulse, through
/// the same area, only when nothing ended it early.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChannelData {
    /// How many times its effects act, 1 to [`MAX_CHANNEL_PULSES`].
    pub pulses: u32,
    /// With `cast_while_moving = true`, its caster walks at this percent
    /// of its speed while it lasts (Millwheel's 70), 1 to 100. Default
    /// 100; only with `cast_while_moving = true`.
    #[serde(default)]
    pub move_percent: Option<u32>,
    /// Each pulse's area is centred where the caster stands then (`true`,
    /// the default: Millwheel's pulses follow it) or where it stood as the
    /// channel began (`false`). Only for an area around the caster.
    #[serde(default = "yes")]
    pub follow: bool,
    /// Effects that act once, after the last pulse, only if the channel
    /// ran its full length (Floodtide Canticle's cleanse). Default none.
    #[serde(default)]
    pub on_complete: Vec<EffectData>,
}

/// Most pulses a channel has (ADR 0115): one a tick for a second.
pub const MAX_CHANNEL_PULSES: u32 = 30;

/// Most a `ConsumeAura` multiplies what it consumes, in percent (ADR
/// 0116): five times.
pub const MAX_CONSUME_PERCENT: u32 = 500;

/// Most charges an ability holds (ADR 0114).
pub const MAX_CHARGES: u32 = 5;
/// Most tags one ability carries (ADR 0114).
pub const MAX_TAGS: usize = 4;
/// Longest icon id (ADR 0120): it names files, so a short slug.
pub const MAX_ICON_ID_CHARS: usize = 40;
/// Longest spell visual id (ADR 0122), as an icon id's.
pub const MAX_VFX_ID_CHARS: usize = MAX_ICON_ID_CHARS;
/// The class folder of a shared ability's icon master (ADR 0120), which
/// has no class of its own.
pub const SHARED_ICON_FOLDER: &str = "shared";

/// A stealth ability that ends its own stealth when pressed again (ADR
/// 0146, `toggle`): only once the stealth has lasted `after_ms`; however the
/// stealth ends, the ability then waits `cooldown_ms` instead of its usual
/// cooldown.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToggleData {
    /// How long the stealth must have lasted before a press ends it; a
    /// press sooner is refused (`Cooldown`).
    pub after_ms: u32,
    /// The ability's cooldown once its stealth ends, however it ends
    /// (ADR 0146 amended), in place of `cooldown_ms` and
    /// `combat_cooldown_ms`.
    pub cooldown_ms: u32,
    /// The icon its action bar slot shows while its stealth is on: an icon
    /// another ability of the data already paints. Default none: its own
    /// icon, marked active.
    #[serde(default)]
    pub icon_id: Option<String>,
}

/// A cooldown an ability starts on others of its kit (ADR 0114).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SharedCooldownData {
    pub abilities: Vec<String>,
    pub ms: u32,
}

/// What an ability gives back when its target dies soon after (ADR 0114).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RefundData {
    pub within_ms: u32,
}

/// A finisher's spend (ADR 0108): all of `resource`, at least `min`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpendAllData {
    pub resource: String,
    pub min: u32,
    /// What the spend gives back, if anything (the Nightblade's finishers,
    /// the user's decision 2026-12-14).
    #[serde(default)]
    pub refund: Option<SpendRefundData>,
}

/// A finisher's refund: `amount` of `resource` for every `per` spent,
/// rounded down, up to the resource's `max`, as the spend is paid (so a
/// cast that fails or is interrupted before it pays gives nothing back).
/// Never a gain rule: gain modifiers do not change it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpendRefundData {
    pub resource: String,
    pub amount: u32,
    pub per: u32,
}

/// A condition on the caster or the target (ADR 0098, ABILITIES.md §5).
/// Health thresholds are strict; a target condition on a spell without a
/// target fails.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum ConditionData {
    /// Target health above `percent` of its pool.
    TargetHealthAbove { percent: u32 },
    /// Target health below `percent` of its pool.
    TargetHealthBelow { percent: u32 },
    /// The target bears an aura of `ability` (from the caster only, with
    /// `own = true`).
    TargetHasAura {
        ability: String,
        #[serde(default)]
        own: bool,
    },
    /// The target bears no aura of `ability` (from the caster, with `own`).
    TargetLacksAura {
        ability: String,
        #[serde(default)]
        own: bool,
    },
    /// The caster bears an aura of `ability`.
    CasterHasAura { ability: String },
    /// The target is stunned.
    TargetStunned,
    /// The target has lost control (stunned, incapacitated or feared).
    TargetLostControl,
    /// The target is rooted or slowed (a negative `MovementSpeed` aura;
    /// stealth's own slower walk is no slow): Chainsweep's larger Zeal
    /// gain (Sunwarden step a).
    TargetSlowedOrRooted,
    /// The caster has at least `at_least` (default 0) and at most
    /// `at_most` (default no limit) living `unit`s (ADR 0110): `at_most =
    /// 0` is "has none". Not a cast gate.
    CasterSummons {
        unit: String,
        #[serde(default)]
        at_least: u32,
        #[serde(default)]
        at_most: Option<u32>,
    },
    /// One of the caster's living `unit`s stands within `within_mm` of the
    /// target, centre to centre (ADR 0110). Not a cast gate.
    SummonWithin { unit: String, within_mm: u32 },
    /// The caster is stealthed (ADR 0112): an ability usable only from
    /// stealth, or a bonus from it.
    CasterStealthed,
    /// The caster stands behind the target, in its rear half (ADR 0112,
    /// `area::behind`). Not a cast gate.
    CasterBehind,
    /// The caster bears a `ModifyAbilities` aura that names the ability
    /// being resolved (ADR 0114, M56: Vaulting Strike's landing damage
    /// during Roar of the Stands). Only as a `Conditional`'s own
    /// condition.
    Empowered,
    /// The unit an area weighs is the cast's own target (ADR 0115,
    /// Millwheel: "the current target plus enemies carrying the
    /// Gladiator's debuffs"). Only in an area's `filters`, on an ability
    /// cast at a unit, and never in a telegraph or zone; the target, when
    /// it qualifies, takes the area's first place.
    IsCastTarget,
    /// At least one of `conditions` holds.
    Any { conditions: Vec<ConditionData> },
    /// Every one of `conditions` holds.
    All { conditions: Vec<ConditionData> },
}

/// What a shield's amount grows with (ADR 0103), added to its `amount`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum ShieldScaleData {
    /// `percent` of the caster's maximum health.
    CasterMaxHealth { percent: u32 },
    /// `percent` of the target's maximum health.
    TargetMaxHealth { percent: u32 },
    /// `percent` of the caster's missing health.
    CasterMissingHealth { percent: u32 },
    /// `percent_per` of the caster's maximum health for each summon the
    /// cast consumes (ADR 0110), `max_percent` at most.
    PerSummon { percent_per: u32, max_percent: u32 },
    /// `percent` of the amount of the event that fired its proc (ADR
    /// 0114): the damage dealt or taken. Only in a `Proc` on
    /// `OnDamageDealt`, `OnHitTaken` or `OnPetHit`.
    Trigger { percent: u32 },
}

/// What a caster's new shield does to the same shield it already has on
/// the bearer (ADR 0103).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum ShieldStack {
    /// Starts over at the new amount (the default).
    #[default]
    Replace,
    /// Adds the new amount to what is left (up to the shield's
    /// `max_percent`), starting its time over.
    Add,
}

/// Who a shield trigger's effects reach (ADR 0103).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Recipient {
    /// The shield's caster.
    Caster,
    /// The unit that bore the shield.
    Bearer,
}

/// Effects a shield fires when it is depleted or removed (ADR 0103).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShieldTriggerData {
    pub to: Recipient,
    /// Helpful effects: heals, resource gains, buffs.
    pub effects: Vec<EffectData>,
}

/// A count-scaled amount (ADR 0098): `per_aura` more for each ability in
/// `auras` that has the caster's aura on the target, `max` at most in all.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScaleData {
    pub per_aura: u32,
    /// Ability ids, each leaving an aura; each counts once.
    pub auras: Vec<String>,
    pub max: u32,
}

/// A cleanse takes crowd control of its types unless its data says
/// `include_control = false` (ADR 0105).
const fn include_control_default() -> bool {
    true
}

/// A default of `true` (a voluntary move is refused while rooted, ADR
/// 0106).
const fn yes() -> bool {
    true
}

/// A default of 1 (a `Summon` raises one unit).
const fn one() -> u32 {
    1
}

/// What an ability does (ADR 0064 effect kinds the rules resolve today).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum EffectData {
    Damage {
        /// May be 0 on a finisher whose `per_spent` gives it all.
        amount: u32,
        categories: DamageCategories,
        /// Count scaling of `amount`, if any.
        #[serde(default)]
        scale: Option<ScaleData>,
        /// Added per point a finisher spends (ADR 0108). Default 0.
        #[serde(default)]
        per_spent: u32,
        /// This effect's own spell school, over the ability's (ADR 0107,
        /// decided 2026-12-12: Crucible Blow's Radiant hit after its Weapon
        /// blow). Default the ability's.
        #[serde(default)]
        school: Option<String>,
        /// Leech (ADR 0113, M54: Vein Hook): the caster is healed for this
        /// percent of the damage the blow deals after reductions (before
        /// shields, redirected shares included). Default 0.
        #[serde(default)]
        leech_percent: u32,
    },
    Heal {
        /// May be 0 on a finisher whose `per_spent` gives it all.
        amount: u32,
        /// Count scaling of `amount`, if any.
        #[serde(default)]
        scale: Option<ScaleData>,
        /// Added per point a finisher spends (ADR 0108). Default 0.
        #[serde(default)]
        per_spent: u32,
    },
    /// `amount` every `tick_interval_ms` for `duration_ms`.
    DamageOverTime {
        /// May be 0 on a finisher whose `per_spent` gives it all.
        amount: u32,
        duration_ms: u32,
        tick_interval_ms: u32,
        categories: DamageCategories,
        /// This effect's own dispel type, over the ability's (ADR 0105).
        #[serde(default)]
        dispel: Option<crate::dispel::DispelType>,
        /// Added to each pulse per point a finisher spends (ADR 0108).
        /// Default 0.
        #[serde(default)]
        per_spent: u32,
        /// This effect's own spell school, over the ability's (ADR 0107).
        #[serde(default)]
        school: Option<String>,
        /// A pulse never takes its bearer below 1 health (ADR 0108,
        /// Brimming). Default `false`.
        #[serde(default)]
        non_lethal: bool,
    },
    /// `amount` every `tick_interval_ms` for `duration_ms`.
    HealOverTime {
        amount: u32,
        duration_ms: u32,
        tick_interval_ms: u32,
        /// This effect's own dispel type, over the ability's (ADR 0105).
        #[serde(default)]
        dispel: Option<crate::dispel::DispelType>,
    },
    ApplyCC {
        category: Control,
        duration_ms: u32,
        /// A finisher's longer control (ADR 0108, Hiltfall): when it spent
        /// at least a step's `at_least`, the highest such step's `add_ms`
        /// is added to the duration. Default none.
        #[serde(default)]
        per_spent_steps: Vec<SpentStep>,
        /// This effect's own dispel type, over the ability's (ADR 0105).
        #[serde(default)]
        dispel: Option<crate::dispel::DispelType>,
        /// Timed from the landing of the knockback or pull the ability puts
        /// on the same unit, not from the cast (ADR 0106). Default `false`.
        #[serde(default)]
        after_move: bool,
        /// Overrides of the category's behaviour (ADR 0118): `Still` or
        /// `Flee` for a stun, incapacitate or fear. Default the category's.
        #[serde(default)]
        motion: Option<crate::spells::Motion>,
        /// Whom a `Flee` runs from: `Caster` (default) or `Companion` (the
        /// one a relayed ability resolves through; the caster while it is
        /// down).
        #[serde(default)]
        flee_from: Option<crate::spells::FleeFrom>,
        /// When damage breaks it. Default the category's.
        #[serde(default)]
        breaks: Option<BreaksData>,
        /// What the held unit is immune to while held. Default the
        /// category's (none in the shipped data).
        #[serde(default)]
        immune: Option<HeldImmunityData>,
        /// Landing takes the caster's own strains off the unit (its damage
        /// over time there, with the rest of those spells' auras), so they
        /// do not break the control (M63: Slumber Phial). Default `false`.
        #[serde(default)]
        cure_own_periodic: bool,
    },
    /// Lands the aura that `ability`'s effect number `effect` (counted
    /// from 0 among its effects, a `Conditional`'s branches in its place)
    /// leaves, as if `ability` had put it on (ADR 0118: Fume Flask giving
    /// Toxic Dart's Sallow Fever): the same aura, refreshing either's. In a
    /// ground zone's rule or the ability's own effects (amended: Hollow
    /// Rend putting on Gloomscar), never a proc's or trigger's.
    ApplyAura {
        ability: String,
        effect: u8,
    },
    /// Negative slows, positive quickens.
    MovementSpeed {
        percent: i32,
        duration_ms: u32,
        /// This effect's own dispel type, over the ability's (ADR 0105).
        #[serde(default)]
        dispel: Option<crate::dispel::DispelType>,
    },
    /// Damage the bearer deals changed by `percent`; with `category`,
    /// only damage of that category; with `except_caster`, not damage to
    /// the aura's caster (ADR 0103).
    DamageDone {
        percent: i32,
        duration_ms: u32,
        #[serde(default)]
        category: Option<DamageCategory>,
        #[serde(default)]
        except_caster: bool,
        /// Blows of this ability (any class's) are left unchanged: Seamrend's
        /// Arcane bonus leaves Fold Shut alone (the Riftcaller's slice 1,
        /// 2026-12-14). Default none.
        #[serde(default)]
        except_ability: Option<String>,
        /// This effect's own dispel type, over the ability's (ADR 0105).
        #[serde(default)]
        dispel: Option<crate::dispel::DispelType>,
    },
    /// Damage the bearer takes changed by `percent`; with `category`, only
    /// damage of that category; with `except_caster`, not damage from the
    /// aura's caster (ADR 0103).
    DamageTaken {
        percent: i32,
        duration_ms: u32,
        #[serde(default)]
        category: Option<DamageCategory>,
        #[serde(default)]
        except_caster: bool,
        /// This effect's own dispel type, over the ability's (ADR 0105).
        #[serde(default)]
        dispel: Option<crate::dispel::DispelType>,
        /// This effect's own spell school, over the ability's (ADR 0107,
        /// amended in Sunwarden step a): Crucible Blow's Radiant debuff
        /// after its Weapon blow, so the debuff is Magic while the blow
        /// stays physical. Default the ability's.
        #[serde(default)]
        school: Option<String>,
    },
    /// Healing the bearer does changed by `percent` (default 0), plus a
    /// bonus that grows with its missing health (ADR 0103).
    HealingDone {
        #[serde(default)]
        percent: i32,
        duration_ms: u32,
        #[serde(default)]
        missing_health: Option<MissingHealthData>,
        /// This effect's own dispel type, over the ability's (ADR 0105).
        #[serde(default)]
        dispel: Option<crate::dispel::DispelType>,
    },
    /// Healing the bearer receives changed by `percent`: negative is
    /// healing reduction (ADR 0103). `spread_max_ms` caps a copy spread to
    /// another unit (spreading comes with slice 1.13).
    HealingTaken {
        percent: i32,
        duration_ms: u32,
        #[serde(default)]
        spread_max_ms: Option<u32>,
        /// This effect's own dispel type, over the ability's (ADR 0105).
        #[serde(default)]
        dispel: Option<crate::dispel::DispelType>,
    },
    /// An absorb shield of `amount` (plus `scale`) for `duration_ms`
    /// (ADR 0103): damage drains it before health. `on_depleted` fires when
    /// damage drains it to nothing, `on_removed` when an effect strips it;
    /// running out of time fires neither.
    Shield {
        #[serde(default)]
        amount: u32,
        duration_ms: u32,
        #[serde(default)]
        scale: Option<ShieldScaleData>,
        /// `Add` tops a caster's shield up; `Replace` starts it over.
        #[serde(default)]
        stack: ShieldStack,
        /// The most this shield holds, in percent of the bearer's maximum
        /// health (within the unit's cap for all shields).
        #[serde(default)]
        max_percent: Option<u32>,
        #[serde(default)]
        on_depleted: Option<ShieldTriggerData>,
        #[serde(default)]
        on_removed: Option<ShieldTriggerData>,
        /// This effect's own dispel type, over the ability's (ADR 0105).
        #[serde(default)]
        dispel: Option<crate::dispel::DispelType>,
    },
    /// Takes harmful auras off a friend (ADR 0105): those of its dispel
    /// `types`, damage over time of its damage `categories`, and with
    /// `roots_and_slows` roots and slows; never one typed `None`, and a
    /// bleed only when `types` names `Bleed`. Crowd control follows its
    /// type; `include_control = false` leaves it (roots excepted with
    /// `roots_and_slows`). At most `max` (all without); one that cannot
    /// take every match picks at random (seeded, deterministic) unless
    /// `order = "Newest"` or `"Oldest"`. `on_each` fires once per aura taken;
    /// `transfer_percent` moves what it takes onto the caster with that
    /// percent of its time left (Shoulder the Wound), and with
    /// `include_healing_reduction` healing reductions too (only on a
    /// transfer: a healing reduction is never dispelled).
    Cleanse {
        #[serde(default)]
        max: Option<u32>,
        #[serde(default)]
        types: Vec<crate::dispel::DispelType>,
        #[serde(default)]
        categories: Vec<DamageCategory>,
        #[serde(default)]
        roots_and_slows: bool,
        #[serde(default = "include_control_default")]
        include_control: bool,
        #[serde(default)]
        order: crate::dispel::RemovalOrder,
        #[serde(default)]
        transfer_percent: Option<u32>,
        #[serde(default)]
        include_healing_reduction: bool,
        #[serde(default)]
        on_each: Vec<ShieldTriggerData>,
    },
    /// Takes buffs off an enemy (ADR 0105), tier by tier in `priority`
    /// (`Shields`, `HealsOverTime`, `Buffs`: any buff left), at most `max`
    /// in all (every buff its tiers match without), at random within a tier
    /// it cannot take in full unless `order = "Newest"` or `"Oldest"`; only
    /// buffs of its dispel `types` (a buff is
    /// `Magic` or `None`). A stripped shield fires its `on_removed`;
    /// `on_each` fires once per aura taken.
    Purge {
        types: Vec<crate::dispel::DispelType>,
        priority: Vec<crate::dispel::PurgeTier>,
        #[serde(default)]
        max: Option<u32>,
        #[serde(default)]
        order: crate::dispel::RemovalOrder,
        #[serde(default)]
        on_each: Vec<ShieldTriggerData>,
    },
    /// Breaks every absorb shield on an enemy, whatever its dispel type
    /// (ADR 0105, the user's decision 2026-12-13): not a dispel, so dispel
    /// types do not limit it, but harmful immunity refuses it (ADR 0104).
    /// A broken shield fires its `on_removed`.
    BreakShields,
    /// Starts the caster's auras of `ability` on the target over at their
    /// full duration, if it bears them (ADR 0103).
    RefreshAura {
        ability: String,
    },
    /// The caster gains `amount` of `resource` (ADR 0108: an ability's
    /// "generates"; with an area, once per unit it reaches), or a trigger's
    /// recipient does (ADR 0103: a shield's or a dispel's refund).
    GainResource {
        resource: String,
        amount: u32,
    },
    /// While it lasts (a buff, ADR 0108), the bearer's gains of `resource`
    /// change by `gain_percent` and its regeneration by `regen_percent`
    /// (summed with others, clamped to `resources.min_rate_percent` and
    /// `max_rate_percent`; -100 stops them), and with `pause_decay` it
    /// does not decay (Roar of the Stands, Molten Vigil, Moonless Hour,
    /// Sink Beneath).
    ResourceRates {
        resource: String,
        duration_ms: u32,
        #[serde(default)]
        gain_percent: i32,
        #[serde(default)]
        regen_percent: i32,
        #[serde(default)]
        pause_decay: bool,
        /// This effect's own dispel type, over the ability's (ADR 0105).
        #[serde(default)]
        dispel: Option<crate::dispel::DispelType>,
    },
    Interrupt {
        lockout_ms: u32,
    },
    /// An immunity for `duration_ms` (ADR 0104, a buff): what the bearer is
    /// immune to (`to`, and with `category` damage of that one category),
    /// and what else holds while it lasts. See `docs/ABILITIES.md` §4.
    Immunity {
        duration_ms: u32,
        /// `Damage` (every blow), `Harmful` (every new harmful effect from
        /// an enemy: debuffs, crowd control included, interrupts and
        /// shield strips), `Control` (crowd control) and `RootsAndSlows`
        /// (roots and slows). Default none.
        #[serde(default)]
        to: Vec<ImmuneTo>,
        /// Immune to damage of this one category (not with `Damage`).
        #[serde(default)]
        category: Option<DamageCategory>,
        /// Enemies cannot target the bearer, and their areas pass it by.
        #[serde(default)]
        untargetable: bool,
        /// The bearer cannot cast or swing (a recast that cancels excepted).
        #[serde(default)]
        cannot_cast: bool,
        /// The bearer cannot walk or jump.
        #[serde(default)]
        cannot_move: bool,
        /// Damage over time on the bearer neither pulses nor runs down.
        #[serde(default)]
        pause_periodic: bool,
        /// Casting the ability again ends it (a `Self` ability only).
        #[serde(default)]
        cancel_on_recast: bool,
        /// A hostile ability the bearer casts ends it; its weapon does not
        /// swing meanwhile.
        #[serde(default)]
        ends_on_hostile: bool,
        /// This effect's own dispel type, over the ability's (ADR 0105).
        #[serde(default)]
        dispel: Option<crate::dispel::DispelType>,
    },
    /// A parry stance for `duration_ms` (ADR 0104, a buff): enemy weapon
    /// blows (weapon abilities and swings) from within `arc_degrees` of
    /// the bearer's facing (1–180; 180 is the front half) deal no damage.
    Parry {
        duration_ms: u32,
        arc_degrees: u32,
        /// This effect's own dispel type, over the ability's (ADR 0105).
        #[serde(default)]
        dispel: Option<crate::dispel::DispelType>,
    },
    /// Stealth (ADR 0112, a buff on the caster of a `Self` ability):
    /// enemies farther than `detection_mm` cannot see or target the bearer
    /// (nearer ones see its shadow and may). Drawn out of combat it lasts
    /// `duration_ms` (absent: until broken, at most the round), in combat
    /// `combat_duration_ms`. It breaks when the bearer uses a hostile
    /// ability (not one with `keeps_stealth`) or deals damage, or takes
    /// damage once `grace_ms` have passed. The bearer moves at
    /// `speed_percent` (negative slows) and its weapon does not swing.
    Stealth {
        #[serde(default)]
        duration_ms: Option<u32>,
        combat_duration_ms: u32,
        detection_mm: u32,
        grace_ms: u32,
        #[serde(default)]
        speed_percent: i32,
        /// This effect's own dispel type, over the ability's (ADR 0105).
        #[serde(default)]
        dispel: Option<crate::dispel::DispelType>,
    },
    /// A link (ADR 0113, M49–M52): a helpful aura from the caster on its
    /// target that moves damage and healing. It lasts `duration_ms`
    /// (absent: until broken, at most the round). With `leash` it breaks
    /// when its bearer and caster stay farther apart than `range_mm` for
    /// `break_ms`, or when the caster falls. With `one_per_caster` the
    /// caster's link of this ability is on one unit at a time: a cast on
    /// another moves it (Kinbond). What it does:
    /// - `redirect`: a share of every blow on the bearer goes to the
    ///   caster or the caster's companion (Kinbond, Shade Pact, Stand
    ///   Over);
    /// - `share`: blows on any unit bearing the caster's link of this
    ///   ability are split evenly across those within `reach_mm` of it
    ///   (Communion of Blood);
    /// - `echo_percent`: the caster's heals on one such unit heal each
    ///   other one within `reach_mm` for this share (Communion of Blood);
    /// - `overheal`: healing past full on the bearer flows to the caster,
    ///   and past full on the caster to the bearer (Kinbond).
    Link {
        #[serde(default)]
        duration_ms: Option<u32>,
        #[serde(default)]
        leash: Option<LeashData>,
        #[serde(default)]
        one_per_caster: bool,
        #[serde(default)]
        redirect: Option<RedirectData>,
        #[serde(default)]
        share: bool,
        #[serde(default)]
        echo_percent: u32,
        /// How near the other linked units stand for `share` and
        /// `echo_percent`, from the struck or healed one.
        #[serde(default)]
        reach_mm: u32,
        #[serde(default)]
        overheal: bool,
        /// This effect's own dispel type, over the ability's (ADR 0105).
        #[serde(default)]
        dispel: Option<crate::dispel::DispelType>,
    },
    /// The caster and its target swap health (ADR 0113, M53: Exchanged
    /// Hearts): their current values (`Values`) or their shares of their
    /// maximum health (`Percent`), each clamped to its own maximum, never
    /// below 1. Shields stay where they are. After the tick's damage and
    /// healing; nothing when either falls this tick.
    SwapHealth {
        #[serde(default)]
        mode: SwapMode,
    },
    /// Removes the target's crowd control of these kinds and, with
    /// `slows`, its slows (ADR 0104: Break Free, root and slow removal).
    RemoveControls {
        #[serde(default)]
        controls: Vec<Control>,
        #[serde(default)]
        slows: bool,
    },
    /// Removes the target's damage over time: all of it, or with
    /// `category` only that category's (ADR 0104).
    RemovePeriodicDamage {
        #[serde(default)]
        category: Option<DamageCategory>,
    },
    /// Pushes the unit `distance_mm` away (ADR 0106), a timed move at
    /// `speed_mm_per_s` or over `duration_ms` (exactly one), stopped by
    /// walls and pillars: away from the caster (`from = "Caster"`), the
    /// area's centre (`"Centre"`) or along the caster's facing
    /// (`"Facing"`). On an enemy it counts toward the Displacement
    /// diminishing returns (the second moves half as far, the third not at
    /// all) and displacement immunity refuses it.
    Knockback {
        distance_mm: u32,
        from: crate::forced::KnockFrom,
        #[serde(default)]
        speed_mm_per_s: Option<u32>,
        #[serde(default)]
        duration_ms: Option<u32>,
    },
    /// Draws the unit at most `distance_mm` (ADR 0106) toward the caster
    /// (`to = "Caster"`), to the point `stop_mm` in front of it
    /// (`"CasterFront"`) or toward the area's centre (`"Centre"`), ending
    /// `stop_mm` short; a timed move as `Knockback`, with its diminishing
    /// returns and immunity on an enemy. A friend's pull counts neither.
    Pull {
        to: crate::forced::PullTo,
        distance_mm: u32,
        #[serde(default)]
        stop_mm: u32,
        #[serde(default)]
        speed_mm_per_s: Option<u32>,
        #[serde(default)]
        duration_ms: Option<u32>,
    },
    /// The caster rushes along the ground to its target (ADR 0106),
    /// following it as it moves and stopping `stop_mm` short; a timed move.
    /// Refused while rooted unless `blocked_by_root = false`.
    Charge {
        #[serde(default)]
        stop_mm: u32,
        #[serde(default)]
        speed_mm_per_s: Option<u32>,
        #[serde(default)]
        duration_ms: Option<u32>,
        #[serde(default = "yes")]
        blocked_by_root: bool,
    },
    /// The caster leaps to the ground point it is cast at (`to = "Point"`)
    /// or `distance_mm` in its movement direction (`"Movement"`, `standing`
    /// saying which way when it stands still); a timed move along the
    /// ground path, stopped by walls and pillars (ADR 0106). Refused while
    /// rooted unless `blocked_by_root = false`; with `untargetable`,
    /// enemies cannot target it in the air.
    Leap {
        to: crate::forced::LeapTo,
        #[serde(default)]
        distance_mm: u32,
        #[serde(default)]
        standing: crate::forced::Standing,
        #[serde(default)]
        speed_mm_per_s: Option<u32>,
        #[serde(default)]
        duration_ms: Option<u32>,
        #[serde(default = "yes")]
        blocked_by_root: bool,
        #[serde(default)]
        untargetable: bool,
        /// `to = "Target"` only: it lands `stop_mm` short of the target.
        #[serde(default)]
        stop_mm: u32,
        /// Who leaps (ADR 0111): the caster (default) or its companion.
        #[serde(default)]
        by: Mover,
    },
    /// The caster dashes `distance_mm` in its movement direction
    /// (`standing` saying which way when it stands still), a timed move
    /// stopped by walls (ADR 0106); as `Leap { to = "Movement" }`.
    Dash {
        distance_mm: u32,
        #[serde(default)]
        standing: crate::forced::Standing,
        #[serde(default)]
        speed_mm_per_s: Option<u32>,
        #[serde(default)]
        duration_ms: Option<u32>,
        #[serde(default = "yes")]
        blocked_by_root: bool,
        #[serde(default)]
        untargetable: bool,
    },
    /// The caster teleports at once (ADR 0106): to the ground point it is
    /// cast at (`to = "Point"`), `distance_mm` forward (`"Forward"`),
    /// `offset_mm` behind its target facing it (`"BehindTarget"`) or beside
    /// it toward the caster (`"BesideTarget"`), as far as walls let it
    /// from where it starts. Usable while rooted unless
    /// `blocked_by_root = true`. Like every teleport and swap it lands on
    /// the floor there: a jump ends with it (the user, 2026-12-18).
    Teleport {
        to: crate::forced::TeleportTo,
        #[serde(default)]
        distance_mm: u32,
        #[serde(default)]
        offset_mm: u32,
        #[serde(default)]
        blocked_by_root: bool,
    },
    /// The target teleports at once to the point `offset_mm` in front of
    /// the caster (ADR 0106; Tears are slice 1.14's anchors). On an enemy
    /// it counts toward the Displacement diminishing returns (the second
    /// lands halfway) and displacement immunity refuses it.
    TeleportTarget {
        #[serde(default)]
        offset_mm: u32,
        /// In front of the caster (default), or to the anchor the
        /// ability's `anchor` rule finds (ADR 0117: Misplace).
        #[serde(default)]
        to: crate::forced::TargetTo,
    },
    /// Opens one of the caster's anchors of `anchor` (ADR 0117, M62) at
    /// the cast's point (default), the caster or the target, once per
    /// cast whoever the ability's area picks.
    OpenAnchor {
        anchor: String,
        #[serde(default)]
        at: crate::anchors::AnchorAt,
    },
    /// The caster and its target swap places at once (ADR 0106); an
    /// enemy's swap counts as its displacement.
    Swap {
        #[serde(default)]
        blocked_by_root: bool,
        /// Its target (default) or its companion (ADR 0111).
        #[serde(default)]
        with: SwapWith,
    },
    /// Raises `count` of the caster's `unit` (ADR 0110) beside the caster,
    /// beside the unit the effect reaches (with an area, one set per unit
    /// hit) or at a ground spell's point. Past the unit's cap the owner's
    /// oldest dissolves; past `summons.max_per_team` too. Default `count`
    /// 1, `at = "Caster"`.
    Summon {
        unit: String,
        #[serde(default = "one")]
        count: u32,
        #[serde(default)]
        at: SummonAt,
        /// What each costs; one not paid for does not rise. Default free.
        #[serde(default)]
        cost: Option<SummonCostData>,
        /// With `at = "Target"` and an area: when the area picks anyone,
        /// at least this many rise in all (the extra beside the first unit
        /// picked), before costs. Default 0, no minimum.
        #[serde(default)]
        min_total: u32,
    },
    /// Orders the caster's living `unit`s (ADR 0110, M43): `Attack` the
    /// ability's enemy target, or `Guard` its friendly target, for
    /// `duration_ms`, swinging `swing_percent` faster meanwhile (100 is
    /// twice as fast). At most `max` of them, nearest the target first
    /// (every one without).
    CommandSummons {
        unit: String,
        order: OrderKind,
        /// How long the order lasts; 0 (a companion's order only, ADR
        /// 0111) until another replaces it. Default 0.
        #[serde(default)]
        duration_ms: u32,
        #[serde(default)]
        swing_percent: u32,
        #[serde(default)]
        max: Option<u32>,
        /// Only units within this of the target take it (ADR 0111).
        /// Default any distance.
        #[serde(default)]
        within_mm: Option<u32>,
        /// A `Guard` order only: the guarded ally bears a mark, an aura of
        /// the ability's dispel type, for the order's duration, and the
        /// order ends for the caster's units guarding it once the mark
        /// goes, purged or run out (the user's decision 2026-12-14: Grave
        /// Wardens' guard is a purgeable Magic buff). Default false.
        #[serde(default)]
        mark: bool,
    },
    /// An event trigger (ADR 0114, M55): while its aura lasts on the unit
    /// the effect reaches (or always, in a passive ability named by a
    /// `Proc` passive, without `duration_ms`), each event `on` of that
    /// bearer fires `effects` on `to`, as the aura's caster. Filters:
    /// `abilities` (the event's spell), `category` (the spell deals it),
    /// `units` and `order` (`OnPetHit`: the summon's kind and order),
    /// `direct` (not damage over time), `while_aura`/`unless_aura` (on the
    /// bearer). `cooldown_ms` is an internal cooldown per bearer;
    /// `once_per_unit` fires once per other unit for each aura (a recast
    /// starts over). Effects fire once per event, never from another
    /// proc's effects; they are auras, `Heal`, `GainResource`,
    /// `RefreshAura` and `ReduceCooldown` (no damage or moves), except
    /// `OnExpire`, which fires as its aura runs out and may also hold a
    /// caster teleport.
    Proc {
        #[serde(default)]
        duration_ms: Option<u32>,
        on: ProcTrigger,
        #[serde(default)]
        to: ProcRecipient,
        /// `LowestHealthAlly` and `LowestHealthAllyNotSelf` only: how near
        /// the ally stands to the
        /// bearer.
        #[serde(default)]
        range_mm: Option<u32>,
        #[serde(default)]
        abilities: Vec<String>,
        #[serde(default)]
        category: Option<DamageCategory>,
        #[serde(default)]
        units: Vec<String>,
        #[serde(default)]
        order: Option<PetOrder>,
        #[serde(default)]
        direct: bool,
        #[serde(default)]
        while_aura: Option<String>,
        #[serde(default)]
        unless_aura: Option<String>,
        #[serde(default)]
        cooldown_ms: Option<u32>,
        #[serde(default)]
        once_per_unit: bool,
        #[serde(default)]
        dispel: Option<crate::dispel::DispelType>,
        effects: Vec<EffectData>,
    },
    /// A buff that changes the bearer's own abilities while it lasts (ADR
    /// 0114, M56–M58): those named in `abilities` or carrying one of
    /// `tags` (every ability with neither). `instant` casts them at once;
    /// `amount_percent` changes their direct damage, healing and shields;
    /// `cost_percent` their resource costs (only `resource`'s with one;
    /// −50 halves); `cooldown_ms` replaces their cooldown (and cuts a
    /// running one to it); `splash` repeats their damage effects on up to
    /// `max_targets` enemies within `radius_mm` of the target at
    /// `percent`; `pay_health_in` pays their health costs in a resource
    /// instead (`per_percent` of it per 1% of the reference pool). Its
    /// abilities' `Empowered` conditions hold. With `consume` the first
    /// of its abilities its bearer completes spends it (the user's request
    /// of 2026-12-21: Vein Hook's proc), that cast still changed by it.
    ModifyAbilities {
        duration_ms: u32,
        /// Spent by the next cast of one of its abilities. Needs named
        /// `abilities` or `tags`. Default false.
        #[serde(default)]
        consume: bool,
        #[serde(default)]
        abilities: Vec<String>,
        #[serde(default)]
        tags: Vec<String>,
        #[serde(default)]
        resource: Option<String>,
        #[serde(default)]
        instant: bool,
        #[serde(default)]
        amount_percent: i32,
        #[serde(default)]
        cost_percent: i32,
        #[serde(default)]
        cooldown_ms: Option<u32>,
        #[serde(default)]
        splash: Option<SplashData>,
        #[serde(default)]
        pay_health_in: Option<PayInData>,
        /// Spreads its abilities' strains faster or farther (ADR 0116).
        #[serde(default)]
        spread: Option<SpreadModifyData>,
        #[serde(default)]
        dispel: Option<crate::dispel::DispelType>,
    },
    /// Takes the caster's auras of `ability` off the unit it reaches and
    /// deals the damage their pulses had left at once, at `percent` of it
    /// (ADR 0116, M61: Caustic Rupture's 150). Nothing without them.
    ConsumeAura {
        ability: String,
        percent: u32,
    },
    /// Shortens the cooldowns of `abilities` of the unit it reaches by
    /// `by_ms`, or with `reset` ends them (every charge back) (ADR 0114,
    /// M58). On a `Self` ability or in a proc.
    ReduceCooldown {
        abilities: Vec<String>,
        #[serde(default)]
        by_ms: u32,
        #[serde(default)]
        reset: bool,
    },
    /// The effects of `then` when `condition` holds as the spell resolves,
    /// else those of `else` (ADR 0098). Branches hold plain effects (no
    /// `Conditional` or `Interrupt`).
    Conditional {
        condition: ConditionData,
        then: Vec<EffectData>,
        #[serde(default, rename = "else")]
        otherwise: Vec<EffectData>,
    },
}
/// What fires a `Proc` (ADR 0114, M55). "The bearer" bears the proc;
/// "the other unit" is the event's other side.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum ProcTrigger {
    /// Each enemy blow that strikes the bearer (a shield taking it or
    /// not); the other unit is the dealer.
    OnHitTaken,
    /// Each blow of the bearer's that strikes an enemy; the other unit is
    /// the struck enemy.
    OnDamageDealt,
    /// Each blow the bearer parries; the other unit is the attacker.
    OnParry,
    /// Each crowd control of the bearer's that lands on an enemy; the
    /// other unit is that enemy.
    OnControlLanded,
    /// Each enemy cast the bearer interrupts; the other unit is the
    /// caster stopped.
    OnInterrupt,
    /// Each swing of one of the bearer's summons that strikes an enemy;
    /// the other unit is the struck enemy.
    OnPetHit,
    /// Its own aura running out of time (not dispelled, broken or
    /// cancelled); the other unit is the bearer.
    OnExpire,
    /// The world's clock (the user's request of 2026-12-21: Arterial
    /// Surge): a passive's proc fires on its bearer every `cooldown_ms` of
    /// the match's or hub world's ticks, whatever the bearer did; the
    /// other unit is the bearer.
    OnBeat,
}

/// Who a `Proc`'s effects reach (ADR 0114).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum ProcRecipient {
    /// The unit bearing the proc (the default).
    #[default]
    Bearer,
    /// The event's other unit.
    Other,
    /// The living friend of the bearer (not the bearer) with the lowest
    /// share of its health within `range_mm` of it, else the bearer.
    LowestHealthAlly,
    /// As `LowestHealthAlly`, but never the bearer: with no friend that
    /// near the proc reaches no one (Sun Tithe, the user's decision
    /// 2026-12-14: allies only).
    LowestHealthAllyNotSelf,
}

/// A summon's order, for `OnPetHit` procs (ADR 0114).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum PetOrder {
    Free,
    Attack,
    Guard,
    Hold,
}

/// A splash an ability modifier adds (ADR 0114: Molten Vigil's Searbrand).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SplashData {
    pub radius_mm: u32,
    pub max_targets: u32,
    pub percent: u32,
}

/// Health costs paid in a resource instead (ADR 0114: Ichor Carapace).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PayInData {
    pub resource: String,
    #[serde(default = "one")]
    pub per_percent: u32,
}

impl EffectData {
    /// This effect and, for a `Conditional`, every effect of its branches
    /// in order (`then` before `else`), leaving out the `Conditional`
    /// itself: the effects a spell may resolve, numbered as auras number
    /// them.
    pub fn leaves(&self) -> Vec<&EffectData> {
        match self {
            Self::Conditional {
                then, otherwise, ..
            } => then.iter().chain(otherwise).collect(),
            // A shield's trigger effects follow it (ADR 0103), as a
            // dispel's per-removal effects do (ADR 0105).
            Self::Shield { .. } | Self::Cleanse { .. } | Self::Purge { .. } | Self::Proc { .. } => {
                std::iter::once(self)
                    .chain(self.trigger_effects())
                    .collect()
            }
            other => vec![other],
        }
    }

    /// A shield's trigger effects, `on_depleted` before `on_removed`, or a
    /// dispel's `on_each` effects (none for any other effect).
    pub fn trigger_effects(&self) -> impl Iterator<Item = &EffectData> {
        let (depleted, removed): (Option<&ShieldTriggerData>, Option<&ShieldTriggerData>) =
            match self {
                Self::Shield {
                    on_depleted,
                    on_removed,
                    ..
                } => (on_depleted.as_ref(), on_removed.as_ref()),
                _ => (None, None),
            };
        let each: &[ShieldTriggerData] = match self {
            Self::Cleanse { on_each, .. } | Self::Purge { on_each, .. } => on_each,
            _ => &[],
        };
        // A proc's effects follow it (ADR 0114).
        let fired: &[EffectData] = match self {
            Self::Proc { effects, .. } => effects,
            _ => &[],
        };
        depleted
            .into_iter()
            .chain(removed)
            .chain(each)
            .flat_map(|trigger| &trigger.effects)
            .chain(fired)
    }

    /// Whether the aura this effect leaves harms its bearer (a debuff, as
    /// [`crate::spells::SpellEffect::polarity`] decides).
    pub const fn leaves_debuff(&self) -> bool {
        match *self {
            Self::DamageOverTime { .. } | Self::ApplyCC { .. } => true,
            Self::MovementSpeed { percent, .. }
            | Self::DamageDone { percent, .. }
            | Self::HealingDone { percent, .. }
            | Self::HealingTaken { percent, .. } => percent < 0,
            Self::DamageTaken { percent, .. } => percent > 0,
            _ => false,
        }
    }

    /// This effect's own dispel type, if it names one (ADR 0105); its
    /// aura's type is this, else its ability's.
    pub const fn own_dispel(&self) -> Option<crate::dispel::DispelType> {
        match *self {
            Self::DamageOverTime { dispel, .. }
            | Self::HealOverTime { dispel, .. }
            | Self::Shield { dispel, .. }
            | Self::Immunity { dispel, .. }
            | Self::Parry { dispel, .. }
            | Self::Stealth { dispel, .. }
            | Self::Link { dispel, .. }
            | Self::ApplyCC { dispel, .. }
            | Self::MovementSpeed { dispel, .. }
            | Self::DamageDone { dispel, .. }
            | Self::DamageTaken { dispel, .. }
            | Self::HealingDone { dispel, .. }
            | Self::HealingTaken { dispel, .. }
            | Self::ResourceRates { dispel, .. }
            | Self::Proc { dispel, .. }
            | Self::ModifyAbilities { dispel, .. } => dispel,
            _ => None,
        }
    }

    /// Whether this effect is a healing reduction (a negative
    /// `HealingTaken`), which is never dispellable (ADR 0105).
    pub const fn reduces_healing(&self) -> bool {
        matches!(*self, Self::HealingTaken { percent, .. } if percent < 0)
    }

    /// Whether this effect moves its caster (a charge, leap, dash,
    /// teleport or swap, ADR 0106): it acts once per cast, not per unit.
    pub const fn moves_caster(&self) -> bool {
        matches!(
            self,
            Self::Charge { .. }
                | Self::Leap { .. }
                | Self::Dash { .. }
                | Self::Teleport { .. }
                | Self::Swap { .. }
        )
    }

    /// Whether this effect moves a unit (ADR 0106).
    pub const fn moves(&self) -> bool {
        self.moves_caster()
            || matches!(
                self,
                Self::Knockback { .. } | Self::Pull { .. } | Self::TeleportTarget { .. }
            )
    }

    /// Whether this effect leaves an aura (it lasts).
    pub const fn lasts(&self) -> bool {
        matches!(
            self,
            Self::DamageOverTime { .. }
                | Self::HealOverTime { .. }
                | Self::ApplyCC { .. }
                | Self::MovementSpeed { .. }
                | Self::DamageDone { .. }
                | Self::DamageTaken { .. }
                | Self::HealingDone { .. }
                | Self::HealingTaken { .. }
                | Self::Shield { .. }
                | Self::Immunity { .. }
                | Self::Parry { .. }
                | Self::Stealth { .. }
                | Self::Link { .. }
                | Self::ResourceRates { .. }
                | Self::ModifyAbilities { .. }
                | Self::Proc {
                    duration_ms: Some(_),
                    ..
                }
                | Self::CommandSummons { mark: true, .. }
        )
    }

    /// The percent of its damage that heals the caster (ADR 0113); 0 for
    /// every effect but a leeching `Damage`.
    pub const fn leech_percent(&self) -> u32 {
        match *self {
            Self::Damage { leech_percent, .. } => leech_percent,
            _ => 0,
        }
    }

    /// This effect's own spell school, if it names one (ADR 0107).
    pub fn own_school(&self) -> Option<&str> {
        match self {
            Self::Damage { school, .. }
            | Self::DamageOverTime { school, .. }
            | Self::DamageTaken { school, .. } => school.as_deref(),
            _ => None,
        }
    }

    /// What it adds per point a finisher spends (ADR 0108); 0 for every
    /// effect but `Damage`, `Heal` and `DamageOverTime`.
    pub const fn per_spent(&self) -> u32 {
        match *self {
            Self::Damage { per_spent, .. }
            | Self::Heal { per_spent, .. }
            | Self::DamageOverTime { per_spent, .. } => per_spent,
            _ => 0,
        }
    }

    /// A finisher's crowd control steps (ADR 0108); none for every other
    /// effect.
    pub fn spent_steps(&self) -> &[SpentStep] {
        match self {
            Self::ApplyCC {
                per_spent_steps, ..
            } => per_spent_steps,
            _ => &[],
        }
    }
}

/// Most steps one finisher's crowd control may hold (ADR 0108).
pub const MAX_SPENT_STEPS: usize = 4;

/// A step of a finisher's crowd control (ADR 0108): spending at least
/// `at_least` adds `add_ms` to its duration.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpentStep {
    pub at_least: u32,
    pub add_ms: u32,
}

/// What an `Immunity` makes its bearer immune to (ADR 0104).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum ImmuneTo {
    /// Every blow: direct, over time and swings.
    Damage,
    /// Every new harmful effect from an enemy: debuffs (crowd control,
    /// slows and harmful modifiers included), interrupts and shield strips.
    Harmful,
    /// Crowd control of every kind.
    Control,
    /// Roots and slows.
    RootsAndSlows,
    /// Knockbacks, pulls, enemy teleports and swaps from enemies (ADR
    /// 0106).
    Displacement,
}
impl AbilityData {
    /// Every effect the ability may resolve, in aura order
    /// ([`EffectData::leaves`]), then its zone rules' effects in rule order
    /// (ADR 0102).
    pub fn leaves(&self) -> Vec<&EffectData> {
        self.effects
            .iter()
            .flat_map(EffectData::leaves)
            .chain(self.zone_effects())
            .chain(self.completion_effects().flat_map(EffectData::leaves))
            .collect()
    }

    /// A channel's `on_complete` effects (ADR 0115; none for another
    /// ability). Their leaves follow the zone's in [`Self::leaves`].
    pub fn completion_effects(&self) -> impl Iterator<Item = &EffectData> {
        self.channel.iter().flat_map(|channel| &channel.on_complete)
    }

    /// Every effect of the zone's rules, in order (none without a zone).
    pub fn zone_effects(&self) -> impl Iterator<Item = &EffectData> {
        self.area
            .iter()
            .flat_map(|area| &area.zone)
            .flat_map(|zone| &zone.rules)
            .flat_map(|rule| &rule.effects)
    }

    /// Whether casting it leaves a marker or a zone on the ground for a
    /// while (ADR 0102): a telegraphed or zone area.
    pub fn lingers(&self) -> bool {
        // An area around anchors waits with its anchors, which flare
        // instead of a marker (ADR 0117).
        self.area.as_ref().is_some_and(|area| {
            (area.delay_ms > 0 && !matches!(area.shape, ShapeData::AroundAnchors { .. }))
                || area.zone.is_some()
        })
    }

    /// Whether it leaves a team zone (TEMPLATE.md, ADR 0102): a zone with
    /// a rule that makes allies take less damage (a negative `DamageTaken`
    /// reaching `Allies`, or a `Both` area's allies by default).
    pub fn team_zone(&self) -> bool {
        self.area.as_ref().is_some_and(|area| {
            area.zone.iter().flat_map(|zone| &zone.rules).any(|rule| {
                // A rule for the unit the zone sits on shelters no team
                // (Pack Oath's hound).
                !rule.on_anchor
                    && rule.affects.unwrap_or(area.affects) != Side::Enemies
                    && rule.effects.iter().any(|effect| {
                        matches!(effect, EffectData::DamageTaken { percent, .. } if *percent < 0)
                    })
            })
        })
    }

    /// Whether some effect of the ability leaves an aura.
    pub fn leaves_aura(&self) -> bool {
        self.leaves().iter().any(|effect| effect.lasts())
    }
}

/// The damage categories of a damage effect: one or two (a weapon blow that
/// is also Shadow, say).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Vec<DamageCategory>")]
pub struct DamageCategories {
    first: DamageCategory,
    second: Option<DamageCategory>,
}
impl TryFrom<Vec<DamageCategory>> for DamageCategories {
    type Error = String;

    fn try_from(list: Vec<DamageCategory>) -> Result<Self, String> {
        match list.as_slice() {
            [first] => Ok(Self {
                first: *first,
                second: None,
            }),
            [first, second] if first != second => Ok(Self {
                first: *first,
                second: Some(*second),
            }),
            _ => Err("`categories` must name one or two different damage categories".into()),
        }
    }
}
impl DamageCategories {
    pub fn to_vec(self) -> Vec<DamageCategory> {
        std::iter::once(self.first).chain(self.second).collect()
    }
}

/// The default `melee_arc_degrees`: the front half.
fn front_half() -> u32 {
    180
}

/// The default `backward_percent`: as fast as ahead.
fn unslowed() -> u32 {
    100
}

/// The default `backward_arc_degrees`: the back diagonals, not the sides.
fn backward_arc() -> u32 {
    126
}

/// What `range_mm = "melee"` reads as until the loader puts the rules'
/// `melee_reach_mm` in its place ([`resolve_melee`]).
pub const MELEE_RANGE: u32 = u32::MAX;

/// An ability's `range_mm` or a unit attack's `reach_mm`: whole
/// millimetres, or `"melee"` ([`MELEE_RANGE`]).
fn range_or_melee<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<u32, D::Error> {
    struct Range;
    impl serde::de::Visitor<'_> for Range {
        type Value = u32;
        fn expecting(&self, out: &mut std::fmt::Formatter) -> std::fmt::Result {
            out.write_str("a whole number of millimetres (0 or more) or \"melee\"")
        }
        fn visit_i64<E: serde::de::Error>(self, mm: i64) -> Result<u32, E> {
            u32::try_from(mm).ok().filter(|&mm| mm != MELEE_RANGE).ok_or_else(|| {
                E::custom(format!(
                    "a range is a whole number of millimetres from 0 to {} or \"melee\", not {mm}",
                    u32::MAX - 1
                ))
            })
        }
        fn visit_u64<E: serde::de::Error>(self, mm: u64) -> Result<u32, E> {
            self.visit_i64(i64::try_from(mm).unwrap_or(i64::MAX))
        }
        fn visit_f64<E: serde::de::Error>(self, mm: f64) -> Result<u32, E> {
            Err(E::custom(format!(
                "a range is a whole number of millimetres or \"melee\", not {mm}"
            )))
        }
        fn visit_str<E: serde::de::Error>(self, name: &str) -> Result<u32, E> {
            if name == "melee" {
                Ok(MELEE_RANGE)
            } else {
                Err(E::custom(format!(
                    "a range is a whole number of millimetres or \"melee\", not {name:?}"
                )))
            }
        }
    }
    deserializer.deserialize_any(Range)
}

/// Puts the rules' melee reach in place of every `"melee"` range: the
/// class's abilities' and its units' attacks'.
/// A melee ability at an enemy must face it (ADR 0167).
fn resolve_melee(abilities: &mut [AbilityData], units: &mut [UnitData], melee_reach_mm: u32) {
    for ability in abilities.iter_mut() {
        if ability.range_mm == MELEE_RANGE && ability.target_type == TargetType::Enemy {
            ability.must_face = true;
        }
    }
    let ranges = abilities
        .iter_mut()
        .map(|ability| &mut ability.range_mm)
        .chain(units.iter_mut().map(|unit| &mut unit.attack.reach_mm));
    for range in ranges {
        if *range == MELEE_RANGE {
            *range = melee_reach_mm;
        }
    }
}

/// Converts a validated time to ticks.
pub const fn ticks(ms: u32) -> u32 {
    (ms as u64 * TICKS_PER_SECOND / 1_000) as u32
}

const fn is_whole_ticks(ms: u32) -> bool {
    (ms as u64 * TICKS_PER_SECOND).is_multiple_of(1_000)
}

impl CombatRules {
    pub const fn cast_buffer_ticks(&self) -> u8 {
        ticks(self.cast_buffer_ms) as u8
    }
}

impl ResourceData {
    /// The rules' resource, for a validated file.
    pub fn resource(&self) -> Resource {
        Resource::from_name(&self.id).expect("validated resource name")
    }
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

/// An `ApplyCC`'s overrides of its category's behaviour (ADR 0118), or a
/// category's defaults.
#[derive(Clone, Copy)]
struct ControlOverrides<'a> {
    motion: Option<crate::spells::Motion>,
    flee_from: Option<crate::spells::FleeFrom>,
    breaks: Option<BreaksData>,
    immune: Option<&'a HeldImmunityData>,
}

/// Checks one control behaviour (ADR 0118): stun, incapacitate and fear
/// hold still or flee, a root holds still, silence and disarm leave the
/// unit free; whom it flees from only for a flight; a threshold of 1–100
/// percent; a held immunity that is immune to something. `motion` is the
/// behaviour's motion once the category's default is applied.
fn check_control_behaviour(
    control: Control,
    overrides: ControlOverrides<'_>,
    motion: crate::spells::Motion,
    at: &str,
    errors: &mut Vec<String>,
) {
    use crate::spells::Motion;
    let allowed: &[Motion] = match control {
        Control::Stun | Control::Incapacitate | Control::Fear => &[Motion::Still, Motion::Flee],
        Control::Root => &[Motion::Still],
        Control::Silence | Control::Disarm => &[Motion::Free],
    };
    if let Some(motion) = overrides.motion
        && !allowed.contains(&motion)
    {
        errors.push(format!(
            "{at}: `motion` `{motion:?}` is not for a {control:?} (it may be {allowed:?})"
        ));
    }
    if overrides.flee_from.is_some() && motion != Motion::Flee {
        errors.push(format!("{at}: `flee_from` is only for `motion = \"Flee\"`"));
    }
    if let Some(BreaksData::Threshold { percent, grace_ms }) = overrides.breaks {
        check_range(percent, 1, 100, at, "breaks.percent", errors);
        check_time(grace_ms, false, at, "breaks.grace_ms", errors);
    }
    if let Some(immune) = overrides.immune {
        for (index, kind) in immune.to.iter().enumerate() {
            if immune.to[..index].contains(kind) {
                errors.push(format!("{at}: `immune.to` names `{kind:?}` twice"));
            }
        }
        if immune.category.is_some() && immune.to.contains(&ImmuneTo::Damage) {
            errors.push(format!(
                "{at}: `immune.category` narrows damage immunity; with `Damage` in `to` it is immune to all damage already"
            ));
        }
        if immune.to.is_empty() && immune.category.is_none() && !immune.untargetable {
            errors.push(format!(
                "{at}: `immune` needs `to`, a `category` or `untargetable`"
            ));
        }
    }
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

fn validate_rules(rules: &CombatRules, path: &str, errors: &mut Vec<String>) {
    // The haste formula rounds the GCD up to whole ticks, so any length works.
    check_range(rules.gcd_ms, 1, 10_000, path, "gcd_ms", errors);
    check_range(
        rules.melee_reach_mm,
        1,
        i32::MAX as u32,
        path,
        "melee_reach_mm",
        errors,
    );
    check_range(
        rules.melee_arc_degrees,
        1,
        180,
        path,
        "melee_arc_degrees",
        errors,
    );
    for (field, value, most) in [
        ("backward_percent", rules.backward_percent, 100),
        ("backward_arc_degrees", rules.backward_arc_degrees, 180),
    ] {
        check_range(value, 1, most, path, field, errors);
    }
    check_time(rules.cast_buffer_ms, false, path, "cast_buffer_ms", errors);
    check_range(
        rules.haste.step_percent,
        1,
        100,
        path,
        "haste.step_percent",
        errors,
    );
    check_range(
        rules.haste.step_ms,
        0,
        rules.gcd_ms,
        path,
        "haste.step_ms",
        errors,
    );
    let limits = &rules.modifier_limits;
    for (field, value, min, max) in [
        (
            "modifier_limits.min_speed_percent",
            limits.min_speed_percent,
            0,
            100,
        ),
        (
            "modifier_limits.max_speed_percent",
            limits.max_speed_percent,
            100,
            1_000,
        ),
        (
            "modifier_limits.min_damage_percent",
            limits.min_damage_percent,
            -100,
            0,
        ),
        (
            "modifier_limits.max_damage_percent",
            limits.max_damage_percent,
            0,
            1_000,
        ),
        (
            "modifier_limits.min_healing_percent",
            limits.min_healing_percent,
            -100,
            0,
        ),
        (
            "modifier_limits.max_healing_percent",
            limits.max_healing_percent,
            0,
            1_000,
        ),
    ] {
        if !(min..=max).contains(&value) {
            errors.push(format!(
                "{path}: `{field}` is {value}, must be {min} to {max}"
            ));
        }
    }
    if ticks(rules.cast_buffer_ms) > u32::from(u8::MAX) {
        errors.push(format!(
            "{path}: `cast_buffer_ms` {} ms is more than {} ticks",
            rules.cast_buffer_ms,
            u8::MAX
        ));
    }
    check_range(
        rules.crit.damage_percent,
        100,
        1_000,
        path,
        "crit.damage_percent",
        errors,
    );
    check_range(
        rules.crit.chance_percent,
        0,
        100,
        path,
        "crit.chance_percent",
        errors,
    );
    let stats = &rules.stats;
    // A build is one byte a stat on the wire.
    check_range(stats.points, 0, 255, path, "stats.points", errors);
    for (field, per_point, most) in [
        (
            "stats.cast_speed_permille",
            stats.cast_speed_permille,
            1_000,
        ),
        ("stats.crit_permille", stats.crit_permille, 1_000),
        // Every point in defense still leaves some damage.
        ("stats.defense_permille", stats.defense_permille, 900),
        ("stats.ruin_permille", stats.ruin_permille, 1_000),
    ] {
        let all = per_point.saturating_mul(stats.points);
        if all > most {
            errors.push(format!(
                "{path}: `{field}` is {per_point}: every point in it gives {all}, more than {most}"
            ));
        }
    }
    if !stats.default_build.is_valid_under(rules) {
        errors.push(format!(
            "{path}: `stats.default_build` spends {} of {} points",
            stats.default_build.total(),
            stats.points
        ));
    }
    check_range(
        u32::from(rules.resilience.reduction_percent),
        0,
        100,
        path,
        "resilience.reduction_percent",
        errors,
    );
    check_range(
        u32::from(rules.resilience.proc_chance_percent),
        0,
        100,
        path,
        "resilience.proc_chance_percent",
        errors,
    );
    let dr = &rules.diminishing_returns;
    let steps = &dr.steps_percent;
    if steps.is_empty() || steps.iter().any(|&step| step > 100) {
        errors.push(format!(
            "{path}: `diminishing_returns.steps_percent` must list percentages from 0 to 100"
        ));
    } else if steps.windows(2).any(|pair| pair[1] > pair[0]) || steps.last() != Some(&0) {
        errors.push(format!(
            "{path}: `diminishing_returns.steps_percent` must never rise and must end at 0"
        ));
    }
    check_time(
        dr.reset_window_ms,
        true,
        path,
        "diminishing_returns.reset_window_ms",
        errors,
    );
    if steps.len() > usize::from(u8::MAX) {
        errors.push(format!(
            "{path}: `diminishing_returns.steps_percent` lists more than {} steps",
            u8::MAX
        ));
    }
    for control in Control::ALL {
        if dr.kinds.of(control) == DrKind::Displacement {
            errors.push(format!(
                "{path}: `diminishing_returns.kinds`: {control:?} cannot count as Displacement (knockbacks, pulls and teleports only)"
            ));
        }
        let defaults = rules.controls.of(control);
        if defaults.periodic_percent > 100 {
            errors.push(format!(
                "{path}: `controls.{}.periodic_percent` {} is above 100",
                format!("{control:?}").to_lowercase(),
                defaults.periodic_percent
            ));
        }
        check_control_behaviour(
            control,
            ControlOverrides {
                motion: Some(defaults.motion),
                flee_from: None,
                breaks: Some(defaults.breaks),
                immune: defaults.immune.as_ref(),
            },
            defaults.motion,
            &format!(
                "{path}: `controls.{}`",
                format!("{control:?}").to_lowercase()
            ),
            errors,
        );
    }
    check_time(
        rules.area_caps.min_damage_cooldown_ms,
        false,
        path,
        "area_caps.min_damage_cooldown_ms",
        errors,
    );
    check_range(
        rules.shields.max_absorb_percent,
        1,
        1_000,
        path,
        "shields.max_absorb_percent",
        errors,
    );
    check_range(
        rules.links.max_redirect_percent,
        1,
        100,
        path,
        "links.max_redirect_percent",
        errors,
    );
    // The preparation phase (ADR 0119): whole ticks, at most a minute.
    check_time(
        rules.round.preparation_ms,
        false,
        path,
        "round.preparation_ms",
        errors,
    );
    check_range(
        rules.round.preparation_ms,
        0,
        MAX_PREPARATION_MS,
        path,
        "round.preparation_ms",
        errors,
    );
    check_time(
        rules.round.preparation_carry_min_ms,
        false,
        path,
        "round.preparation_carry_min_ms",
        errors,
    );
    check_range(
        rules.round.preparation_carry_min_ms,
        0,
        MAX_CARRY_MIN_MS,
        path,
        "round.preparation_carry_min_ms",
        errors,
    );
    for (field, cap) in [
        ("area_caps.damage", rules.area_caps.damage),
        ("area_caps.crowd_control", rules.area_caps.crowd_control),
        ("area_caps.heal", rules.area_caps.heal),
    ] {
        check_range(
            u32::from(cap),
            1,
            crate::arena::MAX_ROSTER as u32,
            path,
            field,
            errors,
        );
    }
    check_wait(
        rules.hub.healing_dummy_reset_ms,
        path,
        "hub.healing_dummy_reset_ms",
        errors,
    );
    check_wait(
        rules.hub.tank_dummy_swing_ms,
        path,
        "hub.tank_dummy_swing_ms",
        errors,
    );
    check_range(
        rules.hub.tank_dummy_damage,
        1,
        MAX_TANK_DUMMY_DAMAGE,
        path,
        "hub.tank_dummy_damage",
        errors,
    );
    check_range(
        rules.hub.tank_dummy_reach_mm,
        1,
        MAX_TANK_DUMMY_REACH_MM,
        path,
        "hub.tank_dummy_reach_mm",
        errors,
    );
    validate_schools(&rules.schools, path, errors);
    let resources = &rules.resources;
    check_wait(
        resources.out_of_combat_ms,
        path,
        "resources.out_of_combat_ms",
        errors,
    );
    if !(-100..=0).contains(&resources.min_rate_percent) {
        errors.push(format!(
            "{path}: `resources.min_rate_percent` is {}, must be -100 to 0",
            resources.min_rate_percent
        ));
    }
    if !(0..=1_000).contains(&resources.max_rate_percent) {
        errors.push(format!(
            "{path}: `resources.max_rate_percent` is {}, must be 0 to 1000",
            resources.max_rate_percent
        ));
    }
    let health = &rules.health_regen;
    if *health != HealthRegenRules::default() {
        for (percent, field) in [
            (health.match_permille, "health_regen.match_permille"),
            (health.world_permille, "health_regen.world_permille"),
        ] {
            if percent > 100 {
                errors.push(format!("{path}: `{field}` is {percent}, must be 0 to 100"));
            }
        }
        check_time(health.every_ms, true, path, "health_regen.every_ms", errors);
        if health.every_ms > 1_000 {
            errors.push(format!(
                "{path}: `health_regen.every_ms` {} ms is longer than 1000 ms",
                health.every_ms
            ));
        }
    }
    let summons = &rules.summons;
    check_range(
        summons.reference_health,
        1,
        MAX_AMOUNT,
        path,
        "summons.reference_health",
        errors,
    );
    check_range(
        summons.max_per_team,
        0,
        MAX_SUMMONS_PER_TEAM,
        path,
        "summons.max_per_team",
        errors,
    );
}

/// Most `summons.max_per_team` may be (ADR 0110): a match's six players
/// and two teams of summons fill a match's roster
/// (`arena::MAX_MATCH_ROSTER`, 44), the most a match snapshot carries.
pub const MAX_SUMMONS_PER_TEAM: u32 = 19;
/// Most of one unit an owner may have (`cap` plus every `cap_raised_by`).
pub const MAX_UNIT_CAP: u32 = 12;

/// What an ability's `school` says when it has none (ADR 0107).
pub const NO_SCHOOL: &str = "None";

/// Checks the school list (ADR 0107): at least one, at most
/// [`crate::schools::MAX_SCHOOLS`], each a capitalised word used once and
/// never "None".
fn validate_schools(schools: &[SchoolData], path: &str, errors: &mut Vec<String>) {
    if schools.is_empty() {
        errors.push(format!("{path}: `schools` is empty"));
    }
    if schools.len() > crate::schools::MAX_SCHOOLS {
        errors.push(format!(
            "{path}: `schools` lists {}, at most {} are allowed",
            schools.len(),
            crate::schools::MAX_SCHOOLS
        ));
    }
    for (index, school) in schools.iter().enumerate() {
        let word = school
            .id
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_uppercase())
            && school.id.chars().all(|c| c.is_ascii_alphabetic());
        if !word || school.id == NO_SCHOOL {
            errors.push(format!(
                "{path}: school `{}`: `id` must be one capitalised word, not \"{NO_SCHOOL}\"",
                school.id
            ));
        }
        if schools[..index].iter().any(|other| other.id == school.id) {
            errors.push(format!(
                "{path}: school `{}`: `id` is used twice",
                school.id
            ));
        }
    }
}

/// Most a gain rule's `every_percent` may be: a share of a health pool.
const MAX_GAIN_PERCENT: u32 = 100;

/// Checks one gain rule (ADR 0108) of `resource` in `class`: its amount,
/// and the fields its trigger takes and needs. The abilities it names are
/// checked by `validate_references`.
fn validate_gain(
    class: &ClassData,
    resource: &ResourceData,
    gain: &GainData,
    at: &str,
    errors: &mut Vec<String>,
) {
    use GainTrigger as T;
    let at = format!("{at} gain `{:?}`", gain.trigger);
    check_range(gain.amount, 1, resource.max, &at, "amount", errors);
    if gain.trigger == T::OnSwing && class.auto_attack.weapon == Weapon::None {
        errors.push(format!(
            "{at}: `OnSwing` needs a weapon: class `{}` has no auto attacks",
            class.id
        ));
    }
    let field =
        |present: bool, allowed: bool, needed: bool, name: &str, errors: &mut Vec<String>| {
            if present && !allowed {
                errors.push(format!("{at}: `{name}` does not apply to this trigger"));
            } else if !present && needed {
                errors.push(format!("{at}: this trigger needs `{name}`"));
            }
        };
    let percent_needed = matches!(gain.trigger, T::OnHealthLost | T::OnAllyDamagedNearby);
    field(
        gain.every_percent.is_some(),
        percent_needed || gain.trigger == T::OnDamageTaken,
        percent_needed,
        "every_percent",
        errors,
    );
    if let Some(percent) = gain.every_percent {
        check_range(percent, 1, MAX_GAIN_PERCENT, &at, "every_percent", errors);
    }
    let nearby = gain.trigger == T::OnAllyDamagedNearby;
    field(gain.range_mm.is_some(), nearby, nearby, "range_mm", errors);
    if let Some(range) = gain.range_mm {
        check_range(range, 1, MAX_RANGE_MM, &at, "range_mm", errors);
    }
    field(
        gain.every_pulse.is_some(),
        matches!(gain.trigger, T::OnDotTick | T::OnHealTick),
        false,
        "every_pulse",
        errors,
    );
    if let Some(every) = gain.every_pulse {
        check_range(every, 2, MAX_GAIN_PERCENT, &at, "every_pulse", errors);
    }
    let beat = gain.trigger == T::OnBeat;
    field(gain.window_ms.is_some(), beat, beat, "window_ms", errors);
    if let Some(ms) = gain.window_ms {
        check_wait(ms, &at, "window_ms", errors);
    }
    field(
        gain.max_per_cast.is_some(),
        matches!(
            gain.trigger,
            T::OnHit
                | T::OnControlLanded
                | T::OnInterrupt
                | T::OnUnitMoved
                | T::OnDispel
                | T::OnZoneTick
        ),
        false,
        "max_per_cast",
        errors,
    );
    if let Some(max) = gain.max_per_cast {
        check_range(max, gain.amount, resource.max, &at, "max_per_cast", errors);
    }
    // Caps per source (ADR 0113): health lost to one ability.
    field(
        !gain.caps.is_empty(),
        gain.trigger == T::OnHealthLost,
        false,
        "caps",
        errors,
    );
    for (index, cap) in gain.caps.iter().enumerate() {
        check_range(cap.max, 1, resource.max, &at, "caps.max", errors);
        if gain.caps[..index]
            .iter()
            .any(|other| other.ability == cap.ability)
        {
            errors.push(format!("{at}: `caps` names `{}` twice", cap.ability));
        }
    }
    // Swings, hurt allies and pets name no spell of their own to filter
    // by.
    field(
        !gain.abilities.is_empty(),
        !matches!(
            gain.trigger,
            T::OnSwing | T::OnSwingTaken | T::OnAllyDamagedNearby | T::OnPetHit | T::OnPetDeath
        ),
        false,
        "abilities",
        errors,
    );
    // ADR 0114: a per-second cap, and blows from a marked dealer.
    if let Some(cap) = gain.per_second {
        check_range(
            cap,
            gain.amount.min(resource.max),
            resource.max,
            &at,
            "per_second",
            errors,
        );
    }
    field(
        gain.from_aura.is_some(),
        matches!(
            gain.trigger,
            T::OnDamageTaken | T::OnSwingTaken | T::OnWeaponBlowTaken
        ),
        false,
        "from_aura",
        errors,
    );
}

/// A class's guide (ADR 0124): every part within its length, no blank
/// points, and every part filled on a playable class. Only a playable
/// class may say its text was checked against its kit.
fn validate_guide(class: &ClassData, at: &str, errors: &mut Vec<String>) {
    let guide = &class.guide;
    for (name, text) in guide.texts() {
        if text.trim().is_empty() {
            if class.playable {
                errors.push(format!(
                    "{at}: `guide.{name}` is empty (a playable class's guide is complete)"
                ));
            }
        } else if text.chars().count() > MAX_GUIDE_TEXT_CHARS {
            errors.push(format!(
                "{at}: `guide.{name}` is longer than {MAX_GUIDE_TEXT_CHARS} characters"
            ));
        }
    }
    for (name, points) in guide.lists() {
        if points.is_empty() && class.playable {
            errors.push(format!(
                "{at}: `guide.{name}` is empty (a playable class's guide is complete)"
            ));
        }
        if points.len() > MAX_GUIDE_POINTS {
            errors.push(format!(
                "{at}: `guide.{name}` lists {}, at most {MAX_GUIDE_POINTS} are allowed",
                points.len()
            ));
        }
        for point in points {
            if point.trim().is_empty() {
                errors.push(format!("{at}: `guide.{name}` has an empty point"));
            } else if point.chars().count() > MAX_GUIDE_POINT_CHARS {
                errors.push(format!(
                    "{at}: `guide.{name}` has a point longer than {MAX_GUIDE_POINT_CHARS} characters"
                ));
            }
        }
    }
    if guide.checked && !class.playable {
        errors.push(format!(
            "{at}: `guide.checked`: a class without a built kit (`playable = false`) cannot have its guide checked against it"
        ));
    }
}

fn validate_class(class: &ClassData, path: &str, errors: &mut Vec<String>) {
    let at = format!("{path}: class `{}`", class.id);
    if Class::from_id(&class.id).is_none() {
        let ids: Vec<_> = Class::ALL.iter().map(|class| class.id()).collect();
        errors.push(format!(
            "{at}: `id` is not a class of the roster ({})",
            ids.join(", ")
        ));
    }
    if class.name.trim().is_empty() {
        errors.push(format!("{at}: `name` is empty"));
    }
    if class.summary.trim().is_empty() {
        errors.push(format!("{at}: `summary` is empty"));
    } else if class.summary.chars().count() > MAX_SUMMARY_CHARS {
        errors.push(format!(
            "{at}: `summary` is longer than {MAX_SUMMARY_CHARS} characters"
        ));
    }
    validate_guide(class, &at, errors);
    if arena_palette::by_id(&class.colour).is_none() {
        errors.push(format!(
            "{at}: `colour` `{}` is not a swatch in docs/palette.json",
            class.colour
        ));
    }
    check_range(class.health_pool, 1, MAX_AMOUNT, &at, "health_pool", errors);
    if class.resources.is_empty() {
        errors.push(format!("{at}: `resources` is empty"));
    } else if class.resources.len() > MAX_RESOURCES {
        errors.push(format!(
            "{at}: `resources` lists {}, at most {MAX_RESOURCES} are allowed",
            class.resources.len()
        ));
    }
    for (index, resource) in class.resources.iter().enumerate() {
        let at = format!("{at} resource `{}`", resource.id);
        if Resource::from_name(&resource.id).is_none() {
            let known: Vec<_> = Resource::ALL.iter().map(|r| r.name()).collect();
            errors.push(format!(
                "{at}: `id` is not a resource ({})",
                known.join(", ")
            ));
        }
        if class.resources[..index]
            .iter()
            .any(|other| other.id == resource.id)
        {
            errors.push(format!("{at}: listed twice"));
        }
        check_range(resource.max, 1, MAX_AMOUNT, &at, "max", errors);
        if resource.start > resource.max {
            errors.push(format!(
                "{at}: `start` {} is above `max` {}",
                resource.start, resource.max
            ));
        }
        let decay = resource.decay.map(|decay| Rate {
            amount: decay.amount,
            every_ms: decay.every_ms,
        });
        for (field, rate) in [
            ("regen", resource.regen),
            ("regen_out_of_combat", resource.regen_out_of_combat),
            ("decay", decay),
        ] {
            if let Some(rate) = rate {
                check_range(
                    rate.amount,
                    1,
                    resource.max,
                    &at,
                    &format!("{field}.amount"),
                    errors,
                );
                check_time(
                    rate.every_ms,
                    true,
                    &at,
                    &format!("{field}.every_ms"),
                    errors,
                );
            }
        }
        if let Some(decay) = resource.decay {
            let waits = matches!(
                decay.when,
                DecayWhen::NoGain | DecayWhen::NoDamageDealt | DecayWhen::NoSpellCompleted
            );
            match decay.after_ms {
                Some(ms) if waits => check_wait(ms, &at, "decay.after_ms", errors),
                None if waits => errors.push(format!(
                    "{at}: `decay.when = \"{:?}\"` needs `decay.after_ms`",
                    decay.when
                )),
                Some(_) => errors.push(format!(
                    "{at}: `decay.after_ms` is only for `when` `NoGain`, `NoDamageDealt` or `NoSpellCompleted` (`OutOfCombat` waits `resources.out_of_combat_ms`)"
                )),
                None => {}
            }
        }
        for gain in &resource.gains {
            validate_gain(class, resource, gain, &at, errors);
        }
    }
    let attack = &class.auto_attack;
    match attack.weapon {
        Weapon::None => {
            if attack.swing_ms.is_some() || attack.damage.is_some() {
                errors.push(format!(
                    "{at}: `auto_attack` has no weapon, so it takes no `swing_ms` or `damage`"
                ));
            }
        }
        Weapon::OneHanded | Weapon::TwoHanded => {
            if class.role != Role::Melee {
                errors.push(format!(
                    "{at}: `auto_attack.weapon`: only melee classes auto attack (ADR 0091)"
                ));
            }
            match attack.swing_ms {
                Some(ms) => check_time(ms, true, &at, "auto_attack.swing_ms", errors),
                None => errors.push(format!("{at}: `auto_attack.swing_ms` is missing")),
            }
            match attack.damage {
                Some(damage) => {
                    check_range(damage, 1, MAX_AMOUNT, &at, "auto_attack.damage", errors)
                }
                None => errors.push(format!("{at}: `auto_attack.damage` is missing")),
            }
        }
    }
    if class.fixture && !class.playable {
        errors.push(format!(
            "{at}: `fixture`: a test fixture is a class a seat may play; it cannot say `playable = false`"
        ));
    }
    if class.custom_only && !class.playable {
        errors.push(format!(
            "{at}: `custom_only`: a class kept for custom matches is one a seat may play; it cannot say `playable = false`"
        ));
    }
    if class.custom_only && class.fixture {
        errors.push(format!(
            "{at}: `custom_only`: a test fixture is never offered, so it needs no `custom_only`"
        ));
    }
    if class.abilities.is_empty() && class.includes.is_empty() && class.playable {
        errors.push(format!(
            "{at}: `abilities` is empty; a class without a kit says `playable = false`"
        ));
    }
}

/// Gives every ability its [`SpellId`] (ADR 0093): the class files in
/// order, then each file's abilities in order, from 0, then the shared
/// abilities of `combat.toml` (ADR 0104). Every id is defined exactly once,
/// and there are at most [`MAX_SPELLS`].
#[allow(clippy::type_complexity)]
fn index_spells(
    classes: &[(&str, ClassData)],
    (combat_path, shared): (&str, &[AbilityData]),
    errors: &mut Vec<String>,
) -> Option<(Vec<(Option<usize>, usize)>, BTreeMap<String, SpellId>)> {
    let mut spells: Vec<(Option<usize>, usize)> = Vec::new();
    let mut keys: BTreeMap<String, SpellId> = BTreeMap::new();
    let before = errors.len();
    let owned = classes
        .iter()
        .enumerate()
        .flat_map(|(class_index, (path, class))| {
            class
                .abilities
                .iter()
                .enumerate()
                .map(move |(index, ability)| {
                    (
                        format!("{path}: class `{}` ability `{}`", class.id, ability.id),
                        Some(class_index),
                        index,
                        ability,
                    )
                })
        });
    let common = shared.iter().enumerate().map(|(index, ability)| {
        (
            format!("{combat_path}: shared ability `{}`", ability.id),
            None,
            index,
            ability,
        )
    });
    for (at, owner, ability_index, ability) in owned.chain(common) {
        if ability.id.trim().is_empty() {
            errors.push(format!("{at}: `id` is empty"));
            continue;
        }
        if let Some(other) = keys.get(&ability.id) {
            let other_path = spells[other.index()]
                .0
                .map_or(combat_path, |class| classes[class].0);
            errors.push(format!(
                "{at}: `id` is defined twice (also in {other_path})"
            ));
            continue;
        }
        if spells.len() == MAX_SPELLS {
            errors.push(format!(
                "{at}: more than {MAX_SPELLS} abilities in all the class files"
            ));
            continue;
        }
        keys.insert(ability.id.clone(), SpellId::new(spells.len() as u16));
        spells.push((owner, ability_index));
    }
    (errors.len() == before).then_some((spells, keys))
}

/// Checks that `class` can pay for `ability` (its own or an included one):
/// `None` costs nothing, any other `resource` is one of the class's, and the
/// cost fits within its maximum.
fn check_cost(
    class: Option<&ClassData>,
    ability: &AbilityData,
    at: &str,
    errors: &mut Vec<String>,
) {
    if ability.resource == "None" {
        if ability.resource_cost != 0 {
            errors.push(format!(
                "{at}: `resource_cost` must be 0 with `resource = \"None\"`"
            ));
        }
        return;
    }
    // A shared ability (ADR 0104) belongs to every class: it costs nothing.
    let Some(class) = class else {
        errors.push(format!(
            "{at}: a shared ability costs nothing: `resource = \"None\"`"
        ));
        return;
    };
    match class
        .resources
        .iter()
        .find(|resource| resource.id == ability.resource)
    {
        None => errors.push(format!(
            "{at}: `resource` `{}` is not a resource of class `{}`",
            ability.resource, class.id
        )),
        Some(resource) => check_range(
            ability.resource_cost,
            1,
            resource.max,
            at,
            "resource_cost",
            errors,
        ),
    }
}

/// Checks a class's `attack` (ADR 0125, the user's decision 2026-12-13):
/// required on a playable class; exactly one of `weapon = true` and
/// `spell`; a class with a weapon attacks with it, a class without one
/// with a spell of its kit that is cast at an enemy unit.
fn check_attack(
    class: &ClassData,
    kit: &[SpellId],
    keys: &BTreeMap<String, SpellId>,
    target_of: impl Fn(SpellId) -> TargetType,
    at: &str,
    errors: &mut Vec<String>,
) {
    let Some(attack) = &class.attack else {
        if class.playable {
            errors.push(format!(
                "{at}: a playable class needs `attack` (`{{ weapon = true }}` with a weapon, else `{{ spell = \"...\" }}`, ADR 0125)"
            ));
        }
        return;
    };
    let armed = class.auto_attack.weapon != Weapon::None;
    match (attack.weapon, attack.spell.as_deref()) {
        (true, Some(_)) | (false, None) => errors.push(format!(
            "{at}: `attack` takes exactly one of `weapon = true` and `spell`"
        )),
        (true, None) if !armed => errors.push(format!(
            "{at}: `attack.weapon`: the class has no weapon (`auto_attack.weapon = \"none\"`)"
        )),
        (true, None) => {}
        (false, Some(_)) if armed => errors.push(format!(
            "{at}: `attack.spell`: a class with a weapon attacks with it (`attack = {{ weapon = true }}`, ADR 0125)"
        )),
        (false, Some(id)) => match keys.get(id) {
            None => errors.push(format!(
                "{at}: `attack.spell` names `{id}`, which no class file defines"
            )),
            Some(spell) if !kit.contains(spell) => errors.push(format!(
                "{at}: `attack.spell` names `{id}`, which is not in the class's kit"
            )),
            Some(&spell) if target_of(spell) != TargetType::Enemy => errors.push(format!(
                "{at}: `attack.spell` names `{id}`, which does not target an enemy (`target_type = \"Enemy\"`)"
            )),
            Some(_) => {}
        },
    }
    if let Some(icon) = attack.icon_id.as_deref() {
        if !attack.weapon {
            errors.push(format!(
                "{at}: `attack.icon_id` only goes with `weapon = true` (a basic spell's icon is its own)"
            ));
        } else if !is_icon_id(icon) {
            errors.push(format!(
                "{at}: `attack.icon_id` `{icon}` must be lowercase letters and digits in words joined by single hyphens, starting with a letter, at most {MAX_ICON_ID_CHARS} characters"
            ));
        }
    }
}

impl ClassData {
    /// Whether an included class's `ability` joins this class's kit: every
    /// one without `include_tags`, else those carrying one of them.
    pub fn takes_included(&self, ability: &AbilityData) -> bool {
        self.include_tags.is_empty()
            || ability
                .tags
                .iter()
                .any(|tag| self.include_tags.contains(tag))
    }

    /// Whether the included classes' passives are this class's too (not
    /// with `include_tags`).
    pub fn takes_included_passives(&self) -> bool {
        self.include_tags.is_empty()
    }
}

/// Builds every class's kit (ADR 0095): the abilities of the classes it
/// `includes`, in order (only those carrying one of its `include_tags`,
/// when it names some), then its own, then for a playable class the shared
/// abilities (ADR 0104). An included class must be another
/// class of the data that includes nobody itself, named once, and the
/// including class must be able to pay for its abilities. A playable class
/// says what its attack input does ([`check_attack`]), and the default
/// class ([`Class::DEFAULT`]) must be defined, playable and attack with a
/// spell.
fn build_kits(
    classes: &[(&str, ClassData)],
    shared: &[AbilityData],
    spells: &[(Option<usize>, usize)],
    keys: &BTreeMap<String, SpellId>,
    class_paths: &str,
    errors: &mut Vec<String>,
) -> Vec<Vec<SpellId>> {
    let position = |id: &str| classes.iter().position(|(_, class)| class.id == id);
    let def = |spell: &SpellId| match spells[spell.index()] {
        (Some(owner), index) => &classes[owner].1.abilities[index],
        (None, index) => &shared[index],
    };
    let owned_by = |owner: Option<usize>| {
        spells
            .iter()
            .enumerate()
            .filter(move |(_, (by, _))| *by == owner)
            .map(|(spell, _)| SpellId::new(spell as u16))
    };
    let mut kits = Vec::with_capacity(classes.len());
    for (path, class) in classes {
        let at = format!("{path}: class `{}`", class.id);
        let mut kit = Vec::new();
        for (index, included) in class.includes.iter().enumerate() {
            if class.includes[..index].contains(included) {
                errors.push(format!("{at}: `includes` names `{included}` twice"));
                continue;
            }
            if *included == class.id {
                errors.push(format!("{at}: `includes` names the class itself"));
                continue;
            }
            let Some(other) = position(included) else {
                errors.push(format!(
                    "{at}: `includes` names `{included}`, which no class file defines"
                ));
                continue;
            };
            let (other_path, other_class) = &classes[other];
            if !other_class.includes.is_empty() {
                errors.push(format!(
                    "{at}: `includes` names `{included}`, which includes other classes itself ({other_path})"
                ));
                continue;
            }
            for ability in other_class
                .abilities
                .iter()
                .filter(|ability| class.takes_included(ability))
            {
                let at = format!("{at}: included ability `{}`", ability.id);
                check_cost(Some(class), ability, &at, errors);
            }
            kit.extend(owned_by(Some(other)).filter(|spell| class.takes_included(def(spell))));
        }
        for (index, tag) in class.include_tags.iter().enumerate() {
            if class.includes.is_empty() {
                errors.push(format!("{at}: `include_tags` without `includes`"));
                break;
            }
            if class.include_tags[..index].contains(tag) {
                errors.push(format!("{at}: `include_tags` names `{tag}` twice"));
                continue;
            }
            let carried = class.includes.iter().any(|id| {
                classes.iter().any(|(_, other)| {
                    other.id == *id
                        && other
                            .abilities
                            .iter()
                            .any(|ability| ability.tags.contains(tag))
                })
            });
            if !carried {
                errors.push(format!(
                    "{at}: `include_tags` names `{tag}`, which no included ability carries"
                ));
            }
        }
        if let Some(own) = position(&class.id) {
            kit.extend(owned_by(Some(own)));
        }
        // Every playable class has the shared abilities, last (ADR 0104).
        if class.playable {
            kit.extend(owned_by(None));
        }
        // Each lingering ability holds at most one marker or zone per
        // fighter (ADR 0102), so this bounds a fighter's areas. A test
        // fixture may hold more (ADR 0111): past the bound its fighter's
        // oldest area gives way to a new one.
        let lingering = kit.iter().filter(|spell| def(spell).lingers()).count();
        if lingering > crate::zones::MAX_FIGHTER_AREAS && !class.fixture {
            errors.push(format!(
                "{at}: the kit has {lingering} telegraphed or zone abilities counting `includes`, more than {}",
                crate::zones::MAX_FIGHTER_AREAS
            ));
        }
        // At most one team zone a kit (TEMPLATE.md).
        let team_zones = kit.iter().filter(|spell| def(spell).team_zone()).count();
        if team_zones > 1 {
            errors.push(format!(
                "{at}: the kit has {team_zones} team zones (allies inside take less damage) counting `includes`, more than 1"
            ));
        }
        // A test fixture holds the mechanic fixtures (ADR 0104).
        let (most, why) = if class.fixture {
            (MAX_FIXTURE_KIT_ABILITIES, "a test fixture's limit")
        } else {
            (MAX_KIT_ABILITIES, "TEMPLATE.md's category maxima")
        };
        if kit.len() > most {
            errors.push(format!(
                "{at}: the kit has {} abilities counting `includes` and shared abilities, more than {most} ({why})",
                kit.len()
            ));
        }
        check_attack(
            class,
            &kit,
            keys,
            |spell| def(&spell).target_type,
            &at,
            errors,
        );
        kits.push(kit);
    }
    let default = Class::DEFAULT.id();
    match classes.iter().find(|(_, class)| class.id == default) {
        None => errors.push(format!(
            "{class_paths}: no class file defines class `{default}`, which a seat given no class plays"
        )),
        Some((path, class)) if !class.playable => errors.push(format!(
            "{path}: class `{default}`: the default class must be playable"
        )),
        // The default class's basic spell is the rules' shorthand attack
        // (`SpellId::attack`, ADR 0125).
        Some((path, class))
            if class
                .attack
                .as_ref()
                .is_some_and(|attack| attack.spell.is_none()) =>
        {
            errors.push(format!(
                "{path}: class `{default}`: the default class attacks with a spell (`attack = {{ spell = \"...\" }}`)"
            ))
        }
        Some((path, class)) if class.fixture => errors.push(format!(
            "{path}: class `{default}`: the default class cannot be a test fixture"
        )),
        Some(_) => {}
    }
    // Players and bots who choose nothing play this one (slice 4.1). A
    // data set without its file (a loader test's) seats no players.
    let player = Class::PLAYER_DEFAULT.id();
    match classes.iter().find(|(_, class)| class.id == player) {
        None => {}
        Some((path, class)) if !class.playable || class.fixture || class.custom_only => {
            errors.push(format!(
                "{path}: class `{player}`: the player default class must be offered (playable, not `fixture`, not `custom_only`)"
            ))
        }
        Some(_) => {}
    }
    kits
}

/// Whether `id` is a valid icon id (ADR 0120): 1 to [`MAX_ICON_ID_CHARS`]
/// lowercase ASCII letters and digits in words joined by single hyphens,
/// starting with a letter, so it names a file on every system.
pub fn is_icon_id(id: &str) -> bool {
    id.len() <= MAX_ICON_ID_CHARS
        && id.starts_with(|c: char| c.is_ascii_lowercase())
        && id.split('-').all(|word| {
            !word.is_empty()
                && word
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
}

/// Whether `id` is a valid spell visual id (ADR 0122): an icon id's form
/// ([`is_icon_id`]), at most [`MAX_VFX_ID_CHARS`].
pub fn is_vfx_id(id: &str) -> bool {
    id.len() <= MAX_VFX_ID_CHARS && is_icon_id(id)
}

/// Checks the icon ids of the data (ADR 0120): an ability's, a passive's,
/// a weapon attack's and a class emblem's, each well formed and one
/// thing's alone, and present on every ability and passive of a playable
/// roster class and every shared ability, which players see on their bars
/// and in the class guide. The test classes' abilities and passives may go
/// without (a text symbol stands in); an emblem is optional.
fn validate_icons(
    classes: &[(&str, ClassData)],
    (combat_path, shared): (&str, &[AbilityData]),
    errors: &mut Vec<String>,
) {
    // Every icon the data names (ADR 0120): where it is, the field that
    // names it, its id and whether it is required. Abilities, passives and
    // emblems are checked here; a weapon attack's icon is checked for its
    // form with the attack (`check_attack`) and only joins the uniqueness
    // check here.
    struct Named<'a> {
        at: String,
        field: &'static str,
        icon: Option<&'a str>,
        required: bool,
    }
    let mut named: Vec<Named<'_>> = Vec::new();
    for (path, class) in classes {
        let required = class.playable && Class::from_id(&class.id).is_some_and(Class::on_roster);
        for ability in &class.abilities {
            named.push(Named {
                at: format!("{path}: class `{}` ability `{}`", class.id, ability.id),
                field: "icon_id",
                icon: ability.icon_id.as_deref(),
                // A passive's hidden ability (`passive = true`) may name
                // none: it shows its passive's icon.
                required: required && !ability.passive,
            });
        }
        for passive in &class.passives {
            named.push(Named {
                at: format!("{path}: class `{}` passive `{}`", class.id, passive.id),
                field: "icon_id",
                icon: passive.icon_id.as_deref(),
                required,
            });
        }
        if let Some(attack) = &class.attack
            && attack.weapon
            && let Some(icon) = attack.icon_id.as_deref()
            && is_icon_id(icon)
        {
            named.push(Named {
                at: format!("{path}: class `{}` weapon attack", class.id),
                field: "attack.icon_id",
                icon: Some(icon),
                required: false,
            });
        }
        named.push(Named {
            at: format!("{path}: class `{}` emblem", class.id),
            field: "emblem",
            icon: class.emblem.as_deref(),
            required: false,
        });
    }
    for ability in shared {
        named.push(Named {
            at: format!("{combat_path}: shared ability `{}`", ability.id),
            field: "icon_id",
            icon: ability.icon_id.as_deref(),
            required: true,
        });
    }
    let mut seen: BTreeMap<&str, String> = BTreeMap::new();
    for Named {
        at,
        field,
        icon,
        required,
    } in named
    {
        let Some(icon) = icon else {
            if required {
                errors.push(format!(
                    "{at}: `{field}` is missing (every ability and passive of a playable roster class, and every shared ability, names its painted icon)"
                ));
            }
            continue;
        };
        if !is_icon_id(icon) {
            errors.push(format!(
                "{at}: `{field}` `{icon}` must be lowercase letters and digits in words joined by single hyphens, starting with a letter, at most {MAX_ICON_ID_CHARS} characters"
            ));
            continue;
        }
        if let Some(other) = seen.get(icon) {
            errors.push(format!(
                "{at}: `{field}` `{icon}` is already the icon of {other}"
            ));
            continue;
        }
        seen.insert(icon, at);
    }
    // A toggle's icon (ADR 0146) is one the data already paints: no new
    // art enters the icon pipeline through it.
    let abilities = classes
        .iter()
        .flat_map(|(path, class)| class.abilities.iter().map(move |ability| (*path, ability)))
        .chain(shared.iter().map(|ability| (combat_path, ability)));
    for (path, ability) in abilities {
        if let Some(icon) = ability.toggle.as_ref().and_then(|t| t.icon_id.as_deref())
            && is_icon_id(icon)
            && !seen.contains_key(icon)
        {
            errors.push(format!(
                "{path}: ability `{}`: `toggle.icon_id` `{icon}` is not an icon the data paints",
                ability.id
            ));
        }
    }
}

/// Checks one ability of `class`, or a shared ability (`None`, ADR 0104);
/// `at` names it in errors.
fn validate_ability(
    class: Option<&ClassData>,
    ability: &AbilityData,
    rules: Option<&CombatRules>,
    at: &str,
    errors: &mut Vec<String>,
) {
    let at = at.to_owned();
    if ability.name.trim().is_empty() {
        errors.push(format!("{at}: `name` is empty"));
    }
    // Its tooltip template (ADR 0121): every placeholder known and filled
    // by this ability's data.
    if let Some(template) = &ability.tooltip {
        for error in crate::tooltip::check(template, ability, class) {
            errors.push(format!("{at}: `tooltip`: {error}"));
        }
    }
    // Its spell visual (ADR 0122): a registry key in the icon id's form;
    // the client checks that its registry has it.
    if let Some(vfx) = ability.vfx_id.as_deref()
        && !is_vfx_id(vfx)
    {
        errors.push(format!(
            "{at}: `vfx_id` `{vfx}` must be lowercase letters and digits in words joined by single hyphens, starting with a letter, at most {MAX_VFX_ID_CHARS} characters"
        ));
    }
    check_cost(class, ability, &at, errors);
    check_time(ability.cast_time_ms, false, &at, "cast_time_ms", errors);
    check_time(ability.cooldown_ms, false, &at, "cooldown_ms", errors);
    match (ability.gcd, ability.gcd_ms) {
        (Gcd::Custom, Some(ms)) => {
            check_time(ms, true, &at, "gcd_ms", errors);
            if let Some(base) = rules.map(|rules| rules.gcd_ms)
                && ms > base.saturating_mul(2)
            {
                errors.push(format!(
                    "{at}: `gcd_ms` {ms} ms is more than twice the global cooldown ({base} ms)"
                ));
            }
        }
        (Gcd::Custom, None) => errors.push(format!("{at}: `gcd = \"Custom\"` needs `gcd_ms`")),
        (_, Some(_)) => errors.push(format!("{at}: `gcd_ms` is only for `gcd = \"Custom\"`")),
        _ => {}
    }
    // Out of combat an ability with a combat cooldown may be free (ADR
    // 0112: Draw the Veil).
    if ability.gcd == Gcd::Off
        && ability.cooldown_ms == 0
        && ability.cast_time_ms == 0
        && !ability.passive
        && ability.combat_cooldown_ms.is_none()
    {
        errors.push(format!(
            "{at}: `cooldown_ms` is 0 on an instant off the global cooldown, so it could fire every tick"
        ));
    }
    // Stealth rules of the ability itself (ADR 0112).
    if let Some(ms) = ability.combat_cooldown_ms {
        check_time(ms, true, &at, "combat_cooldown_ms", errors);
        if ability.cast_time_ms > 0 {
            errors.push(format!(
                "{at}: `combat_cooldown_ms` is for an instant ability"
            ));
        }
    }
    if ability.instant_in_stealth && ability.cast_time_ms == 0 {
        errors.push(format!(
            "{at}: `instant_in_stealth` is for a timed ability (`cast_time_ms` above 0)"
        ));
    }
    if (ability.keeps_stealth
        || ability.instant_in_stealth
        || ability.combat_cooldown_ms.is_some()
        || ability.toggle.is_some())
        && ability.passive
    {
        errors.push(format!("{at}: a passive ability has no stealth rules"));
    }
    // A toggle (ADR 0146): an instant `Self` stealth with a plain cooldown.
    if let Some(toggle) = &ability.toggle {
        check_time(toggle.after_ms, false, &at, "toggle.after_ms", errors);
        check_time(toggle.cooldown_ms, true, &at, "toggle.cooldown_ms", errors);
        let stealth = ability
            .effects
            .iter()
            .any(|effect| matches!(effect, EffectData::Stealth { .. }));
        if !stealth || ability.target_type != TargetType::SelfTarget {
            errors.push(format!(
                "{at}: `toggle` is for a `Self` ability with a `Stealth` effect"
            ));
        }
        if ability.cast_time_ms > 0 || ability.charges.is_some() || ability.channel.is_some() {
            errors.push(format!(
                "{at}: `toggle` is for an instant ability without charges"
            ));
        }
        if let Some(icon) = toggle.icon_id.as_deref()
            && !is_icon_id(icon)
        {
            errors.push(format!(
                "{at}: `toggle.icon_id` `{icon}` must be lowercase letters and digits in words joined by single hyphens, starting with a letter, at most {MAX_ICON_ID_CHARS} characters"
            ));
        }
    }
    // What does not stop it (ADR 0104), each named once; the type itself
    // admits only what stops casts.
    for (index, hindrance) in ability.usable_while.iter().enumerate() {
        if ability.usable_while[..index].contains(hindrance) {
            errors.push(format!("{at}: `usable_while` names `{hindrance:?}` twice"));
        }
    }
    // Its school (ADR 0107): one of the rules' list, or "None". Only an
    // ability with a school can be locked out, so only one names `Lockout`.
    if ability.school == NO_SCHOOL {
        if ability.usable_while.contains(&Hindrance::Lockout) {
            errors.push(format!(
                "{at}: `usable_while` names `Lockout` on an ability with no school, which no lockout stops"
            ));
        }
    } else if let Some(rules) = rules
        && !rules
            .schools
            .iter()
            .any(|school| school.id == ability.school)
    {
        let known: Vec<_> = rules
            .schools
            .iter()
            .map(|school| school.id.as_str())
            .collect();
        errors.push(format!(
            "{at}: `school` `{}` is not a school of combat.toml (one of {}, or \"{NO_SCHOOL}\")",
            ability.school,
            known.join(", ")
        ));
    }
    // A `Self` ability with an `Always` relay reaches its companion within
    // its range (ADR 0111: Trade Ground's 40 m).
    let companion_range = ability
        .relay
        .as_ref()
        .is_some_and(|relay| relay.mode == RelayMode::Always);
    if ability.target_type == TargetType::SelfTarget {
        if ability.range_mm != 0 && !companion_range {
            errors.push(format!("{at}: `range_mm` must be 0 for a `Self` ability"));
        }
    } else {
        check_range(ability.range_mm, 1, MAX_RANGE_MM, &at, "range_mm", errors);
    }
    if ability.must_face && ability.target_type != TargetType::Enemy {
        errors.push(format!("{at}: `must_face` needs an `Enemy` target"));
    }
    if ability.min_range_mm != 0 {
        if ability.target_type == TargetType::SelfTarget {
            errors.push(format!("{at}: `min_range_mm` needs a target or a point"));
        } else if ability.min_range_mm >= ability.range_mm {
            errors.push(format!(
                "{at}: `min_range_mm` is {}, must be below `range_mm` ({})",
                ability.min_range_mm, ability.range_mm
            ));
        }
    }
    let leaves = ability.leaves().len();
    let zone = ability
        .area
        .as_ref()
        .is_some_and(|area| area.zone.is_some());
    if ability.effects.is_empty() && !zone {
        errors.push(format!("{at}: `effects` is empty"));
    } else if leaves > crate::auras::MAX_SPELL_EFFECTS {
        errors.push(format!(
            "{at}: `effects` lists {leaves}, at most {} are allowed (a `Conditional` counts the effects of its branches, and a zone's rules count theirs)",
            crate::auras::MAX_SPELL_EFFECTS
        ));
    }
    for (index, condition) in ability.conditions.iter().enumerate() {
        let at = format!("{at} condition {}", index + 1);
        validate_condition(condition, &at, 1, errors);
        // A ground cast has no unit target for a cast gate to read
        // (ADR 0101); its area's filters read each unit instead.
        if ability.target_type == TargetType::Ground && reads_target(condition) {
            errors.push(format!(
                "{at}: a `Ground` ability has no target to test; test the units with `area.filters`"
            ));
        }
    }
    match &ability.area {
        Some(area) => validate_area(ability, area, rules, &at, errors),
        None if ability.target_type == TargetType::Ground => errors.push(format!(
            "{at}: a `Ground` ability needs an `area` with shape `AtPoint` (the units at the point it is cast at)"
        )),
        None => {}
    }
    validate_dispel_types(ability, rules, &at, errors);
    // One move of the caster (or of its target, for a teleport or a swap)
    // per ability (ADR 0106).
    if ability
        .effects
        .iter()
        .filter(|effect| {
            effect.moves_caster() || matches!(effect, EffectData::TeleportTarget { .. })
        })
        .count()
        > 1
    {
        errors.push(format!(
            "{at}: at most one `Charge`, `Leap`, `Dash`, `Teleport`, `TeleportTarget` or `Swap` per ability"
        ));
    }
    validate_resource_rules(class, ability, rules, &at, errors);
    validate_ability_rules(ability, &at, errors);
    validate_channel(class, ability, rules, &at, errors);
    validate_spread(ability, rules, &at, errors);
    let side = ability.area.as_ref().map(|area| area.affects);
    for (index, effect) in ability.effects.iter().enumerate() {
        let at = format!("{at} effect {}", index + 1);
        validate_effect(effect, ability, side, rules, &at, errors);
        // An ability's own gain (ADR 0108) is its caster's: a resource of
        // its class (a shield's and a dispel's triggers check theirs).
        if !matches!(
            effect,
            EffectData::Shield { .. } | EffectData::Cleanse { .. } | EffectData::Purge { .. }
        ) {
            for leaf in effect.leaves() {
                let EffectData::GainResource { resource, .. } = leaf else {
                    continue;
                };
                match class {
                    Some(class) if !class.resources.iter().any(|held| held.id == *resource) => {
                        errors.push(format!(
                            "{at}: `GainResource` `resource` `{resource}` is not a resource of class `{}`",
                            class.id
                        ));
                    }
                    Some(_) => {}
                    None => errors.push(format!(
                        "{at}: a shared ability has no class, so no resource to gain"
                    )),
                }
            }
        }
        if let EffectData::Shield {
            on_depleted,
            on_removed,
            ..
        } = effect
        {
            for (field, trigger) in [("on_depleted", on_depleted), ("on_removed", on_removed)] {
                if let Some(trigger) = trigger {
                    validate_trigger(
                        class,
                        ability,
                        trigger,
                        rules,
                        &format!("{at} `{field}`"),
                        errors,
                    );
                }
            }
        }
        if let EffectData::Proc { .. } = effect {
            validate_proc(ability, effect, rules, &at, errors);
        }
        // A shield sized by a proc's event sits in a proc (ADR 0114).
        if !matches!(effect, EffectData::Proc { .. })
            && effect.leaves().iter().any(|leaf| {
                matches!(
                    leaf,
                    EffectData::Shield {
                        scale: Some(ShieldScaleData::Trigger { .. }),
                        ..
                    }
                )
            })
        {
            errors.push(format!(
                "{at}: a shield with `scale.type = \"Trigger\"` belongs in a `Proc`"
            ));
        }
        // A cooldown change reaches its caster's own abilities: on a `Self`
        // ability (or in a proc).
        if effect
            .leaves()
            .iter()
            .any(|leaf| matches!(leaf, EffectData::ReduceCooldown { .. }))
            && !matches!(effect, EffectData::Proc { .. })
            && (ability.target_type != TargetType::SelfTarget || ability.area.is_some())
        {
            errors.push(format!(
                "{at}: a `ReduceCooldown` is on a `Self` ability without an area, or in a `Proc`"
            ));
        }
        if let EffectData::Cleanse { on_each, .. } | EffectData::Purge { on_each, .. } = effect {
            let purge = matches!(effect, EffectData::Purge { .. });
            for (index, trigger) in on_each.iter().enumerate() {
                let at = format!("{at} `on_each` {}", index + 1);
                if purge && trigger.to == Recipient::Bearer {
                    errors.push(format!(
                        "{at}: a purge's `on_each` goes to its `Caster` (the bearer is an enemy)"
                    ));
                }
                validate_each(class, ability, trigger, rules, &at, errors);
            }
        }
        if let EffectData::Conditional {
            condition,
            then,
            otherwise,
        } = effect
        {
            match condition {
                ConditionData::Empowered => {}
                // The unit the cast names (ADR 0115, amended for Twilight
                // Reel): an area's main target, on an ability cast at a
                // unit whose effects act as it lands.
                ConditionData::IsCastTarget => {
                    if matches!(
                        ability.target_type,
                        TargetType::SelfTarget | TargetType::Ground
                    ) || ability.lingers()
                        || ability.channel.is_some()
                    {
                        errors.push(format!(
                            "{at} `condition`: `IsCastTarget` needs an ability cast at a unit, acting as it lands (no telegraph, zone or channel)"
                        ));
                    }
                }
                _ => validate_condition(condition, &format!("{at} `condition`"), 1, errors),
            }
            if then.is_empty() {
                errors.push(format!("{at}: `then` is empty"));
            }
            for (branch, effects) in [("then", then), ("else", otherwise)] {
                for (index, inner) in effects.iter().enumerate() {
                    let at = format!("{at} `{branch}` effect {}", index + 1);
                    match inner {
                        EffectData::Conditional { .. } => errors.push(format!(
                            "{at}: a `Conditional` cannot hold another; combine the conditions with `All` or `Any`"
                        )),
                        EffectData::Interrupt { .. } => errors.push(format!(
                            "{at}: an `Interrupt` cannot be conditional"
                        )),
                        EffectData::Shield { .. } => errors.push(format!(
                            "{at}: a `Shield` cannot be conditional"
                        )),
                        EffectData::Immunity { .. }
                        | EffectData::Parry { .. }
                        | EffectData::Stealth { .. }
                        | EffectData::Link { .. }
                        | EffectData::SwapHealth { .. } => errors.push(format!(
                            "{at}: an `Immunity`, `Parry`, `Stealth`, `Link` or `SwapHealth` cannot be conditional"
                        )),
                        EffectData::Cleanse { .. }
                        | EffectData::Purge { .. }
                        | EffectData::BreakShields => errors.push(format!(
                            "{at}: a `Cleanse`, `Purge` or `BreakShields` cannot be conditional"
                        )),
                        EffectData::Proc { .. } | EffectData::ModifyAbilities { .. } => errors
                            .push(format!(
                                "{at}: a `Proc` or `ModifyAbilities` cannot be conditional"
                            )),
                        inner if inner.moves() => errors.push(format!(
                            "{at}: a movement effect (ADR 0106) cannot be conditional"
                        )),
                        _ => validate_effect(inner, ability, side, rules, &at, errors),
                    }
                }
            }
        }
    }
}

/// Checks a finisher's crowd control steps (ADR 0108): only on a
/// finisher, at most [`MAX_SPENT_STEPS`], each spending more than the
/// last (above the finisher's minimum, within its resource) and adding
/// more time (at most [`MAX_RESOURCE_WAIT_MS`]).
fn validate_spent_steps(
    class: Option<&ClassData>,
    ability: &AbilityData,
    steps: &[SpentStep],
    at: &str,
    errors: &mut Vec<String>,
) {
    if steps.is_empty() {
        return;
    }
    let Some(spend) = &ability.spend_all else {
        errors.push(format!(
            "{at}: `per_spent_steps` needs a finisher (`spend_all`)"
        ));
        return;
    };
    if steps.len() > MAX_SPENT_STEPS {
        errors.push(format!(
            "{at}: `per_spent_steps` holds {} steps, more than {MAX_SPENT_STEPS}",
            steps.len()
        ));
    }
    let most = class
        .and_then(|class| {
            class
                .resources
                .iter()
                .find(|held| held.id == spend.resource)
        })
        .map_or(u32::MAX, |held| held.max);
    let mut last = (spend.min, 0);
    for step in steps {
        if step.at_least <= last.0 || step.at_least > most {
            errors.push(format!(
                "{at}: `per_spent_steps` `at_least` {} is not above {} and at most {most}",
                step.at_least, last.0
            ));
        }
        if step.add_ms <= last.1 {
            errors.push(format!(
                "{at}: `per_spent_steps` `add_ms` {} is not more than {}",
                step.add_ms, last.1
            ));
        }
        check_wait(step.add_ms, at, "per_spent_steps.add_ms", errors);
        last = (step.at_least, step.add_ms);
    }
}

/// Checks an ability's resource rules (ADR 0108) and its effects'
/// schools (ADR 0107): a health cost below the class's pool, a finisher's
/// spend, what `per_spent` needs, a passive ability's shape, and that a
/// school no interrupt locks is not named with `usable_while = ["Lockout"]`.
fn validate_resource_rules(
    class: Option<&ClassData>,
    ability: &AbilityData,
    rules: Option<&CombatRules>,
    at: &str,
    errors: &mut Vec<String>,
) {
    // Every interrupt is free and off the global cooldown, in every class
    // (the user's request of 2026-12-21).
    if ability
        .leaves()
        .iter()
        .any(|effect| matches!(effect, EffectData::Interrupt { .. }))
        && (ability.resource_cost > 0
            || ability.health_cost > 0
            || ability.spend_all.is_some()
            || ability.gcd != Gcd::Off)
    {
        errors.push(format!(
            "{at}: an interrupt costs nothing (no `resource_cost`, `health_cost` or \
             `spend_all`) and is off the global cooldown (`gcd = \"Off\"`)"
        ));
    }
    if ability.heals_caster && ability.health_cost == 0 {
        errors.push(format!(
            "{at}: `heals_caster` is for an ability with a `health_cost`"
        ));
    }
    if ability.health_cost > 0 {
        match class {
            Some(class) => check_range(
                ability.health_cost,
                1,
                class.health_pool.saturating_sub(1).max(1),
                at,
                "health_cost",
                errors,
            ),
            None => errors.push(format!(
                "{at}: a shared ability costs nothing: no `health_cost`"
            )),
        }
    }
    if let Some(spend) = &ability.spend_all {
        match class.and_then(|class| {
            class
                .resources
                .iter()
                .find(|held| held.id == spend.resource)
        }) {
            Some(held) => check_range(spend.min, 1, held.max, at, "spend_all.min", errors),
            None => errors.push(format!(
                "{at}: `spend_all.resource` `{}` is not a resource of its class",
                spend.resource
            )),
        }
        if spend.resource == ability.resource {
            errors.push(format!(
                "{at}: `spend_all` spends all of `{}`, so `resource` names another (or `None`)",
                spend.resource
            ));
        }
        if let Some(refund) = &spend.refund {
            match class.and_then(|class| {
                class
                    .resources
                    .iter()
                    .find(|held| held.id == refund.resource)
            }) {
                Some(held) => {
                    check_range(
                        refund.amount,
                        1,
                        held.max,
                        at,
                        "spend_all.refund.amount",
                        errors,
                    );
                }
                None => errors.push(format!(
                    "{at}: `spend_all.refund.resource` `{}` is not a resource of its class",
                    refund.resource
                )),
            }
            if refund.resource == spend.resource {
                errors.push(format!(
                    "{at}: `spend_all.refund` gives back `{}`, the resource it spends all of",
                    refund.resource
                ));
            }
            check_range(
                refund.per,
                1,
                u32::from(u16::MAX),
                at,
                "spend_all.refund.per",
                errors,
            );
        }
    }
    for leaf in ability.leaves() {
        let per_spent = leaf.per_spent();
        if per_spent > 0 && ability.spend_all.is_none() {
            errors.push(format!("{at}: `per_spent` needs a finisher (`spend_all`)"));
        }
        if per_spent > MAX_AMOUNT / 1_000 {
            errors.push(format!(
                "{at}: `per_spent` {per_spent} is more than {} per point",
                MAX_AMOUNT / 1_000
            ));
        }
        let zero = match *leaf {
            EffectData::Damage { amount, .. }
            | EffectData::Heal { amount, .. }
            | EffectData::DamageOverTime { amount, .. } => amount == 0,
            _ => false,
        };
        if zero && per_spent == 0 {
            errors.push(format!("{at}: `amount` is 0 without `per_spent`"));
        }
        validate_spent_steps(class, ability, leaf.spent_steps(), at, errors);
        if let Some(key) = leaf.own_school()
            && let Some(rules) = rules
            && !rules.schools.iter().any(|school| school.id == key)
        {
            errors.push(format!(
                "{at}: effect `school` `{key}` is not a school of combat.toml"
            ));
        }
    }
    if let Some(rules) = rules
        && ability.usable_while.contains(&Hindrance::Lockout)
        && rules
            .schools
            .iter()
            .any(|school| school.id == ability.school && !school.lockable)
    {
        errors.push(format!(
            "{at}: `usable_while` names `Lockout`, but no interrupt locks school `{}`",
            ability.school
        ));
    }
    if ability.passive {
        // A proc's own effects fire elsewhere (ADR 0114).
        let lasting = ability
            .effects
            .iter()
            .flat_map(|effect| match effect {
                EffectData::Proc { .. } => vec![effect],
                other => other.leaves(),
            })
            .all(|effect| {
                effect.lasts() && !effect.leaves_debuff()
                    || matches!(
                        effect,
                        EffectData::DamageOverTime { .. } | EffectData::Proc { .. }
                    )
            });
        if ability.target_type != TargetType::SelfTarget
            || ability.cast_time_ms != 0
            || ability.cooldown_ms != 0
            || ability.gcd != Gcd::Off
            || ability.resource != "None"
            || ability.health_cost != 0
            || ability.spend_all.is_some()
            || ability.area.is_some()
            || !ability.conditions.is_empty()
            || !lasting
        {
            errors.push(format!(
                "{at}: a `passive` ability is `Self`, instant, `gcd = \"Off\"`, free, without cooldown, area or conditions, and only leaves auras"
            ));
        }
    }
}

/// Checks an ability's area (ADR 0100): its shape's sizes, shapes that need
/// a target, a chain's side, the target cap against `area_caps` for what
/// the ability does, the cooldown of area damage, and its filters.
fn validate_area(
    ability: &AbilityData,
    area: &AreaData,
    rules: Option<&CombatRules>,
    at: &str,
    errors: &mut Vec<String>,
) {
    let at = format!("{at} `area`");
    // Which side an area picks is fixed in the data; a two-sided ability
    // (ADR 0106) is single target.
    if either_side(ability.target_type) {
        errors.push(format!(
            "{at}: an ability that targets an enemy or a friend has no area"
        ));
    }
    let size = |value: u32, field: &str, errors: &mut Vec<String>| {
        check_range(
            value,
            1,
            MAX_RANGE_MM,
            &at,
            &format!("shape.{field}"),
            errors,
        );
    };
    let needs_target = |what: &str, errors: &mut Vec<String>| {
        if ability.target_type == TargetType::SelfTarget {
            errors.push(format!(
                "{at}: {what} needs a target; a `Self` ability uses `AroundCaster` or `aim = \"Facing\"`"
            ));
        }
    };
    // A ground cast names a point, not a unit (ADR 0101): its area is the
    // circle at that point, and only it is placed there.
    let ground = ability.target_type == TargetType::Ground;
    match area.shape {
        ShapeData::AtPoint { radius_mm } => {
            size(radius_mm, "radius_mm", errors);
            if !ground {
                errors.push(format!(
                    "{at}: `AtPoint` is only for `target_type = \"Ground\"`"
                ));
            }
        }
        _ if ground => errors.push(format!(
            "{at}: a `Ground` ability's shape is `AtPoint` (around the point it is cast at)"
        )),
        ShapeData::AroundCaster { radius_mm } => size(radius_mm, "radius_mm", errors),
        ShapeData::AroundTarget { radius_mm } => {
            size(radius_mm, "radius_mm", errors);
            needs_target("`AroundTarget`", errors);
        }
        // Around the caster's summon nearest the target (ADR 0111): the
        // unit is checked with the units.
        ShapeData::AroundSummon { radius_mm, .. } => {
            size(radius_mm, "radius_mm", errors);
            needs_target("`AroundSummon`", errors);
        }
        // Around the anchors the ability finds (ADR 0117): checked with
        // the anchors.
        ShapeData::AroundAnchors { radius_mm } => size(radius_mm, "radius_mm", errors),
        ShapeData::Cone {
            radius_mm,
            angle_degrees,
            aim,
        } => {
            size(radius_mm, "radius_mm", errors);
            check_range(angle_degrees, 1, 180, &at, "shape.angle_degrees", errors);
            if aim == Aim::Target {
                needs_target("`aim = \"Target\"`", errors);
            }
        }
        ShapeData::Line {
            length_mm,
            width_mm,
            aim,
        } => {
            size(length_mm, "length_mm", errors);
            size(width_mm, "width_mm", errors);
            if aim == Aim::Target {
                needs_target("`aim = \"Target\"`", errors);
            }
        }
        ShapeData::Chain { jump_radius_mm } => {
            size(jump_radius_mm, "jump_radius_mm", errors);
            needs_target("`Chain`", errors);
            let side = if ability.target_type == TargetType::Enemy {
                Side::Enemies
            } else {
                Side::Allies
            };
            if ability.target_type != TargetType::SelfTarget && area.affects != side {
                errors.push(format!(
                    "{at}: a `Chain` starts at its target, so `affects` must be `{side:?}` for this target type"
                ));
            }
            if area.order != Order::Nearest {
                errors.push(format!(
                    "{at}: a `Chain` always jumps to the nearest unit; `order` must be `Nearest`"
                ));
            }
        }
    }
    // The global caps by what the ability does to the units it picks
    // (TEMPLATE.md "Area effects"): damage, crowd control (interrupts and
    // slows count; a slow reaches only enemies, `validate_effect`) and
    // healing; an area doing none of these is capped by the roster alone,
    // allies and enemies together for `Both`.
    let leaves = ability.leaves();
    let damages = leaves.iter().any(|effect| {
        matches!(
            effect,
            EffectData::Damage { .. } | EffectData::DamageOverTime { .. }
        )
    });
    let controls = leaves.iter().any(|effect| match effect {
        EffectData::ApplyCC { .. }
        | EffectData::Interrupt { .. }
        | EffectData::Knockback { .. }
        | EffectData::Pull { .. } => true,
        EffectData::MovementSpeed { percent, .. } => *percent < 0,
        _ => false,
    });
    let heals = leaves.iter().any(|effect| {
        matches!(
            effect,
            EffectData::Heal { .. } | EffectData::HealOverTime { .. } | EffectData::Shield { .. }
        )
    });
    let mut cap = (crate::arena::MAX_ROSTER as u32, "the roster size");
    if let Some(caps) = rules.map(|rules| &rules.area_caps) {
        for (applies, limit, field) in [
            (damages, caps.damage, "`area_caps.damage`"),
            (controls, caps.crowd_control, "`area_caps.crowd_control`"),
            (heals, caps.heal, "`area_caps.heal`"),
        ] {
            if applies && u32::from(limit) < cap.0 {
                cap = (u32::from(limit), field);
            }
        }
        if damages && area.max_targets > 1 && ability.cooldown_ms < caps.min_damage_cooldown_ms {
            errors.push(format!(
                "{at}: area damage needs `cooldown_ms` of at least {} (`area_caps.min_damage_cooldown_ms`: no spammable area damage), not {}",
                caps.min_damage_cooldown_ms, ability.cooldown_ms
            ));
        }
    }
    if area.max_targets == 0 || area.max_targets > cap.0 {
        errors.push(format!(
            "{at}: `max_targets` is {}, must be 1 to {} ({})",
            area.max_targets, cap.0, cap.1
        ));
    }
    for (index, filter) in area.filters.iter().enumerate() {
        let at = format!("{at} filter {}", index + 1);
        validate_filter(filter, &at, 1, errors);
        // The cast's target (ADR 0115): an ability cast at a unit, its
        // area acting as it lands.
        if names_cast_target(filter) {
            if matches!(
                ability.target_type,
                TargetType::SelfTarget | TargetType::Ground
            ) {
                errors.push(format!(
                    "{at}: `IsCastTarget` needs an ability cast at a unit, not `{:?}`",
                    ability.target_type
                ));
            }
            if ability.lingers() {
                errors.push(format!(
                    "{at}: `IsCastTarget` is not for a telegraph or zone"
                ));
            }
        }
    }
    validate_lingering(ability, area, rules, &at, errors);
}

/// Longest telegraph delay (ADR 0102): long enough for any warning, short
/// enough that a marker is about what happens next.
pub const MAX_DELAY_MS: u32 = 10_000;
/// Longest ground zone (ADR 0102).
pub const MAX_ZONE_MS: u32 = 60_000;

/// Checks an area's telegraph and zone (ADR 0102): whole-tick times within
/// their limits, a warning inside the delay, shapes with a fixed place (no
/// chain; a zone is a circle), and each zone rule's trigger, side and
/// effects.
fn validate_lingering(
    ability: &AbilityData,
    area: &AreaData,
    rules: Option<&CombatRules>,
    at: &str,
    errors: &mut Vec<String>,
) {
    use crate::zones::Trigger;
    if area.delay_ms > 0 {
        check_time(area.delay_ms, true, at, "delay_ms", errors);
        check_range(area.delay_ms, 1, MAX_DELAY_MS, at, "delay_ms", errors);
    }
    if area.warn_ms > 0 {
        check_time(area.warn_ms, true, at, "warn_ms", errors);
        if area.warn_ms > area.delay_ms {
            errors.push(format!(
                "{at}: `warn_ms` {} is longer than `delay_ms` {} (the warning is the end of the delay)",
                area.warn_ms, area.delay_ms
            ));
        }
    }
    let lingers = area.delay_ms > 0 || area.zone.is_some();
    if lingers && matches!(area.shape, ShapeData::Chain { .. }) {
        errors.push(format!(
            "{at}: a `Chain` has no fixed place, so it cannot be telegraphed or leave a zone"
        ));
    }
    let Some(zone) = &area.zone else {
        return;
    };
    let at = format!("{at} `zone`");
    check_time(zone.duration_ms, true, &at, "duration_ms", errors);
    check_range(zone.duration_ms, 1, MAX_ZONE_MS, &at, "duration_ms", errors);
    if !matches!(
        area.shape,
        ShapeData::AroundCaster { .. }
            | ShapeData::AroundTarget { .. }
            | ShapeData::AtPoint { .. }
            | ShapeData::AroundSummon { .. }
    ) {
        errors.push(format!(
            "{at}: a zone is a circle: its area's shape must be `AroundCaster`, `AroundTarget`, `AtPoint` or `AroundSummon`"
        ));
    }
    let ticks = zone.rules.iter().any(|rule| rule.when == Trigger::Tick);
    if ticks {
        check_time(zone.interval_ms, true, &at, "interval_ms", errors);
        if zone.interval_ms > 0 && !zone.duration_ms.is_multiple_of(zone.interval_ms) {
            errors.push(format!(
                "{at}: `duration_ms` {} is not a whole number of `interval_ms` {}",
                zone.duration_ms, zone.interval_ms
            ));
        }
    } else if zone.interval_ms != 0 {
        errors.push(format!(
            "{at}: `interval_ms` is only for a zone with a `Tick` rule"
        ));
    }
    if zone.rules.is_empty() {
        errors.push(format!("{at}: `rules` is empty"));
    }
    if zone.per_side && area.affects != Side::Both {
        errors.push(format!(
            "{at}: `per_side` caps allies and enemies apart, so it needs `affects = \"Both\"`"
        ));
    }
    for (index, rule) in zone.rules.iter().enumerate() {
        let at = format!("{at} rule {}", index + 1);
        let side = match rule.affects {
            None => area.affects,
            Some(side) if side == area.affects || area.affects == Side::Both => side,
            Some(side) => {
                errors.push(format!(
                    "{at}: `affects` `{side:?}` is outside the area's `{:?}`",
                    area.affects
                ));
                side
            }
        };
        if rule.linger && rule.when != Trigger::Inside {
            errors.push(format!("{at}: `linger` is only for an `Inside` rule"));
        }
        if rule.on_anchor {
            if rule.when != Trigger::Inside || rule.linger {
                errors.push(format!(
                    "{at}: `on_anchor` is only for an `Inside` rule that does not linger"
                ));
            }
            let centred_on_unit = match &area.shape {
                ShapeData::AroundSummon { .. } => true,
                ShapeData::AroundCaster { .. } => ability.relay.is_some(),
                _ => false,
            };
            if !centred_on_unit {
                errors.push(format!(
                    "{at}: `on_anchor` needs a zone centred on a unit: an `AroundSummon` shape, or `AroundCaster` with a `relay`"
                ));
            }
        }
        if rule.effects.is_empty() {
            errors.push(format!("{at}: `effects` is empty"));
        }
        for (index, effect) in rule.effects.iter().enumerate() {
            let at = format!("{at} effect {}", index + 1);
            match effect {
                EffectData::Conditional { .. }
                | EffectData::Interrupt { .. }
                | EffectData::Shield { .. }
                | EffectData::GainResource { .. }
                | EffectData::Immunity { .. }
                | EffectData::Parry { .. }
                | EffectData::Stealth { .. }
                | EffectData::Link { .. }
                | EffectData::SwapHealth { .. }
                | EffectData::Cleanse { .. }
                | EffectData::Purge { .. }
                | EffectData::BreakShields
                | EffectData::Charge { .. }
                | EffectData::Leap { .. }
                | EffectData::Dash { .. }
                | EffectData::Teleport { .. }
                | EffectData::TeleportTarget { .. }
                | EffectData::Swap { .. }
                | EffectData::ConsumeAura { .. } => {
                    errors.push(format!(
                        "{at}: a zone rule holds plain effects (no `Conditional`, `Interrupt`, `Shield`, `GainResource`, `Immunity`, `Parry`, `Cleanse`, `Purge`, `BreakShields`, `ConsumeAura`, or a move of the caster or teleport; `Knockback` and `Pull` are allowed)"
                    ));
                    continue;
                }
                EffectData::MovementSpeed { .. }
                | EffectData::DamageDone { .. }
                | EffectData::DamageTaken { .. }
                | EffectData::HealingDone { .. }
                | EffectData::HealingTaken { .. } => {}
                _ if rule.when == Trigger::Inside => errors.push(format!(
                    "{at}: an `Inside` rule holds auras that modify (`MovementSpeed`, `DamageDone`, `DamageTaken`, `HealingDone`, `HealingTaken`); apply other effects on `Enter`, `FirstEnter` or `Tick`"
                )),
                _ => {}
            }
            validate_effect(effect, ability, Some(side), rules, &at, errors);
        }
    }
}

/// Deepest level of a condition: `Any` and `All` nest at most three levels
/// deep, with plain conditions at the fourth.
const MAX_CONDITION_DEPTH: usize = 4;

/// Checks one condition's own values (its ability ids are checked in
/// [`validate_references`]).
/// [`validate_condition`] for an area's filter, where `IsCastTarget` may
/// stand (ADR 0115).
fn validate_filter(condition: &ConditionData, at: &str, depth: usize, errors: &mut Vec<String>) {
    match condition {
        ConditionData::IsCastTarget => {}
        ConditionData::Any { conditions } | ConditionData::All { conditions }
            if depth < MAX_CONDITION_DEPTH && !conditions.is_empty() =>
        {
            for (index, inner) in conditions.iter().enumerate() {
                validate_filter(inner, &format!("{at}.{}", index + 1), depth + 1, errors);
            }
        }
        _ => validate_condition(condition, at, depth, errors),
    }
}

/// Whether a condition names the cast's target (ADR 0115), in any part of
/// an `Any` or `All`.
pub(crate) fn names_cast_target(condition: &ConditionData) -> bool {
    match condition {
        ConditionData::Any { conditions } | ConditionData::All { conditions } => {
            conditions.iter().any(names_cast_target)
        }
        ConditionData::IsCastTarget => true,
        _ => false,
    }
}

fn validate_condition(condition: &ConditionData, at: &str, depth: usize, errors: &mut Vec<String>) {
    match condition {
        ConditionData::TargetHealthAbove { percent }
        | ConditionData::TargetHealthBelow { percent } => {
            check_range(*percent, 1, 99, at, "percent", errors)
        }
        ConditionData::Any { conditions } | ConditionData::All { conditions } => {
            if conditions.is_empty() {
                errors.push(format!("{at}: `conditions` is empty"));
            }
            if depth >= MAX_CONDITION_DEPTH {
                errors.push(format!(
                    "{at}: `Any` and `All` nest more than {} levels deep",
                    MAX_CONDITION_DEPTH - 1
                ));
                return;
            }
            for (index, inner) in conditions.iter().enumerate() {
                validate_condition(inner, &format!("{at}.{}", index + 1), depth + 1, errors);
            }
        }
        ConditionData::CasterSummons {
            at_least, at_most, ..
        } => {
            check_range(*at_least, 0, MAX_UNIT_CAP, at, "at_least", errors);
            match at_most {
                Some(most) => check_range(*most, *at_least, MAX_UNIT_CAP, at, "at_most", errors),
                None if *at_least == 0 => errors.push(format!(
                    "{at}: `CasterSummons` needs `at_least` or `at_most`"
                )),
                None => {}
            }
        }
        ConditionData::SummonWithin { within_mm, .. } => {
            check_range(*within_mm, 1, MAX_RANGE_MM, at, "within_mm", errors)
        }
        // Only as a `Conditional`'s own condition, where the ability being
        // resolved is known (`validate_ability`, ADR 0114).
        ConditionData::Empowered => errors.push(format!(
            "{at}: `Empowered` is only a `Conditional`'s own condition"
        )),
        ConditionData::IsCastTarget => errors.push(format!(
            "{at}: `IsCastTarget` is only in an area's `filters`"
        )),
        ConditionData::TargetHasAura { .. }
        | ConditionData::TargetLacksAura { .. }
        | ConditionData::CasterHasAura { .. }
        | ConditionData::TargetStunned
        | ConditionData::TargetLostControl
        | ConditionData::TargetSlowedOrRooted
        | ConditionData::CasterStealthed
        | ConditionData::CasterBehind => {}
    }
}

/// Whether a condition reads where units stand and face (ADR 0112:
/// `CasterBehind`), which a cast gate does not see.
fn reads_places(condition: &ConditionData) -> bool {
    match condition {
        ConditionData::Any { conditions } | ConditionData::All { conditions } => {
            conditions.iter().any(reads_places)
        }
        ConditionData::CasterBehind => true,
        _ => false,
    }
}

/// Every unit id a condition names (ADR 0110).
fn condition_units<'a>(condition: &'a ConditionData, out: &mut Vec<&'a String>) {
    match condition {
        ConditionData::CasterSummons { unit, .. } | ConditionData::SummonWithin { unit, .. } => {
            out.push(unit)
        }
        ConditionData::Any { conditions } | ConditionData::All { conditions } => {
            for inner in conditions {
                condition_units(inner, out);
            }
        }
        _ => {}
    }
}

/// Whether a condition tests the spell's target (any part of an `Any` or
/// `All`), which a `Ground` cast does not have (ADR 0101).
fn reads_target(condition: &ConditionData) -> bool {
    match condition {
        ConditionData::Any { conditions } | ConditionData::All { conditions } => {
            conditions.iter().any(reads_target)
        }
        ConditionData::CasterHasAura { .. }
        | ConditionData::CasterSummons { .. }
        | ConditionData::CasterStealthed
        | ConditionData::Empowered => false,
        ConditionData::SummonWithin { .. }
        | ConditionData::CasterBehind
        | ConditionData::TargetHealthAbove { .. }
        | ConditionData::TargetHealthBelow { .. }
        | ConditionData::TargetHasAura { .. }
        | ConditionData::TargetLacksAura { .. }
        | ConditionData::TargetStunned
        | ConditionData::TargetLostControl
        | ConditionData::TargetSlowedOrRooted
        | ConditionData::IsCastTarget => true,
    }
}

/// Every ability id a condition names.
fn condition_abilities<'a>(condition: &'a ConditionData, out: &mut Vec<&'a String>) {
    match condition {
        ConditionData::TargetHasAura { ability, .. }
        | ConditionData::TargetLacksAura { ability, .. }
        | ConditionData::CasterHasAura { ability } => out.push(ability),
        ConditionData::Any { conditions } | ConditionData::All { conditions } => {
            for inner in conditions {
                condition_abilities(inner, out);
            }
        }
        _ => {}
    }
}

/// Where each spell index's ability is defined, by class (`None` shared)
/// and position, as the data's checks see it.
type SpellSources<'a> = (
    &'a [AbilityData],
    &'a [(Option<usize>, usize)],
    &'a BTreeMap<String, SpellId>,
);

/// Checks every class file's anchor kinds and what abilities do with them
/// (ADR 0117): each kind's numbers and the abilities raising its cap, each
/// `OpenAnchor` (once per ability, among its own effects, a point only for
/// a `Ground` ability, a target only for one cast at a unit), each
/// `anchor` rule (a known kind, an instant ability, `Target` only for one
/// cast at a unit, `All` only for an area around the anchors), and each
/// teleport to an anchor or area around anchors (only with a rule).
fn validate_anchors(
    classes: &[(&str, ClassData)],
    (shared, spells, keys): SpellSources<'_>,
    errors: &mut Vec<String>,
) {
    use crate::anchors::{
        AnchorAt, AnchorFrom, AnchorPick, MAX_ANCHOR_LIFETIME_MS, MAX_FIGHTER_ANCHORS,
    };
    let ability_of = |id: &str| {
        keys.get(id).map(|spell| match spells[spell.index()] {
            (Some(class), ability) => &classes[class].1.abilities[ability],
            (None, ability) => &shared[ability],
        })
    };
    let most = MAX_FIGHTER_ANCHORS as u32;
    let mut ids: Vec<&str> = Vec::new();
    for (path, class) in classes {
        for anchor in &class.anchors {
            let at = format!("{path}: class `{}` anchor `{}`", class.id, anchor.id);
            let named = |text: &str| {
                !text.is_empty()
                    && text
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
            };
            if !named(&anchor.id) {
                errors.push(format!(
                    "{at}: `id` must be lowercase letters, digits and `_`"
                ));
            }
            if ids.contains(&anchor.id.as_str()) {
                errors.push(format!("{at}: `id` is used by another anchor"));
            }
            ids.push(&anchor.id);
            if anchor.name.trim().is_empty() {
                errors.push(format!("{at}: `name` is empty"));
            }
            if !named(&anchor.model) {
                errors.push(format!(
                    "{at}: `model` must be lowercase letters, digits and `_`"
                ));
            }
            check_time(anchor.lifetime_ms, true, &at, "lifetime_ms", errors);
            check_range(
                anchor.lifetime_ms,
                1,
                MAX_ANCHOR_LIFETIME_MS,
                &at,
                "lifetime_ms",
                errors,
            );
            check_range(anchor.cap, 1, most, &at, "cap", errors);
            let raised = anchor
                .cap_raised_by
                .iter()
                .fold(anchor.cap, |sum, raise| sum.saturating_add(raise.add));
            if raised > most {
                errors.push(format!(
                    "{at}: `cap` with every `cap_raised_by` is {raised}, more than {most} (`MAX_FIGHTER_ANCHORS`)"
                ));
            }
            for raise in &anchor.cap_raised_by {
                check_range(raise.add, 1, most, &at, "cap_raised_by.add", errors);
                match ability_of(&raise.ability) {
                    None => errors.push(format!(
                        "{at}: `cap_raised_by` names `{}`, which no class file defines",
                        raise.ability
                    )),
                    Some(ability) if !ability.leaves_aura() => errors.push(format!(
                        "{at}: `cap_raised_by` names `{}`, which leaves no aura",
                        raise.ability
                    )),
                    Some(_) => {}
                }
            }
        }
    }
    let known = |id: &str| {
        classes
            .iter()
            .any(|(_, class)| class.anchors.iter().any(|anchor| anchor.id == id))
    };
    let abilities = classes
        .iter()
        .flat_map(|(path, class)| {
            class.abilities.iter().map(move |ability| {
                (
                    format!("{path}: class `{}` ability `{}`", class.id, ability.id),
                    ability,
                )
            })
        })
        .chain(
            shared
                .iter()
                .map(|ability| (format!("shared ability `{}`", ability.id), ability)),
        );
    for (at, ability) in abilities {
        let leaves = ability.leaves();
        let opens = |effect: &EffectData| matches!(effect, EffectData::OpenAnchor { .. });
        let nested = leaves.iter().filter(|effect| opens(effect)).count();
        let own = ability
            .effects
            .iter()
            .filter(|effect| opens(effect))
            .count();
        if nested > own {
            errors.push(format!(
                "{at}: an `OpenAnchor` is one of the ability's own `effects` (not in a branch, trigger, zone or channel)"
            ));
        }
        if own > 1 {
            errors.push(format!("{at}: at most one `OpenAnchor` per ability"));
        }
        for effect in &leaves {
            if let EffectData::OpenAnchor { anchor, at: place } = effect {
                if !known(anchor) {
                    errors.push(format!(
                        "{at}: `OpenAnchor` names `{anchor}`, which no class file's `[[anchors]]` defines"
                    ));
                }
                match place {
                    AnchorAt::Point if ability.target_type != TargetType::Ground => errors.push(
                        format!("{at}: an `OpenAnchor` at the `Point` is for a `Ground` ability"),
                    ),
                    AnchorAt::Target if !targets_unit(ability.target_type) => errors.push(format!(
                        "{at}: an `OpenAnchor` at the `Target` is for an ability cast at a unit"
                    )),
                    _ => {}
                }
            }
        }
        let to_anchor = leaves.iter().any(|effect| {
            matches!(
                effect,
                EffectData::Teleport {
                    to: crate::forced::TeleportTo::Anchor,
                    ..
                } | EffectData::TeleportTarget {
                    to: crate::forced::TargetTo::Anchor,
                    ..
                }
            )
        });
        let around = ability
            .area
            .as_ref()
            .is_some_and(|area| matches!(area.shape, ShapeData::AroundAnchors { .. }));
        let Some(rule) = &ability.anchor else {
            if to_anchor || around {
                errors.push(format!(
                    "{at}: a teleport to an anchor or an area `AroundAnchors` needs an `anchor` rule"
                ));
            }
            continue;
        };
        let at = format!("{at} `anchor`");
        if !known(&rule.kind) {
            errors.push(format!(
                "{at}: `kind` `{}` is no class file's `[[anchors]]`",
                rule.kind
            ));
        }
        check_range(rule.within_mm, 0, MAX_RANGE_MM, &at, "within_mm", errors);
        if ability.cast_time_ms != 0 || ability.channel.is_some() || ability.passive {
            errors.push(format!(
                "{at}: an ability using anchors is an instant cast (it finds them as it is cast)"
            ));
        }
        if rule.from == AnchorFrom::Target && !targets_unit(ability.target_type) {
            errors.push(format!(
                "{at}: `from = \"Target\"` is for an ability cast at a unit"
            ));
        }
        if rule.pick == AnchorPick::All && !around {
            errors.push(format!(
                "{at}: `pick = \"All\"` is for an area `AroundAnchors` (a teleport lands on one)"
            ));
        }
        if !to_anchor && !around {
            errors.push(format!(
                "{at}: the ability uses no anchor: a `Teleport` or `TeleportTarget` `to = \"Anchor\"`, or an area `AroundAnchors`"
            ));
        }
        if let Some(area) = &ability.area
            && around
        {
            if area.delay_ms > 0 && !rule.consume {
                errors.push(format!(
                    "{at}: anchors that flare (an area `AroundAnchors` with a `delay_ms`) close as it acts: `consume = true`"
                ));
            }
            if area.zone.is_some() {
                errors.push(format!("{at}: an area `AroundAnchors` leaves no zone"));
            }
            if area.order != Order::Nearest {
                errors.push(format!(
                    "{at}: an area `AroundAnchors` takes the units nearest an anchor first: `order` must be `Nearest`"
                ));
            }
        }
    }
}

/// Checks every class file's units and what abilities do with them (ADR
/// 0110): each unit's numbers and the ability ids and school it names, and
/// each `Summon`, `CommandSummons` and `summons` use's unit and shape.
fn validate_units(
    classes: &[(&str, ClassData)],
    (shared, spells, keys): SpellSources<'_>,
    rules: Option<&CombatRules>,
    errors: &mut Vec<String>,
) {
    let ability_of = |id: &str| {
        keys.get(id).map(|spell| match spells[spell.index()] {
            (Some(class), ability) => &classes[class].1.abilities[ability],
            (None, ability) => &shared[ability],
        })
    };
    let mut ids: Vec<&str> = Vec::new();
    for (path, class) in classes {
        for unit in &class.units {
            let at = format!("{path}: class `{}` unit `{}`", class.id, unit.id);
            if unit.id.is_empty()
                || !unit
                    .id
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
            {
                errors.push(format!(
                    "{at}: `id` must be lowercase letters, digits and `_`"
                ));
            }
            if ids.contains(&unit.id.as_str()) {
                errors.push(format!("{at}: `id` is used by another unit"));
            }
            ids.push(&unit.id);
            if unit.name.trim().is_empty() {
                errors.push(format!("{at}: `name` is empty"));
            }
            if unit.model.is_empty()
                || !unit
                    .model
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
            {
                errors.push(format!(
                    "{at}: `model` must be lowercase letters, digits and `_`"
                ));
            }
            check_range(unit.health_percent, 1, 100, &at, "health_percent", errors);
            if let Some(rules) = rules {
                let limits = &rules.modifier_limits;
                if !(limits.min_damage_percent..=limits.max_damage_percent)
                    .contains(&unit.damage_taken_percent)
                {
                    errors.push(format!(
                        "{at}: `damage_taken_percent` {} is outside `modifier_limits` ({} to {})",
                        unit.damage_taken_percent,
                        limits.min_damage_percent,
                        limits.max_damage_percent
                    ));
                }
                let school = &unit.school;
                if school != NO_SCHOOL && !rules.schools.iter().any(|known| &known.id == school) {
                    errors.push(format!(
                        "{at}: `school` `{school}` is not one of `combat.toml`'s schools"
                    ));
                }
            }
            check_range(unit.speed_percent, 1, 300, &at, "speed_percent", errors);
            // A companion lasts until it is killed, one per owner, and
            // regrows (ADR 0111).
            if let Some(companion) = &unit.companion {
                if unit.lifetime_ms != 0 || unit.cap != 1 || !unit.cap_raised_by.is_empty() {
                    errors.push(format!(
                        "{at}: a `companion` has no lifetime (`lifetime_ms = 0`), a `cap` of 1 and no `cap_raised_by`"
                    ));
                }
                if unit.untargetable || unit.mirror.is_some() {
                    errors.push(format!(
                        "{at}: a `companion` is neither `untargetable` nor a `mirror`"
                    ));
                }
                check_time(
                    companion.regrow_ms,
                    true,
                    &at,
                    "companion.regrow_ms",
                    errors,
                );
                check_range(
                    companion.regrow_ms,
                    1,
                    MAX_TIME_MS,
                    &at,
                    "companion.regrow_ms",
                    errors,
                );
                if let Some(rules) = rules {
                    let limits = &rules.modifier_limits;
                    if !(limits.min_damage_percent..=limits.max_damage_percent)
                        .contains(&companion.area_taken_percent)
                    {
                        errors.push(format!(
                            "{at}: `companion.area_taken_percent` {} is outside `modifier_limits`",
                            companion.area_taken_percent
                        ));
                    }
                }
            } else {
                check_time(unit.lifetime_ms, true, &at, "lifetime_ms", errors);
            }
            if let Some(mirror) = &unit.mirror {
                check_range(mirror.percent, 1, 100, &at, "mirror.percent", errors);
                if mirror.abilities.is_empty() {
                    errors.push(format!("{at}: a `mirror` names the abilities it repeats"));
                }
                for id in &mirror.abilities {
                    match ability_of(id) {
                        None => errors.push(format!(
                            "{at}: `mirror.abilities` names `{id}`, which no class file defines"
                        )),
                        Some(ability)
                            if !ability
                                .leaves()
                                .iter()
                                .any(|effect| matches!(effect, EffectData::Damage { .. })) =>
                        {
                            errors.push(format!(
                                "{at}: `mirror.abilities` names `{id}`, which deals no direct damage"
                            ))
                        }
                        Some(_) => {}
                    }
                }
            }
            // A guard's share (ADR 0113); a mirror guards nobody.
            if let Some(guard) = unit.guard {
                check_range(guard.percent, 1, 100, &at, "guard.percent", errors);
                check_range(
                    guard.range_mm,
                    1,
                    MAX_RANGE_MM,
                    &at,
                    "guard.range_mm",
                    errors,
                );
                if unit.mirror.is_some() || unit.untargetable {
                    errors.push(format!(
                        "{at}: an untargetable unit or a mirror takes no `guard` share"
                    ));
                }
            }
            check_range(unit.cap, 1, MAX_UNIT_CAP, &at, "cap", errors);
            let raised = unit
                .cap_raised_by
                .iter()
                .fold(unit.cap, |sum, raise| sum.saturating_add(raise.add));
            if raised > MAX_UNIT_CAP {
                errors.push(format!(
                    "{at}: `cap` with every `cap_raised_by` is {raised}, more than {MAX_UNIT_CAP}"
                ));
            }
            for raise in &unit.cap_raised_by {
                check_range(raise.add, 1, MAX_UNIT_CAP, &at, "cap_raised_by.add", errors);
                match ability_of(&raise.ability) {
                    None => errors.push(format!(
                        "{at}: `cap_raised_by` names `{}`, which no class file defines",
                        raise.ability
                    )),
                    Some(ability) if !ability.leaves_aura() => errors.push(format!(
                        "{at}: `cap_raised_by` names `{}`, which leaves no aura",
                        raise.ability
                    )),
                    Some(_) => {}
                }
            }
            check_range(unit.leash_mm, 1, MAX_RANGE_MM, &at, "leash_mm", errors);
            check_range(unit.follow_mm, 0, unit.leash_mm, &at, "follow_mm", errors);
            let attack = &unit.attack;
            check_range(
                attack.reach_mm,
                1,
                MAX_RANGE_MM,
                &at,
                "attack.reach_mm",
                errors,
            );
            check_time(attack.swing_ms, true, &at, "attack.swing_ms", errors);
            check_range(attack.damage, 1, MAX_AMOUNT, &at, "attack.damage", errors);
        }
    }
    let known = |id: &str| {
        classes
            .iter()
            .any(|(_, class)| class.units.iter().any(|u| u.id == id))
    };
    let units_by_id = |id: &str| {
        classes
            .iter()
            .flat_map(|(_, class)| &class.units)
            .find(|unit| unit.id == id)
    };
    // A `Companion` passive names a companion, one per class (ADR 0111).
    for (path, class) in classes {
        let named: Vec<&String> = class
            .passives
            .iter()
            .flat_map(|passive| &passive.effects)
            .filter_map(|effect| match effect {
                PassiveEffectData::Companion { unit } => Some(unit),
                _ => None,
            })
            .collect();
        let at = format!("{path}: class `{}`", class.id);
        if named.len() > 1 {
            errors.push(format!("{at}: at most one `Companion` passive"));
        }
        for unit in named {
            match units_by_id(unit) {
                None => errors.push(format!(
                    "{at}: `Companion` names unit `{unit}`, which no class file defines"
                )),
                Some(def) if def.companion.is_none() => errors.push(format!(
                    "{at}: `Companion` names `{unit}`, which is not a `companion`"
                )),
                Some(_) => {}
            }
        }
    }
    let every = classes
        .iter()
        .flat_map(|(path, class)| {
            class.abilities.iter().map(move |ability| {
                (
                    format!("{path}: class `{}` ability `{}`", class.id, ability.id),
                    Some(class),
                    ability,
                )
            })
        })
        .chain(
            shared
                .iter()
                .map(|ability| (format!("shared ability `{}`", ability.id), None, ability)),
        );
    for (at, class, ability) in every {
        let unit_named = |id: &str, field: &str, errors: &mut Vec<String>| {
            if !known(id) {
                errors.push(format!(
                    "{at}: `{field}` names unit `{id}`, which no class file defines"
                ));
            }
        };
        // A relay goes through a companion (ADR 0111).
        if let Some(relay) = &ability.relay {
            match units_by_id(&relay.unit) {
                None => unit_named(&relay.unit, "relay.unit", errors),
                Some(unit) if unit.companion.is_none() => errors.push(format!(
                    "{at}: `relay.unit` `{}` is not a `companion`",
                    relay.unit
                )),
                Some(_) => {}
            }
            match relay.mode {
                RelayMode::Always => {
                    if relay.range_mm != 0 {
                        errors.push(format!(
                            "{at}: `relay.range_mm` is for `mode = \"Fallback\"`; an `Always` relay reaches the ability's `range_mm` from the companion"
                        ));
                    }
                }
                RelayMode::Fallback => {
                    if targets_unit(ability.target_type) {
                        check_range(
                            relay.range_mm,
                            1,
                            ability.range_mm.max(1),
                            &at,
                            "relay.range_mm",
                            errors,
                        );
                    } else if relay.range_mm != 0 {
                        errors.push(format!(
                            "{at}: `relay.range_mm` is for an ability with a unit target"
                        ));
                    }
                }
            }
            if ability.target_type == TargetType::Ground {
                errors.push(format!("{at}: a `Ground` ability is not relayed"));
            }
        }
        if let Some(AreaData {
            shape: ShapeData::AroundSummon { unit, .. },
            ..
        }) = &ability.area
        {
            unit_named(unit, "area.shape.unit", errors);
            if ability.cast_time_ms > 0 {
                errors.push(format!(
                    "{at}: an area around a summon picks it as it is cast: the ability is instant"
                ));
            }
        }
        if let Some(uses) = &ability.summons {
            unit_named(&uses.unit, "summons.unit", errors);
            check_range(
                uses.at_least,
                0,
                MAX_UNIT_CAP,
                &at,
                "summons.at_least",
                errors,
            );
            check_range(
                uses.consume,
                0,
                MAX_UNIT_CAP,
                &at,
                "summons.consume",
                errors,
            );
            if uses.consume > 0 && uses.consume_all {
                errors.push(format!(
                    "{at}: `summons` takes `consume` or `consume_all`, not both"
                ));
            }
            if uses.at_least == 0 && uses.consume == 0 && !uses.consume_all && !uses.share {
                errors.push(format!(
                    "{at}: `summons` needs `at_least`, `consume`, `consume_all` or `share`"
                ));
            }
            if uses.share
                && (ability.target_type != TargetType::SelfTarget || ability.area.is_some())
            {
                errors.push(format!(
                    "{at}: `summons.share` shares effects on the caster: only on a `Self` ability without an area"
                ));
            }
            if ability.passive {
                errors.push(format!("{at}: a passive ability uses no summons"));
            }
            // Its summons are counted and spent as it is cast.
            if ability.cast_time_ms > 0 {
                errors.push(format!("{at}: an ability that uses summons is instant"));
            }
        }
        // Summon conditions read the roster, which a cast gate does not
        // see; a `Conditional` and an area's filters do.
        let mut gated = Vec::new();
        for condition in &ability.conditions {
            condition_units(condition, &mut gated);
        }
        if !gated.is_empty() {
            errors.push(format!(
                "{at}: `CasterSummons` and `SummonWithin` are not cast gates: test them in a `Conditional` effect or an area's `filters`"
            ));
        }
        if ability.conditions.iter().any(reads_places) {
            errors.push(format!(
                "{at}: `CasterBehind` is not a cast gate: test it in a `Conditional` effect"
            ));
        }
        let mut named = Vec::new();
        for condition in ability.area.iter().flat_map(|area| &area.filters) {
            condition_units(condition, &mut named);
        }
        for effect in &ability.effects {
            if let EffectData::Conditional { condition, .. } = effect {
                condition_units(condition, &mut named);
            }
        }
        for id in named.into_iter().chain(gated) {
            unit_named(id, "unit", errors);
        }
        // A proc's summon kinds (ADR 0114).
        for effect in &ability.effects {
            if let EffectData::Proc { units, .. } = effect {
                for id in units {
                    unit_named(id, "units", errors);
                }
            }
        }
        for (index, effect) in ability.leaves().into_iter().enumerate() {
            let at = format!("{at} effect {}", index + 1);
            match effect {
                EffectData::Summon {
                    unit,
                    count,
                    at: place,
                    cost,
                    min_total,
                } => {
                    unit_named(unit, "unit", errors);
                    check_range(*count, 1, MAX_UNIT_CAP, &at, "count", errors);
                    if let Some(cost) = cost {
                        match class.and_then(|class| {
                            class.resources.iter().find(|held| held.id == cost.resource)
                        }) {
                            Some(held) => {
                                check_range(cost.amount, 1, held.max, &at, "cost.amount", errors)
                            }
                            None => errors.push(format!(
                                "{at}: `cost.resource` `{}` is not a resource of its class",
                                cost.resource
                            )),
                        }
                    }
                    if *min_total > 0 {
                        check_range(*min_total, 1, MAX_UNIT_CAP, &at, "min_total", errors);
                        if *place != SummonAt::Target || ability.area.is_none() {
                            errors.push(format!(
                                "{at}: `min_total` counts the units an area picks: only with `at = \"Target\"` and an `area`"
                            ));
                        }
                    }
                    let fits = match place {
                        SummonAt::Caster => true,
                        SummonAt::Target => {
                            ability.area.is_some() || targets_unit(ability.target_type)
                        }
                        SummonAt::Point => ability.target_type == TargetType::Ground,
                    };
                    if !fits {
                        errors.push(format!(
                            "{at}: a `Summon` `at = \"{place:?}\"` needs a unit target or an area (`Target`) or a `Ground` ability (`Point`)"
                        ));
                    }
                    if ability
                        .area
                        .as_ref()
                        .is_some_and(|area| area.zone.is_some())
                        || ability.area.as_ref().is_some_and(|area| area.delay_ms > 0)
                    {
                        errors.push(format!(
                            "{at}: a `Summon` resolves as the cast lands: not in a telegraph or zone"
                        ));
                    }
                }
                EffectData::CommandSummons {
                    unit,
                    order,
                    duration_ms,
                    swing_percent,
                    max,
                    within_mm,
                    mark,
                } => {
                    unit_named(unit, "unit", errors);
                    if *mark && (*order != OrderKind::Guard || *duration_ms == 0) {
                        errors.push(format!(
                            "{at}: a `CommandSummons` `mark` is a timed `Guard` order's: `order = \"Guard\"` with a positive `duration_ms`"
                        ));
                    }
                    let fits = match order {
                        OrderKind::Attack | OrderKind::Hold => {
                            ability.target_type == TargetType::Enemy
                        }
                        OrderKind::Guard => matches!(
                            ability.target_type,
                            TargetType::Friendly | TargetType::FriendlyNotSelf
                        ),
                        OrderKind::ByTarget => ability.target_type == TargetType::EnemyOrFriendly,
                    } && ability.area.is_none();
                    if !fits {
                        errors.push(format!(
                            "{at}: a `CommandSummons` `{order:?}` names its unit target without an area (`Attack` and `Hold`: `Enemy`; `Guard`: `Friendly` or `FriendlyNotSelf`; `ByTarget`: `EnemyOrFriendly`)"
                        ));
                    }
                    // Only a companion's order may last until replaced
                    // (ADR 0111).
                    let companion = units_by_id(unit).is_some_and(|def| def.companion.is_some());
                    if *duration_ms == 0 {
                        if !companion {
                            errors.push(format!(
                                "{at}: only a companion's order lasts until replaced: `duration_ms` must be positive"
                            ));
                        }
                    } else {
                        check_time(*duration_ms, true, &at, "duration_ms", errors);
                    }
                    if *order == OrderKind::ByTarget && !companion {
                        errors.push(format!(
                            "{at}: `ByTarget` orders a companion (Harry, Guard or Heel)"
                        ));
                    }
                    if let Some(within) = within_mm {
                        check_range(*within, 1, MAX_RANGE_MM, &at, "within_mm", errors);
                    }
                    check_range(*swing_percent, 0, 300, &at, "swing_percent", errors);
                    if let Some(max) = max {
                        check_range(*max, 1, MAX_UNIT_CAP, &at, "max", errors);
                    }
                }
                _ => {}
            }
        }
    }
}

/// Checks the ability ids that conditions, count scaling and passives name
/// (ADR 0098): each is defined, a named aura is one its ability leaves, and
/// a passive's ability is in its class's kit. Also checks the passives'
/// own values, ids and the one-`GlobalCooldown` rule.
fn validate_references(
    classes: &[(&str, ClassData)],
    (combat_path, shared): (&str, &[AbilityData]),
    spells: &[(Option<usize>, usize)],
    keys: &BTreeMap<String, SpellId>,
    kits: &[Vec<SpellId>],
    rules: Option<&CombatRules>,
    errors: &mut Vec<String>,
) {
    let ability_of = |id: &str| {
        keys.get(id).map(|spell| match spells[spell.index()] {
            (Some(class), ability) => &classes[class].1.abilities[ability],
            (None, ability) => &shared[ability],
        })
    };
    let aura = |id: &String, at: &str, field: &str, errors: &mut Vec<String>| match ability_of(id) {
        None => errors.push(format!(
            "{at}: `{field}` names `{id}`, which no class file defines"
        )),
        Some(ability) if !ability.leaves_aura() => errors.push(format!(
            "{at}: `{field}` names `{id}`, which leaves no aura"
        )),
        Some(_) => {}
    };
    let every = classes
        .iter()
        .flat_map(|(path, class)| {
            class.abilities.iter().map(move |ability| {
                (
                    format!("{path}: class `{}` ability `{}`", class.id, ability.id),
                    ability,
                )
            })
        })
        .chain(shared.iter().map(|ability| {
            (
                format!("{combat_path}: shared ability `{}`", ability.id),
                ability,
            )
        }));
    {
        for (at, ability) in every {
            let mut named = Vec::new();
            for condition in ability
                .conditions
                .iter()
                .chain(ability.area.iter().flat_map(|area| &area.filters))
            {
                condition_abilities(condition, &mut named);
            }
            for effect in &ability.effects {
                if let EffectData::Conditional { condition, .. } = effect {
                    condition_abilities(condition, &mut named);
                }
            }
            for effect in ability.leaves() {
                if let EffectData::RefreshAura { ability } = effect {
                    named.push(ability);
                }
            }
            for id in named {
                aura(id, &at, "ability", errors);
            }
            // A damage modifier's exempt ability exists.
            for effect in ability.leaves() {
                if let EffectData::DamageDone {
                    except_ability: Some(id),
                    ..
                } = effect
                    && ability_of(id).is_none()
                {
                    errors.push(format!(
                        "{at}: `except_ability` names `{id}`, which no class file defines"
                    ));
                }
            }
            // What a consume takes deals damage over time (ADR 0116).
            for effect in ability.leaves() {
                if let EffectData::ConsumeAura { ability: id, .. } = effect {
                    match ability_of(id) {
                        None => errors.push(format!(
                            "{at}: `ability` names `{id}`, which no class file defines"
                        )),
                        Some(other)
                            if !other
                                .leaves()
                                .iter()
                                .any(|leaf| matches!(leaf, EffectData::DamageOverTime { .. })) =>
                        {
                            errors.push(format!(
                                "{at}: `ConsumeAura` names `{id}`, which deals no damage over time"
                            ));
                        }
                        Some(_) => {}
                    }
                }
            }
            // Another ability's aura (ADR 0118): in a zone rule (Fume
            // Flask) or among the ability's own effects, a `Conditional`'s
            // branches included (amended for Hollow Rend giving Gloomscar),
            // never in a channel's completion, a proc or a trigger; a plain
            // lasting effect of it (damage or healing over time, a slow or
            // a modifier; not a finisher's), harmful only toward enemies
            // and helpful only toward friends.
            let is_apply = |effect: &&EffectData| matches!(effect, EffectData::ApplyAura { .. });
            let own: Vec<&EffectData> = ability
                .effects
                .iter()
                .flat_map(|effect| match effect {
                    EffectData::Conditional {
                        then, otherwise, ..
                    } => then.iter().chain(otherwise).collect::<Vec<_>>(),
                    other => vec![other],
                })
                .filter(is_apply)
                .collect();
            if ability
                .effects
                .iter()
                .chain(ability.completion_effects())
                .flat_map(EffectData::leaves)
                .filter(is_apply)
                .count()
                > own.len()
            {
                errors.push(format!(
                    "{at}: `ApplyAura` lands only from the ability's own effects or a ground zone's rule"
                ));
            }
            if !own.is_empty() && ability.area.is_none() && either_side(ability.target_type) {
                errors.push(format!(
                    "{at}: `ApplyAura` is not for an ability that targets an enemy or a friend"
                ));
            }
            let own_enemies = match &ability.area {
                Some(area) => area.affects == Side::Enemies,
                None => ability.target_type == TargetType::Enemy,
            };
            let given = ability
                .area
                .iter()
                .flat_map(|area| area.zone.iter().map(move |zone| (area, zone)))
                .flat_map(|(area, zone)| {
                    zone.rules.iter().flat_map(move |rule| {
                        let enemies = rule.affects.unwrap_or(area.affects) == Side::Enemies;
                        rule.effects.iter().map(move |effect| (effect, enemies))
                    })
                })
                .chain(own.iter().map(|effect| (*effect, own_enemies)));
            for (effect, at_enemies) in given {
                let EffectData::ApplyAura {
                    ability: ref id,
                    effect: index,
                } = *effect
                else {
                    continue;
                };
                let Some(other) = ability_of(id) else {
                    errors.push(format!(
                        "{at}: `ApplyAura` names `{id}`, which no class file defines"
                    ));
                    continue;
                };
                let leaves = other.leaves();
                match leaves.get(usize::from(index)).copied() {
                    Some(
                        leaf @ (EffectData::DamageOverTime { .. }
                        | EffectData::HealOverTime { .. }
                        | EffectData::MovementSpeed { .. }
                        | EffectData::DamageDone { .. }
                        | EffectData::DamageTaken { .. }
                        | EffectData::HealingDone { .. }
                        | EffectData::HealingTaken { .. }),
                    ) if leaf.per_spent() == 0 => {
                        if leaf.leaves_debuff() != at_enemies {
                            errors.push(format!(
                                "{at}: `ApplyAura` gives `{id}` effect {index}, which {}",
                                if leaf.leaves_debuff() {
                                    "harms: it reaches enemies only"
                                } else {
                                    "helps: it reaches friends only"
                                }
                            ));
                        }
                    }
                    _ => errors.push(format!(
                        "{at}: `ApplyAura` names `{id}` effect {index}, which is no damage or healing over time, slow or modifier of it (counted from 0 among its effects)"
                    )),
                }
            }
            // The abilities ADR 0114's rules name: any class's (or a shared
            // one), and for `while_aura`, `unless_aura` and `free_at_aura`
            // one that leaves an aura.
            let exists = |id: &String, field: &str, errors: &mut Vec<String>| {
                if !keys.contains_key(id.as_str()) {
                    errors.push(format!(
                        "{at}: `{field}` names `{id}`, which no class file defines"
                    ));
                }
            };
            for effect in ability.leaves() {
                match effect {
                    EffectData::Proc {
                        abilities,
                        while_aura,
                        unless_aura,
                        ..
                    } => {
                        for id in abilities {
                            exists(id, "abilities", errors);
                        }
                        for id in while_aura.iter().chain(unless_aura) {
                            aura(id, &at, "while_aura", errors);
                        }
                    }
                    EffectData::ModifyAbilities {
                        abilities,
                        tags,
                        cooldown_ms,
                        spread,
                        ..
                    } => {
                        for id in abilities {
                            exists(id, "abilities", errors);
                        }
                        let mut every = classes
                            .iter()
                            .flat_map(|(_, class)| &class.abilities)
                            .chain(shared);
                        // One that only turns on `Empowered` branches
                        // names an ability with one (ADR 0114, M56:
                        // Roar of the Stands and Vaulting Strike).
                        if (!abilities.is_empty() || !tags.is_empty())
                            && !modifies_directly(effect)
                            && !ability_empowers(ability)
                            && !every.clone().any(|other| {
                                ability_empowers(other)
                                    && (abilities.contains(&other.id)
                                        || other.tags.iter().any(|tag| tags.contains(tag)))
                            })
                        {
                            errors.push(format!(
                                "{at}: a `ModifyAbilities` changes nothing: give `instant`, `amount_percent`, `cost_percent`, `cooldown_ms`, `splash`, `pay_health_in` or `spread`, or name abilities with an `Empowered` condition"
                            ));
                        }
                        // A spread change names a spreading ability (ADR
                        // 0116).
                        if spread.is_some()
                            && !every.clone().any(|other| {
                                other.spread.is_some()
                                    && (abilities.contains(&other.id)
                                        || other.tags.iter().any(|tag| tags.contains(tag)))
                            })
                        {
                            errors.push(format!(
                                "{at}: `spread` changes abilities that spread: name one with `spread`"
                            ));
                        }
                        for tag in tags {
                            if !every.clone().any(|other| other.tags.contains(tag)) {
                                errors.push(format!(
                                    "{at}: `tags` names `{tag}`, which no ability carries"
                                ));
                            }
                        }
                        // A cooldown change leaves abilities with charges
                        // alone (their charges recharge by their own
                        // cooldown): naming one is an error.
                        if cooldown_ms.is_some()
                            && let Some(charged) = every.find(|other| {
                                other.charges.is_some_and(|charges| charges > 0)
                                    && (abilities.contains(&other.id)
                                        || other.tags.iter().any(|tag| tags.contains(tag)))
                            })
                        {
                            errors.push(format!(
                                "{at}: `cooldown_ms` names `{}`, which has charges: a cooldown change leaves charges alone",
                                charged.id
                            ));
                        }
                    }
                    EffectData::ReduceCooldown { abilities, .. } => {
                        for id in abilities {
                            exists(id, "abilities", errors);
                        }
                    }
                    _ => {}
                }
            }
            if let Some(shared_cooldown) = &ability.shared_cooldown {
                for id in &shared_cooldown.abilities {
                    exists(id, "shared_cooldown.abilities", errors);
                }
            }
            if let Some(id) = &ability.free_at_aura {
                aura(id, &at, "free_at_aura", errors);
            }
            for effect in ability.leaves() {
                let (EffectData::Damage {
                    amount,
                    scale: Some(scale),
                    ..
                }
                | EffectData::Heal {
                    amount,
                    scale: Some(scale),
                    ..
                }) = effect
                else {
                    continue;
                };
                let at = format!("{at} `scale`");
                check_range(scale.per_aura, 1, MAX_AMOUNT, &at, "per_aura", errors);
                check_range(scale.max, *amount, MAX_AMOUNT, &at, "max", errors);
                if scale.auras.is_empty() {
                    errors.push(format!("{at}: `auras` is empty"));
                }
                for (index, id) in scale.auras.iter().enumerate() {
                    if scale.auras[..index].contains(id) {
                        errors.push(format!("{at}: `auras` names `{id}` twice"));
                    }
                    aura(id, &at, "auras", errors);
                }
            }
        }
    }
    let max_damage = rules.map_or(1_000, |rules| {
        rules.modifier_limits.max_damage_percent.max(1) as u32
    });
    let mut ids: BTreeMap<&str, &str> = BTreeMap::new();
    for (index, (path, class)) in classes.iter().enumerate() {
        let at = format!("{path}: class `{}`", class.id);
        // The abilities gain rules name (ADR 0108): any class's, or a
        // shared one; `while_aura` and `unless_aura` one that leaves an
        // aura.
        let gain_names = |gain: &GainData, at: &str, errors: &mut Vec<String>| {
            for id in &gain.abilities {
                if !keys.contains_key(id.as_str()) {
                    errors.push(format!(
                        "{at}: `abilities` names `{id}`, which no class file defines"
                    ));
                }
            }
            // A cap names an ability the rule counts (ADR 0113).
            for cap in &gain.caps {
                if !keys.contains_key(cap.ability.as_str()) {
                    errors.push(format!(
                        "{at}: `caps` names `{}`, which no class file defines",
                        cap.ability
                    ));
                } else if !gain.abilities.is_empty() && !gain.abilities.contains(&cap.ability) {
                    errors.push(format!(
                        "{at}: `caps` names `{}`, which the rule's `abilities` leave out",
                        cap.ability
                    ));
                }
            }
            if let Some(id) = &gain.while_aura {
                aura(id, at, "while_aura", errors);
            }
            if let Some(id) = &gain.from_aura {
                aura(id, at, "from_aura", errors);
            }
            if let Some(id) = &gain.unless_aura {
                aura(id, at, "unless_aura", errors);
                if gain.while_aura.as_ref() == Some(id) {
                    errors.push(format!(
                        "{at}: `while_aura` and `unless_aura` both name `{id}`: it never fires"
                    ));
                }
            }
        };
        for resource in &class.resources {
            for gain in &resource.gains {
                gain_names(
                    gain,
                    &format!("{at} resource `{}` gain `{:?}`", resource.id, gain.trigger),
                    errors,
                );
            }
        }
        for passive in &class.passives {
            let at = format!("{at} passive `{}`", passive.id);
            if passive.id.trim().is_empty() {
                errors.push(format!("{at}: `id` is empty"));
            } else if let Some(other) = ids.insert(&passive.id, path) {
                errors.push(format!("{at}: `id` is defined twice (also in {other})"));
            }
            if passive.name.trim().is_empty() {
                errors.push(format!("{at}: `name` is empty"));
            }
            if let Some(text) = &passive.text {
                if text.trim().is_empty() {
                    errors.push(format!("{at}: `text` is empty"));
                }
                if text.len() > crate::tooltip::MAX_TOOLTIP_CHARS {
                    errors.push(format!(
                        "{at}: `text` is longer than {} bytes",
                        crate::tooltip::MAX_TOOLTIP_CHARS
                    ));
                }
                if text.contains(['{', '}']) {
                    errors.push(format!("{at}: `text` has no placeholders to fill"));
                }
            }
            // A kit rule (the Wildkeeper's Through the Hound: the `relay` of
            // four heals) lists none; every other passive one to four.
            if passive.kit_rule {
                if !passive.effects.is_empty() {
                    errors.push(format!("{at}: a `kit_rule` passive lists no `effects`"));
                }
            } else if passive.effects.is_empty()
                || passive.effects.len() > crate::auras::MAX_SPELL_EFFECTS
            {
                errors.push(format!(
                    "{at}: `effects` must list 1 to {} (none only with `kit_rule = true`)",
                    crate::auras::MAX_SPELL_EFFECTS
                ));
            }
            for effect in &passive.effects {
                let in_kit = |id: &String, errors: &mut Vec<String>| match keys.get(id.as_str()) {
                    Some(spell) if kits[index].contains(spell) => {}
                    _ => errors.push(format!(
                        "{at}: `ability` `{id}` is not in class `{}`'s kit",
                        class.id
                    )),
                };
                match effect {
                    PassiveEffectData::SpellDamage { ability, percent } => {
                        in_kit(ability, errors);
                        check_range(*percent, 1, max_damage, &at, "percent", errors);
                    }
                    PassiveEffectData::CategoryDamage { percent, .. } => {
                        check_range(*percent, 1, max_damage, &at, "percent", errors);
                    }
                    PassiveEffectData::AmbushDamage { percent } => {
                        check_range(*percent, 1, max_damage, &at, "percent", errors);
                    }
                    PassiveEffectData::AmbushUnparried => {}
                    PassiveEffectData::TargetAurasDamage { auras, percent, .. } => {
                        check_range(*percent, 1, max_damage, &at, "percent", errors);
                        if auras.is_empty() {
                            errors.push(format!("{at}: `auras` is empty"));
                        }
                        for (place, ability) in auras.iter().enumerate() {
                            if auras[..place].contains(ability) {
                                errors.push(format!("{at}: `auras` names `{ability}` twice"));
                            }
                            in_kit(ability, errors);
                            if ability_of(ability).is_some_and(|data| !data.leaves_aura()) {
                                errors.push(format!(
                                    "{at}: `auras` names `{ability}`, which leaves no aura"
                                ));
                            }
                        }
                    }
                    PassiveEffectData::CastWhileMoving { ability } => in_kit(ability, errors),
                    PassiveEffectData::GlobalCooldown { percent } => {
                        check_range(*percent, 50, 200, &at, "percent", errors);
                        if *percent == 100 {
                            errors.push(format!("{at}: `percent` 100 changes nothing"));
                        }
                    }
                    PassiveEffectData::HealingDone {
                        percent,
                        missing_health,
                        ..
                    } => {
                        validate_healing_done(*percent, missing_health.as_ref(), rules, &at, errors)
                    }
                    // A passive ability of the kit whose procs have no
                    // duration (ADR 0114).
                    PassiveEffectData::Proc { ability } => {
                        in_kit(ability, errors);
                        match ability_of(ability) {
                            Some(data) if !data.passive => errors.push(format!(
                                "{at}: `ability` `{ability}` is not a `passive` ability"
                            )),
                            Some(data)
                                if !data.effects.iter().any(|effect| {
                                    matches!(
                                        effect,
                                        EffectData::Proc {
                                            duration_ms: None,
                                            ..
                                        }
                                    )
                                }) =>
                            {
                                errors.push(format!(
                                    "{at}: `ability` `{ability}` has no `Proc` without `duration_ms`"
                                ))
                            }
                            _ => {}
                        }
                    }
                    PassiveEffectData::ResourceGain { resource, gain } => {
                        match class.resources.iter().find(|held| held.id == *resource) {
                            Some(held) => validate_gain(class, held, gain, &at, errors),
                            None => errors.push(format!(
                                "{at}: `resource` `{resource}` is not a resource of class `{}`",
                                class.id
                            )),
                        }
                        gain_names(gain, &at, errors);
                    }
                    // Checked with the units (ADR 0111).
                    PassiveEffectData::Companion { .. } => {}
                    PassiveEffectData::Threshold {
                        resource,
                        at_least,
                        ability,
                    } => {
                        match class.resources.iter().find(|held| held.id == *resource) {
                            Some(held) => {
                                check_range(*at_least, 1, held.max, &at, "at_least", errors)
                            }
                            None => errors.push(format!(
                                "{at}: `resource` `{resource}` is not a resource of class `{}`",
                                class.id
                            )),
                        }
                        in_kit(ability, errors);
                        if ability_of(ability).is_some_and(|data| !data.passive) {
                            errors.push(format!(
                                "{at}: `ability` `{ability}` is not a `passive` ability"
                            ));
                        }
                    }
                }
            }
        }
        // One per-second cap per resource (ADR 0114): its window counts
        // that rule's gains.
        for resource in &class.resources {
            let capped = resource
                .gains
                .iter()
                .chain(
                    class
                        .passives
                        .iter()
                        .flat_map(|passive| &passive.effects)
                        .filter_map(|effect| match effect {
                            PassiveEffectData::ResourceGain { resource: of, gain }
                                if *of == resource.id =>
                            {
                                Some(gain)
                            }
                            _ => None,
                        }),
                )
                .filter(|gain| gain.per_second.is_some())
                .count();
            if capped > 1 {
                errors.push(format!(
                    "{at}: resource `{}` has {capped} gain rules with `per_second`; one at most",
                    resource.id
                ));
            }
        }
        let gcd_passives = class
            .includes
            .iter()
            .filter(|_| class.takes_included_passives())
            .filter_map(|id| classes.iter().find(|(_, other)| other.id == *id))
            .map(|(_, other)| other)
            .chain(std::iter::once(class))
            .flat_map(|class| &class.passives)
            .flat_map(|passive| &passive.effects)
            .filter(|effect| matches!(effect, PassiveEffectData::GlobalCooldown { .. }))
            .count();
        if gcd_passives > 1 {
            errors.push(format!(
                "{at}: {gcd_passives} `GlobalCooldown` passives; a class may have one, its includes counted"
            ));
        }
    }
}

/// Checks one effect's values and that `side` may take it: with an area
/// the effects reach the units it picks, so its side (or a zone rule's,
/// ADR 0102) decides; without one (`None`), the target type (ADR 0100).
fn validate_effect(
    effect: &EffectData,
    ability: &AbilityData,
    side: Option<Side>,
    rules: Option<&CombatRules>,
    at: &str,
    errors: &mut Vec<String>,
) {
    let harmful = |errors: &mut Vec<String>, kind: &str| match side {
        Some(Side::Enemies) => {}
        Some(_) => errors.push(format!("{at}: {kind} needs `area.affects = \"Enemies\"`")),
        None if ability.target_type != TargetType::Enemy => {
            errors.push(format!("{at}: {kind} needs `target_type = \"Enemy\"`"));
        }
        None => {}
    };
    let helpful = |errors: &mut Vec<String>, kind: &str| match side {
        Some(Side::Allies) => {}
        Some(_) => errors.push(format!("{at}: {kind} needs `area.affects = \"Allies\"`")),
        None if ability.target_type == TargetType::Enemy => {
            errors.push(format!("{at}: {kind} cannot target an `Enemy`"));
        }
        None if either_side(ability.target_type) => errors.push(format!(
            "{at}: {kind} cannot be on an ability that targets an enemy or a friend"
        )),
        None => {}
    };
    // A finisher's effect may get its whole amount from `per_spent`
    // (ADR 0108); `validate_resource_rules` checks that one of them gives.
    let least = u32::from(effect.per_spent() == 0);
    let over_time = |amount: u32, duration_ms: u32, tick_ms: u32, errors: &mut Vec<String>| {
        check_range(amount, least, MAX_AMOUNT, at, "amount", errors);
        check_time(duration_ms, true, at, "duration_ms", errors);
        check_time(tick_ms, true, at, "tick_interval_ms", errors);
        if tick_ms > 0 && !duration_ms.is_multiple_of(tick_ms) {
            errors.push(format!(
                "{at}: `duration_ms` {duration_ms} is not a whole number of `tick_interval_ms` {tick_ms}"
            ));
        } else if tick_ms > 0
            && u64::from(amount) * u64::from(duration_ms / tick_ms) > u64::from(MAX_AMOUNT)
        {
            errors.push(format!(
                "{at}: `amount` × ticks is more than {MAX_AMOUNT} in all"
            ));
        }
    };
    // A percent must not be 0 and must lie within the aura limits in
    // `combat.toml`, so one effect alone is never clamped.
    let percent = |value: i32, (min, max): (i32, i32), errors: &mut Vec<String>| {
        if value == 0 || !(min..=max).contains(&value) {
            errors.push(format!(
                "{at}: `percent` is {value}, must be {min} to {max} and not 0"
            ));
        }
    };
    let limits = rules.map(|rules| &rules.modifier_limits);
    let speed_range = limits.map_or((-100, 1_000), |limits| {
        (
            limits.min_speed_percent - 100,
            limits.max_speed_percent - 100,
        )
    });
    let damage_range = limits.map_or((-100, 1_000), |limits| {
        (limits.min_damage_percent, limits.max_damage_percent)
    });
    let healing_range = limits.map_or((-100, 1_000), |limits| {
        (limits.min_healing_percent, limits.max_healing_percent)
    });
    match *effect {
        // Checked with the unit registry (`validate_units`, ADR 0110).
        EffectData::Summon { .. } | EffectData::CommandSummons { .. } => {}
        // Checked with the anchor registry (`validate_anchors`, ADR 0117).
        EffectData::OpenAnchor { .. } => {}
        // Checked with every ability (`validate_references`, ADR 0118).
        EffectData::ApplyAura { .. } => {}
        EffectData::Damage {
            amount,
            leech_percent,
            ..
        } => {
            harmful(errors, "Damage");
            // Leech (ADR 0113): a share of the blow heals the caster.
            // Up to 300: Vein Hook's Arterial Surge heals 150% of what
            // it deals (the user's request of 2026-12-21).
            check_range(
                leech_percent,
                0,
                MAX_LEECH_PERCENT,
                at,
                "leech_percent",
                errors,
            );
            check_range(amount, least, MAX_AMOUNT, at, "amount", errors);
        }
        EffectData::Heal { amount, .. } => {
            helpful(errors, "Heal");
            check_range(amount, least, MAX_AMOUNT, at, "amount", errors);
        }
        EffectData::DamageOverTime {
            amount,
            duration_ms,
            tick_interval_ms,
            non_lethal,
            ..
        } => {
            // A passive ability's damage over time is its own fighter's
            // (Brimming, ADR 0108), and never kills it.
            if ability.passive {
                if !non_lethal {
                    errors.push(format!(
                        "{at}: a `passive` ability's `DamageOverTime` hurts its own fighter: it must be `non_lethal`"
                    ));
                }
            } else {
                harmful(errors, "DamageOverTime");
            }
            over_time(amount, duration_ms, tick_interval_ms, errors);
        }
        EffectData::HealOverTime {
            amount,
            duration_ms,
            tick_interval_ms,
            ..
        } => {
            helpful(errors, "HealOverTime");
            over_time(amount, duration_ms, tick_interval_ms, errors);
        }
        EffectData::ApplyCC {
            category,
            duration_ms,
            after_move,
            motion,
            flee_from,
            breaks,
            ref immune,
            ..
        } => {
            harmful(errors, "ApplyCC");
            check_time(duration_ms, true, at, "duration_ms", errors);
            // Its behaviour (ADR 0118), with the category's default motion
            // where the rules are known.
            let resolved = motion
                .or_else(|| rules.map(|rules| rules.controls.of(category).motion))
                .unwrap_or(crate::spells::Motion::Flee);
            check_control_behaviour(
                category,
                ControlOverrides {
                    motion,
                    flee_from,
                    breaks,
                    immune: immune.as_ref(),
                },
                resolved,
                at,
                errors,
            );
            // A grace shorter than the control: one as long would never
            // count a blow.
            let grace =
                match breaks.or_else(|| rules.map(|rules| rules.controls.of(category).breaks)) {
                    Some(BreaksData::Threshold { grace_ms, .. }) => Some(grace_ms),
                    _ => None,
                };
            if let Some(grace_ms) = grace
                && grace_ms >= duration_ms
            {
                errors.push(format!(
                    "{at}: its threshold's grace ({grace_ms} ms{}) must be shorter than `duration_ms` {duration_ms}",
                    if breaks.is_some() { "" } else { ", the category's default" }
                ));
            }
            if flee_from == Some(crate::spells::FleeFrom::Companion) && ability.relay.is_none() {
                errors.push(format!(
                    "{at}: `flee_from = \"Companion\"` needs a `relay` (the companion it resolves through)"
                ));
            }
            // Timed from a landing (ADR 0106): the ability moves the unit.
            let moves_target = ability.effects.iter().any(|effect| {
                matches!(
                    effect,
                    EffectData::Knockback { .. } | EffectData::Pull { .. }
                )
            });
            if after_move && !moves_target {
                errors.push(format!(
                    "{at}: `after_move` needs a `Knockback` or `Pull` in the same ability"
                ));
            }
        }
        EffectData::MovementSpeed {
            percent: value,
            duration_ms,
            ..
        } => {
            // In an area a slow, like the debuffs below, is harmful: it
            // reaches enemies only (ADR 0100). A single-target one keeps
            // its target type.
            if value < 0 && side.is_some() {
                harmful(errors, "A slow (negative `MovementSpeed`)");
            }
            percent(value, speed_range, errors);
            check_time(duration_ms, true, at, "duration_ms", errors);
        }
        EffectData::DamageDone {
            percent: value,
            duration_ms,
            ..
        } => {
            if value < 0 && side.is_some() {
                harmful(errors, "Less damage done (negative `DamageDone`)");
            }
            percent(value, damage_range, errors);
            check_time(duration_ms, true, at, "duration_ms", errors);
        }
        EffectData::DamageTaken {
            percent: value,
            duration_ms,
            ..
        } => {
            if value > 0 && side.is_some() {
                harmful(errors, "More damage taken (positive `DamageTaken`)");
            }
            percent(value, damage_range, errors);
            check_time(duration_ms, true, at, "duration_ms", errors);
        }
        EffectData::HealingDone {
            percent: value,
            duration_ms,
            ref missing_health,
            ..
        } => {
            if value < 0 && side.is_some() {
                harmful(errors, "Less healing done (negative `HealingDone`)");
            }
            validate_healing_done(value, missing_health.as_ref(), rules, at, errors);
            check_time(duration_ms, true, at, "duration_ms", errors);
        }
        EffectData::HealingTaken {
            percent: value,
            duration_ms,
            spread_max_ms,
            ..
        } => {
            if value < 0 && side.is_some() {
                harmful(errors, "Healing reduction (negative `HealingTaken`)");
            }
            percent(value, healing_range, errors);
            check_time(duration_ms, true, at, "duration_ms", errors);
            if let Some(spread) = spread_max_ms {
                check_time(spread, true, at, "spread_max_ms", errors);
                if spread > duration_ms {
                    errors.push(format!(
                        "{at}: `spread_max_ms` {spread} is longer than `duration_ms` {duration_ms}"
                    ));
                }
            }
        }
        EffectData::Shield {
            amount,
            duration_ms,
            scale,
            max_percent,
            ..
        } => {
            helpful(errors, "Shield");
            if let Some(max_percent) = max_percent {
                check_range(max_percent, 1, 1_000, at, "max_percent", errors);
            }
            check_time(duration_ms, true, at, "duration_ms", errors);
            check_range(
                amount,
                u32::from(scale.is_none()),
                MAX_AMOUNT,
                at,
                "amount",
                errors,
            );
            match scale {
                None => {}
                Some(
                    ShieldScaleData::CasterMaxHealth { percent: value }
                    | ShieldScaleData::TargetMaxHealth { percent: value }
                    | ShieldScaleData::CasterMissingHealth { percent: value },
                ) => check_range(value, 1, 100, at, "scale.percent", errors),
                // Only in a proc (`validate_proc`, ADR 0114).
                Some(ShieldScaleData::Trigger { percent: value }) => {
                    check_range(value, 1, 100, at, "scale.percent", errors)
                }
                Some(ShieldScaleData::PerSummon {
                    percent_per,
                    max_percent,
                }) => {
                    check_range(percent_per, 1, 100, at, "scale.percent_per", errors);
                    check_range(
                        max_percent,
                        percent_per,
                        1_000,
                        at,
                        "scale.max_percent",
                        errors,
                    );
                }
            }
        }
        EffectData::Cleanse {
            max,
            ref types,
            ref categories,
            roots_and_slows,
            include_control,
            transfer_percent,
            include_healing_reduction,
            ..
        } => {
            helpful(errors, "Cleanse");
            // Healing reduction is never dispelled: only a transfer moves it.
            if include_healing_reduction && transfer_percent.is_none() {
                errors.push(format!(
                    "{at}: `include_healing_reduction` is only for a transfer (`transfer_percent`): a healing reduction is never dispelled"
                ));
            }
            if let Some(max) = max {
                check_range(max, 1, crate::auras::MAX_AURAS as u32, at, "max", errors);
            }
            if types.is_empty() && categories.is_empty() && !roots_and_slows {
                errors.push(format!(
                    "{at}: a `Cleanse` needs `types`, `categories` or `roots_and_slows = true`"
                ));
            }
            if types.contains(&crate::dispel::DispelType::Undispellable) {
                errors.push(format!(
                    "{at}: `types` cannot name `None`: nothing dispels it"
                ));
            }
            for (index, kind) in types.iter().enumerate() {
                if types[..index].contains(kind) {
                    errors.push(format!("{at}: `types` names `{}` twice", kind.name()));
                }
            }
            for (index, category) in categories.iter().enumerate() {
                if categories[..index].contains(category) {
                    errors.push(format!("{at}: `categories` names `{category:?}` twice"));
                }
            }
            if let Some(percent) = transfer_percent {
                check_range(percent, 1, 100, at, "transfer_percent", errors);
                // It moves auras from a friend to the caster.
                if ability.target_type != TargetType::FriendlyNotSelf || ability.area.is_some() {
                    errors.push(format!(
                        "{at}: `transfer_percent` is for a `FriendlyNotSelf` ability without an area (it moves auras from the friend onto the caster)"
                    ));
                }
                // A transfer never moves crowd control (ADR 0105).
                if include_control || roots_and_slows {
                    errors.push(format!(
                        "{at}: a transfer never moves crowd control: `transfer_percent` needs `include_control = false` and no `roots_and_slows`"
                    ));
                }
            }
        }
        EffectData::BreakShields => harmful(errors, "BreakShields"),
        EffectData::Purge {
            ref types,
            ref priority,
            max,
            ..
        } => {
            harmful(errors, "Purge");
            // A buff is `Magic` or `None`, so a purge names `Magic`.
            if types.is_empty() {
                errors.push(format!(
                    "{at}: `types` is empty: a purge names the buff types it takes (`Magic`)"
                ));
            }
            for (index, kind) in types.iter().enumerate() {
                if *kind != crate::dispel::DispelType::Magic {
                    errors.push(format!(
                        "{at}: `types` cannot name `{}`: a buff is `Magic` or `None`, so a purge takes `Magic`",
                        kind.name()
                    ));
                } else if types[..index].contains(kind) {
                    errors.push(format!("{at}: `types` names `{}` twice", kind.name()));
                }
            }
            if let Some(max) = max {
                check_range(max, 1, crate::auras::MAX_AURAS as u32, at, "max", errors);
            }
            if priority.is_empty() {
                errors.push(format!(
                    "{at}: `priority` is empty: list `Shields`, `HealsOverTime` or `Buffs` in the order taken"
                ));
            }
            for (index, tier) in priority.iter().enumerate() {
                if priority[..index].contains(tier) {
                    errors.push(format!("{at}: `priority` names `{tier:?}` twice"));
                }
            }
        }
        // Its ability is checked by `validate_references`.
        EffectData::RefreshAura { .. } => {}
        // ADR 0116: the remaining damage of an enemy's aura, at once; its
        // ability is checked by `validate_references`.
        EffectData::ConsumeAura { percent, .. } => {
            harmful(errors, "ConsumeAura");
            check_range(percent, 1, MAX_CONSUME_PERCENT, at, "percent", errors);
        }
        // ADR 0114: its nested effects and its fit with the ability are
        // checked by `validate_proc`.
        EffectData::Proc {
            duration_ms,
            range_mm,
            cooldown_ms,
            ..
        } => {
            if let Some(ms) = duration_ms {
                helpful(errors, "Proc");
                check_time(ms, true, at, "duration_ms", errors);
            }
            if let Some(range) = range_mm {
                check_range(range, 1, MAX_RANGE_MM, at, "range_mm", errors);
            }
            if let Some(ms) = cooldown_ms {
                check_time(ms, true, at, "cooldown_ms", errors);
            }
        }
        EffectData::ModifyAbilities {
            duration_ms,
            ref abilities,
            ref tags,
            ref resource,
            amount_percent,
            cost_percent,
            cooldown_ms,
            splash,
            ref pay_health_in,
            spread,
            consume,
            ..
        } => {
            helpful(errors, "ModifyAbilities");
            // A buff spent by any cast at all would vanish with the next
            // ability its bearer used.
            if consume && abilities.is_empty() && tags.is_empty() {
                errors.push(format!(
                    "{at}: a `consume` modifier names its `abilities` or `tags`"
                ));
            }
            // ADR 0116: a faster or wider spread.
            if let Some(spread) = spread {
                if spread.every_ms.is_none() && spread.radius_mm.is_none() {
                    errors.push(format!(
                        "{at}: `spread` changes nothing: give `every_ms` or `radius_mm`"
                    ));
                }
                if let Some(ms) = spread.every_ms {
                    check_time(ms, true, at, "spread.every_ms", errors);
                }
                if let Some(radius) = spread.radius_mm {
                    check_range(radius, 1, MAX_RANGE_MM, at, "spread.radius_mm", errors);
                }
            }
            check_time(duration_ms, true, at, "duration_ms", errors);
            if amount_percent != 0 {
                percent(amount_percent, damage_range, errors);
            }
            if cost_percent != 0 && !(-100..=100).contains(&cost_percent) {
                errors.push(format!(
                    "{at}: `cost_percent` is {cost_percent}, must be -100 to 100"
                ));
            }
            if resource.is_some() && cost_percent == 0 {
                errors.push(format!("{at}: `resource` is only for `cost_percent`"));
            }
            if let Some(resource) = resource
                && Resource::from_name(resource).is_none()
            {
                errors.push(format!("{at}: `resource` `{resource}` is not a resource"));
            }
            if let Some(ms) = cooldown_ms {
                check_time(ms, false, at, "cooldown_ms", errors);
            }
            if let Some(splash) = splash {
                check_range(
                    splash.radius_mm,
                    1,
                    MAX_RANGE_MM,
                    at,
                    "splash.radius_mm",
                    errors,
                );
                check_range(
                    splash.max_targets,
                    1,
                    MAX_UNIT_CAP,
                    at,
                    "splash.max_targets",
                    errors,
                );
                check_range(splash.percent, 1, 100, at, "splash.percent", errors);
            }
            if let Some(pay) = pay_health_in {
                if Resource::from_name(&pay.resource).is_none() {
                    errors.push(format!(
                        "{at}: `pay_health_in.resource` `{}` is not a resource",
                        pay.resource
                    ));
                }
                check_range(
                    pay.per_percent,
                    1,
                    100,
                    at,
                    "pay_health_in.per_percent",
                    errors,
                );
            }
            // One naming abilities or tags may only turn on their
            // `Empowered` branches; the cross-file check sees them.
            if !modifies_directly(effect)
                && !ability_empowers(ability)
                && abilities.is_empty()
                && tags.is_empty()
            {
                errors.push(format!(
                    "{at}: a `ModifyAbilities` changes nothing: give `instant`, `amount_percent`, `cost_percent`, `cooldown_ms`, `splash`, `pay_health_in` or `spread`, or name abilities with an `Empowered` condition"
                ));
            }
        }
        EffectData::ReduceCooldown {
            ref abilities,
            by_ms,
            reset,
        } => {
            if abilities.is_empty() {
                errors.push(format!("{at}: `abilities` is empty"));
            }
            match (by_ms, reset) {
                (0, false) => errors.push(format!(
                    "{at}: a `ReduceCooldown` needs `by_ms` or `reset = true`"
                )),
                (ms, false) => check_time(ms, true, at, "by_ms", errors),
                (0, true) => {}
                (_, true) => errors.push(format!("{at}: give `by_ms` or `reset`, not both")),
            }
        }
        EffectData::GainResource { amount, .. } => {
            check_range(amount, 1, MAX_AMOUNT, at, "amount", errors);
        }
        EffectData::ResourceRates {
            ref resource,
            duration_ms,
            gain_percent,
            regen_percent,
            pause_decay,
            ..
        } => {
            helpful(errors, "ResourceRates");
            check_time(duration_ms, true, at, "duration_ms", errors);
            if Resource::from_name(resource).is_none() {
                errors.push(format!("{at}: `resource` `{resource}` is not a resource"));
            }
            let (min, max) = rules.map_or((-100, 1_000), |rules| {
                (
                    rules.resources.min_rate_percent,
                    rules.resources.max_rate_percent,
                )
            });
            for (field, value) in [
                ("gain_percent", gain_percent),
                ("regen_percent", regen_percent),
            ] {
                if !(min..=max).contains(&value) {
                    errors.push(format!(
                        "{at}: `{field}` is {value}, must be {min} to {max}"
                    ));
                }
            }
            if gain_percent == 0 && regen_percent == 0 && !pause_decay {
                errors.push(format!(
                    "{at}: a `ResourceRates` changes nothing: give `gain_percent`, `regen_percent` or `pause_decay`"
                ));
            }
        }
        EffectData::Interrupt { lockout_ms } => {
            harmful(errors, "Interrupt");
            check_time(lockout_ms, true, at, "lockout_ms", errors);
        }
        // Its condition and branches are checked by `validate_ability`.
        EffectData::Conditional { .. } => {}
        EffectData::Immunity {
            duration_ms,
            ref to,
            category,
            untargetable,
            cancel_on_recast,
            ..
        } => {
            helpful(errors, "Immunity");
            check_time(duration_ms, true, at, "duration_ms", errors);
            for (index, kind) in to.iter().enumerate() {
                if to[..index].contains(kind) {
                    errors.push(format!("{at}: `to` names `{kind:?}` twice"));
                }
            }
            if category.is_some() && to.contains(&ImmuneTo::Damage) {
                errors.push(format!(
                    "{at}: `category` narrows damage immunity; with `Damage` in `to` it is immune to all damage already"
                ));
            }
            // The other rules come with an immunity, never alone.
            if to.is_empty() && category.is_none() && !untargetable {
                errors.push(format!(
                    "{at}: an `Immunity` needs `to`, a `category` or `untargetable`"
                ));
            }
            if cancel_on_recast
                && (ability.target_type != TargetType::SelfTarget || ability.area.is_some())
            {
                errors.push(format!(
                    "{at}: `cancel_on_recast` is for a `Self` ability without an area (its caster recasts it to end it)"
                ));
            }
        }
        EffectData::Parry {
            duration_ms,
            arc_degrees,
            ..
        } => {
            helpful(errors, "Parry");
            check_time(duration_ms, true, at, "duration_ms", errors);
            check_range(arc_degrees, 1, 180, at, "arc_degrees", errors);
        }
        EffectData::Link {
            duration_ms,
            leash,
            one_per_caster,
            redirect,
            share,
            echo_percent,
            reach_mm,
            overheal,
            ..
        } => {
            // A link helps (ADR 0113): on a friend, oneself or allies.
            helpful(errors, "Link");
            if let Some(duration_ms) = duration_ms {
                check_time(duration_ms, true, at, "duration_ms", errors);
            } else if leash.is_none() && !one_per_caster {
                errors.push(format!(
                    "{at}: a `Link` without `duration_ms` lasts until broken: give it a `leash` or `one_per_caster`"
                ));
            }
            if let Some(leash) = leash {
                check_range(
                    leash.range_mm,
                    1,
                    MAX_RANGE_MM,
                    at,
                    "leash.range_mm",
                    errors,
                );
                check_time(leash.break_ms, true, at, "leash.break_ms", errors);
            }
            if one_per_caster
                && (ability.area.is_some()
                    || !matches!(
                        ability.target_type,
                        TargetType::Friendly | TargetType::FriendlyNotSelf
                    ))
            {
                errors.push(format!(
                    "{at}: a `one_per_caster` link is on one friend: `target_type` `Friendly` or `FriendlyNotSelf`, without an area"
                ));
            }
            if let Some(redirect) = redirect {
                check_range(redirect.percent, 1, 100, at, "redirect.percent", errors);
                if redirect.to == RedirectTo::Caster
                    && ability.target_type == TargetType::SelfTarget
                {
                    errors.push(format!(
                        "{at}: a redirect to the `Caster` needs a target other than the caster"
                    ));
                }
            }
            check_range(echo_percent, 0, 100, at, "echo_percent", errors);
            if share || echo_percent > 0 {
                check_range(reach_mm, 1, MAX_RANGE_MM, at, "reach_mm", errors);
            } else if reach_mm != 0 {
                errors.push(format!(
                    "{at}: `reach_mm` is only for a link that shares damage or echoes heals"
                ));
            }
            if redirect.is_none() && !share && echo_percent == 0 && !overheal {
                errors.push(format!(
                    "{at}: a `Link` does nothing: give it a `redirect`, `share`, `echo_percent` or `overheal`"
                ));
            }
        }
        EffectData::SwapHealth { .. } => {
            // Two units trade health (ADR 0113): the caster and one other.
            if ability.area.is_some()
                || !matches!(
                    ability.target_type,
                    TargetType::FriendlyNotSelf | TargetType::BondPartner
                )
            {
                errors.push(format!(
                    "{at}: a `SwapHealth` trades with one friend other than the caster: `target_type` `FriendlyNotSelf` or `BondPartner`, without an area"
                ));
            }
        }
        EffectData::Stealth {
            duration_ms,
            combat_duration_ms,
            detection_mm,
            grace_ms,
            speed_percent,
            ..
        } => {
            // Stealth hides its caster (ADR 0112): one `Self` ability
            // without an area puts it on.
            if ability.target_type != TargetType::SelfTarget || ability.area.is_some() {
                errors.push(format!(
                    "{at}: `Stealth` is for a `Self` ability without an area"
                ));
            }
            if let Some(duration_ms) = duration_ms {
                check_time(duration_ms, true, at, "duration_ms", errors);
            }
            check_time(combat_duration_ms, true, at, "combat_duration_ms", errors);
            check_range(detection_mm, 1, MAX_RANGE_MM, at, "detection_mm", errors);
            check_time(grace_ms, false, at, "grace_ms", errors);
            if combat_duration_ms > duration_ms.unwrap_or(MAX_TIME_MS) {
                errors.push(format!(
                    "{at}: `combat_duration_ms` is longer than `duration_ms`"
                ));
            }
            if !(-90..=0).contains(&speed_percent) {
                errors.push(format!(
                    "{at}: `speed_percent` {speed_percent} must be from -90 to 0 (stealth slows or keeps the pace)"
                ));
            }
        }
        EffectData::RemoveControls {
            ref controls,
            slows,
        } => {
            helpful(errors, "RemoveControls");
            if controls.is_empty() && !slows {
                errors.push(format!(
                    "{at}: `RemoveControls` needs `controls` or `slows = true`"
                ));
            }
            for (index, control) in controls.iter().enumerate() {
                if controls[..index].contains(control) {
                    errors.push(format!("{at}: `controls` names `{control:?}` twice"));
                }
            }
        }
        EffectData::RemovePeriodicDamage { .. } => helpful(errors, "RemovePeriodicDamage"),
        EffectData::Knockback {
            distance_mm,
            from,
            speed_mm_per_s,
            duration_ms,
        } => {
            harmful(errors, "Knockback");
            validate_moved(
                ability,
                from == crate::forced::KnockFrom::Centre,
                "Knockback",
                at,
                errors,
            );
            check_range(distance_mm, 1, MAX_RANGE_MM, at, "distance_mm", errors);
            validate_pace(speed_mm_per_s, duration_ms, distance_mm, at, errors);
        }
        EffectData::Pull {
            to,
            distance_mm,
            stop_mm,
            speed_mm_per_s,
            duration_ms,
        } => {
            validate_moved(
                ability,
                to == crate::forced::PullTo::Centre,
                "Pull",
                at,
                errors,
            );
            check_range(distance_mm, 1, MAX_RANGE_MM, at, "distance_mm", errors);
            check_range(stop_mm, 0, MAX_RANGE_MM, at, "stop_mm", errors);
            validate_pace(speed_mm_per_s, duration_ms, distance_mm, at, errors);
        }
        EffectData::Charge {
            stop_mm,
            speed_mm_per_s,
            duration_ms,
            ..
        } => {
            if !targets_unit(ability.target_type) {
                errors.push(format!(
                    "{at}: a `Charge` rushes to its target: `target_type` must name a unit"
                ));
            }
            check_range(stop_mm, 0, MAX_RANGE_MM, at, "stop_mm", errors);
            validate_pace(speed_mm_per_s, duration_ms, ability.range_mm, at, errors);
        }
        EffectData::Leap {
            to,
            distance_mm,
            speed_mm_per_s,
            duration_ms,
            stop_mm,
            by,
            ..
        } => {
            use crate::forced::LeapTo;
            if by == Mover::Companion && ability.relay.is_none() {
                errors.push(format!(
                    "{at}: a companion's `Leap` (`by = \"Companion\"`) needs the ability's `relay` (its companion)"
                ));
            }
            if to != LeapTo::Target && stop_mm != 0 {
                errors.push(format!("{at}: `stop_mm` is for a `Leap` to the `Target`"));
            }
            let longest = match to {
                LeapTo::Target => {
                    if !targets_unit(ability.target_type) {
                        errors.push(format!(
                            "{at}: a `Leap` to the `Target` needs a unit target"
                        ));
                    }
                    check_range(stop_mm, 0, MAX_RANGE_MM, at, "stop_mm", errors);
                    if distance_mm != 0 {
                        errors.push(format!(
                            "{at}: `distance_mm` is for a `Leap` in the `Movement` direction"
                        ));
                    }
                    // A companion leaps from where it stands: up to its
                    // reach and the ability's range together.
                    ability.range_mm.saturating_mul(2).min(MAX_RANGE_MM)
                }
                LeapTo::Point => {
                    if ability.target_type != TargetType::Ground {
                        errors.push(format!("{at}: a `Leap` to a `Point` is a `Ground` ability"));
                    }
                    if distance_mm != 0 {
                        errors.push(format!(
                            "{at}: `distance_mm` is for a `Leap` in the `Movement` direction"
                        ));
                    }
                    ability.range_mm
                }
                LeapTo::Movement => {
                    if ability.target_type != TargetType::SelfTarget {
                        errors.push(format!(
                            "{at}: a `Leap` in the `Movement` direction is a `Self` ability"
                        ));
                    }
                    check_range(distance_mm, 1, MAX_RANGE_MM, at, "distance_mm", errors);
                    distance_mm
                }
            };
            validate_pace(speed_mm_per_s, duration_ms, longest, at, errors);
        }
        EffectData::Dash {
            distance_mm,
            speed_mm_per_s,
            duration_ms,
            ..
        } => {
            if ability.target_type != TargetType::SelfTarget {
                errors.push(format!("{at}: a `Dash` is a `Self` ability"));
            }
            check_range(distance_mm, 1, MAX_RANGE_MM, at, "distance_mm", errors);
            validate_pace(speed_mm_per_s, duration_ms, distance_mm, at, errors);
        }
        EffectData::Teleport {
            to,
            distance_mm,
            offset_mm,
            ..
        } => {
            use crate::forced::TeleportTo;
            let (target_ok, wants, distance, offset) = match to {
                TeleportTo::Point => (
                    ability.target_type == TargetType::Ground,
                    "a `Ground` ability",
                    false,
                    false,
                ),
                TeleportTo::Forward => (
                    ability.target_type == TargetType::SelfTarget,
                    "a `Self` ability",
                    true,
                    false,
                ),
                TeleportTo::BehindTarget | TeleportTo::BesideTarget => (
                    targets_unit(ability.target_type),
                    "an ability with a unit target (`Enemy`, `Friendly`, `FriendlyNotSelf` or either side)",
                    false,
                    true,
                ),
                // Beside the caster's companion (ADR 0111).
                TeleportTo::Companion => (
                    ability.target_type == TargetType::SelfTarget && ability.relay.is_some(),
                    "a `Self` ability with a `relay` (its companion)",
                    false,
                    true,
                ),
                // To the newest anchor found, or forward without one (ADR
                // 0117); the rule is checked with the anchors.
                TeleportTo::Anchor => (
                    ability.target_type == TargetType::SelfTarget,
                    "a `Self` ability",
                    false,
                    false,
                ),
            };
            if !target_ok {
                errors.push(format!("{at}: a `Teleport` to `{to:?}` is {wants}"));
            }
            if to == TeleportTo::Anchor {
                check_range(distance_mm, 0, MAX_RANGE_MM, at, "distance_mm", errors);
            } else if distance {
                check_range(distance_mm, 1, MAX_RANGE_MM, at, "distance_mm", errors);
            } else if distance_mm != 0 {
                errors.push(format!(
                    "{at}: `distance_mm` is only for a `Teleport` `Forward`"
                ));
            }
            if offset {
                check_range(offset_mm, 0, MAX_RANGE_MM, at, "offset_mm", errors);
            } else if offset_mm != 0 {
                errors.push(format!(
                    "{at}: `offset_mm` is only for a `Teleport` behind or beside the target"
                ));
            }
        }
        EffectData::TeleportTarget { offset_mm, to } => {
            if to == crate::forced::TargetTo::Anchor && offset_mm != 0 {
                errors.push(format!(
                    "{at}: `offset_mm` is for a `TeleportTarget` in front of the caster"
                ));
            }
            if !matches!(
                ability.target_type,
                TargetType::Enemy
                    | TargetType::FriendlyNotSelf
                    | TargetType::EnemyOrFriendlyNotSelf
            ) || ability.area.is_some()
            {
                errors.push(format!(
                    "{at}: a `TeleportTarget` moves its target: `target_type` `Enemy`, `FriendlyNotSelf` or `EnemyOrFriendlyNotSelf`, without an area"
                ));
            }
            check_range(offset_mm, 0, MAX_RANGE_MM, at, "offset_mm", errors);
        }
        EffectData::Swap {
            with: SwapWith::Companion,
            ..
        } => {
            if ability.target_type != TargetType::SelfTarget
                || ability.relay.is_none()
                || ability.area.is_some()
            {
                errors.push(format!(
                    "{at}: a `Swap` with the companion is a `Self` ability with a `relay` (its companion), without an area"
                ));
            }
        }
        EffectData::Swap { .. } => {
            if !matches!(
                ability.target_type,
                TargetType::Enemy
                    | TargetType::FriendlyNotSelf
                    | TargetType::EnemyOrFriendlyNotSelf
            ) || ability.area.is_some()
            {
                errors.push(format!(
                    "{at}: a `Swap` trades places with its target: `target_type` `Enemy`, `FriendlyNotSelf` or `EnemyOrFriendlyNotSelf`, without an area"
                ));
            }
        }
    }
}

/// Checks who a knockback or pull moves (ADR 0106): units its area picks,
/// or its unit target, never its caster; one from or to the `Centre` needs
/// an area to have one.
fn validate_moved(
    ability: &AbilityData,
    centre: bool,
    name: &str,
    at: &str,
    errors: &mut Vec<String>,
) {
    if ability.area.is_none() && !targets_unit(ability.target_type) {
        errors.push(format!(
            "{at}: a `{name}` moves the units its area picks or its unit target, never its caster"
        ));
    }
    if centre && ability.area.is_none() {
        errors.push(format!("{at}: a `{name}` at the `Centre` needs an `area`"));
    }
}

/// Whether an ability of `target` names a unit other than (or besides) its
/// caster.
const fn targets_unit(target: TargetType) -> bool {
    matches!(
        target,
        TargetType::Enemy
            | TargetType::Friendly
            | TargetType::FriendlyNotSelf
            | TargetType::EnemyOrFriendly
            | TargetType::EnemyOrFriendlyNotSelf
            | TargetType::BondPartner
    )
}

/// Whether an ability of `target` takes a unit of either side (ADR 0106).
const fn either_side(target: TargetType) -> bool {
    matches!(
        target,
        TargetType::EnemyOrFriendly | TargetType::EnemyOrFriendlyNotSelf
    )
}

/// Checks a timed move's pace (ADR 0106): exactly one of `speed_mm_per_s`
/// (within the engine's fastest) and `duration_ms` (whole ticks, at most
/// `forced::MAX_MOTION_MS`), so that a path up to `longest` mm takes at
/// most `MAX_MOTION_MS` and goes no faster than the fastest move.
fn validate_pace(
    speed_mm_per_s: Option<u32>,
    duration_ms: Option<u32>,
    longest: u32,
    at: &str,
    errors: &mut Vec<String>,
) {
    use crate::forced::{MAX_MOTION_MS, MAX_MOTION_SPEED_MM_PER_S};
    match (speed_mm_per_s, duration_ms) {
        (Some(speed), None) => {
            check_range(
                speed,
                1_000,
                MAX_MOTION_SPEED_MM_PER_S,
                at,
                "speed_mm_per_s",
                errors,
            );
            if speed > 0 && u64::from(longest) * 1_000 > u64::from(speed) * u64::from(MAX_MOTION_MS)
            {
                errors.push(format!(
                    "{at}: {longest} mm at `speed_mm_per_s` {speed} takes longer than {MAX_MOTION_MS} ms (a move is a moment)"
                ));
            }
        }
        (None, Some(ms)) => {
            check_time(ms, true, at, "duration_ms", errors);
            check_range(ms, 1, MAX_MOTION_MS, at, "duration_ms", errors);
            if ms > 0
                && u64::from(longest) * 1_000 > u64::from(MAX_MOTION_SPEED_MM_PER_S) * u64::from(ms)
            {
                errors.push(format!(
                    "{at}: {longest} mm in `duration_ms` {ms} is faster than {MAX_MOTION_SPEED_MM_PER_S} mm/s"
                ));
            }
        }
        _ => errors.push(format!(
            "{at}: a timed move needs exactly one of `speed_mm_per_s` and `duration_ms`"
        )),
    }
}

/// Checks a healing-done modifier (ADR 0103): `percent` within the
/// healing limits (0 only with a missing-health bonus), and the bonus's
/// step, size and cap.
fn validate_healing_done(
    percent: i32,
    missing_health: Option<&MissingHealthData>,
    rules: Option<&CombatRules>,
    at: &str,
    errors: &mut Vec<String>,
) {
    let (min, max) = rules.map_or((-100, 1_000), |rules| {
        (
            rules.modifier_limits.min_healing_percent,
            rules.modifier_limits.max_healing_percent,
        )
    });
    if (percent == 0 && missing_health.is_none()) || !(min..=max).contains(&percent) {
        errors.push(format!(
            "{at}: `percent` is {percent}, must be {min} to {max} and not 0 without `missing_health`"
        ));
    }
    if let Some(bonus) = missing_health {
        let max = max.max(1) as u32;
        check_range(
            bonus.every_percent,
            1,
            99,
            at,
            "missing_health.every_percent",
            errors,
        );
        check_range(bonus.percent, 1, max, at, "missing_health.percent", errors);
        check_range(
            bonus.max_percent,
            bonus.percent,
            max,
            at,
            "missing_health.max_percent",
            errors,
        );
    }
}

/// Whether an ability is physical or martial for dispels (ADR 0105,
/// ADR 0107): a weapon blow (`weapon = true`), one of a `physical` school
/// of `rules` (Martial, Weapon, Blade), or one dealing `Physical` damage
/// (direct or over time).
pub fn is_martial(ability: &AbilityData, rules: Option<&CombatRules>) -> bool {
    ability.weapon
        || rules.is_some_and(|rules| {
            rules
                .schools
                .iter()
                .any(|school| school.physical && school.id == ability.school)
        })
        || ability.leaves().iter().any(|effect| match effect {
            EffectData::Damage { categories, .. }
            | EffectData::DamageOverTime { categories, .. } => {
                categories.to_vec().contains(&DamageCategory::Physical)
            }
            _ => false,
        })
}

/// Whether one effect of an ability is physical or martial for dispels
/// (ADR 0105, ADR 0107). An effect in a school of its own (decided
/// 2026-12-12) is when that school is `physical` or it deals `Physical`
/// damage; every other effect is when the ability is ([`is_martial`]).
pub fn is_martial_effect(
    ability: &AbilityData,
    effect: &EffectData,
    rules: Option<&CombatRules>,
) -> bool {
    let Some(school) = effect.own_school() else {
        return is_martial(ability, rules);
    };
    rules.is_some_and(|rules| {
        rules
            .schools
            .iter()
            .any(|known| known.physical && known.id == school)
    }) || match effect {
        EffectData::Damage { categories, .. } | EffectData::DamageOverTime { categories, .. } => {
            categories.to_vec().contains(&DamageCategory::Physical)
        }
        _ => false,
    }
}

/// Checks the dispel types of an ability's auras (ADR 0105): every debuff
/// has one (its effect's `dispel`, else the ability's); a physical or
/// martial ability's auras are `None` or `Bleed`; a healing reduction is
/// `None`.
fn validate_dispel_types(
    ability: &AbilityData,
    rules: Option<&CombatRules>,
    at: &str,
    errors: &mut Vec<String>,
) {
    use crate::dispel::DispelType;
    // Each effect is judged by its own school (ADR 0107): the ability's
    // type binds every effect that inherits it.
    let not_martial = |martial: bool, kind: DispelType, at: &str, errors: &mut Vec<String>| {
        if martial && !matches!(kind, DispelType::Undispellable | DispelType::Bleed) {
            errors.push(format!(
                "{at}: a physical or martial ability's effects are never dispellable: `dispel` is `None` or `Bleed`, not `{}`",
                kind.name()
            ));
        }
    };
    let mut missing = false;
    for (index, effect) in ability.leaves().into_iter().enumerate() {
        let at = format!("{at} leaf {}", index + 1);
        let martial = is_martial_effect(ability, effect, rules);
        match effect.own_dispel() {
            Some(kind) => not_martial(martial, kind, &at, errors),
            None => {
                if let Some(kind) = ability.dispel {
                    not_martial(martial, kind, &at, errors);
                }
            }
        }
        if !effect.lasts() {
            continue;
        }
        match effect.own_dispel().or(ability.dispel) {
            None => missing = true,
            Some(kind) if effect.reduces_healing() && kind != DispelType::Undispellable => {
                errors.push(format!(
                    "{at}: a healing reduction is never dispellable: its `dispel` is `None`, not `{}` (name `dispel = \"None\"` on the effect when the ability's type is another)",
                    kind.name()
                ));
            }
            Some(kind)
                if !effect.leaves_debuff()
                    && !matches!(kind, DispelType::Magic | DispelType::Undispellable) =>
            {
                errors.push(format!(
                    "{at}: a buff's `dispel` is `Magic` or `None`, not `{}` (name it on the effect when the ability's type is another)",
                    kind.name()
                ));
            }
            Some(_) => {}
        }
    }
    if missing {
        errors.push(format!(
            "{at}: `dispel` is missing: every aura names its dispel type (`Magic`, `Poison`, `Curse` or `Bleed` for a debuff, `Magic` for a buff, or `None` when nothing dispels it), on the ability or on the effect"
        ));
    }
}

/// Checks a dispel's `on_each` trigger (ADR 0105): at least one effect,
/// each a `Heal` without a scale or a `GainResource` (to the `Caster`,
/// naming a resource of the class), fired once per aura taken.
fn validate_each(
    class: Option<&ClassData>,
    ability: &AbilityData,
    trigger: &ShieldTriggerData,
    rules: Option<&CombatRules>,
    at: &str,
    errors: &mut Vec<String>,
) {
    let mut fit = true;
    for (index, effect) in trigger.effects.iter().enumerate() {
        if !matches!(
            effect,
            EffectData::Heal { scale: None, .. } | EffectData::GainResource { .. }
        ) {
            errors.push(format!(
                "{at} effect {}: an `on_each` holds a `Heal` (without `scale`) or a `GainResource`",
                index + 1
            ));
            fit = false;
        }
        // The bearer may be of another class: a gain goes to the caster.
        if matches!(effect, EffectData::GainResource { .. }) && trigger.to == Recipient::Bearer {
            errors.push(format!(
                "{at} effect {}: an `on_each` `GainResource` goes to the dispel's `Caster`, not the unit it dispelled",
                index + 1
            ));
            fit = false;
        }
    }
    if fit {
        validate_trigger(class, ability, trigger, rules, at, errors);
    }
}

/// Whether a `ModifyAbilities` changes its abilities by itself (ADR 0114),
/// beyond turning on their `Empowered` branches.
fn modifies_directly(effect: &EffectData) -> bool {
    matches!(
        *effect,
        EffectData::ModifyAbilities {
            instant,
            amount_percent,
            cost_percent,
            cooldown_ms,
            ref splash,
            ref pay_health_in,
            ref spread,
            ..
        } if instant
            || amount_percent != 0
            || cost_percent != 0
            || cooldown_ms.is_some()
            || splash.is_some()
            || pay_health_in.is_some()
            || spread.is_some()
    )
}

/// Whether one of the ability's `Conditional`s tests `Empowered` (ADR
/// 0114): a modifier naming the ability then changes it.
fn ability_empowers(ability: &AbilityData) -> bool {
    ability.effects.iter().any(|effect| {
        matches!(
            effect,
            EffectData::Conditional {
                condition: ConditionData::Empowered,
                ..
            }
        )
    })
}

/// Checks an ability's tags, charges, shared cooldown, kill refund and
/// free cast (ADR 0114, M56 and M58).
fn validate_ability_rules(ability: &AbilityData, at: &str, errors: &mut Vec<String>) {
    if ability.tags.len() > MAX_TAGS {
        errors.push(format!("{at}: `tags` lists more than {MAX_TAGS}"));
    }
    for (index, tag) in ability.tags.iter().enumerate() {
        if tag.is_empty() || !tag.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
            errors.push(format!("{at}: tag `{tag}` is not a lowercase word"));
        }
        if ability.tags[..index].contains(tag) {
            errors.push(format!("{at}: `tags` names `{tag}` twice"));
        }
    }
    let active = !ability.passive;
    if let Some(charges) = ability.charges {
        check_range(charges, 2, MAX_CHARGES, at, "charges", errors);
        if ability.cooldown_ms == 0 || ability.combat_cooldown_ms.is_some() || !active {
            errors.push(format!(
                "{at}: `charges` recharge over `cooldown_ms` (above 0, without `combat_cooldown_ms`)"
            ));
        }
    }
    if let Some(shared) = &ability.shared_cooldown {
        check_time(shared.ms, true, at, "shared_cooldown.ms", errors);
        if shared.abilities.is_empty() {
            errors.push(format!("{at}: `shared_cooldown.abilities` is empty"));
        }
        if shared.abilities.contains(&ability.id) {
            errors.push(format!("{at}: `shared_cooldown` names the ability itself"));
        }
    }
    if let Some(refund) = ability.refund_on_kill {
        check_range(
            refund.within_ms,
            1,
            MAX_DELAY_MS,
            at,
            "refund_on_kill.within_ms",
            errors,
        );
        if ability.target_type != TargetType::Enemy
            || ability.resource == "None"
            || ability.resource_cost == 0
        {
            errors.push(format!(
                "{at}: `refund_on_kill` gives back a resource cost of an ability cast at an `Enemy`"
            ));
        }
    }
    if ability.free_at_aura.is_some()
        && (ability.cast_time_ms > 0
            || ability.cooldown_ms == 0
            || !targets_unit(ability.target_type)
            || ability.target_type == TargetType::SelfTarget
            || ability.charges.is_some())
    {
        errors.push(format!(
            "{at}: `free_at_aura` is for an instant ability with a cooldown (no charges) cast at a unit"
        ));
    }
}

/// Checks a spreading strain (ADR 0116, M60): whole-tick pulse and copy
/// cap, a reach, a host cap from 2 to `area_caps.damage` (spreading is area
/// damage), and an ability that leaves debuffs on enemies, none of them
/// crowd control (each jump would count toward diminishing returns).
fn validate_spread(
    ability: &AbilityData,
    rules: Option<&CombatRules>,
    at: &str,
    errors: &mut Vec<String>,
) {
    let Some(spread) = &ability.spread else {
        return;
    };
    check_time(spread.every_ms, true, at, "spread.every_ms", errors);
    check_range(
        spread.radius_mm,
        1,
        MAX_RANGE_MM,
        at,
        "spread.radius_mm",
        errors,
    );
    let cap = rules.map_or(crate::arena::MAX_ROSTER as u32, |rules| {
        u32::from(rules.area_caps.damage)
    });
    check_range(
        spread.max_hosts,
        2,
        cap.max(2),
        at,
        "spread.max_hosts",
        errors,
    );
    if let Some(ms) = spread.copy_max_ms {
        check_time(ms, true, at, "spread.copy_max_ms", errors);
    }
    let leaves = ability.leaves();
    let on_enemies = match &ability.area {
        Some(area) => area.affects == Side::Enemies,
        None => ability.target_type == TargetType::Enemy,
    };
    if ability.passive || !on_enemies || !leaves.iter().any(|effect| effect.leaves_debuff()) {
        errors.push(format!(
            "{at}: `spread` is for a cast ability that leaves debuffs on enemies (`target_type = \"Enemy\"` or an area on `Enemies`)"
        ));
    }
    if leaves
        .iter()
        .any(|effect| matches!(effect, EffectData::ApplyCC { .. }))
    {
        errors.push(format!(
            "{at}: a spreading ability leaves no crowd control (each jump would count toward diminishing returns)"
        ));
    }
}

/// Checks a channel (ADR 0115, M59): its pulses and moving, what a
/// channel cannot be, and its `on_complete` effects as its others.
fn validate_channel(
    class: Option<&ClassData>,
    ability: &AbilityData,
    rules: Option<&CombatRules>,
    at: &str,
    errors: &mut Vec<String>,
) {
    let Some(channel) = &ability.channel else {
        return;
    };
    check_range(
        channel.pulses,
        1,
        MAX_CHANNEL_PULSES,
        at,
        "channel.pulses",
        errors,
    );
    if ability.cast_time_ms == 0 || ability.passive {
        errors.push(format!(
            "{at}: a `channel` lasts its `cast_time_ms`, which must be above 0 (and it is cast, not passive)"
        ));
    } else if channel.pulses > ticks(ability.cast_time_ms) {
        errors.push(format!(
            "{at}: `channel.pulses` {} is more than one a tick over `cast_time_ms`",
            channel.pulses
        ));
    }
    if let Some(percent) = channel.move_percent {
        check_range(percent, 1, 100, at, "channel.move_percent", errors);
        if !ability.cast_while_moving {
            errors.push(format!(
                "{at}: `channel.move_percent` is for a channel with `cast_while_moving = true`"
            ));
        }
    }
    if !channel.follow
        && !ability
            .area
            .as_ref()
            .is_some_and(|area| matches!(area.shape, ShapeData::AroundCaster { .. }))
    {
        errors.push(format!(
            "{at}: `channel.follow = false` is for an area around the caster"
        ));
    }
    if ability.spend_all.is_some()
        || ability.summons.is_some()
        || ability.relay.is_some()
        || ability.instant_in_stealth
    {
        errors.push(format!(
            "{at}: a channel is not a finisher (`spend_all`), needs or spends no `summons`, is not relayed and is never `instant_in_stealth`"
        ));
    }
    match &ability.area {
        Some(area)
            if area.delay_ms > 0
                || area.zone.is_some()
                || matches!(area.shape, ShapeData::AroundSummon { .. }) =>
        {
            errors.push(format!(
                "{at}: a channel's area acts at each pulse: no telegraph, zone or area around a summon"
            ));
        }
        None if ability.target_type != TargetType::SelfTarget => errors.push(format!(
            "{at}: a channel at a unit or a point needs an `area` (its pulses reach the units the area picks)"
        )),
        _ => {}
    }
    if ability
        .effects
        .iter()
        .chain(&channel.on_complete)
        .flat_map(EffectData::leaves)
        .any(|leaf| {
            leaf.moves_caster()
                || matches!(
                    leaf,
                    EffectData::TeleportTarget { .. } | EffectData::Summon { .. }
                )
        })
    {
        errors.push(format!(
            "{at}: a channel holds no move of the caster, `TeleportTarget`, `Swap` or `Summon`"
        ));
    }
    let side = ability.area.as_ref().map(|area| area.affects);
    for (index, effect) in channel.on_complete.iter().enumerate() {
        let at = format!("{at} `on_complete` {}", index + 1);
        validate_effect(effect, ability, side, rules, &at, errors);
        match effect {
            EffectData::Proc { .. } => validate_proc(ability, effect, rules, &at, errors),
            EffectData::Shield {
                on_depleted,
                on_removed,
                ..
            } => {
                for trigger in [on_depleted, on_removed].into_iter().flatten() {
                    validate_trigger(class, ability, trigger, rules, &at, errors);
                }
            }
            EffectData::Cleanse { on_each, .. } | EffectData::Purge { on_each, .. } => {
                for trigger in on_each {
                    validate_each(class, ability, trigger, rules, &at, errors);
                }
            }
            _ => {}
        }
        for leaf in effect.leaves() {
            if let EffectData::GainResource { resource, .. } = leaf
                && !class
                    .is_some_and(|class| class.resources.iter().any(|held| held.id == *resource))
            {
                errors.push(format!(
                    "{at}: `GainResource` `resource` `{resource}` is not a resource of the ability's class"
                ));
            }
        }
    }
}

/// Checks a `Proc` (ADR 0114, M55) against its ability: what its trigger
/// allows of `to`, its filters and its effects.
fn validate_proc(
    ability: &AbilityData,
    proc: &EffectData,
    rules: Option<&CombatRules>,
    at: &str,
    errors: &mut Vec<String>,
) {
    let EffectData::Proc {
        duration_ms,
        on,
        to,
        range_mm,
        ref abilities,
        category,
        ref units,
        order,
        direct,
        ref while_aura,
        ref unless_aura,
        cooldown_ms: proc_cooldown,
        once_per_unit,
        ref effects,
        ..
    } = *proc
    else {
        return;
    };
    use ProcTrigger as T;
    if ability.passive == duration_ms.is_some() {
        errors.push(format!(
            "{at}: a `Proc` has `duration_ms` on an ability that is cast, and none on a `passive` one"
        ));
    }
    if effects.is_empty() {
        errors.push(format!("{at}: `effects` is empty"));
    }
    // How far the lowest-health ally may be, or (Sink to the Roots) how
    // far the companion an aura's end teleports beside.
    let companion_teleport = on == T::OnExpire
        && effects.iter().any(|effect| {
            matches!(
                effect,
                EffectData::Teleport {
                    to: crate::forced::TeleportTo::Companion,
                    ..
                }
            )
        });
    let lowest = matches!(
        to,
        ProcRecipient::LowestHealthAlly | ProcRecipient::LowestHealthAllyNotSelf
    );
    if (lowest || companion_teleport) != range_mm.is_some() {
        errors.push(format!(
            "{at}: `range_mm` goes with `to = \"LowestHealthAlly\"` or `\"LowestHealthAllyNotSelf\"` or an `OnExpire` teleport to the companion (how far it may be), and each needs it"
        ));
    }
    if range_mm == Some(0) {
        errors.push(format!("{at}: `range_mm` must be above 0"));
    }
    if on == T::OnExpire {
        if duration_ms.is_none() {
            errors.push(format!("{at}: `OnExpire` needs an aura (`duration_ms`)"));
        }
        if to != ProcRecipient::Bearer || once_per_unit {
            errors.push(format!("{at}: `OnExpire` fires once, on its `Bearer`"));
        }
    }
    if on == T::OnBeat
        && (duration_ms.is_some()
            || to != ProcRecipient::Bearer
            || once_per_unit
            || !matches!(proc_cooldown, Some(ms) if ms > 0))
    {
        errors.push(format!(
            "{at}: `OnBeat` is a passive's, fires on its `Bearer`, and needs `cooldown_ms` (its beat)"
        ));
    }
    if once_per_unit && duration_ms.is_none() {
        errors.push(format!(
            "{at}: `once_per_unit` counts per aura: it needs `duration_ms`"
        ));
    }
    if (!units.is_empty() || order.is_some()) && on != T::OnPetHit {
        errors.push(format!("{at}: `units` and `order` are for `OnPetHit`"));
    }
    let blows = matches!(on, T::OnHitTaken | T::OnDamageDealt | T::OnPetHit);
    if (category.is_some() || direct) && !blows {
        errors.push(format!(
            "{at}: `category` and `direct` are for `OnHitTaken`, `OnDamageDealt` and `OnPetHit`"
        ));
    }
    if !abilities.is_empty() && matches!(on, T::OnPetHit | T::OnExpire | T::OnBeat) {
        errors.push(format!("{at}: `abilities` does not filter `{on:?}`"));
    }
    if while_aura.is_some() && while_aura == unless_aura {
        errors.push(format!(
            "{at}: `while_aura` and `unless_aura` name the same ability: it never fires"
        ));
    }
    // Who the effects reach: the bearer is a friend (a proc is a buff),
    // the other unit an enemy (for `OnExpire` the bearer).
    let side = match to {
        ProcRecipient::Other if on != T::OnExpire => Side::Enemies,
        _ => Side::Allies,
    };
    for (index, effect) in effects.iter().enumerate() {
        let at = format!("{at} proc effect {}", index + 1);
        let fits = match effect {
            // An aura's end lands heals, gains, buffs and a teleport only.
            EffectData::RefreshAura { .. } | EffectData::ReduceCooldown { .. }
                if on == T::OnExpire =>
            {
                false
            }
            EffectData::Heal { .. }
            | EffectData::GainResource { .. }
            | EffectData::RefreshAura { .. }
            | EffectData::ReduceCooldown { .. } => true,
            // No damage, direct or over time.
            EffectData::DamageOverTime { .. } => false,
            // An aura's end lands at once, without the shield step.
            EffectData::Shield { .. } if on == T::OnExpire => false,
            EffectData::Shield { scale, .. } => {
                if matches!(scale, Some(ShieldScaleData::Trigger { .. })) && !blows {
                    errors.push(format!(
                        "{at}: a `Trigger` shield needs a proc on blows (`OnHitTaken`, `OnDamageDealt` or `OnPetHit`)"
                    ));
                }
                true
            }
            EffectData::Teleport { to, .. } => {
                on == T::OnExpire && *to == crate::forced::TeleportTo::Companion
            }
            // A modifier spent by the next cast (the user's request of
            // 2026-12-21: Arterial Surge's Vein Hook): it changes casts
            // from the next tick on and fires nothing, so the one-level
            // guard holds. Not one that cuts running cooldowns as it
            // lands.
            EffectData::ModifyAbilities {
                consume: true,
                cooldown_ms: None,
                ..
            } if on != T::OnExpire && to == ProcRecipient::Bearer => true,
            EffectData::Proc { .. }
            | EffectData::ModifyAbilities { .. }
            | EffectData::Link { .. }
            | EffectData::Stealth { .. } => false,
            other => other.lasts(),
        };
        if !fits {
            errors.push(format!(
                "{at}: a proc fires auras, `Heal`, `GainResource`, `RefreshAura` or `ReduceCooldown` (on `OnExpire` heals, gains, buffs and a `Teleport` to the companion only); no damage (direct or over time), moves, procs or ability modifiers"
            ));
            continue;
        }
        if matches!(effect, EffectData::Teleport { .. }) {
            continue;
        }
        validate_effect(effect, ability, Some(side), rules, &at, errors);
    }
}

/// Checks a shield trigger (ADR 0103): at least one effect, each helpful
/// (its recipient is the caster or the shield's bearer, both friendly), a
/// resource gain naming a resource of the class.
fn validate_trigger(
    class: Option<&ClassData>,
    ability: &AbilityData,
    trigger: &ShieldTriggerData,
    rules: Option<&CombatRules>,
    at: &str,
    errors: &mut Vec<String>,
) {
    if trigger.effects.is_empty() {
        errors.push(format!("{at}: `effects` is empty"));
    }
    for (index, effect) in trigger.effects.iter().enumerate() {
        let at = format!("{at} effect {}", index + 1);
        match effect {
            EffectData::Heal { .. }
            | EffectData::HealOverTime { .. }
            | EffectData::GainResource { .. } => {}
            EffectData::MovementSpeed { percent, .. }
            | EffectData::DamageDone { percent, .. }
            | EffectData::HealingDone { percent, .. }
            | EffectData::HealingTaken { percent, .. }
                if *percent > 0 => {}
            EffectData::DamageTaken { percent, .. } if *percent < 0 => {}
            _ => {
                errors.push(format!(
                    "{at}: a shield trigger holds helpful effects (`Heal`, `HealOverTime`, `GainResource` or a buff)"
                ));
                continue;
            }
        }
        // The bearer may be of another class: a gain goes to the caster.
        if matches!(effect, EffectData::GainResource { .. }) && trigger.to == Recipient::Bearer {
            errors.push(format!(
                "{at}: a `GainResource` goes to the shield's `Caster`, not its `Bearer`"
            ));
            continue;
        }
        if let EffectData::GainResource { resource, .. } = effect {
            match class {
                Some(class) if !class.resources.iter().any(|held| held.id == *resource) => {
                    errors.push(format!(
                        "{at}: `resource` `{resource}` is not a resource of class `{}`",
                        class.id
                    ));
                }
                Some(_) => {}
                None => errors.push(format!(
                    "{at}: a shared ability has no class, so no resource to gain"
                )),
            }
        }
        validate_effect(effect, ability, Some(Side::Allies), rules, &at, errors);
    }
}

#[cfg(test)]
#[path = "data_tests.rs"]
mod tests;
