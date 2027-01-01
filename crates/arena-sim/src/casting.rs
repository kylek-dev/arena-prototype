use std::collections::BTreeMap;

use crate::arena::Position;
use crate::auras::Auras;
use crate::classes::Resource;
use crate::combat_state::{CastStart, CastStateError, CombatState};
use crate::conditions::{self, ResourcesView, UnitView};
use crate::spells::{Spell, SpellId, SpellTarget, SpellType};

// Use your arena's stable unit ID type here.
pub type UnitId = usize;

// Borrow the player's actual values, so paying costs updates the player.
pub struct CasterContext<'a> {
    pub id: UnitId,
    pub health: &'a mut u32,
    pub max_health: u32,
    pub resources: &'a mut BTreeMap<Resource, u32>,
    /// The caster's kit (ADR 0095): the only spells it may cast.
    pub known_spells: &'a [SpellId],
    /// The caster's auras, for conditions (ADR 0098).
    pub auras: &'a Auras,
    pub is_stunned: bool,

    /// An immunity keeps the caster from casting (ADR 0104).
    pub cannot_cast: bool,

    // True only when the current silence blocks THIS spell.
    // The arena supplies this using the spell's school/exemption rules.
    pub silence_blocks_spell: bool,

    // True only when a disarm blocks THIS spell (a weapon blow).
    pub disarm_blocks_spell: bool,

    pub is_moving: bool,

    /// The point a ground cast names, as the caster sees it (ADR 0101);
    /// `None` for a cast at a unit.
    pub ground: Option<GroundContext>,
}

/// A ground cast's point as its caster sees it (ADR 0101), supplied by the
/// arena from the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GroundContext {
    pub point: Position,
    /// From the caster, squared, in the units of `Spell::range`.
    pub distance_squared: u64,
    pub has_line_of_sight: bool,
    /// Whether the point is open floor: where a body could stand.
    pub on_floor: bool,
}

// Supply a fresh view from the arena when checking a target.
#[derive(Clone, Copy)]
pub struct TargetContext<'a> {
    pub id: UnitId,
    pub is_friendly: bool,
    pub health: u32,
    pub max_health: u32,

    // Use the same distance units as Spell.range, squared.
    pub distance_squared: u64,

    pub has_line_of_sight: bool,
    /// The caster faces it, within the melee arc (ADR 0167).
    pub faced: bool,
    pub is_stunned: bool,
    /// An enemy the caster may not target (ADR 0104): it holds an
    /// untargetable immunity.
    pub untargetable: bool,
    /// The target's auras, for conditions (ADR 0098).
    pub auras: &'a Auras,
}

// Returned when a spell is ready for effects.rs to resolve.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreparedCast {
    pub spell: Spell,
    pub caster_id: UnitId,
    pub target_id: Option<UnitId>,
    /// The ground point of a `Ground` spell (ADR 0101).
    pub point: Option<Position>,
    /// How far its caster turned the wall it raises (ADR 0232), set by the
    /// arena as it resolves; 0 for any other spell.
    pub turn: u16,
    /// What a finisher spent of its `spend_all` resource (ADR 0108), set
    /// when its costs are paid; 0 for any other spell.
    pub spent: u32,
    /// How many of the caster's summons the cast consumed (ADR 0110), set
    /// by the arena as it resolves; 0 for any other spell.
    pub consumed: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CastError {
    Timing(CastStateError),
    /// The spell is not in the caster's kit (ADR 0095).
    NotInKit,
    CasterDead,
    InvalidHealth,
    Stunned,
    Silenced,
    Disarmed,
    Moving,
    InvalidTarget,
    TargetDead,
    /// The target is an untargetable enemy (ADR 0104).
    Untargetable,
    /// An immunity keeps the caster from casting (ADR 0104).
    CannotAct,
    OutOfRange,
    /// The target or point is nearer than the spell's minimum range
    /// (ADR 0106).
    TooClose,
    NoLineOfSight,
    /// The caster faces away from the target of a melee blow (ADR 0167).
    NotFacing,
    /// A ground cast's point is not open floor (ADR 0101).
    InvalidPoint,
    ConditionNotMet,
    NotEnoughHealth,
    NotEnoughResource(Resource),
    InvalidResourceCost,
    StateMismatch,
}

#[derive(Default, Debug)]
pub struct CastingState {
    pending: Option<PreparedCast>,
}

impl CastingState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_pending(pending: Option<PreparedCast>) -> Self {
        Self { pending }
    }

    pub fn pending_cast(&self) -> Option<&PreparedCast> {
        self.pending.as_ref()
    }

    pub fn pending_target_id(&self) -> Option<UnitId> {
        self.pending.as_ref().and_then(|cast| cast.target_id)
    }

    /// Read-only pre-flight check matching [`Self::try_cast`] without mutating
    /// timers, health, or resources.
    pub fn can_cast(
        &self,
        combat: &CombatState,
        caster: &CasterContext<'_>,
        spell: &Spell,
        target: Option<&TargetContext<'_>>,
    ) -> Result<Option<UnitId>, CastError> {
        let (target_id, _) = self.validate_attempt(combat, caster, spell, target)?;
        Ok(target_id)
    }

    // Some = instant spell ready to resolve.
    // None = timed cast started.
    // Validation happens before resources or timers are changed.
    //
    // Costs (resources and health) are checked here but only charged for
    // instant spells. A timed cast re-checks and charges them on its
    // completion tick in [`Self::tick`], so an interrupted, cancelled, moved
    // or failed cast spends nothing (ADR 0048 amendment, rules version 6).
    pub fn try_cast(
        &mut self,
        combat: &mut CombatState,
        caster: &mut CasterContext<'_>,
        spell: &Spell,
        target: Option<&TargetContext<'_>>,
    ) -> Result<Option<PreparedCast>, CastError> {
        let (target_id, costs) = self.validate_attempt(combat, caster, spell, target)?;

        let prepared = PreparedCast {
            spell: spell.clone(),
            caster_id: caster.id,
            target_id,
            point: caster.ground.map(|ground| ground.point),
            turn: 0,
            spent: 0,
            consumed: 0,
        };

        let started = combat.start_cast(spell).map_err(CastError::Timing)?;

        match started {
            CastStart::Instant(_) => {
                let spent = pay_costs(caster, spell, &costs);
                Ok(Some(PreparedCast { spent, ..prepared }))
            }

            // A channel (ADR 0115) pays as it starts: its pulses act
            // before it ends, so ending it early refunds nothing.
            CastStart::Casting if spell.channel.is_some() => {
                let spent = pay_costs(caster, spell, &costs);
                self.pending = Some(PreparedCast { spent, ..prepared });
                Ok(None)
            }

            CastStart::Casting => {
                self.pending = Some(prepared);
                Ok(None)
            }
        }
    }

    fn validate_attempt(
        &self,
        combat: &CombatState,
        caster: &CasterContext<'_>,
        spell: &Spell,
        target: Option<&TargetContext<'_>>,
    ) -> Result<(Option<UnitId>, BTreeMap<Resource, u32>), CastError> {
        if spell.spell_type == SpellType::Passive {
            return Err(CastError::Timing(CastStateError::PassiveSpell));
        }

        if *caster.health == 0 {
            return Err(CastError::CasterDead);
        }

        if caster.max_health == 0 {
            return Err(CastError::InvalidHealth);
        }

        if !caster.known_spells.contains(&spell.id) {
            return Err(CastError::NotInKit);
        }

        let resolved = resolve_target(spell, caster, target)?;

        if self.pending.is_some() || combat.is_casting() {
            return Err(CastError::Timing(CastStateError::AlreadyCasting));
        }

        check_caster_can_act(spell, caster)?;

        let remaining_ticks = combat.cooldown_remaining(spell.id);
        if !cooldown_is_ready(remaining_ticks) {
            return Err(CastError::Timing(CastStateError::SpellCooldown {
                remaining_ticks,
            }));
        }

        combat.can_cast(spell).map_err(CastError::Timing)?;

        check_target_geometry(spell, caster, resolved.as_ref())?;

        check_conditions(spell, caster, resolved.as_ref())?;

        let costs = check_costs(spell, caster)?;

        Ok((resolved.map(|target| target.id), costs))
    }

    // Call once per simulation tick.
    // This also advances CombatState.
    //
    // Look up pending_target_id() in the arena instead of using
    // whichever target the player currently has selected.
    //
    // On the completion tick the spell's costs are re-checked and, only if the
    // cast resolves, charged to `caster`.
    pub fn tick(
        &mut self,
        combat: &mut CombatState,
        caster: &mut CasterContext<'_>,
        target: Option<&TargetContext<'_>>,
    ) -> Result<Option<PreparedCast>, CastError> {
        if self.pending.is_none() && combat.is_casting() {
            self.interrupt_cast(combat);
            let _ = combat.tick();

            return Err(CastError::StateMismatch);
        }

        let mut completion_costs = None;

        if let Some(pending) = self.pending.as_ref() {
            let active = combat.active_cast();

            if active.map(|cast| cast.spell_id) != Some(pending.spell.id)
                || pending.caster_id != caster.id
            {
                self.interrupt_cast(combat);
                let _ = combat.tick();

                return Err(CastError::StateMismatch);
            }

            // These can interrupt the cast immediately.
            let mut validation = check_caster(&pending.spell, caster);

            // Recheck the target, conditions and costs before completion.
            if validation.is_ok() && active.is_some_and(|cast| cast.remaining_ticks <= 1) {
                validation = validate_cast(&pending.spell, caster, target)
                    .and_then(|target_id| {
                        if target_id == pending.target_id
                            && caster.ground.map(|ground| ground.point) == pending.point
                        {
                            Ok(())
                        } else {
                            Err(CastError::InvalidTarget)
                        }
                    })
                    .and_then(|()| {
                        completion_costs = Some(check_costs(&pending.spell, caster)?);
                        Ok(())
                    });
            }

            if let Err(error) = validation {
                self.interrupt_cast(combat);
                let _ = combat.tick();

                return Err(error);
            }
        }

        // A cast about to complete must have passed the cost re-check above;
        // refuse before `combat.tick()` would start its cooldown.
        if self.pending.is_some()
            && completion_costs.is_none()
            && combat
                .active_cast()
                .is_some_and(|cast| cast.remaining_ticks <= 1)
        {
            self.interrupt_cast(combat);
            let _ = combat.tick();

            return Err(CastError::StateMismatch);
        }

        match combat.tick() {
            Some(id) => {
                let mut finished = self.pending.take().ok_or(CastError::StateMismatch)?;

                if finished.spell.id != id {
                    return Err(CastError::StateMismatch);
                }

                // Costs were re-checked above on this same tick.
                let costs = completion_costs.ok_or(CastError::StateMismatch)?;
                finished.spent = pay_costs(caster, &finished.spell, &costs);

                Ok(Some(finished))
            }

            None => Ok(None),
        }
    }

    // Route interrupts through here to keep both states synchronized.
    pub fn interrupt_cast(&mut self, combat: &mut CombatState) -> Option<SpellId> {
        self.pending = None;
        combat.interrupt_cast()
    }

    pub fn reset(&mut self, combat: &mut CombatState) {
        self.pending = None;
        combat.reset();
    }
}

/// Combines repeated costs per resource and confirms the caster can afford
/// them (and keep at least 1 HP after any health cost) without charging.
fn check_costs(
    spell: &Spell,
    caster: &CasterContext<'_>,
) -> Result<BTreeMap<Resource, u32>, CastError> {
    let mut costs = BTreeMap::<Resource, u32>::new();

    for cost in &spell.resource_costs {
        let total = costs.entry(cost.resource).or_insert(0);

        *total = total
            .checked_add(cost.amount)
            .ok_or(CastError::InvalidResourceCost)?;
    }

    for (resource, amount) in &costs {
        let available = caster.resources.get(resource).copied().unwrap_or(0);

        if available < *amount {
            return Err(CastError::NotEnoughResource(*resource));
        }
    }

    // A finisher needs at least its minimum (ADR 0108).
    if let Some((resource, min)) = spell.spend_all
        && caster.resources.get(&resource).copied().unwrap_or(0) < min
    {
        return Err(CastError::NotEnoughResource(resource));
    }

    // HP costs must leave at least 1 HP (ADR 0108: never lethal; a cast
    // it would kill is refused).
    if spell.health_cost >= *caster.health && spell.health_cost > 0 {
        return Err(CastError::NotEnoughHealth);
    }

    Ok(costs)
}

/// Charges costs already confirmed by [`check_costs`] on the same state,
/// returning what a finisher spent of its `spend_all` resource (all of it,
/// ADR 0108; 0 for any other spell), and gives back its refund, if any. A health cost is taken from health
/// directly: shields and damage modifiers never lower it.
fn pay_costs(
    caster: &mut CasterContext<'_>,
    spell: &Spell,
    costs: &BTreeMap<Resource, u32>,
) -> u32 {
    *caster.health = caster.health.saturating_sub(spell.health_cost);

    for (resource, &amount) in costs {
        if let Some(current) = caster.resources.get_mut(resource) {
            *current = current.saturating_sub(amount);
        }
    }

    let spent = spell.spend_all.map_or(0, |(resource, _)| {
        caster
            .resources
            .get_mut(&resource)
            .map_or(0, std::mem::take)
    });
    // A finisher's refund (the user's decision 2026-12-14), as it pays:
    // by what it spent, up to the resource's cap; no gain rule changes it.
    if let Some(refund) = spell.spend_refund
        && let Some(current) = caster.resources.get_mut(&refund.resource)
    {
        crate::effects::gain_resource(current, refund.max, refund.of(spent));
    }
    spent
}

/// What may end a channel each tick (ADR 0115): what stops a timed cast
/// in its caster (death, crowd control, a silence or lockout of its
/// school, a disarm of a weapon blow, an immunity that keeps it from
/// acting, moving unless it is cast while moving). Its target, range,
/// conditions and costs are judged only as it starts.
pub fn check_channel(spell: &Spell, caster: &CasterContext<'_>) -> Result<(), CastError> {
    check_caster(spell, caster)
}

fn check_caster(spell: &Spell, caster: &CasterContext<'_>) -> Result<(), CastError> {
    if *caster.health == 0 {
        return Err(CastError::CasterDead);
    }

    if caster.max_health == 0 {
        return Err(CastError::InvalidHealth);
    }

    check_caster_can_act(spell, caster)
}

fn check_caster_can_act(spell: &Spell, caster: &CasterContext<'_>) -> Result<(), CastError> {
    if caster.cannot_cast {
        return Err(CastError::CannotAct);
    }

    if caster.is_stunned {
        return Err(CastError::Stunned);
    }

    if caster.silence_blocks_spell {
        return Err(CastError::Silenced);
    }

    if caster.disarm_blocks_spell {
        return Err(CastError::Disarmed);
    }

    if caster.is_moving && spell.cast_ticks > 0 && !spell.can_cast_while_moving {
        return Err(CastError::Moving);
    }

    Ok(())
}

pub fn cooldown_is_ready(remaining_ticks: u32) -> bool {
    remaining_ticks == 0
}

fn resolve_target<'a>(
    spell: &Spell,
    caster: &'a CasterContext<'_>,
    target: Option<&'a TargetContext<'a>>,
) -> Result<Option<TargetContext<'a>>, CastError> {
    let self_target = TargetContext {
        id: caster.id,
        is_friendly: true,
        health: *caster.health,
        max_health: caster.max_health,
        distance_squared: 0,
        has_line_of_sight: true,
        faced: true,
        is_stunned: caster.is_stunned,
        untargetable: false,
        auras: caster.auras,
    };

    // A point only for a ground spell, and a ground spell only at a point
    // (ADR 0101; the wire refuses both already).
    if caster.ground.is_some() != (spell.target == SpellTarget::Ground) {
        return Err(CastError::InvalidTarget);
    }

    let resolved = match spell.target {
        SpellTarget::NoTarget | SpellTarget::Ground => None,

        SpellTarget::SelfTarget => Some(self_target),

        SpellTarget::Enemy
        | SpellTarget::Friendly
        | SpellTarget::FriendlyNotSelf
        | SpellTarget::EnemyOrFriendly
        | SpellTarget::EnemyOrFriendlyNotSelf => {
            let requested = target.ok_or(CastError::InvalidTarget)?;

            // "Friendly (not self)" refuses the caster (ADR 0100), and so
            // does "Enemy or Friendly (not self)" (ADR 0106).
            if requested.id == caster.id
                && matches!(
                    spell.target,
                    SpellTarget::FriendlyNotSelf | SpellTarget::EnemyOrFriendlyNotSelf
                )
            {
                return Err(CastError::InvalidTarget);
            }

            let target = if requested.id == caster.id {
                self_target
            } else {
                *requested
            };

            // A two-sided spell takes either side (ADR 0106).
            let needs_friendly = spell.target != SpellTarget::Enemy;

            if !spell.target.either_side() && target.is_friendly != needs_friendly {
                return Err(CastError::InvalidTarget);
            }

            Some(target)
        }
    };

    if let Some(target) = resolved.as_ref() {
        if target.health == 0 {
            return Err(CastError::TargetDead);
        }

        if target.untargetable {
            return Err(CastError::Untargetable);
        }

        if target.max_health == 0 {
            return Err(CastError::InvalidHealth);
        }
    }

    Ok(resolved)
}

fn check_target_geometry(
    spell: &Spell,
    caster: &CasterContext<'_>,
    resolved: Option<&TargetContext<'_>>,
) -> Result<(), CastError> {
    // A ground point (ADR 0101): within range of the caster, then open
    // floor, then in its sight.
    let min_range = u64::from(spell.min_range);
    if let Some(ground) = caster.ground {
        let range = u64::from(spell.range);

        if ground.distance_squared > range * range {
            return Err(CastError::OutOfRange);
        }

        if ground.distance_squared < min_range * min_range {
            return Err(CastError::TooClose);
        }

        if !ground.on_floor {
            return Err(CastError::InvalidPoint);
        }

        if !ground.has_line_of_sight {
            return Err(CastError::NoLineOfSight);
        }
    }

    if let Some(target) = resolved
        && target.id != caster.id
    {
        let range = u64::from(spell.range);

        if target.distance_squared > range * range {
            return Err(CastError::OutOfRange);
        }

        if target.distance_squared < min_range * min_range {
            return Err(CastError::TooClose);
        }

        if !target.has_line_of_sight {
            return Err(CastError::NoLineOfSight);
        }

        if spell.must_face && !target.faced {
            return Err(CastError::NotFacing);
        }
    }

    Ok(())
}

/// Every condition of the spell holds; one on the caster's own resource is
/// refused as too little of it, not as a wrong target.
fn check_conditions(
    spell: &Spell,
    caster: &CasterContext<'_>,
    target: Option<&TargetContext<'_>>,
) -> Result<(), CastError> {
    let unmet = spell
        .conditions
        .iter()
        .find(|condition| !condition_met(condition, caster, target));
    match unmet {
        None => Ok(()),
        Some(crate::spells::SpellCondition::CasterResource {
            resource, at_least, ..
        }) if caster
            .resources
            .get(resource)
            .is_none_or(|held| held < at_least) =>
        {
            Err(CastError::NotEnoughResource(*resource))
        }
        Some(_) => Err(CastError::ConditionNotMet),
    }
}

fn validate_cast(
    spell: &Spell,
    caster: &CasterContext<'_>,
    target: Option<&TargetContext<'_>>,
) -> Result<Option<UnitId>, CastError> {
    check_caster(spell, caster)?;

    if !caster.known_spells.contains(&spell.id) {
        return Err(CastError::NotInKit);
    }

    let resolved = resolve_target(spell, caster, target)?;
    check_target_geometry(spell, caster, resolved.as_ref())?;

    check_conditions(spell, caster, resolved.as_ref())?;

    Ok(resolved.map(|target| target.id))
}

fn condition_met(
    condition: &crate::spells::SpellCondition,
    caster: &CasterContext<'_>,
    target: Option<&TargetContext<'_>>,
) -> bool {
    let caster = UnitView {
        id: caster.id,
        health: *caster.health,
        max_health: caster.max_health,
        auras: caster.auras,
        resources: ResourcesView::Map(caster.resources),
    };
    let target = target.map(|target| UnitView {
        id: target.id,
        health: target.health,
        max_health: target.max_health,
        auras: target.auras,
        resources: ResourcesView::None,
    });
    conditions::holds(condition, caster, target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classes::Class;
    use crate::spells::{ResourceAmount, SpellCondition, SpellId};

    fn enemy_target(distance: u64, los: bool) -> TargetContext<'static> {
        TargetContext {
            id: 1,
            is_friendly: false,
            health: 100,
            max_health: 100,
            distance_squared: distance * distance,
            has_line_of_sight: los,
            faced: true,
            is_stunned: false,
            untargetable: false,
            auras: &Auras::EMPTY,
        }
    }

    fn resources(mana: u32) -> BTreeMap<Resource, u32> {
        BTreeMap::from([(Resource::Mana, mana)])
    }

    #[test]
    fn timed_cast_charges_nothing_at_start_and_pays_once_on_completion() {
        let mut combat = CombatState::new();
        let mut casting = CastingState::new();
        let bolt = SpellId::named("rift_bolt").definition();
        let mut health = 100u32;
        let mut pool = resources(100);
        let target = enemy_target(6_000, true);

        let mut caster = CasterContext {
            id: 0,
            health: &mut health,
            max_health: 100,
            resources: &mut pool,
            known_spells: SpellId::all(),
            auras: &Auras::EMPTY,
            is_stunned: false,
            cannot_cast: false,
            silence_blocks_spell: false,
            disarm_blocks_spell: false,
            is_moving: false,
            ground: None,
        };

        assert_eq!(
            casting.try_cast(&mut combat, &mut caster, &bolt, Some(&target)),
            Ok(None)
        );
        assert_eq!(caster.resources.get(&Resource::Mana), Some(&100));
        for _ in 1..SpellId::named("rift_bolt").spell().cast_ticks {
            assert_eq!(
                casting.tick(&mut combat, &mut caster, Some(&target)),
                Ok(None)
            );
            assert_eq!(caster.resources.get(&Resource::Mana), Some(&100));
        }
        let finished = casting
            .tick(&mut combat, &mut caster, Some(&target))
            .unwrap()
            .expect("cast completes");
        assert_eq!(finished.spell.id, SpellId::named("rift_bolt"));
        assert_eq!(caster.resources.get(&Resource::Mana), Some(&65));
        assert_eq!(*caster.health, 100);
        assert!(casting.pending_cast().is_none());
    }

    #[test]
    fn completion_rechecks_costs_and_spends_nothing_when_unaffordable() {
        let mut combat = CombatState::new();
        let mut casting = CastingState::new();
        let mut spell = SpellId::named("rift_bolt").definition();
        spell.health_cost = 30;
        let mut health = 100u32;
        let mut pool = resources(100);
        let target = enemy_target(6_000, true);

        let mut caster = CasterContext {
            id: 0,
            health: &mut health,
            max_health: 100,
            resources: &mut pool,
            known_spells: SpellId::all(),
            auras: &Auras::EMPTY,
            is_stunned: false,
            cannot_cast: false,
            silence_blocks_spell: false,
            disarm_blocks_spell: false,
            is_moving: false,
            ground: None,
        };

        // Resource drained mid-cast: completion fails and spends nothing.
        assert_eq!(
            casting.try_cast(&mut combat, &mut caster, &spell, Some(&target)),
            Ok(None)
        );
        for _ in 1..SpellId::named("rift_bolt").spell().cast_ticks {
            assert_eq!(
                casting.tick(&mut combat, &mut caster, Some(&target)),
                Ok(None)
            );
        }
        *caster.resources.get_mut(&Resource::Mana).unwrap() = 34;
        assert_eq!(
            casting.tick(&mut combat, &mut caster, Some(&target)),
            Err(CastError::NotEnoughResource(Resource::Mana))
        );
        assert!(casting.pending_cast().is_none());
        assert!(!combat.is_casting());
        assert_eq!(caster.resources.get(&Resource::Mana), Some(&34));
        assert_eq!(*caster.health, 100);
        assert_eq!(combat.cooldown_remaining(SpellId::named("rift_bolt")), 0);

        // Health dropped mid-cast so the health cost would be lethal.
        *caster.resources.get_mut(&Resource::Mana).unwrap() = 100;
        while combat.gcd_remaining() > 0 {
            let _ = casting.tick(&mut combat, &mut caster, Some(&target));
        }
        assert_eq!(
            casting.try_cast(&mut combat, &mut caster, &spell, Some(&target)),
            Ok(None)
        );
        assert_eq!(*caster.health, 100);
        for _ in 1..SpellId::named("rift_bolt").spell().cast_ticks {
            assert_eq!(
                casting.tick(&mut combat, &mut caster, Some(&target)),
                Ok(None)
            );
        }
        *caster.health = 30;
        assert_eq!(
            casting.tick(&mut combat, &mut caster, Some(&target)),
            Err(CastError::NotEnoughHealth)
        );
        assert!(casting.pending_cast().is_none());
        assert!(!combat.is_casting());
        assert_eq!(combat.cooldown_remaining(SpellId::named("rift_bolt")), 0);
        assert_eq!(*caster.health, 30);
        assert_eq!(caster.resources.get(&Resource::Mana), Some(&100));

        // Affordable at completion: both costs are charged exactly once.
        *caster.health = 100;
        while combat.gcd_remaining() > 0 {
            let _ = casting.tick(&mut combat, &mut caster, Some(&target));
        }
        assert_eq!(
            casting.try_cast(&mut combat, &mut caster, &spell, Some(&target)),
            Ok(None)
        );
        for _ in 1..SpellId::named("rift_bolt").spell().cast_ticks {
            let _ = casting.tick(&mut combat, &mut caster, Some(&target));
        }
        assert!(
            casting
                .tick(&mut combat, &mut caster, Some(&target))
                .unwrap()
                .is_some()
        );
        assert_eq!(*caster.health, 70);
        assert_eq!(caster.resources.get(&Resource::Mana), Some(&65));
    }

    #[test]
    fn timed_cast_spends_nothing_and_rechecks_range_and_los_at_completion() {
        let mut combat = CombatState::new();
        combat.set_haste_percentage(23);
        let mut casting = CastingState::new();
        let bolt = SpellId::named("rift_bolt").definition();
        let mut health = 100u32;
        let mut pool = resources(100);
        let target = enemy_target(6_000, true);

        let mut caster = CasterContext {
            id: 0,
            health: &mut health,
            max_health: 100,
            resources: &mut pool,
            known_spells: SpellId::all(),
            auras: &Auras::EMPTY,
            is_stunned: false,
            cannot_cast: false,
            silence_blocks_spell: false,
            disarm_blocks_spell: false,
            is_moving: false,
            ground: None,
        };

        assert_eq!(
            casting.try_cast(&mut combat, &mut caster, &bolt, Some(&target)),
            Ok(None)
        );
        assert_eq!(caster.resources.get(&Resource::Mana), Some(&100));
        assert_eq!(casting.pending_target_id(), Some(1));

        // Walk out of range on the final tick: cast fails, no resource is spent,
        // and Rift Bolt's personal cooldown does NOT start.
        for _ in 1..SpellId::named("rift_bolt").spell().cast_ticks {
            assert_eq!(
                casting.tick(&mut combat, &mut caster, Some(&target)),
                Ok(None)
            );
        }
        let far = enemy_target(12_001, true);
        assert_eq!(
            casting.tick(&mut combat, &mut caster, Some(&far)),
            Err(CastError::OutOfRange)
        );
        assert!(casting.pending_cast().is_none());
        assert_eq!(caster.resources.get(&Resource::Mana), Some(&100));
        assert_eq!(combat.cooldown_remaining(SpellId::named("rift_bolt")), 0);

        // Start again and lose LoS on the completion tick.
        while combat.gcd_remaining() > 0 {
            let _ = casting.tick(&mut combat, &mut caster, Some(&target));
        }
        assert_eq!(
            casting.try_cast(&mut combat, &mut caster, &bolt, Some(&target)),
            Ok(None)
        );
        for _ in 1..SpellId::named("rift_bolt").spell().cast_ticks {
            assert_eq!(
                casting.tick(&mut combat, &mut caster, Some(&target)),
                Ok(None)
            );
        }
        let blocked = enemy_target(6_000, false);
        assert_eq!(
            casting.tick(&mut combat, &mut caster, Some(&blocked)),
            Err(CastError::NoLineOfSight)
        );
        assert_eq!(caster.resources.get(&Resource::Mana), Some(&100));
        assert_eq!(combat.cooldown_remaining(SpellId::named("rift_bolt")), 0);
    }

    #[test]
    fn movement_interrupts_stationary_casts_immediately_and_failed_attempts_leave_state_intact() {
        let mut combat = CombatState::new();
        let mut casting = CastingState::new();
        let bolt = SpellId::named("rift_bolt").definition();
        let mut health = 100u32;
        let mut pool = resources(20); // too little for Rift Bolt (35)
        let target = enemy_target(5_000, true);

        let mut caster = CasterContext {
            id: 0,
            health: &mut health,
            max_health: 100,
            resources: &mut pool,
            known_spells: SpellId::all(),
            auras: &Auras::EMPTY,
            is_stunned: false,
            cannot_cast: false,
            silence_blocks_spell: false,
            disarm_blocks_spell: false,
            is_moving: false,
            ground: None,
        };

        assert_eq!(
            casting.try_cast(&mut combat, &mut caster, &bolt, Some(&target)),
            Err(CastError::NotEnoughResource(Resource::Mana))
        );
        assert_eq!(caster.resources.get(&Resource::Mana), Some(&20));
        assert_eq!(combat.gcd_remaining(), 0);

        *caster.resources.get_mut(&Resource::Mana).unwrap() = 100;
        caster.is_moving = true;
        assert_eq!(
            casting.try_cast(&mut combat, &mut caster, &bolt, Some(&target)),
            Err(CastError::Moving)
        );
        assert_eq!(caster.resources.get(&Resource::Mana), Some(&100));

        caster.is_moving = false;
        assert_eq!(
            casting.try_cast(&mut combat, &mut caster, &bolt, Some(&target)),
            Ok(None)
        );
        caster.is_moving = true;
        assert_eq!(
            casting.tick(&mut combat, &mut caster, Some(&target)),
            Err(CastError::Moving)
        );
        assert!(!combat.is_casting());
        assert_eq!(caster.resources.get(&Resource::Mana), Some(&100));
    }

    #[test]
    fn repeated_costs_health_costs_and_conditions_are_enforced_strictly() {
        let mut combat = CombatState::new();
        let mut casting = CastingState::new();
        let mut spell = Spell::active(SpellId::named("pulse"), "Blood Pact", Class::DEFAULT);
        spell.range = 6_000;
        spell.resource_costs = vec![
            ResourceAmount {
                resource: Resource::Mana,
                amount: 30,
            },
            ResourceAmount {
                resource: Resource::Mana,
                amount: 25,
            },
        ];
        spell.health_cost = 50;
        spell.conditions = vec![SpellCondition::All(vec![
            SpellCondition::TargetHealthBelow(50),
            SpellCondition::Any(vec![
                SpellCondition::TargetIsStunned,
                SpellCondition::CasterHasAura(SpellId::named("mend")),
            ]),
        ])];

        let mut health = 50u32; // HP cost 50 would leave 0 HP -> rejected
        let mut pool = resources(54); // combined resource cost is 55
        let mut target = enemy_target(3_000, true);
        target.health = 50; // strictly below 50% requires < 50
        let mended = Auras::from_list(&[crate::auras::Aura {
            spell: SpellId::named("mend"),
            effect: 0,
            caster: 0,
            remaining_ticks: 10,
            amount: 0,
        }])
        .unwrap();

        let mut caster = CasterContext {
            id: 0,
            health: &mut health,
            max_health: 100,
            resources: &mut pool,
            known_spells: SpellId::all(),
            auras: &mended,
            is_stunned: false,
            cannot_cast: false,
            silence_blocks_spell: false,
            disarm_blocks_spell: false,
            is_moving: false,
            ground: None,
        };

        assert_eq!(
            casting.try_cast(&mut combat, &mut caster, &spell, Some(&target)),
            Err(CastError::ConditionNotMet)
        );
        target.health = 49;
        assert_eq!(
            casting.try_cast(&mut combat, &mut caster, &spell, Some(&target)),
            Err(CastError::NotEnoughResource(Resource::Mana))
        );
        *caster.resources.get_mut(&Resource::Mana).unwrap() = 55;
        assert_eq!(
            casting.try_cast(&mut combat, &mut caster, &spell, Some(&target)),
            Err(CastError::NotEnoughHealth)
        );
        *caster.health = 51;
        let prepared = casting
            .try_cast(&mut combat, &mut caster, &spell, Some(&target))
            .unwrap()
            .unwrap();
        assert_eq!(prepared.target_id, Some(1));
        assert_eq!(*caster.health, 1);
        assert_eq!(caster.resources.get(&Resource::Mana), Some(&0));
    }

    #[test]
    fn state_mismatch_resynchronizes_combat_and_casting_states() {
        let mut combat = CombatState::new();
        let mut casting = CastingState::new();
        let bolt = SpellId::named("rift_bolt").definition();
        let mut health = 100u32;
        let mut pool = resources(100);
        let target = enemy_target(5_000, true);
        let mut caster = CasterContext {
            id: 0,
            health: &mut health,
            max_health: 100,
            resources: &mut pool,
            known_spells: SpellId::all(),
            auras: &Auras::EMPTY,
            is_stunned: false,
            cannot_cast: false,
            silence_blocks_spell: false,
            disarm_blocks_spell: false,
            is_moving: false,
            ground: None,
        };

        // Start cast directly on combat without going through casting.
        combat.start_cast(&bolt).unwrap();
        assert_eq!(
            casting.tick(&mut combat, &mut caster, Some(&target)),
            Err(CastError::StateMismatch)
        );
        assert!(!combat.is_casting());
    }

    /// A spell outside the caster's kit is refused before anything else is
    /// checked or paid (ADR 0095), from a standing start and through the
    /// read-only check alike.
    #[test]
    fn a_spell_outside_the_kit_is_refused() {
        let mut combat = CombatState::new();
        let mut casting = CastingState::new();
        let bolt = SpellId::named("rift_bolt").definition();
        let kit = [SpellId::named("pulse")];
        let mut health = 100u32;
        let mut pool = resources(100);
        let target = enemy_target(5_000, true);
        let mut caster = CasterContext {
            id: 0,
            health: &mut health,
            max_health: 100,
            resources: &mut pool,
            known_spells: &kit,
            auras: &Auras::EMPTY,
            is_stunned: false,
            cannot_cast: false,
            silence_blocks_spell: false,
            disarm_blocks_spell: false,
            is_moving: false,
            ground: None,
        };
        assert_eq!(
            casting.can_cast(&combat, &caster, &bolt, Some(&target)),
            Err(CastError::NotInKit)
        );
        assert_eq!(
            casting.try_cast(&mut combat, &mut caster, &bolt, Some(&target)),
            Err(CastError::NotInKit)
        );
        assert!(!combat.is_casting());
        assert_eq!(caster.resources.get(&Resource::Mana), Some(&100));
    }
}
