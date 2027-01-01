//! One spell of the rules, [`Spell`], its leaves and what can be read from
//! them.

use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spell {
    pub id: SpellId,
    pub name: &'static str,
    /// The class whose file defines it; `None` for a shared ability every
    /// playable class has (ADR 0104).
    pub class: Option<Class>,
    pub spell_type: SpellType,
    pub target: SpellTarget,

    pub resource_costs: Vec<ResourceAmount>,
    /// Paid in the caster's health on completion, never lethal (ADR 0108).
    pub health_cost: u32,
    /// Its heals reach its caster although it costs health (an exception
    /// to Lifeprice: Crimson Font, the user's request of 2026-12-21).
    pub heals_caster: bool,
    /// A finisher's spend (ADR 0108): all of the resource, at least the
    /// amount.
    pub spend_all: Option<(Resource, u32)>,
    /// What a finisher's spend gives back (the user's decision 2026-12-14).
    pub spend_refund: Option<SpendRefund>,

    pub cast_ticks: u32,
    pub cooldown_ticks: u32,

    // Separate from the spell's personal cooldown.
    pub gcd: GcdType,

    pub range: u16,
    /// The nearest a target or a ground point may be (ADR 0106); 0 is none.
    pub min_range: u16,
    /// The caster must face its target (ADR 0167).
    pub must_face: bool,
    /// The units the effects reach instead of the target alone (ADR 0100);
    /// `None` is single target.
    pub area: Option<Area>,

    // All conditions must pass unless Any is used.
    pub conditions: Vec<SpellCondition>,

    pub can_cast_while_moving: bool,
    /// Its spell school (data `school`, ADR 0107): an interrupt that stops
    /// a cast of it locks this school. `None` for a schoolless ability,
    /// which no lockout stops.
    pub school: Option<crate::schools::School>,
    /// A weapon blow (data `weapon`, ADR 0099): a disarm stops it, a
    /// silence does not; every other spell the other way round.
    pub weapon: bool,
    /// Crowd control, and its school's lockout, that do not stop it (data
    /// `usable_while`, ADR 0104, ADR 0107).
    pub usable_while: Vec<Hindrance>,
    /// The dispel type of the auras it leaves (data `dispel`, ADR 0105);
    /// `None` when the data names none (then every aura's effect names its
    /// own, or it leaves none; see `dispels`).
    pub dispel: Option<crate::dispel::DispelType>,
    /// The dispel type of each leaf's aura (ADR 0105): the effect's own
    /// `dispel`, else the ability's; by leaf index, as auras name effects.
    pub dispels: Vec<Option<crate::dispel::DispelType>>,
    /// Each leaf's own rules, by leaf index (ADR 0107, ADR 0108).
    pub leaf_rules: Vec<LeafRules>,
    /// What it needs or spends of the caster's summons (ADR 0110).
    pub summons: Option<SummonUse>,
    /// Resolves through the caster's companion (ADR 0111).
    pub relay: Option<Relay>,
    /// Using it never breaks its caster's stealth, nor does its damage
    /// (ADR 0112).
    pub keeps_stealth: bool,
    /// Its auras are on one unit at a time per caster (ADR 0118, M63:
    /// Bloodless Swoon): one landing ends the caster's others elsewhere.
    pub one_target: bool,
    /// Instant while its caster is stealthed (ADR 0112).
    pub instant_in_stealth: bool,
    /// Its cooldown when cast in combat (ADR 0112), if it differs.
    pub combat_cooldown_ticks: Option<u32>,
    /// Its bearer may never cancel its auras (data `no_cancel`, ADR 0146).
    pub no_cancel: bool,
    /// Pressed again in its own stealth, it ends it (data `toggle`, ADR
    /// 0146); `None` for an ability a press only casts.
    pub toggle: Option<Toggle>,
    /// Its target is the caster's bond partner, whatever the cast names
    /// (ADR 0113: Threadwalk).
    pub bond_partner: bool,
    /// Its uses held at once (ADR 0114); 0 for a plain cooldown. Each
    /// charge recharges over `cooldown_ticks`, one after another.
    pub charges: u32,
    /// Abilities whose cooldowns it starts as it is cast, and for how long
    /// at least (ADR 0114).
    pub shared_cooldown: (Vec<SpellId>, u32),
    /// Ticks after it lands within which its target's death refunds its
    /// resource cost (ADR 0114); 0 for none.
    pub refund_ticks: u32,
    /// One cast at a unit bearing the caster's aura of this spell ignores
    /// the cooldown, once per such aura (ADR 0114).
    pub free_at_aura: Option<SpellId>,
    /// A channel (ADR 0115): pulses over its cast time and an effect on
    /// completion; `None` for a plain cast.
    pub channel: Option<Channel>,
    /// How its debuffs spread (ADR 0116); `None` for a spell whose auras
    /// stay where they land.
    pub spread: Option<Spread>,
    /// What it does with its caster's anchors (ADR 0117), if anything.
    pub anchor: Option<crate::anchors::AnchorUse>,
    /// What casting it again in its aura's last ticks gives.
    pub renew: Option<Renew>,
    /// The hit that spending on its aura's bearer adds.
    pub on_spent: Option<OnSpent>,
    /// The ground zone its damage is shared in.
    pub zone_share: Option<ZoneShare>,
    pub effects: Vec<SpellEffect>,
}

/// A hit for what its caster spends on a bearer of the spell's aura (data
/// `on_spent`, ADR 0231): `effects` is its one `Damage`, for one point.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnSpent {
    pub resource: Resource,
    pub effects: Vec<SpellEffect>,
}

/// A share of a spell's damage for others in its caster's zone of `zone`
/// (data `zone_share`, ADR 0231).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZoneShare {
    pub zone: SpellId,
    pub percent: u32,
    pub max_targets: u8,
}

/// A renewal, from data `renew`: a recast at an aura of it with at most
/// `within_ticks` left adds its duration to them and gives the caster
/// `effects`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Renew {
    pub within_ticks: u32,
    pub effects: Vec<SpellEffect>,
}

/// A strain's spreading (ADR 0116, M60), from data `spread`: every
/// `every_ticks` of the match clock each carrier of the caster's debuffs
/// of the spell copies them to the nearest enemy within `radius_mm` and in
/// its sight that bears none, while fewer than `max_hosts` enemies bear
/// them; a copy keeps the carrier's time left, at most `copy_max_ticks`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spread {
    pub every_ticks: u32,
    pub radius_mm: u32,
    pub max_hosts: u32,
    pub copy_max_ticks: Option<u32>,
}

/// What one leaf of a spell carries beside its effect (ADR 0107, ADR
/// 0108): its spell school (its own, else the spell's), whether it is a
/// weapon blow (the spell's, unless the leaf names a school that is not
/// physical), what a finisher adds per point spent (an amount) or by
/// steps (crowd control time), and whether its pulses spare the last
/// health.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LeafRules {
    pub school: Option<crate::schools::School>,
    pub weapon: bool,
    pub per_spent: u32,
    /// A finisher's crowd control steps, `(at_least, add_ticks)`, in
    /// rising order; unused steps add nothing.
    pub steps: [(u32, u32); crate::data::MAX_SPENT_STEPS],
    pub non_lethal: bool,
    /// The percent of its damage that heals the caster (ADR 0113).
    pub leech_percent: u32,
    /// A pulse's damage as a percent of its bearer's maximum health, in
    /// place of its amount (ADR 0231); 0 without.
    pub health_percent: u32,
}

impl LeafRules {
    /// Whether a finisher's crowd control grows by steps.
    pub fn has_steps(&self) -> bool {
        self.steps[0].1 > 0
    }

    /// Ticks a finisher's crowd control gains for `spent` points: the
    /// highest step reached (ADR 0108).
    pub fn step_ticks(&self, spent: u32) -> u32 {
        self.steps
            .iter()
            .filter(|&&(at_least, add)| add > 0 && at_least <= spent)
            .map(|&(_, add)| add)
            .max()
            .unwrap_or(0)
    }

    /// The most ticks its steps add.
    pub fn most_step_ticks(&self) -> u32 {
        self.steps.iter().map(|&(_, add)| add).max().unwrap_or(0)
    }
}

/// Validated steps as `(at_least, add_ticks)`, the rest unused.
pub(super) fn steps_of(
    steps: &[crate::data::SpentStep],
) -> [(u32, u32); crate::data::MAX_SPENT_STEPS] {
    let mut out = [(0, 0); crate::data::MAX_SPENT_STEPS];
    for (slot, step) in out.iter_mut().zip(steps) {
        *slot = (step.at_least, crate::data::ticks(step.add_ms));
    }
    out
}

impl Spell {
    /// The rules of leaf `effect` (the spell's own school and weapon tag
    /// for a leaf it does not describe).
    pub fn leaf(&self, effect: usize) -> LeafRules {
        self.leaf_rules.get(effect).copied().unwrap_or(LeafRules {
            school: self.school,
            weapon: self.weapon,
            ..LeafRules::default()
        })
    }

    /// The dispel type of the aura its leaf `effect` leaves (ADR 0105).
    pub fn dispel_of(&self, effect: u8) -> Option<crate::dispel::DispelType> {
        self.dispels.get(usize::from(effect)).copied().flatten()
    }

    /// Every effect the spell may resolve, in order, with a `Conditional`'s
    /// branches in its place (`effects` before `otherwise`) and the
    /// `Conditional` itself left out. An aura's effect number indexes this.
    pub fn leaves(&self) -> Vec<&SpellEffect> {
        self.effects
            .iter()
            .flat_map(|effect| match effect {
                SpellEffect::Conditional {
                    effects, otherwise, ..
                } => effects.iter().chain(otherwise).collect::<Vec<_>>(),
                other => other.with_triggers(),
            })
            .chain(self.zone_rules().flat_map(|rule| &rule.effects))
            .chain(
                self.channel
                    .iter()
                    .flat_map(|channel| &channel.on_complete)
                    .flat_map(|effect| match effect {
                        SpellEffect::Conditional {
                            effects, otherwise, ..
                        } => effects.iter().chain(otherwise).collect::<Vec<_>>(),
                        other => other.with_triggers(),
                    }),
            )
            .collect()
    }

    /// The leaf number of a channel's first `on_complete` effect (ADR
    /// 0115): after its own effects' leaves and its zone's.
    pub fn completion_leaf(&self) -> usize {
        let on_complete = self.channel.as_ref().map_or(0, |channel| {
            channel
                .on_complete
                .iter()
                .map(|effect| match effect {
                    SpellEffect::Conditional {
                        effects, otherwise, ..
                    } => effects.len() + otherwise.len(),
                    other => other.with_triggers().len(),
                })
                .sum()
        });
        self.leaves().len() - on_complete
    }

    /// The rules of the zone its area leaves, in order (ADR 0102; none
    /// without one). Their effects follow the spell's own in
    /// [`Self::leaves`].
    pub fn zone_rules(&self) -> impl Iterator<Item = &crate::zones::ZoneRule> {
        self.area
            .iter()
            .flat_map(|area| &area.zone)
            .flat_map(|zone| &zone.rules)
    }

    /// Whether some effect of the spell applies `control`.
    pub fn applies_control(&self, control: Control) -> bool {
        self.leaves().into_iter().any(
            |effect| matches!(effect, SpellEffect::CrowdControl { control: c, .. } if *c == control),
        )
    }

    /// Whether some effect of the spell applies crowd control of any kind.
    pub fn applies_crowd_control(&self) -> bool {
        self.leaves()
            .into_iter()
            .any(|effect| matches!(effect, SpellEffect::CrowdControl { .. }))
    }

    /// Whether any of its effects applies a control that takes control
    /// away and that damage can break (ADR 0118,
    /// [`crate::auras::AuraSpec::pauses_attacks`]).
    pub fn applies_breakable_control(&self) -> bool {
        self.leaves().into_iter().any(|effect| {
            matches!(effect, SpellEffect::CrowdControl { control, rules, .. }
                if control.loses_control() && rules.damage_breaks())
        })
    }

    /// Whether casting it is a hostile action (ADR 0104: one that ends an
    /// immunity with `ends_on_hostile`): it targets an enemy, or its area
    /// reaches enemies only (a `Both` area neither harms nor heals).
    pub fn is_hostile(&self) -> bool {
        self.is_hostile_at(false)
    }

    /// [`Self::is_hostile`] cast at a unit, `at_enemy` when that unit is an
    /// enemy: a two-sided spell (ADR 0106) is hostile on an enemy only.
    pub fn is_hostile_at(&self, at_enemy: bool) -> bool {
        (at_enemy && self.target.either_side()) || self.is_hostile_by_type()
    }

    fn is_hostile_by_type(&self) -> bool {
        self.target == SpellTarget::Enemy
            || self
                .area
                .as_ref()
                .is_some_and(|area| area.affects == crate::area::Side::Enemies)
    }

    /// Whether it may be cast in a round's preparation phase (ADR 0119,
    /// the user's decision 2026-12-12: only friendly spells, on the caster
    /// and its allies). It may not when it targets an enemy, when its area
    /// or a zone it leaves reaches enemies (a `Both` area included), when
    /// its debuffs spread, or when any effect it resolves (a conditional's
    /// branches, its zone's, a dispel's triggers and a channel's
    /// completion included) harms a unit: damage, damage over
    /// time, crowd control, an interrupt, a purge, a resource drain, a
    /// knockback or a pull, or an aura that is a debuff, unless the spell
    /// lands on its caster alone (a self-only spell's own slow, say). A
    /// proc's or a shield's triggers are not judged: they answer blows
    /// and events of the round.
    /// A spell that takes either side is judged at its target as it is
    /// cast ([`crate::arena::Rejection::Preparation`]).
    pub fn friendly_only(&self) -> bool {
        let reaches_enemies = |side: crate::area::Side| side != crate::area::Side::Allies;
        if self.is_hostile_by_type()
            || self.spread.is_some()
            || self
                .area
                .as_ref()
                .is_some_and(|area| reaches_enemies(area.affects))
            || self.zone_rules().any(|rule| reaches_enemies(rule.affects))
        {
            return false;
        }
        let self_only = self.target == SpellTarget::SelfTarget && self.area.is_none();
        let mut effects = Vec::new();
        judged_effects(&self.effects, &mut effects);
        for rule in self.zone_rules() {
            judged_effects(&rule.effects, &mut effects);
        }
        if let Some(channel) = &self.channel {
            judged_effects(&channel.on_complete, &mut effects);
        }
        !effects.into_iter().any(|effect| match effect {
            // Another ability's aura (ADR 0102) is judged as that one.
            SpellEffect::ApplyAura { spell, effect } => spell
                .spell()
                .leaves()
                .get(usize::from(*effect))
                .is_some_and(|aura| harms(aura, self_only)),
            other => harms(other, self_only),
        })
    }

    /// Whether, cast at an enemy behind an enemy's wall, it strikes the wall
    /// (ADR 0232): a blow at one unit that does instant damage whatever the
    /// unit bears. Anything else needs its target in sight.
    pub fn strikes_walls(&self) -> bool {
        fn deals(effects: &[SpellEffect]) -> bool {
            effects.iter().any(|effect| match effect {
                SpellEffect::Damage { .. } => true,
                SpellEffect::Conditional { otherwise, .. } => deals(otherwise),
                _ => false,
            })
        }
        (self.target == SpellTarget::Enemy || self.target.either_side())
            && self.area.is_none()
            && self.channel.is_none()
            && self.caster_move().is_none()
            && deals(&self.effects)
    }

    /// The effect that moves its caster (a charge, leap, dash, teleport or
    /// swap, ADR 0106), if any: at most one, acting once per cast.
    pub fn caster_move(&self) -> Option<&SpellEffect> {
        self.effects.iter().find(|effect| effect.moves_caster())
    }

    /// Whether a root stops casting it (ADR 0106): its move of the caster
    /// says `blocked_by_root`.
    pub fn blocked_by_root(&self) -> bool {
        self.caster_move().is_some_and(|effect| match *effect {
            SpellEffect::SelfMove {
                blocked_by_root, ..
            }
            | SpellEffect::Teleport {
                blocked_by_root, ..
            }
            | SpellEffect::Swap {
                blocked_by_root, ..
            } => blocked_by_root,
            _ => false,
        })
    }

    /// Whether it may move a unit as `kind` (ADR 0106): a `Displaced` of
    /// it is one of its moves.
    pub fn displaces(&self, kind: crate::arena::Displacement) -> bool {
        use crate::arena::Displacement;
        self.leaves().into_iter().any(|effect| match *effect {
            SpellEffect::Knockback { .. } => kind == Displacement::Knockback,
            SpellEffect::Pull { .. } => kind == Displacement::Pull,
            SpellEffect::SelfMove { kind: own, .. } => kind == own,
            SpellEffect::Teleport { .. }
            | SpellEffect::TeleportTarget { .. }
            | SpellEffect::Swap { .. } => kind == Displacement::Teleport,
            _ => false,
        })
    }

    /// Whether it raises summons of `kind` (ADR 0110): a `Summoned` of it
    /// names that kind.
    pub fn raises(&self, kind: SummonId) -> bool {
        self.leaves()
            .into_iter()
            .any(|effect| matches!(*effect, SpellEffect::Summon { summon, .. } if summon == kind))
    }

    /// Whether casting it again while its caster holds its immunity ends
    /// that immunity (`cancel_on_recast`, ADR 0104).
    pub fn cancels_on_recast(&self) -> bool {
        self.leaves().into_iter().any(|effect| {
            matches!(effect, SpellEffect::Immunity { immunity, .. } if immunity.cancel_on_recast)
        })
    }

    /// Whether this is a weapon blow: its data says `weapon = true`
    /// (ADR 0099), whatever damage it deals.
    pub const fn is_weapon_blow(&self) -> bool {
        self.weapon
    }

    /// What the spell costs in `resource`.
    pub fn cost(&self, resource: Resource) -> u32 {
        self.resource_costs
            .iter()
            .filter(|cost| cost.resource == resource)
            .fold(0, |sum, cost| sum.saturating_add(cost.amount))
    }

    /// Most damage the spell's instant damage effects deal: a
    /// `Conditional` counts its larger branch, a scaled amount its cap.
    pub fn damage(&self) -> u32 {
        most(&self.effects, &|effect| match effect {
            SpellEffect::Damage { amount, scale, .. } => Some(capped(*amount, scale.as_ref())),
            _ => None,
        })
    }

    /// Most damage and healing the spell does in all, over time included
    /// (the action bar's tooltip number), as [`Self::damage`].
    pub fn power(&self) -> u32 {
        most(&self.effects, &|effect| match effect {
            SpellEffect::Damage { amount, scale, .. } | SpellEffect::Heal { amount, scale } => {
                Some(capped(*amount, scale.as_ref()))
            }
            SpellEffect::DamageOverTime { total_damage, .. } => Some(*total_damage),
            SpellEffect::HealOverTime { total_heal, .. } => Some(*total_heal),
            _ => None,
        })
    }

    /// Most healing of the spell's instant heal effects, as [`Self::damage`].
    pub fn heal(&self) -> u32 {
        most(&self.effects, &|effect| match effect {
            SpellEffect::Heal { amount, scale } => Some(capped(*amount, scale.as_ref())),
            _ => None,
        })
    }

    /// Lockout of the spell's interrupt, or 0 if it does not interrupt.
    pub fn interrupt_lockout_ticks(&self) -> u32 {
        self.effects
            .iter()
            .find_map(|effect| match effect {
                SpellEffect::Interrupt { lockout_ticks } => Some(*lockout_ticks),
                _ => None,
            })
            .unwrap_or(0)
    }

    pub fn active(id: SpellId, name: &'static str, class: Class) -> Self {
        Self {
            id,
            name,
            class: Some(class),
            spell_type: SpellType::Active,
            target: SpellTarget::Enemy,

            resource_costs: Vec::new(),
            health_cost: 0,
            heals_caster: false,
            spend_all: None,
            spend_refund: None,

            cast_ticks: 0,
            cooldown_ticks: 0,

            gcd: GcdType::Normal,

            range: 0,
            min_range: 0,
            must_face: false,
            area: None,

            conditions: Vec::new(),
            summons: None,
            relay: None,
            keeps_stealth: false,
            one_target: false,
            instant_in_stealth: false,
            combat_cooldown_ticks: None,
            no_cancel: false,
            toggle: None,
            bond_partner: false,
            charges: 0,
            shared_cooldown: (Vec::new(), 0),
            refund_ticks: 0,
            free_at_aura: None,
            channel: None,
            spread: None,
            anchor: None,
            renew: None,
            on_spent: None,
            zone_share: None,

            can_cast_while_moving: false,
            school: None,
            weapon: false,
            usable_while: Vec::new(),
            dispel: None,
            dispels: Vec::new(),
            leaf_rules: Vec::new(),
            effects: Vec::new(),
        }
    }

    pub fn passive(
        id: SpellId,
        name: &'static str,
        class: Class,
        effects: Vec<SpellEffect>,
    ) -> Self {
        Self {
            spell_type: SpellType::Passive,
            target: SpellTarget::NoTarget,
            gcd: GcdType::OffGcd,
            effects,
            ..Self::active(id, name, class)
        }
    }
}

/// The largest total `pick` gives `effects`: summed in order, a
/// `Conditional` counting its larger branch (ADR 0098).
fn most(effects: &[SpellEffect], pick: &dyn Fn(&SpellEffect) -> Option<u32>) -> u32 {
    effects
        .iter()
        .map(|effect| match effect {
            SpellEffect::Conditional {
                effects, otherwise, ..
            } => most(effects, pick).max(most(otherwise, pick)),
            effect => pick(effect).unwrap_or(0),
        })
        .fold(0, u32::saturating_add)
}

/// An amount at its most: a scaled one's cap.
fn capped(amount: u32, scale: Option<&AmountScale>) -> u32 {
    scale.map_or(amount, |scale| scale.max.max(amount))
}
