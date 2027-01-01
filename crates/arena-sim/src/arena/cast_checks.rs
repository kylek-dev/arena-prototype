//! Whether a cast or an attack may start, and what a cast costs its caster
//! (cooldowns, free casts, lockouts, silence, disarm).

use super::*;

/// Longest cast buffer in ticks (`cast_buffer_ms` in combat data; 400 ms is
/// 12 ticks at 30 Hz). A cast intent sent this close to the end of the
/// sender's GCD or active cast is held and fires on the tick they end (ADR 0058).
pub fn max_cast_buffer_ticks() -> u8 {
    crate::data::CombatData::embedded()
        .rules()
        .cast_buffer_ticks()
}

impl Arena {
    /// Whether `actor`'s cast of `spell` at `target` would be free of its
    /// cooldown now (ADR 0114: `free_at_aura`, Shade Pact's Shadeslip),
    /// neither waiting for it nor starting it. An action bar shows such a
    /// spell ready. The ledger is in no snapshot (ADR 0114): a network
    /// client puts the free casts it saw spent, or was told of on joining
    /// again, on its rebuilt fighter (`Session::spent_free_casts`), or
    /// this cannot see them.
    pub fn is_free_cast(&self, actor: usize, spell: SpellId, target: Option<usize>) -> bool {
        free_cast(&self.fighters, actor, spell, target).is_some()
    }

    /// Read-only validation of `actor` casting `spell` at `target` (standing still).
    pub fn can_cast(
        &self,
        actor: usize,
        spell: SpellId,
        target: Option<usize>,
    ) -> Result<(), Rejection> {
        self.check_cast(actor, spell, target, None, 0)
    }

    /// Read-only validation of `actor` casting the ground spell `spell` at
    /// `point` (standing still, ADR 0101).
    pub fn can_cast_at(
        &self,
        actor: usize,
        spell: SpellId,
        point: Position,
    ) -> Result<(), Rejection> {
        self.can_cast_turned(actor, spell, point, 0)
    }

    /// [`Self::can_cast_at`] with the wall the spell raises turned by `turn`
    /// (ADR 0232).
    pub fn can_cast_turned(
        &self,
        actor: usize,
        spell: SpellId,
        point: Position,
        turn: u16,
    ) -> Result<(), Rejection> {
        self.check_cast(actor, spell, None, Some(point), turn)
    }

    /// The read-only check behind [`Self::can_cast`], with `moving` this
    /// tick's movement (`None`: only a jump or a timed move counts). A
    /// channel another cast would end (ADR 0115) is judged gone.
    pub(super) fn check_cast(
        &self,
        actor: usize,
        spell: SpellId,
        target: Option<usize>,
        point: Option<Position>,
        turn: u16,
    ) -> Result<(), Rejection> {
        if self.result.is_some() {
            return Err(Rejection::MatchOver);
        }
        let Some(fighter) = self.fighters.get(actor) else {
            return Err(Rejection::InvalidActor);
        };
        if self.rules == Rules::Hub && !self.acts(actor) {
            return Err(Rejection::InvalidActor);
        }
        fighter.movement_gate(spell)?;
        let def = fighter.spell(spell);
        // The bond partner (ADR 0113), whatever the cast names.
        let target = if def.bond_partner {
            Some(crate::links::bond_partner(&self.fighters, actor).ok_or(Rejection::NoBond)?)
        } else {
            target
        };
        if self.preparing() {
            self.preparation_gate(actor, spell, target, point)?;
        }
        // A toggle in its own stealth (ADR 0146) only ends it: allowed once
        // the stealth has lasted long enough, whatever its cooldown says.
        if let Some(toggle) = def.toggle
            && fighter.health > 0
            && let Some(age) = own_stealth_age(fighter, actor, spell)
        {
            return if age < toggle.after_ticks {
                Err(Rejection::Cooldown)
            } else {
                Ok(())
            };
        }
        if let Some(uses) = def.summons
            && self.owned(actor, uses.summon).count() < uses.at_least as usize
        {
            return Err(Rejection::NoSummons);
        }
        // A relayed spell needs its companion, an area around a summon one
        // in range (ADR 0111).
        if let Some(reason) = companion_refusal(&self.fighters, actor, spell) {
            return Err(reason);
        }
        if around_summon(spell).is_some()
            && area_anchor(&self.fighters, actor, spell, target).is_none()
        {
            return Err(Rejection::NoSummons);
        }
        if let Some(reason) = anchor_refusal(&self.fighters, actor, spell, target, &[]) {
            return Err(reason);
        }
        let unchannelled;
        let fighter = if fighter.breakable_channel().is_some() {
            unchannelled = Combatant {
                active_cast: None,
                ..fighter.clone()
            };
            &unchannelled
        } else {
            fighter
        };
        let (mut combat, casting) = hydrate_casting(fighter, actor);
        // A free cast at a marked unit (ADR 0114).
        if free_cast(&self.fighters, actor, spell, target).is_some() {
            combat.reset_spell_cooldown(spell);
        }
        let mut health = fighter.health;
        let mut resources = fighter.resource_map();
        let caster = CasterContext {
            id: actor,
            health: &mut health,
            max_health: fighter.max_health(),
            resources: &mut resources,
            known_spells: fighter.kit(),
            auras: &fighter.auras,
            is_stunned: fighter.auras.controls().against(spell).lost_control(),
            cannot_cast: fighter.auras.immunity().cannot_cast,
            silence_blocks_spell: silence_blocks(fighter, spell),
            disarm_blocks_spell: disarm_blocks(fighter, spell),
            is_moving: fighter.height > self.layout.ground(fighter.position, fighter.height)
                || fighter.motion.is_some(),
            ground: point.map(|point| {
                wall_step::checked(
                    ground_context(&self.layout, fighter.position, point),
                    &self.fighters,
                    (&self.slots, &self.layout),
                    &[],
                    (actor, spell, turn),
                    self.tick,
                    &mut crate::walls::Looks::default(),
                )
            }),
        };
        let target_ctx = target.and_then(|t| {
            if around_summon(spell).is_some() {
                summon_area_context(&self.fighters, (&self.slots, &self.layout), actor, t)
            } else {
                relayed_context(&self.fighters, (&self.slots, &self.layout), actor, t, spell)
            }
        });
        // A blow at an enemy behind an enemy's wall strikes it (ADR 0232).
        let target_ctx = target_ctx.map(|seen| TargetContext {
            has_line_of_sight: seen.has_line_of_sight
                || self
                    .wall_struck(&self.fighters, actor, spell, &seen)
                    .is_some(),
            ..seen
        });
        casting
            .can_cast(&combat, &caster, &def, target_ctx.as_ref())
            .map(|_| ())
            .map_err(rejection_from)
    }

    /// Whose wall `actor`'s `spell` at the unit `seen` strikes (ADR 0232):
    /// one that hides an enemy from where the spell is seen from, for a
    /// spell that strikes walls. `None` for a target in sight.
    pub(super) fn wall_struck(
        &self,
        fighters: &[Combatant],
        actor: usize,
        spell: SpellId,
        seen: &TargetContext<'_>,
    ) -> Option<usize> {
        if seen.has_line_of_sight || seen.is_friendly || !spell.spell().strikes_walls() {
            return None;
        }
        let via = relay_via(fighters, &self.layout, actor, seen.id, spell).unwrap_or(actor);
        wall_step::between(
            fighters,
            (&self.slots, &self.layout),
            actor,
            fighters[via].position,
            fighters[seen.id].position,
        )
    }

    /// Whether `actor` may cast `spell` at `target` or `point` in the
    /// preparation phase (ADR 0119): a friendly spell
    /// ([`Spell::friendly_only`]), not at an enemy (a spell that takes
    /// either side), and a ground point only inside the start room the
    /// caster stands in (no anchor or zone out on the floor before the
    /// gates open).
    pub(super) fn preparation_gate(
        &self,
        actor: usize,
        spell: SpellId,
        target: Option<usize>,
        point: Option<Position>,
    ) -> Result<(), Rejection> {
        let at_enemy =
            target.is_some_and(|target| friendly(&self.slots, actor, target) == Some(false));
        let outside = point.is_some_and(|point| {
            let room = self
                .fighters
                .get(actor)
                .and_then(|fighter| self.layout.room_holding(fighter.position));
            room.is_none_or(|room| !self.layout.room_rect(room).contains(point))
        });
        if spell.spell().friendly_only() && !at_enemy && !outside {
            Ok(())
        } else {
            Err(Rejection::Preparation)
        }
    }
    /// Whether `actor`'s attack input at `target` would be accepted now
    /// (ADR 0125): its basic spell's [`Self::can_cast`] for a caster, the
    /// engagement's checks ([`Self::engagement_refusal`]) for a class with
    /// a weapon.
    pub fn can_attack(&self, actor: usize, target: usize) -> Result<(), Rejection> {
        let Some(fighter) = self.fighters.get(actor) else {
            return Err(Rejection::InvalidActor);
        };
        match class_kit(fighter.class).attack {
            Some(Attack::Spell(spell)) => self.can_cast(actor, spell, Some(target)),
            Some(Attack::Weapon) => self.engagement_refusal(actor, target).map_or(Ok(()), Err),
            None => Err(Rejection::NotInKit),
        }
    }

    /// Why `actor`'s weapon may not engage `target` now (ADR 0125), or
    /// `None`: it must stand, the round must be on (not over, not in its
    /// preparation phase), weapons must swing here (auto attacks on), only
    /// a player acts in a hub world, and `target` must be a living enemy it may target and see past
    /// stealth. Reach and sight are not judged: the swings wait for them
    /// (ADR 0099).
    pub fn engagement_refusal(&self, actor: usize, target: usize) -> Option<Rejection> {
        let fighter = self.fighters.get(actor)?;
        if fighter.health == 0
            || fighter.unit.is_some()
            || (self.rules == Rules::Hub && !self.acts(actor))
        {
            return Some(Rejection::InvalidActor);
        }
        if self.result.is_some() {
            return Some(Rejection::MatchOver);
        }
        if self.preparing() {
            return Some(Rejection::Preparation);
        }
        if !self.auto_attacks {
            return Some(Rejection::NoSwings);
        }
        let Some(enemy) = self.fighters.get(target) else {
            return Some(Rejection::InvalidTarget);
        };
        if friendly(&self.slots, actor, target) != Some(false)
            || enemy.health == 0
            || crate::stealth::hidden_from(fighter, enemy)
        {
            return Some(Rejection::InvalidTarget);
        }
        if enemy.untargetable() {
            return Some(Rejection::Untargetable);
        }
        None
    }

    /// Whether `actor`'s weapon is ready to swing at the enemy it is
    /// engaged with, in reach and sight, and waits only because it faces
    /// away (ADR 0167). For the player's error line.
    pub fn swing_faces_away(&self, actor: usize) -> bool {
        let Some(fighter) = self.fighters.get(actor) else {
            return false;
        };
        let Some(engaged) = fighter.engaged else {
            return false;
        };
        if self.result.is_some()
            || self.preparing()
            || fighter.health == 0
            || fighter.unit.is_some()
            || class_kit(fighter.class).auto_attack.is_none()
            || fighter.swing_remaining > 0
            || fighter.active_cast.is_some()
            || fighter.auras.controls().blocks_swings()
            || fighter.auras.immunity().stops_swings()
            || crate::stealth::is_stealthed(&fighter.auras)
        {
            return false;
        }
        let reach = crate::data::CombatData::embedded().rules().melee_reach_mm;
        target_context(
            &self.fighters,
            &self.slots,
            &self.layout,
            actor,
            engaged.actor,
        )
        .is_some_and(|seen| {
            !seen.faced
                && swing_reaches(
                    Candidate {
                        friendly: seen.is_friendly,
                        alive: seen.health > 0,
                        distance_squared: seen.distance_squared,
                        in_sight: seen.has_line_of_sight,
                        breakable: seen.auras.under_breakable_control(),
                        untargetable: seen.untargetable,
                    },
                    reach,
                )
        })
    }
}

/// Whether `actor`'s cast of `spell` at `target` is free of its cooldown
/// (ADR 0114, M58): the target bears the caster's aura of the spell's
/// `free_at_aura`, and no free cast was spent on that aura yet. A free
/// cast neither waits for the cooldown nor starts it, so it is free
/// whether or not the spell is cooling down (amended 2026-12-16, the
/// user's decision: a ready Shadeslip to a pacted ally started it).
/// An aura with no time left, gone as the next tick steps, frees nothing:
/// the mark of a free cast spent on it has already run out.
/// `Some((target, the aura's time left))`.
pub(super) fn free_cast(
    fighters: &[Combatant],
    actor: usize,
    spell: SpellId,
    target: Option<usize>,
) -> Option<(usize, u32)> {
    let of = spell.spell().free_at_aura?;
    let target = target?;
    let fighter = fighters.get(actor)?;
    // A ledger that cannot remember the free cast spends none.
    if fighter.ledger.entries.len() >= crate::procs::MAX_ENTRIES {
        return None;
    }
    let remaining = fighters
        .get(target)?
        .auras
        .iter()
        .filter(|aura| aura.spell == of && aura.caster == actor && aura.remaining_ticks > 0)
        .map(|aura| aura.remaining_ticks)
        .max()?;
    let spent = fighter.ledger.holds(|entry| {
        entry.mark == crate::procs::Mark::FreeCast
            && entry.spell == spell
            && entry.other == target
            && remaining <= entry.ticks
    });
    (!spent).then_some((target, remaining))
}

/// What a completed cast of `def` leaves on its caster (ADR 0114): its
/// cooldown at `fresh` ticks (`None`: a buff let it go without one; a free
/// cast's stays as it was, and the aura it used is marked), its shared cooldowns, and a refund waiting on
/// the death of `enemy`, the enemy it was cast at.
pub(super) fn after_cast(
    fighter: &mut Combatant,
    def: &Spell,
    fresh: Option<u32>,
    enemy: Option<usize>,
    free: Option<(usize, u32)>,
) {
    use crate::procs::{Entry, Mark};
    let spell = def.id;
    match free {
        Some((target, remaining)) => {
            // [`free_cast`] checked there is room; should the mark still
            // not fit, the cast costs its cooldown.
            let marked = fighter.ledger.push(Entry {
                mark: Mark::FreeCast,
                spell,
                leaf: 0,
                caster: target,
                other: target,
                ticks: remaining.min(crate::data::ticks(crate::data::MAX_TIME_MS)),
                amount: 0,
            });
            if !marked && let Some(fresh) = fresh {
                fighter.store_cooldown(spell, fresh);
            }
        }
        None => {
            if let Some(fresh) = fresh {
                fighter.store_cooldown(spell, fresh);
            }
        }
    }
    let (shared, ticks) = &def.shared_cooldown;
    for &other in shared {
        fighter.hold_cooldown(other, *ticks);
    }
    if def.refund_ticks > 0
        && let Some(target) = enemy
        && let Some(cost) = def.resource_costs.first()
        && cost.amount > 0
        && let Some(slot) = fighter.class_kit().slot(cost.resource)
    {
        fighter.ledger.push(Entry {
            mark: Mark::Refund,
            spell,
            leaf: slot as u8,
            caster: target,
            other: target,
            ticks: def.refund_ticks,
            amount: cost.amount,
        });
    }
}

pub(super) fn hydrate_casting(fighter: &Combatant, actor: usize) -> (CombatState, CastingState) {
    // A channel's cooldown already runs (ADR 0115).
    let channelled = |cast: ActiveCast, def: &Spell| {
        if def.channel.is_some() {
            cast.channelled()
        } else {
            cast
        }
    };
    let mut cooldowns = BTreeMap::new();
    for &spell in SpellId::all() {
        let remaining = fighter.cooldown_remaining(spell);
        if remaining > 0 {
            cooldowns.insert(spell, remaining);
        }
    }
    let (active_cast, pending) = match fighter.active_cast {
        Some(cast) => {
            let def = fighter.spell(cast.spell);
            (
                Some(channelled(
                    ActiveCast::new(
                        cast.spell,
                        cast.remaining_ticks,
                        cast.total_ticks,
                        def.cooldown_ticks,
                        !matches!(def.gcd, GcdType::OffGcd),
                    ),
                    &def,
                )),
                Some(PreparedCast {
                    spell: def,
                    caster_id: actor,
                    target_id: cast.target,
                    point: cast.point,
                    turn: 0,
                    spent: 0,
                    consumed: 0,
                }),
            )
        }
        None => (None, None),
    };
    let combat = fighter
        .casting_speed()
        .running(fighter.gcd_remaining, cooldowns, active_cast);
    (combat, CastingState::from_pending(pending))
}

/// Whether an interrupt can lock `school` on a fighter with `kit`: a timed
/// spell of the kit (the only kind that can be interrupted: a cast, or a
/// channel, whose `cast_ticks` are its length, ADR 0115) is of that school
/// (ADR 0107).
pub fn lockable(kit: &[SpellId], school: crate::schools::School) -> bool {
    school.lockable()
        && kit.iter().any(|spell| {
            let spell = spell.spell();
            spell.cast_ticks > 0 && spell.school == Some(school)
        })
}

/// Whether `fighter` may not cast `spell` for a lockout of its school
/// (ADR 0107) or a silence (a silence leaves weapon blows alone; ADR 0064,
/// ADR 0099), unless the spell is usable through it (`usable_while`,
/// ADR 0104).
pub(super) fn silence_blocks(fighter: &Combatant, spell: SpellId) -> bool {
    fighter.lockouts.blocks(spell.spell())
        || (fighter
            .auras
            .controls()
            .against(spell)
            .has(Control::Silence)
            && !spell.is_weapon_blow()
            // A silence never stops a `silence_exempt` school (Martial,
            // decided 2026-12-12, ADR 0107).
            && !spell
                .spell()
                .school
                .is_some_and(crate::schools::School::silence_exempt))
}

/// Whether a disarm stops `fighter`'s `spell`: a weapon blow, by the data's
/// `weapon` tag (ADR 0064, ADR 0099).
pub(super) fn disarm_blocks(fighter: &Combatant, spell: SpellId) -> bool {
    fighter.auras.controls().has(Control::Disarm) && spell.is_weapon_blow()
}
