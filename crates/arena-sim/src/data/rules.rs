//! The shared rules of `combat.toml` ([`CombatRules`]): schools, resources,
//! shields, control, the hub, the round, crits, stats and area caps.

use super::*;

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
    /// Steps and a window of its own for being moved by enemies (ADR
    /// 0231); left out, it follows those above.
    #[serde(default)]
    pub displacement: Option<KindReturns>,
}

/// One DR kind's own steps and window ([`DiminishingReturns`]).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KindReturns {
    pub steps_percent: Vec<u32>,
    pub reset_window_ms: u32,
}

impl DiminishingReturns {
    /// The steps `kind` takes, and how long after its last application its
    /// window resets, milliseconds.
    pub fn of(&self, kind: DrKind) -> (&[u32], u32) {
        match (&self.displacement, kind) {
            (Some(own), DrKind::Displacement) => (&own.steps_percent, own.reset_window_ms),
            _ => (&self.steps_percent, self.reset_window_ms),
        }
    }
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
            pause_own_periodic,
            ..
        } = *effect
        else {
            return self.default_rules(Control::Stun);
        };
        crate::spells::ControlRules {
            pause_own_periodic,
            ..self
                .of(category)
                .rules(motion, breaks, immune.as_ref(), cure_own_periodic)
                .with_flee(flee_from)
        }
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
    pub(super) fn rules(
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
            pause_own_periodic: false,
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
    /// `Damage`, `Harmful`, `Control`, `RootsAndSlows`,
    /// `InterruptsAndSilences`, `Displacement`.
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
            interrupts_and_silences: self.to.contains(&ImmuneTo::InterruptsAndSilences),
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

impl CombatRules {
    pub const fn cast_buffer_ticks(&self) -> u8 {
        ticks(self.cast_buffer_ms) as u8
    }
}
