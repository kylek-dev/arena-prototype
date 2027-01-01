//! What an ability does, one [`EffectData`] per effect, and its triggers.

use super::*;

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
        /// Each pulse is this percent of its bearer's maximum health
        /// (ADR 0231; `amount` 0). Only for a `passive` ability, which
        /// hurts its own fighter. Default 0.
        #[serde(default)]
        health_percent: u32,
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
        /// While it holds the unit, its caster's own damage over time (and
        /// delayed curses) there neither pulses nor counts down, so it
        /// cannot break the control (ADR 0231: Inflict Dread). Default
        /// `false`.
        #[serde(default)]
        pause_own_periodic: bool,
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
        /// A slow that holds only steps away from its caster (ADR 0231):
        /// those within an arc this wide around straight away.
        #[serde(default)]
        fleeing_degrees: Option<u32>,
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
        /// Costs and decay never take the resource below this (one that
        /// holds less loses nothing; ADR 0231). Default 0.
        #[serde(default)]
        min_held: u32,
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
        /// shield strips), `Control` (crowd control), `RootsAndSlows`
        /// (roots and slows), `Displacement` and `InterruptsAndSilences`.
        /// Default none.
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
    /// Raises a wall across the caster's aim at the cast's point (ADR
    /// 0232), once per cast: `width_mm` long where there is room for it, at
    /// least `min_width_mm`. Solid after `rise_ms`, it stands `duration_ms`
    /// and falls `crumble_ms` after `health` damage broke it (0: nothing
    /// breaks it).
    RaiseWall {
        width_mm: u32,
        min_width_mm: u32,
        thickness_mm: u32,
        height_mm: u32,
        rise_ms: u32,
        duration_ms: u32,
        #[serde(default)]
        crumble_ms: u32,
        #[serde(default)]
        health: u32,
        #[serde(default = "yes")]
        blocks_walking: bool,
        #[serde(default = "yes")]
        blocks_sight: bool,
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
        /// `OnAllyLow` only: the share of health the ally falls below
        /// (`range_mm` is then how near it stands).
        #[serde(default)]
        below_percent: Option<u32>,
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
        /// How often an event it answers fires it, in percent, rolled from
        /// the match's seed. Default 100.
        #[serde(default = "always")]
        chance_percent: u32,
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
        /// A choice: each entry changes one ability its own way. Named in
        /// place of `abilities`, `tags` and the changes above; with
        /// `consume`, using any one of them spends the buff.
        #[serde(default)]
        each: Vec<AbilityChangeData>,
        #[serde(default)]
        dispel: Option<crate::dispel::DispelType>,
    },
    /// Takes the caster's auras of `ability` off the unit it reaches and
    /// deals the damage their pulses had left at once, at `percent` of it
    /// (ADR 0116, M61: Caustic Rupture's 150). Nothing without them.
    ConsumeAura {
        ability: String,
        #[serde(default = "always")]
        percent: u32,
    },
    /// One pulse of the caster's damage over time of `ability` on the
    /// target, at once, its time untouched (ADR 0231): a pulse like any
    /// other for what counts pulses. Nothing without it.
    TickAura {
        ability: String,
    },
    /// A stance (ADR 0231): a buff without a time that its ability puts on
    /// and, cast again, takes off. What it changes, other rules say
    /// (`while_aura`, `unless_aura`, `CasterHasAura`).
    Stance,
    /// A counter that grows with play (ADR 0231): the only effect of a
    /// `passive` ability that the class passive `Levels` names. Its level
    /// rises by `gain` and falls by `lose`, up to `max`; its buff shows
    /// while it has any.
    Levels {
        /// Gone this long after its last gain; left out, never.
        #[serde(default)]
        duration_ms: Option<u32>,
        max: u32,
        /// Uses (`Used`) a level takes.
        #[serde(default = "one")]
        per_level: u32,
        /// What each level gives its bearer, one number a level: cast
        /// speed, damage dealt, and what its shields hold.
        #[serde(default)]
        cast_speed_percent: Vec<u32>,
        #[serde(default)]
        damage_done_percent: Vec<u32>,
        #[serde(default)]
        shield_percent: Vec<u32>,
        /// What abilities get besides at `max`.
        #[serde(default)]
        top: Vec<AbilityChangeData>,
        gain: Vec<LevelGainData>,
        #[serde(default)]
        lose: Vec<LevelLossData>,
    },
    /// A debuff that does nothing while it lasts (ADR 0231): a mark other
    /// effects look for (`TargetHasAura`) and use up (`ConsumeAura`), or,
    /// with an `amount` or a `percent`, a delayed curse: as its time runs
    /// out it deals `amount` plus `percent` of the damage its caster dealt
    /// its bearer while it lasted. Dispelled it deals nothing and gives
    /// its caster `on_dispel` (`GainResource`, `ApplyAura`).
    Mark {
        duration_ms: u32,
        #[serde(default)]
        amount: u32,
        #[serde(default)]
        percent: u32,
        #[serde(default)]
        categories: Option<DamageCategories>,
        #[serde(default)]
        on_dispel: Vec<EffectData>,
        #[serde(default)]
        dispel: Option<crate::dispel::DispelType>,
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
    /// An ally (a player's fighter, not the bearer) within `range_mm`
    /// falling below `below_percent` of its health by this tick's damage
    /// and living (ADR 0231); the other unit is that ally.
    OnAllyLow,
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
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SplashData {
    pub radius_mm: u32,
    pub max_targets: u32,
    pub percent: u32,
    /// Only enemies bearing the caster's own aura of this ability (ADR
    /// 0231).
    #[serde(default)]
    pub bearing: Option<String>,
}

/// What raises a counter (`Levels`, ADR 0231).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "on", deny_unknown_fields)]
pub enum LevelGainData {
    /// A level for every `every_ms` in which some enemy always bore one of
    /// the fighter's auras of `abilities`; a gap starts the time over.
    Kept {
        abilities: Vec<String>,
        every_ms: u32,
    },
    /// A level for using one of `abilities` within `within_ms` of
    /// `resource` rising to `at_least`, once for each rise.
    Vented {
        resource: String,
        at_least: u32,
        within_ms: u32,
        abilities: Vec<String>,
    },
    /// One of the `per_level` uses for each completed cast of one of
    /// `abilities`.
    Used { abilities: Vec<String> },
}

/// What lowers a counter by `levels` (`Levels`, ADR 0231), at most once a
/// tick each.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "on", deny_unknown_fields)]
pub enum LevelLossData {
    /// The fighter's aura of one of `abilities` ran out on an enemy (not
    /// dispelled, and its bearer alive); with `last`, only if no enemy
    /// bears one any more.
    RanOut {
        abilities: Vec<String>,
        #[serde(default)]
        last: bool,
        levels: u32,
    },
    /// An enemy interrupted the fighter's cast.
    Interrupted { levels: u32 },
    /// `resource` rose to `at_least`.
    Reached {
        resource: String,
        at_least: u32,
        levels: u32,
    },
}

/// How a choice's buff changes one of its abilities (`each` of a
/// `ModifyAbilities`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AbilityChangeData {
    pub ability: String,
    #[serde(default)]
    pub instant: bool,
    #[serde(default)]
    pub amount_percent: i32,
    #[serde(default)]
    pub cost_percent: i32,
    /// It neither waits for its cooldown nor starts it.
    #[serde(default)]
    pub no_cooldown: bool,
    /// Its cast gates (`conditions`) need not hold.
    #[serde(default)]
    pub no_conditions: bool,
    #[serde(default)]
    pub splash: Option<SplashData>,
}

impl AbilityChangeData {
    /// Whether it changes anything.
    pub const fn changes(&self) -> bool {
        self.instant
            || self.amount_percent != 0
            || self.cost_percent != 0
            || self.no_cooldown
            || self.no_conditions
            || self.splash.is_some()
    }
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
            Self::DamageOverTime { .. } | Self::ApplyCC { .. } | Self::Mark { .. } => true,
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
            | Self::ModifyAbilities { dispel, .. }
            | Self::Mark { dispel, .. } => dispel,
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
                | Self::Mark { .. }
                | Self::Stance
                | Self::Levels { .. }
                | Self::Proc {
                    duration_ms: Some(_),
                    ..
                }
                | Self::CommandSummons { mark: true, .. }
        )
    }

    /// The duration a renewal adds to this effect's aura, for one a renewal
    /// may extend (`SpellEffect::renews` is the same list).
    pub const fn renewed_ms(&self) -> Option<u32> {
        match *self {
            Self::DamageOverTime { duration_ms, .. }
            | Self::HealOverTime { duration_ms, .. }
            | Self::MovementSpeed { duration_ms, .. }
            | Self::DamageDone { duration_ms, .. }
            | Self::DamageTaken { duration_ms, .. }
            | Self::HealingDone { duration_ms, .. }
            | Self::HealingTaken { duration_ms, .. } => Some(duration_ms),
            _ => None,
        }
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
