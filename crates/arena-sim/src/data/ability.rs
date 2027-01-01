//! One ability as the data writes it ([`AbilityData`]): target, area, zone,
//! conditions, channel, spread, costs and cooldown rules.

use super::*;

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
    /// (`assets/data/visuals/`), in the icon id's form (lowercase words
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
    /// Cast again by the same caster while its aura has at most `within_ms`
    /// left, it adds its full duration to the time left and gives the
    /// caster `effects`. Default none: a recast starts the aura over.
    #[serde(default)]
    pub renew: Option<RenewData>,
    /// While an enemy bears the caster's aura of this ability, what the
    /// caster spends of a resource on casts at it hits it again (ADR
    /// 0231). Default none.
    #[serde(default)]
    pub on_spent: Option<OnSpentData>,
    /// Cast at an enemy in the caster's ground zone of another ability, its
    /// damage reaches others in it for a share (ADR 0231). Default none.
    #[serde(default)]
    pub zone_share: Option<ZoneShareData>,
}

/// The further hit of `on_spent`: `damage` for each point of `resource` the
/// caster's cast at the bearer spent, all of it one blow of the aura's
/// ability.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OnSpentData {
    pub resource: String,
    pub damage: u32,
    pub categories: DamageCategories,
}

/// Who else an ability's damage reaches (`zone_share`): up to `max_targets`
/// other enemies in the same zone of `zone`, nearest to its target first,
/// each for `percent` of it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoneShareData {
    pub zone: String,
    pub percent: u32,
    pub max_targets: u32,
}

/// A renewal: what casting an ability again in its aura's last moments
/// gives. Cast earlier, the aura only starts over.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenewData {
    pub within_ms: u32,
    /// For the caster, once a cast however many units it renews on:
    /// `GainResource` and `ApplyAura` (a buff of a passive ability).
    #[serde(default)]
    pub effects: Vec<EffectData>,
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
    /// The caster holds at least `at_least` (default 0) and at most
    /// `at_most` (default no limit) of `resource` of its class. As a cast
    /// gate it is a minimum the cast does not spend; in an effect it reads
    /// what was held before this cast paid.
    CasterResource {
        resource: String,
        #[serde(default)]
        at_least: u32,
        #[serde(default)]
        at_most: Option<u32>,
    },
    /// The target is stunned.
    TargetStunned,
    /// The target has lost control (stunned, incapacitated or feared).
    TargetLostControl,
    /// The target is rooted or slowed (a negative `MovementSpeed` aura;
    /// stealth's own slower walk is no slow).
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
    /// The cast's own target bears the caster's own aura of `ability`,
    /// whichever unit of the area is being struck (ADR 0231: a brand that
    /// one enemy bears makes the sweep hit everyone harder). Only as a
    /// `Conditional`'s own condition, on an ability cast at a unit.
    CastTargetHasAura { ability: String },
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
    #[serde(default)]
    pub per_aura: u32,
    /// In place of `per_aura`, this percent of the amount (ADR 0231).
    #[serde(default)]
    pub percent: u32,
    /// Ability ids, each leaving an aura; each counts once.
    pub auras: Vec<String>,
    /// Default every aura's.
    #[serde(default)]
    pub max: Option<u32>,
}

impl ScaleData {
    /// What `amount` gains for each aura, and the most it reaches.
    pub fn resolve(&self, amount: u32) -> (u32, u32) {
        let share = u64::from(amount) * u64::from(self.percent) / 100;
        let per = u64::from(self.per_aura) + share;
        let all = u64::from(amount) + per * self.auras.len() as u64;
        let most = all.min(u64::from(MAX_AMOUNT)) as u32;
        (
            per.min(u64::from(MAX_AMOUNT)) as u32,
            self.max.unwrap_or(most),
        )
    }
}

/// A cleanse takes crowd control of its types unless its data says
/// `include_control = false` (ADR 0105).
pub(super) const fn include_control_default() -> bool {
    true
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
    /// Interrupts and silences: what stops a caster's casts without
    /// holding the caster (ADR 0231).
    InterruptsAndSilences,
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

    /// What its rules reward its caster with, beside its effects: a
    /// renewal's `effects` and its marks' `on_dispel` (no leaves of it).
    pub fn rewards(&self) -> Vec<&EffectData> {
        let dispelled = self.leaves().into_iter().flat_map(|effect| match effect {
            EffectData::Mark { on_dispel, .. } => &on_dispel[..],
            _ => &[],
        });
        self.renew
            .iter()
            .flat_map(|renew| &renew.effects)
            .chain(dispelled)
            .collect()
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
    pub(super) first: DamageCategory,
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

/// What `range_mm = "melee"` reads as until the loader puts the rules'
/// `melee_reach_mm` in its place ([`resolve_melee`]).
pub const MELEE_RANGE: u32 = u32::MAX;

/// An ability's `range_mm` or a unit attack's `reach_mm`: whole
/// millimetres, or `"melee"` ([`MELEE_RANGE`]).
pub(super) fn range_or_melee<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<u32, D::Error> {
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
pub(super) fn resolve_melee(
    abilities: &mut [AbilityData],
    units: &mut [UnitData],
    melee_reach_mm: u32,
) {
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
