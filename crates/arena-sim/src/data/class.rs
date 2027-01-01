//! A class as its file writes it ([`ClassData`]): role, guide, resources and
//! their gains and decays, passives and weapon.

use super::*;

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
    /// The fighter keeps the counter of `ability`, a `passive` ability of
    /// the class with a `Levels` effect (ADR 0231).
    Levels { ability: String },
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
        /// Not while the fighter bears its own aura of this ability
        /// (ADR 0231).
        #[serde(default)]
        unless_aura: Option<String>,
    },
    /// For every whole `every` of `resource` (of the class) the fighter
    /// holds, its damage dealt changes by `damage_done` percent and its
    /// damage taken from others by `damage_taken` (ADR 0231), only while it
    /// bears its own aura of `while_aura`, or not of `unless_aura` (a
    /// stance).
    ResourcePower {
        resource: String,
        every: u32,
        #[serde(default)]
        damage_done: i32,
        #[serde(default)]
        damage_taken: i32,
        #[serde(default)]
        while_aura: Option<String>,
        #[serde(default)]
        unless_aura: Option<String>,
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

pub(super) const fn required_by_default() -> bool {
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
/// without dealing damage to an enemy (`NoDamageDealt`), without striking
/// one (`NoBlowDealt`: damage over time does not count) or without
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
    /// The pause, for `NoGain`, `NoDamageDealt`, `NoBlowDealt` and
    /// `NoSpellCompleted`.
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
    /// `after_ms` after a swing or spell of the fighter last struck an
    /// enemy; a pulse of damage over time is no blow (ADR 0231: Heat).
    NoBlowDealt,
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
    /// How long an enemy bears the fighter's aura for each gain
    /// (`OnBearing`).
    #[serde(default)]
    pub every_ms: Option<u32>,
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
    /// rate modifiers (ADR 0114: the Sunwarden's old 5 Zeal a second). At most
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
    /// Every `every_ms` that an enemy bears the fighter's aura of one of
    /// `abilities`, each enemy by its own clock, which stops while it
    /// bears none (ADR 0231: Soulwither's Souls).
    OnBearing,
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

impl ResourceData {
    /// The rules' resource, for a validated file.
    pub fn resource(&self) -> Resource {
        Resource::from_name(&self.id).expect("validated resource name")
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
