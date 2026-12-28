//! Summoned units, companions and anchors, and how an ability uses them.

use super::*;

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
