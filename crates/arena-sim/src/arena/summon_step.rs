//! Summons and companions (ADR 0110, ADR 0111): raising, placing, ordering
//! and dismissing them, and spells relayed through one.

use super::*;

/// Pets in hub worlds (ADR 0110 amended, 2026-12-15).
impl Arena {
    /// Hub worlds only, as a tick begins: the slot of each pet gone by the
    /// last tick (fallen, dissolved, replaced or consumed; not a companion
    /// waiting to regrow) falls vacant, and whatever aimed at it ends.
    pub(super) fn release_gone_pets(&mut self, events: &mut Vec<ArenaEvent>) {
        for actor in 0..self.slots.len() {
            if self.slots[actor].occupant == Occupant::Summon && !holds_place(&self.fighters[actor])
            {
                self.vacate(actor, events);
            }
        }
    }

    /// Hub worlds only, as a tick begins: each standing player whose class
    /// has a companion (its passive, ADR 0111) and who has none, standing
    /// or waiting to regrow, gets it beside them, as a match's round start
    /// gives it (on arrival, after a class change, on standing up again,
    /// and once room frees for one that found none). Within its owner's
    /// limit; a place as [`Self::hub_place`] finds one. No event says so,
    /// as at a round's start.
    pub(super) fn raise_hub_companions(&mut self, events: &mut Vec<ArenaEvent>) {
        let limit = pets_per_owner();
        let mut gone = [false; MAX_ROSTER];
        for owner in 0..self.slots.len() {
            if self.slots[owner].occupant != Occupant::Player || self.fighters[owner].health == 0 {
                continue;
            }
            let Some(kind) = class_kit(self.fighters[owner].class).companion else {
                continue;
            };
            let has = self.fighters.iter().any(|fighter| {
                holds_place(fighter)
                    && fighter
                        .unit
                        .is_some_and(|unit| unit.owner == owner && unit.kind == kind)
            });
            if has || self.pets_of(owner) >= limit || self.next_id.checked_add(1).is_none() {
                continue;
            }
            let Some(place) = self.hub_place(owner, None, events, &mut gone) else {
                continue;
            };
            let (anchor, facing, class) = {
                let fighter = &self.fighters[owner];
                (fighter.position, fighter.facing, fighter.class)
            };
            let at = summon_place(&self.layout, anchor, facing, place);
            self.clear_place(place, at, events);
            self.seat_pet(place, at, facing);
            self.fighters[place] = Combatant::summoned(kind, owner, class, (at, facing), self.tick);
        }
    }

    /// Hub worlds: the pets `owner` has out (standing, or a companion
    /// waiting to regrow).
    fn pets_of(&self, owner: usize) -> usize {
        self.fighters
            .iter()
            .filter(|fighter| {
                holds_place(fighter) && fighter.unit.is_some_and(|u| u.owner == owner)
            })
            .count()
    }

    /// Hub worlds: the slot `owner`'s rising pet takes (ADR 0110 amended,
    /// proposed): the first vacant slot; else `freed`, the slot of the
    /// owner's own pet it just replaced; else a new slot while the roster
    /// has room; else, every place held, the place of the oldest pet of
    /// the player with the most out, if they have more than `owner` would
    /// after rising (that pet goes, `Replaced`). `None`: it does not rise.
    /// With [`HUB_PET_PLACES`] places (36) for [`HUB_PLAYER_CAP`] players
    /// (20), every player can keep at least one pet out of a full world,
    /// and most two.
    fn hub_place(
        &mut self,
        owner: usize,
        freed: Option<usize>,
        events: &mut Vec<ArenaEvent>,
        gone: &mut [bool],
    ) -> Option<usize> {
        if let Some(vacant) = self
            .slots
            .iter()
            .position(|slot| slot.occupant == Occupant::Vacant)
        {
            return Some(vacant);
        }
        if freed.is_some() {
            return freed;
        }
        if self.slots.len() < MAX_ROSTER {
            self.slots.push(Slot::VACANT);
            self.fighters.push(vacant_fighter());
            return Some(self.slots.len() - 1);
        }
        let pet = self.crowded_pet(Some(owner))?;
        self.despawn(pet, Despawn::Replaced, events, gone);
        Some(pet)
    }

    /// Hub worlds: the pet that gives way when every place is held (ADR
    /// 0110 amended, proposed): the oldest standing pet of the player with
    /// the most pets out (ties to the lowest slot), or their companion
    /// waiting to regrow if that is all they have. For a pet of `raiser`
    /// rising, only if that player has more than `raiser` would after it
    /// rose; for an arriving player (`None`), any.
    pub(super) fn crowded_pet(&self, raiser: Option<usize>) -> Option<usize> {
        let (crowded, most) = (0..self.slots.len())
            .filter(|&owner| self.slots[owner].occupant == Occupant::Player)
            .map(|owner| (owner, self.pets_of(owner)))
            .max_by_key(|&(owner, count)| (count, std::cmp::Reverse(owner)))?;
        let floor = raiser.map_or(0, |raiser| self.pets_of(raiser) + 1);
        if most <= floor {
            return None;
        }
        self.oldest(crowded, |_| true).or_else(|| {
            (0..self.fighters.len()).find(|&actor| {
                let fighter = &self.fighters[actor];
                fighter.unit.is_some_and(|unit| {
                    unit.owner == crowded && unit.awaits_regrowth(fighter.health)
                })
            })
        })
    }

    /// Hub worlds: `place` holds a new pet standing at `at`, with a fresh
    /// id (checked by the caller).
    fn seat_pet(&mut self, place: usize, at: Position, facing: u16) {
        let id = self.next_id;
        self.next_id = id.saturating_add(1);
        self.forget_cheats(place);
        self.slots[place] = Slot {
            occupant: Occupant::Summon,
            id,
            home: at,
            home_facing: facing,
            respawn_at: None,
        };
    }
}

/// Most pets one hub player may have out (ADR 0110 amended, proposed): the
/// data's `summons.max_per_team`, a match team's limit, per player.
pub(super) fn pets_per_owner() -> usize {
    crate::data::CombatData::embedded()
        .rules()
        .summons
        .max_per_team as usize
}

impl Arena {
    /// `owner`'s living summons of `kind`, in actor order.
    pub fn owned(
        &self,
        owner: usize,
        kind: crate::spells::SummonId,
    ) -> impl Iterator<Item = usize> + '_ {
        self.fighters
            .iter()
            .enumerate()
            .filter(move |(_, fighter)| {
                fighter.health > 0
                    && fighter
                        .unit
                        .is_some_and(|unit| unit.owner == owner && unit.kind == kind)
            })
            .map(|(actor, _)| actor)
    }

    /// Most of `kind` `owner` may have now: its cap, raised while `owner`
    /// bears an aura of a `cap_raised_by` ability.
    pub fn unit_cap(&self, owner: usize, kind: crate::spells::SummonId) -> usize {
        let def = kind.unit();
        let auras = &self.fighters[owner].auras;
        def.cap_raised_by
            .iter()
            .filter(|(spell, _)| auras.iter().any(|aura| aura.spell == *spell))
            .fold(def.cap, |cap, (_, add)| cap.saturating_add(*add)) as usize
    }

    /// The summon at `actor` is gone without dying (ADR 0110): it falls,
    /// bearing nothing, and `Despawned` says why. Nothing for a fighter
    /// that is no living summon. Marks it in `gone` (when in range), so
    /// the tick counts no death for it.
    pub(super) fn despawn(
        &mut self,
        actor: usize,
        why: Despawn,
        events: &mut Vec<ArenaEvent>,
        gone: &mut [bool],
    ) {
        let fighter = &mut self.fighters[actor];
        // A companion gone without dying does not regrow (ADR 0111),
        // standing or waiting.
        if let Some(unit) = &mut fighter.unit
            && unit.kind.unit().is_companion()
        {
            unit.expires = unit.born;
        }
        if fighter.unit.is_none() || fighter.health == 0 {
            return;
        }
        fighter.health = 0;
        fighter.auras.clear();
        fighter.diminishing.clear();
        fighter.engaged = None;
        fighter.motion = None;
        fighter.swing_remaining = 0;
        if let Some(flag) = gone.get_mut(actor) {
            *flag = true;
        }
        events.push(ArenaEvent::Despawned { actor, why });
    }

    /// The oldest of `owner`'s living summons that `pick` takes (ties to
    /// the lowest actor).
    fn oldest(&self, owner: usize, pick: impl Fn(&crate::summons::Unit) -> bool) -> Option<usize> {
        self.fighters
            .iter()
            .enumerate()
            .filter_map(|(actor, fighter)| {
                let unit = fighter.unit?;
                (fighter.health > 0 && unit.owner == owner && pick(&unit))
                    .then_some((unit.born, actor))
            })
            .min()
            .map(|(_, actor)| actor)
    }

    /// Raises one of `summon`'s units (ADR 0110): past its kind's cap the
    /// owner's oldest of the kind is replaced, past the limit the owner's
    /// oldest summon of any kind (with none, it does not rise). In a match
    /// the limit is the team's, and it takes the first place of its
    /// owner's parity whose summon is gone (not one that fell or left this
    /// tick), or a new one. In a hub world (amended 2026-12-15) only a
    /// player raises, the limit is each player's (`summons.max_per_team`,
    /// proposed), and it takes a slot of its own with a fresh id
    /// ([`Self::hub_place`]).
    pub(super) fn raise(
        &mut self,
        summon: &QueuedSummon,
        pre_combat: &[Combatant],
        events: &mut Vec<ArenaEvent>,
        gone: &mut [bool],
    ) {
        let owner = summon.owner;
        let hub = self.rules == Rules::Hub;
        if self.fighters[owner].health == 0
            || (hub
                && (self.slots[owner].occupant != Occupant::Player
                    || self.next_id.checked_add(1).is_none()))
        {
            return;
        }
        // One its owner cannot pay for does not rise (and replaces none).
        let slot = summon.cost.map(|cost| {
            (
                self.fighters[owner].class_kit().slot(cost.resource),
                cost.amount,
            )
        });
        if let Some((slot, amount)) = slot
            && slot.is_none_or(|slot| self.fighters[owner].resources.as_slice()[slot] < amount)
        {
            return;
        }
        let kind = summon.kind;
        // A new companion takes the place of one waiting to regrow (ADR
        // 0111), which then never does.
        for fighter in &mut self.fighters {
            if let Some(unit) = &mut fighter.unit
                && unit.owner == owner
                && unit.kind == kind
                && unit.awaits_regrowth(fighter.health)
            {
                unit.expires = unit.born;
            }
        }
        // The slot of the owner's own pet this one replaces (a hub world's
        // place for it when no slot is vacant).
        let mut freed = None;
        while self.owned(owner, kind).count() >= self.unit_cap(owner, kind) {
            let Some(oldest) = self.oldest(owner, |unit| unit.kind == kind) else {
                return;
            };
            self.despawn(oldest, Despawn::Replaced, events, gone);
            freed = Some(oldest);
        }
        let limit = pets_per_owner();
        let place = if hub {
            // Companions waiting to regrow keep their places and count (ADR
            // 0111); another kind's rise never replaces a companion.
            while self.pets_of(owner) >= limit {
                let Some(oldest) = self.oldest(owner, |unit| !unit.kind.unit().is_companion())
                else {
                    return;
                };
                self.despawn(oldest, Despawn::Replaced, events, gone);
                freed = Some(oldest);
            }
            match self.hub_place(owner, freed, events, gone) {
                Some(place) => place,
                None => return,
            }
        } else {
            match self.match_place(owner, kind, limit, pre_combat, events, gone) {
                Some(place) => place,
                None => return,
            }
        };
        if let Some((Some(slot), amount)) = slot {
            let owner = &mut self.fighters[owner];
            let resource = owner.class_kit().resources[slot].resource;
            let value = &mut owner.resources.as_mut_slice()[slot];
            *value = owner.auras.kept(resource, *value, *value - amount);
        }
        let at = summon_place(&self.layout, summon.place, summon.facing, place);
        self.clear_place(place, at, events);
        if hub {
            self.seat_pet(place, at, summon.facing);
        }
        self.fighters[place] = Combatant::summoned(
            kind,
            owner,
            self.fighters[owner].class,
            (at, summon.facing),
            self.tick,
        );
        // A mirror stands by the unit it rose beside for its whole life
        // (ADR 0111).
        if kind.unit().mirror.is_some()
            && let (Some(target), Some(unit)) = (summon.bound, &mut self.fighters[place].unit)
        {
            unit.order = crate::summons::Order::Attack { target };
            unit.order_until = unit.expires;
        }
        events.push(ArenaEvent::Summoned {
            actor: owner,
            unit: place,
            spell: summon.spell,
            kind,
        });
    }

    /// A match's place for a summon of `owner` (ADR 0110): past the team's
    /// `limit` the owner's oldest summon of any kind is replaced (none:
    /// `None`, it does not rise); then the first place of the owner's
    /// parity whose summon is gone (not one that fell or left this tick),
    /// or a new one, padded by a gone summon of the other team when the
    /// parity needs it, within [`MAX_MATCH_ROSTER`].
    fn match_place(
        &mut self,
        owner: usize,
        kind: crate::spells::SummonId,
        limit: usize,
        pre_combat: &[Combatant],
        events: &mut Vec<ArenaEvent>,
        gone: &mut [bool],
    ) -> Option<usize> {
        let team = owner % 2;
        // Companions waiting to regrow keep their places and count (ADR
        // 0111); another kind's rise never replaces a companion.
        let living = |fighters: &[Combatant]| {
            fighters
                .iter()
                .enumerate()
                .filter(|(actor, fighter)| actor % 2 == team && holds_place(fighter))
                .count()
        };
        while living(&self.fighters) >= limit {
            let oldest = self.oldest(owner, |unit| !unit.kind.unit().is_companion())?;
            self.despawn(oldest, Despawn::Replaced, events, gone);
        }
        let seats = self.seats();
        // Not a place whose summon left this tick either (one risen and
        // replaced in the same tick): clients see each place's summons in
        // turn.
        let free = (seats..self.fighters.len()).find(|&actor| {
            actor % 2 == team
                && !holds_place(&self.fighters[actor])
                && !gone.get(actor).copied().unwrap_or(false)
                && pre_combat
                    .get(actor)
                    .is_none_or(|before| before.health == 0)
        });
        if let Some(place) = free {
            return Some(place);
        }
        let mut len = self.fighters.len();
        if len % 2 != team {
            // A gone summon of the other team pads the place.
            if len >= MAX_MATCH_ROSTER {
                return None;
            }
            let mut pad = Combatant::summoned(
                kind,
                1 - team,
                self.fighters[1 - team].class,
                (Position { x: 0, z: 0 }, 0),
                self.tick,
            );
            pad.health = 0;
            self.fighters.push(pad);
            len += 1;
        }
        if len >= MAX_MATCH_ROSTER {
            return None;
        }
        self.fighters.push(vacant_fighter());
        Some(len)
    }

    /// Forgets whatever aimed at summon place `actor` before it takes a new
    /// summon standing at `at` (ADR 0110): held casts and casts in
    /// progress at it (interrupted, `TargetDead`), engagements, focus and
    /// orders, moves toward it, auras its old summon cast, zone slots and
    /// its position history.
    pub(super) fn clear_place(&mut self, actor: usize, at: Position, events: &mut Vec<ArenaEvent>) {
        for fighter in &mut self.fighters {
            fighter.auras.remove_where(|aura| aura.caster == actor);
        }
        self.forget_in_zones(actor);
        for (caster, fighter) in self.fighters.iter_mut().enumerate() {
            if fighter
                .buffered_cast
                .is_some_and(|held| held.target == Some(actor))
            {
                fighter.buffered_cast = None;
            }
            if let Some(cast) = fighter.active_cast
                && cast.target == Some(actor)
            {
                fighter.end_cast_early();
                events.push(ArenaEvent::CastInterrupted {
                    actor: caster,
                    spell: cast.spell,
                    reason: InterruptReason::TargetDead,
                    by: None,
                });
            }
            if fighter
                .engaged
                .is_some_and(|engaged| engaged.actor == actor)
            {
                fighter.engaged = None;
            }
            if fighter.motion.is_some_and(
                |motion| matches!(motion.goal, MotionGoal::Unit { actor: unit, .. } if unit == actor),
            ) {
                fighter.motion = None;
            }
            if let Some(unit) = &mut fighter.unit {
                if unit.focus == Some(actor) {
                    unit.focus = None;
                }
                if matches!(
                    unit.order,
                    crate::summons::Order::Attack { target: aim }
                        | crate::summons::Order::Guard { ally: aim }
                        | crate::summons::Order::Hold { target: aim } if aim == actor
                ) {
                    unit.order = crate::summons::Order::Free;
                    unit.order_until = 0;
                    unit.swing_percent = 0;
                }
            }
        }
        self.position_history.reset_actor(actor, at);
    }

    /// Gives `command`'s order to its owner's living summons of its kind
    /// (ADR 0110), at most `max`, nearest its target first.
    pub(super) fn command(&mut self, command: &QueuedCommand) {
        let mut owned: Vec<usize> = self
            .owned(command.owner, command.kind)
            .filter(|&unit| {
                command.within.is_none_or(|within| {
                    command
                        .at
                        .distance_squared(self.fighters[unit].position)
                        .unsigned_abs()
                        <= u64::from(within).pow(2)
                })
            })
            .collect();
        owned.sort_by_key(|&unit| {
            (
                command.at.distance_squared(self.fighters[unit].position),
                unit,
            )
        });
        if let Some(max) = command.max {
            owned.truncate(max as usize);
        }
        // A companion's order without a time lasts until replaced, and
        // Heel ends every order (ADR 0111).
        let (until, swing_percent) = match (command.order, command.ticks) {
            (crate::summons::Order::Free, _) => (0, 0),
            (_, 0) => (crate::summons::UNTIL_REPLACED, command.swing_percent),
            (_, ticks) => (
                self.tick.saturating_add(1).saturating_add(u64::from(ticks)),
                command.swing_percent,
            ),
        };
        for unit in owned {
            if let Some(state) = &mut self.fighters[unit].unit {
                state.order = command.order;
                state.order_until = until;
                state.swing_percent = swing_percent;
            }
        }
    }

    /// The waiting companion at `actor` regrows beside its owner on
    /// `tick` (ADR 0111): a fresh unit of its kind in its place, with no
    /// order, and `Regrown` says so.
    pub(super) fn regrow(&mut self, actor: usize, tick: u64, events: &mut Vec<ArenaEvent>) {
        let Some(unit) = self.fighters[actor].unit else {
            return;
        };
        let owner = &self.fighters[unit.owner];
        if owner.health == 0 {
            return;
        }
        let (anchor, facing, class) = (owner.position, owner.facing, owner.class);
        let at = summon_place(&self.layout, anchor, facing, actor);
        self.clear_place(actor, at, events);
        self.fighters[actor] =
            Combatant::summoned(unit.kind, unit.owner, class, (at, facing), tick);
        events.push(ArenaEvent::Regrown {
            actor: unit.owner,
            unit: actor,
        });
    }

    /// Every player whose class has a companion gets it as the round
    /// starts (ADR 0111): in a summon place of its parity, beside it.
    pub(super) fn raise_companions(&mut self) {
        self.raise_companions_by(|class| class_kit(class).companion);
    }

    /// [`Self::raise_companions`] with the class's companion named by
    /// `companion` (the class passive's, in play): each player whose class
    /// has one gets it in the first free summon place of its parity (a
    /// new one at the end, padded by a gone summon of the other team when
    /// the parity needs it). Tests and tools name companions for classes
    /// whose data has none.
    pub fn raise_companions_by(
        &mut self,
        companion: impl Fn(Class) -> Option<crate::spells::SummonId>,
    ) {
        let seats = self.seats();
        for owner in 0..seats {
            let Some(kind) = companion(self.fighters[owner].class) else {
                continue;
            };
            let team = owner % 2;
            let place = match (seats..self.fighters.len())
                .find(|&actor| actor % 2 == team && !holds_place(&self.fighters[actor]))
            {
                Some(place) => place,
                None => {
                    if self.fighters.len() % 2 != team {
                        let mut pad = Combatant::summoned(
                            kind,
                            1 - team,
                            self.fighters[1 - team].class,
                            (Position { x: 0, z: 0 }, 0),
                            self.tick,
                        );
                        pad.health = 0;
                        self.fighters.push(pad);
                    }
                    self.fighters.push(vacant_fighter());
                    self.fighters.len() - 1
                }
            };
            let (anchor, facing, class) = {
                let fighter = &self.fighters[owner];
                (fighter.position, fighter.facing, fighter.class)
            };
            let at = summon_place(&self.layout, anchor, facing, place);
            self.fighters[place] = Combatant::summoned(kind, owner, class, (at, facing), self.tick);
        }
        self.position_history.clear();
        self.position_history.push(&self.fighters);
    }
}

/// Where the summon taking place `place` rises (ADR 0110): a body's width
/// from `anchor`, around it by place so a batch spreads, as far as walls
/// let it (an anchor the map refuses keeps it on the anchor).
fn summon_place(layout: &Layout, anchor: Position, facing: u16, place: usize) -> Position {
    use crate::area::{QUARTER_TURN, facing_direction};
    use crate::forced::{along, travel};
    let turn = facing.wrapping_add(QUARTER_TURN.wrapping_mul(place as u16 % 4));
    let reach = i64::from(2 * BODY_RADIUS);
    let spot = travel(layout, anchor, along(anchor, facing_direction(turn), reach));
    if layout.walkable(spot) { spot } else { anchor }
}

/// `owner`'s standing companion of `kind` (ADR 0111), if any.
pub fn companion_of(
    fighters: &[Combatant],
    owner: usize,
    kind: crate::spells::SummonId,
) -> Option<usize> {
    fighters.iter().position(|fighter| {
        fighter.health > 0
            && fighter
                .unit
                .is_some_and(|unit| unit.owner == owner && unit.kind == kind)
    })
}

/// `owner`'s companion that can carry `relay` (ADR 0111): standing and in
/// control (not stunned, incapacitated or feared).
pub fn relay_companion(
    fighters: &[Combatant],
    owner: usize,
    relay: crate::spells::Relay,
) -> Option<usize> {
    companion_of(fighters, owner, relay.summon)
        .filter(|&companion| !fighters[companion].auras.controls().lost_control())
}

/// The companion `actor`'s `spell` at `target` resolves through (ADR 0111,
/// M45): with an `Always` relay its companion in control, with a
/// `Fallback` one only when the caster does not reach or see the target
/// and the companion does within its relay range. `None` for a cast on
/// the caster itself or one that is not relayed. Clients draw the relay
/// thread from it.
pub fn relay_via(
    fighters: &[Combatant],
    layout: &Layout,
    actor: usize,
    target: usize,
    spell: SpellId,
) -> Option<usize> {
    let def = spell.spell();
    let relay = def.relay?;
    if target == actor || target >= fighters.len() {
        return None;
    }
    let companion = relay_companion(fighters, actor, relay)?;
    match relay.mode {
        crate::data::RelayMode::Always => Some(companion),
        crate::data::RelayMode::Fallback => {
            let to = fighters[target].position;
            let me = fighters[actor].position;
            let reaches = |from: Position, range: u32| {
                from.distance_squared(to).unsigned_abs() <= u64::from(range).pow(2)
                    && (from == to || layout.line_of_sight(from, to))
            };
            if reaches(me, u32::from(def.range)) {
                return None;
            }
            let from = fighters[companion].position;
            (companion == target || reaches(from, relay.range)).then_some(companion)
        }
    }
}

/// Why `actor` may not cast `spell` for want of its companion (ADR 0111):
/// an `Always` relay with no companion standing in control
/// (`NoCompanion`), or on a `Self` ability with a range, one farther than
/// it (`OutOfRange`). Public for bots, which never press what the server
/// would refuse.
pub fn companion_refusal(
    fighters: &[Combatant],
    actor: usize,
    spell: SpellId,
) -> Option<Rejection> {
    let def = spell.spell();
    let relay = def
        .relay
        .filter(|relay| relay.mode == crate::data::RelayMode::Always)?;
    let Some(companion) = relay_companion(fighters, actor, relay) else {
        return Some(Rejection::NoCompanion);
    };
    let far = fighters[actor]
        .position
        .distance_squared(fighters[companion].position)
        .unsigned_abs()
        > u64::from(def.range).pow(2);
    (def.target == crate::spells::SpellTarget::SelfTarget && def.range > 0 && far)
        .then_some(Rejection::OutOfRange)
}

/// A `Summon` one tick's effects queued (ADR 0110): `count` of `kind`
/// for `owner`'s `spell`, rising beside `place` (facing `facing`).
#[derive(Clone, Copy, Debug)]
pub(super) struct QueuedSummon {
    pub(super) owner: usize,
    pub(super) spell: SpellId,
    pub(super) kind: crate::spells::SummonId,
    pub(super) count: u32,
    pub(super) place: Position,
    pub(super) facing: u16,
    /// What each costs its owner as it rises.
    pub(super) cost: Option<crate::spells::ResourceAmount>,
    /// The fewest the cast raises in all when its area picks anyone.
    pub(super) min_total: u32,
    /// The unit it rose beside (`at = "Target"`): a mirror's (ADR 0111).
    pub(super) bound: Option<usize>,
}

/// A `CommandSummons` one tick's effects queued (ADR 0110).
#[derive(Clone, Copy, Debug)]
pub(super) struct QueuedCommand {
    pub(super) owner: usize,
    pub(super) kind: crate::spells::SummonId,
    pub(super) order: crate::summons::Order,
    /// Where the ordered summons are counted from (nearest first).
    pub(super) at: Position,
    /// 0: until replaced (a companion's order, ADR 0111).
    pub(super) ticks: u32,
    pub(super) swing_percent: u32,
    pub(super) max: Option<u32>,
    /// Only units within this of `at` take it (ADR 0111).
    pub(super) within: Option<u32>,
}

/// `owner`'s standing mirrors (ADR 0111, M42) bound to `target` that
/// repeat `spell`, with their share in percent and their copies' damage
/// categories, in actor order.
pub(super) fn mirrors_of(
    pre_combat: &[Combatant],
    owner: usize,
    target: usize,
    spell: SpellId,
) -> impl Iterator<Item = (usize, u32, &'static [crate::spells::DamageCategory])> + '_ {
    pre_combat
        .iter()
        .enumerate()
        .filter_map(move |(actor, fighter)| {
            let unit = fighter.unit.filter(|_| fighter.health > 0)?;
            let mirror = unit.kind.unit().mirror.as_ref()?;
            (unit.owner == owner
                && unit.order == crate::summons::Order::Attack { target }
                && mirror.spells.contains(&spell))
            .then_some((actor, mirror.percent, mirror.categories.as_slice()))
        })
}

/// Whether `owner`'s companion is dead, waiting to regrow (ADR 0111, ADR
/// 0114); one never raised is not down.
pub fn companion_down(fighters: &[Combatant], owner: usize) -> bool {
    fighters.iter().any(|fighter| {
        fighter.health == 0
            && fighter.unit.is_some_and(|unit| {
                unit.owner == owner
                    && unit.kind.unit().companion.is_some()
                    && unit.expires > unit.born
            })
    })
}
