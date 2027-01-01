//! A bot file as written: rules and their conditions.

use super::*;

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
    /// The target bears the bot's own aura of the rule's ability, in the
    /// last moments in which casting it again renews it (`renew`, ADR 0231):
    /// Soulwither's last 3 seconds. The rule's ability must have a `renew`.
    TargetRenewable,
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
