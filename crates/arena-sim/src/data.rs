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
use crate::spells::{
    ATTACK_SPELL, Control, DamageCategory, Hindrance, MAX_RESOURCES, MAX_SPELLS, SpellId,
};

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
/// from 48 to 56 by the dispel fixtures (ADR 0105), and to 68 by the
/// movement fixtures (ADR 0106).
pub const MAX_FIXTURE_KIT_ABILITIES: usize = 68;

/// `combat.toml`: rules every class plays by.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CombatRules {
    /// Global cooldown before haste.
    pub gcd_ms: u32,
    /// How close a melee fighter must stand to swing.
    pub melee_reach_mm: u32,
    /// Longest cast buffer (ADR 0058).
    pub cast_buffer_ms: u32,
    pub haste: HasteRules,
    pub modifier_limits: ModifierLimits,
    pub crit: CritRules,
    pub resilience: ResilienceRules,
    pub diminishing_returns: DiminishingReturns,
    pub area_caps: AreaCaps,
    pub shields: ShieldRules,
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
    /// Classes whose abilities open this class's kit, in order, defined
    /// once in their own files (ADR 0095). An included class may not
    /// include others. Default none.
    #[serde(default)]
    pub includes: Vec<String>,
    /// Class colour: a swatch id in `docs/palette.json`.
    pub colour: String,
    /// Health of a fighter of this class.
    pub health_pool: u32,
    /// One sentence on who the class is, for the class picker (ADR 0097):
    /// the first sentence of the class file's Identity section.
    pub summary: String,
    /// Short class guide for the game (Phase 3 writes it).
    pub guide: String,
    pub resources: Vec<ResourceData>,
    pub auto_attack: AutoAttackData,
    /// Passive modifiers every fighter of the class has (ADR 0098), with
    /// those of the classes it `includes` first. Default none.
    #[serde(default)]
    pub passives: Vec<PassiveData>,
    pub abilities: Vec<AbilityData>,
}

/// A passive: always on for every fighter of its class (ADR 0098).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PassiveData {
    /// Stable id, unique among the passives of all class files.
    pub id: String,
    /// Display name.
    pub name: String,
    /// One to four modifiers.
    pub effects: Vec<PassiveEffectData>,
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

const fn playable_by_default() -> bool {
    true
}

/// One of a class's resources.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResourceData {
    /// A resource name ([`Resource::name`]).
    pub id: String,
    pub max: u32,
    pub start: u32,
    /// Passive regeneration, if any.
    #[serde(default)]
    pub regen: Option<Rate>,
    /// Passive decay towards 0, if any (ADR 0094).
    #[serde(default)]
    pub decay: Option<Rate>,
    /// Events that grant the resource. `OnSwing` applies from slice 1.2
    /// (ADR 0099), and only on a class with a weapon; slice 1.9 applies the
    /// others (parsed and validated until then).
    pub gains: Vec<Gain>,
}

/// `amount` every `every_ms`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rate {
    pub amount: u32,
    pub every_ms: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gain {
    pub trigger: GainTrigger,
    pub amount: u32,
}

/// What grants a resource (CLASS-KITS-PLAN slice 1.9).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum GainTrigger {
    OnHit,
    OnSwing,
    OnDamageTaken,
    OnAllyDamagedNearby,
    OnDotTick,
    OnUnitMoved,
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
    /// Plain effects (no `Conditional` or `Interrupt`); an `Inside` rule's
    /// are auras that modify (movement speed, damage done or taken).
    pub effects: Vec<EffectData>,
}

/// An area's shape; distances in millimetres.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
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
    /// 0 is instant.
    pub cast_time_ms: u32,
    pub cooldown_ms: u32,
    pub gcd: Gcd,
    /// Only with `gcd = "Custom"`.
    #[serde(default)]
    pub gcd_ms: Option<u32>,
    /// 0 for `Self` abilities.
    pub range_mm: u32,
    /// The nearest a target or a ground point may be (ADR 0106): a charge
    /// or a leap that needs a run-up. Default 0, no minimum; below
    /// `range_mm`, never on a `Self` ability.
    #[serde(default)]
    pub min_range_mm: u32,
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
    /// The visual its hits show, if any (presentation only; the full
    /// registry comes with slice 2.3).
    #[serde(default)]
    pub vfx: Option<Vfx>,
}

/// A spell visual the client knows how to draw (ADR 0096).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Vfx {
    /// Forking lightning from the caster's hand to the target, on each hit.
    Lightning,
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
    /// cast consumes, `max_percent` at most. Summons come with slice 1.10;
    /// until then the count is 0.
    PerSummon { percent_per: u32, max_percent: u32 },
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

/// What an ability does (ADR 0064 effect kinds the rules resolve today).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum EffectData {
    Damage {
        amount: u32,
        categories: DamageCategories,
        /// Count scaling of `amount`, if any.
        #[serde(default)]
        scale: Option<ScaleData>,
    },
    Heal {
        amount: u32,
        /// Count scaling of `amount`, if any.
        #[serde(default)]
        scale: Option<ScaleData>,
    },
    /// `amount` every `tick_interval_ms` for `duration_ms`.
    DamageOverTime {
        amount: u32,
        duration_ms: u32,
        tick_interval_ms: u32,
        categories: DamageCategories,
        /// This effect's own dispel type, over the ability's (ADR 0105).
        #[serde(default)]
        dispel: Option<crate::dispel::DispelType>,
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
        /// This effect's own dispel type, over the ability's (ADR 0105).
        #[serde(default)]
        dispel: Option<crate::dispel::DispelType>,
        /// Timed from the landing of the knockback or pull the ability puts
        /// on the same unit, not from the cast (ADR 0106). Default `false`.
        #[serde(default)]
        after_move: bool,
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
    /// `roots_and_slows`). At most `max` (all without), newest first unless
    /// `order = "Oldest"`. `on_each` fires once per aura taken;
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
    /// in all (every buff its tiers match without), newest first unless
    /// `order = "Oldest"`; only buffs of its dispel `types` (a buff is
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
    /// Starts the caster's auras of `ability` on the target over at their
    /// full duration, if it bears them (ADR 0103).
    RefreshAura {
        ability: String,
    },
    /// The unit gains `amount` of `resource` if it has it (ADR 0103; a
    /// shield trigger's resource refund).
    GainResource {
        resource: String,
        amount: u32,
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
    /// `blocked_by_root = true`.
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
        offset_mm: u32,
    },
    /// The caster and its target swap places at once (ADR 0106); an
    /// enemy's swap counts as its displacement.
    Swap {
        #[serde(default)]
        blocked_by_root: bool,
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
            Self::Shield { .. } | Self::Cleanse { .. } | Self::Purge { .. } => {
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
        depleted
            .into_iter()
            .chain(removed)
            .chain(each)
            .flat_map(|trigger| &trigger.effects)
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
            | Self::ApplyCC { dispel, .. }
            | Self::MovementSpeed { dispel, .. }
            | Self::DamageDone { dispel, .. }
            | Self::DamageTaken { dispel, .. }
            | Self::HealingDone { dispel, .. }
            | Self::HealingTaken { dispel, .. } => dispel,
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
        )
    }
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
            .collect()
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
        self.area
            .as_ref()
            .is_some_and(|area| area.delay_ms > 0 || area.zone.is_some())
    }

    /// Whether it leaves a team zone (TEMPLATE.md, ADR 0102): a zone with
    /// a rule that makes allies take less damage (a negative `DamageTaken`
    /// reaching `Allies`, or a `Both` area's allies by default).
    pub fn team_zone(&self) -> bool {
        self.area.as_ref().is_some_and(|area| {
            area.zone.iter().flat_map(|zone| &zone.rules).any(|rule| {
                rule.affects.unwrap_or(area.affects) != Side::Enemies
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
            Ok(rules) => {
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
                Ok(class) => {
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
        let spells = index_spells(&parsed, (combat.path, shared), &class_paths, &mut errors);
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
        let kits = spells.as_ref().map(|(spells, keys)| {
            build_kits(&parsed, shared, spells, keys, &class_paths, &mut errors)
        });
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

    /// Whether `class` is offered to players and bots: playable and not a
    /// test fixture (ADR 0099). The class picker lists only these, and bots
    /// pick only these.
    pub fn is_offered(&self, class: Class) -> bool {
        self.class_of(class)
            .is_some_and(|class| class.playable && !class.fixture)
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
    validate_schools(&rules.schools, path, errors);
}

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
    if class.guide.trim().is_empty() {
        errors.push(format!("{at}: `guide` is empty"));
    }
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
        for (field, rate) in [("regen", resource.regen), ("decay", resource.decay)] {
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
        for gain in &resource.gains {
            if gain.trigger == GainTrigger::OnSwing && class.auto_attack.weapon == Weapon::None {
                errors.push(format!(
                    "{at}: `gains` `OnSwing` needs a weapon: class `{}` has no auto attacks",
                    class.id
                ));
            }
            check_range(
                gain.amount,
                1,
                resource.max,
                &at,
                &format!("gains {:?} amount", gain.trigger),
                errors,
            );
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
    if class.abilities.is_empty() && class.includes.is_empty() && class.playable {
        errors.push(format!(
            "{at}: `abilities` is empty; a class without a kit says `playable = false`"
        ));
    }
}

/// Gives every ability its [`SpellId`] (ADR 0093): the class files in
/// order, then each file's abilities in order, from 0, then the shared
/// abilities of `combat.toml` (ADR 0104). Every id is defined exactly once,
/// there are at most [`MAX_SPELLS`], and the ability the rules name
/// ([`ATTACK_SPELL`]) is among them.
#[allow(clippy::type_complexity)]
fn index_spells(
    classes: &[(&str, ClassData)],
    (combat_path, shared): (&str, &[AbilityData]),
    class_paths: &str,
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
    if !keys.contains_key(ATTACK_SPELL) {
        errors.push(format!(
            "{class_paths}: no class file defines ability `{ATTACK_SPELL}`, which the rules need (the attack input casts it)"
        ));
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

/// Builds every class's kit (ADR 0095): the abilities of the classes it
/// `includes`, in order, then its own, then for a playable class the shared
/// abilities (ADR 0104). An included class must be another
/// class of the data that includes nobody itself, named once, and the
/// including class must be able to pay for its abilities. A playable class
/// needs the ability the attack input casts ([`ATTACK_SPELL`]), and the
/// default class ([`Class::DEFAULT`]) must be defined and playable.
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
            for ability in &other_class.abilities {
                let at = format!("{at}: included ability `{}`", ability.id);
                check_cost(Some(class), ability, &at, errors);
            }
            kit.extend(owned_by(Some(other)));
        }
        if let Some(own) = position(&class.id) {
            kit.extend(owned_by(Some(own)));
        }
        // Every playable class has the shared abilities, last (ADR 0104).
        if class.playable {
            kit.extend(owned_by(None));
        }
        // Each lingering ability holds at most one marker or zone per
        // fighter (ADR 0102), so this bounds a fighter's areas.
        let lingering = kit.iter().filter(|spell| def(spell).lingers()).count();
        if lingering > crate::zones::MAX_FIGHTER_AREAS {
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
        if class.playable
            && let Some(attack) = keys.get(ATTACK_SPELL)
            && !kit.contains(attack)
        {
            errors.push(format!(
                "{at}: a playable class's kit needs ability `{ATTACK_SPELL}` (the attack input casts it); include it or say `playable = false`"
            ));
        }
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
        Some((path, class)) if class.fixture => errors.push(format!(
            "{path}: class `{default}`: the default class cannot be a test fixture"
        )),
        Some(_) => {}
    }
    kits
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
    if ability.gcd == Gcd::Off && ability.cooldown_ms == 0 && ability.cast_time_ms == 0 {
        errors.push(format!(
            "{at}: `cooldown_ms` is 0 on an instant off the global cooldown, so it could fire every tick"
        ));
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
    if ability.target_type == TargetType::SelfTarget {
        if ability.range_mm != 0 {
            errors.push(format!("{at}: `range_mm` must be 0 for a `Self` ability"));
        }
    } else {
        check_range(ability.range_mm, 1, MAX_RANGE_MM, &at, "range_mm", errors);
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
    let side = ability.area.as_ref().map(|area| area.affects);
    for (index, effect) in ability.effects.iter().enumerate() {
        let at = format!("{at} effect {}", index + 1);
        validate_effect(effect, ability, side, rules, &at, errors);
        // A shield's leaves are itself and its triggers, which may gain, as
        // are a dispel's (ADR 0105).
        let gains = !matches!(
            effect,
            EffectData::Shield { .. } | EffectData::Cleanse { .. } | EffectData::Purge { .. }
        ) && effect
            .leaves()
            .iter()
            .any(|effect| matches!(effect, EffectData::GainResource { .. }));
        if gains {
            errors.push(format!(
                "{at}: `GainResource` is only for a shield trigger (resource gains from abilities come with slice 1.9)"
            ));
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
            validate_condition(condition, &format!("{at} `condition`"), 1, errors);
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
                        EffectData::Immunity { .. } | EffectData::Parry { .. } => errors.push(
                            format!("{at}: an `Immunity` or `Parry` cannot be conditional"),
                        ),
                        EffectData::Cleanse { .. } | EffectData::Purge { .. } => errors.push(
                            format!("{at}: a `Cleanse` or `Purge` cannot be conditional"),
                        ),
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
        validate_condition(filter, &format!("{at} filter {}", index + 1), 1, errors);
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
        ShapeData::AroundCaster { .. } | ShapeData::AroundTarget { .. } | ShapeData::AtPoint { .. }
    ) {
        errors.push(format!(
            "{at}: a zone is a circle: its area's shape must be `AroundCaster`, `AroundTarget` or `AtPoint`"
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
                | EffectData::Cleanse { .. }
                | EffectData::Purge { .. }
                | EffectData::Charge { .. }
                | EffectData::Leap { .. }
                | EffectData::Dash { .. }
                | EffectData::Teleport { .. }
                | EffectData::TeleportTarget { .. }
                | EffectData::Swap { .. } => {
                    errors.push(format!(
                        "{at}: a zone rule holds plain effects (no `Conditional`, `Interrupt`, `Shield`, `GainResource`, `Immunity`, `Parry`, `Cleanse`, `Purge`, or a move of the caster or teleport; `Knockback` and `Pull` are allowed)"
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
        ConditionData::TargetHasAura { .. }
        | ConditionData::TargetLacksAura { .. }
        | ConditionData::CasterHasAura { .. }
        | ConditionData::TargetStunned
        | ConditionData::TargetLostControl => {}
    }
}

/// Whether a condition tests the spell's target (any part of an `Any` or
/// `All`), which a `Ground` cast does not have (ADR 0101).
fn reads_target(condition: &ConditionData) -> bool {
    match condition {
        ConditionData::Any { conditions } | ConditionData::All { conditions } => {
            conditions.iter().any(reads_target)
        }
        ConditionData::CasterHasAura { .. } => false,
        ConditionData::TargetHealthAbove { .. }
        | ConditionData::TargetHealthBelow { .. }
        | ConditionData::TargetHasAura { .. }
        | ConditionData::TargetLacksAura { .. }
        | ConditionData::TargetStunned
        | ConditionData::TargetLostControl => true,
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
            for effect in ability.leaves() {
                let (EffectData::Damage {
                    amount,
                    scale: Some(scale),
                    ..
                }
                | EffectData::Heal {
                    amount,
                    scale: Some(scale),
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
            if passive.effects.is_empty() || passive.effects.len() > crate::auras::MAX_SPELL_EFFECTS
            {
                errors.push(format!(
                    "{at}: `effects` must list 1 to {}",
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
                    } => {
                        validate_healing_done(*percent, missing_health.as_ref(), rules, &at, errors)
                    }
                }
            }
        }
        let gcd_passives = class
            .includes
            .iter()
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
    let over_time = |amount: u32, duration_ms: u32, tick_ms: u32, errors: &mut Vec<String>| {
        check_range(amount, 1, MAX_AMOUNT, at, "amount", errors);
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
        EffectData::Damage { amount, .. } => {
            harmful(errors, "Damage");
            check_range(amount, 1, MAX_AMOUNT, at, "amount", errors);
        }
        EffectData::Heal { amount, .. } => {
            helpful(errors, "Heal");
            check_range(amount, 1, MAX_AMOUNT, at, "amount", errors);
        }
        EffectData::DamageOverTime {
            amount,
            duration_ms,
            tick_interval_ms,
            ..
        } => {
            harmful(errors, "DamageOverTime");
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
            duration_ms,
            after_move,
            ..
        } => {
            harmful(errors, "ApplyCC");
            check_time(duration_ms, true, at, "duration_ms", errors);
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
        EffectData::GainResource { amount, .. } => {
            check_range(amount, 1, MAX_AMOUNT, at, "amount", errors);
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
            ..
        } => {
            use crate::forced::LeapTo;
            let longest = match to {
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
            };
            if !target_ok {
                errors.push(format!("{at}: a `Teleport` to `{to:?}` is {wants}"));
            }
            if distance {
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
        EffectData::TeleportTarget { offset_mm } => {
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
    let martial = is_martial(ability, rules);
    let not_martial = |kind: DispelType, at: &str, errors: &mut Vec<String>| {
        if martial && !matches!(kind, DispelType::Undispellable | DispelType::Bleed) {
            errors.push(format!(
                "{at}: a physical or martial ability's effects are never dispellable: `dispel` is `None` or `Bleed`, not `{}`",
                kind.name()
            ));
        }
    };
    if let Some(kind) = ability.dispel {
        not_martial(kind, at, errors);
    }
    let mut missing = false;
    for (index, effect) in ability.leaves().into_iter().enumerate() {
        let at = format!("{at} leaf {}", index + 1);
        if let Some(kind) = effect.own_dispel() {
            not_martial(kind, &at, errors);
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
