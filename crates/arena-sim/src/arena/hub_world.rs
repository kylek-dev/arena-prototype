//! The hub world's own rules (ADR 0075): joining, leaving, changing class,
//! the training enemies and healing dummies, and standing up the fallen.

use super::*;

/// Ticks a fallen fighter in a hub world stays down before standing up again
/// at home with full health and resources (5 s).
pub const HUB_RESPAWN_TICKS: u64 = 5 * TICKS_PER_SECOND;
const _: () = assert!(HUB_PLAYER_CAP + crate::hub::POSTS <= MAX_ROSTER);
// Every player can keep a pet out of a full world, a companion included
// (ADR 0110 amended: 35 places for 20 players since the tank dummy).
const _: () = assert!(HUB_PET_PLACES >= HUB_PLAYER_CAP);
// Every player of a full world has an arrival place of their own.
const _: () = assert!(HUB_PLAYER_CAP <= crate::hub::MAX_HUB_PLAYERS);

/// A hub world (ADR 0057): [`Rules::Hub`] on the plaza.
impl Arena {
    /// A fresh hub world on [`crate::hub::plaza`]: no players yet and a
    /// training enemy on each of [`crate::hub::TRAINING_POSTS`].
    pub fn hub() -> Self {
        let mut arena = Self {
            tick: 0,
            max_round_ticks: MAX_ROUND_TICKS,
            preparation_ticks: 0,
            layout: crate::hub::plaza(),
            fighters: Vec::with_capacity(MAX_ROSTER),
            result: None,
            position_history: PositionHistory::default(),
            rules: Rules::Hub,
            slots: Vec::with_capacity(MAX_ROSTER),
            next_id: 1,
            seed: 0,
            // Pets swing here (ADR 0110 amended, 2026-12-15), and players
            // at a training enemy they chose (ADR 0099 amended,
            // 2026-12-18).
            auto_attacks: true,
            replaying: false,
            health_permille: health_permille(Rules::Hub),
            sandbox: None,
        };
        for (home, facing) in crate::hub::TRAINING_POSTS {
            arena.occupy(Occupant::TrainingEnemy, home, facing);
        }
        // Healing dummies start at 1 health (ADR 0075 amended).
        for (home, facing) in crate::hub::HEALING_POSTS {
            if let Some(slot) = arena.occupy(Occupant::HealingDummy, home, facing) {
                arena.fighters[slot].health = 1;
            }
        }
        // The tank dummy last (the user's request of 2026-12-21).
        for (home, facing) in crate::hub::TANK_POSTS {
            arena.occupy(Occupant::TankDummy, home, facing);
        }
        arena.position_history.push(&arena.fighters);
        arena
    }

    /// Rebuilds a hub world from authoritative state, as a client presenting
    /// a world server's snapshot does. `None` unless there is one slot per
    /// fighter and the roster passes [`valid_hub_roster`].
    pub fn restore_hub(
        tick: u64,
        slots: Vec<Slot>,
        fighters: Vec<Combatant>,
        next_id: u32,
    ) -> Option<Self> {
        let layout = crate::hub::plaza();
        // Anchors lie on open floor (ADR 0117).
        if !valid_hub_roster(&slots, &fighters, next_id)
            || !crate::anchors::valid_places(&layout, &fighters)
        {
            return None;
        }
        let mut layout = layout;
        crate::walls::set_standing(&mut layout, &fighters, tick);
        Some(Self {
            tick,
            max_round_ticks: MAX_ROUND_TICKS,
            preparation_ticks: 0,
            layout,
            fighters,
            result: None,
            position_history: PositionHistory::default(),
            rules: Rules::Hub,
            slots,
            next_id,
            seed: 0,
            auto_attacks: true,
            replaying: false,
            health_permille: health_permille(Rules::Hub),
            sandbox: None,
        })
    }

    pub fn rules(&self) -> Rules {
        self.rules
    }

    /// One slot per fighter in a hub world; empty for a match.
    pub fn slots(&self) -> &[Slot] {
        &self.slots
    }

    /// The fighter id the next arrival in this hub world gets.
    pub fn next_id(&self) -> u32 {
        self.next_id
    }

    /// The team `actor` fights for: actor parity in a match, the occupant's
    /// team in a hub world (`None` for a vacant slot or a missing actor).
    pub fn team(&self, actor: usize) -> Option<usize> {
        if actor >= self.fighters.len() {
            return None;
        }
        match self.rules {
            Rules::Match => Some(actor % 2),
            Rules::Hub => self.slots[actor].team(),
        }
    }

    /// Players in this hub world (0 for a match).
    pub fn players(&self) -> usize {
        count_players(&self.slots)
    }

    /// A player arrives in this hub world: the first vacant slot (or a new
    /// one), a fresh fighter id, full health at the next arrival place,
    /// facing the fountain. `None` for a match, a full world
    /// ([`HUB_PLAYER_CAP`]) or exhausted ids. Players come first: when
    /// every place of the roster is held, a pet's slot is freed for them
    /// ([`Self::arrive`]); this drops the events that eviction causes, so a
    /// server calls [`Self::arrive`]. Call between ticks; the arrival acts
    /// from the next one.
    pub fn join(&mut self) -> Option<usize> {
        self.arrive().map(|(slot, _)| slot)
    }

    /// [`Self::join`], with the events of freeing a pet's slot for the
    /// arrival when every place of the roster is held (ADR 0110 amended,
    /// 2026-12-15, proposed): a gone pet's slot first, else the oldest pet
    /// of the player with the most out (a companion waiting to regrow only
    /// if that is all they have). The pet goes without a `Despawned` (its
    /// slot holds the arrival by the snapshot), and whatever aimed at it
    /// ends (`CastInterrupted`, `TargetDead`). With [`HUB_PLAYER_CAP`]
    /// players at most and [`HUB_PET_PLACES`] places beyond them, it frees
    /// a slot only when pets fill places players left empty.
    pub fn arrive(&mut self) -> Option<(usize, Vec<ArenaEvent>)> {
        if self.rules != Rules::Hub || self.players() >= HUB_PLAYER_CAP {
            return None;
        }
        // Ids first, so a world out of ids changes nothing.
        self.next_id.checked_add(1)?;
        let mut events = Vec::new();
        let full = self.slots.len() >= MAX_ROSTER
            && self
                .slots
                .iter()
                .all(|slot| slot.occupant != Occupant::Vacant);
        if full {
            let gone = (0..self.slots.len()).find(|&actor| {
                self.slots[actor].occupant == Occupant::Summon
                    && !holds_place(&self.fighters[actor])
            });
            let pet = gone.or_else(|| self.crowded_pet(None))?;
            self.vacate(pet, &mut events);
        }
        let home = crate::hub::spawn_point(self.next_id.wrapping_sub(1));
        let slot = self.occupy(Occupant::Player, home, 0)?;
        Some((slot, events))
    }

    /// The player in `actor`'s slot leaves this hub world. Their slot falls
    /// vacant, and every cast aimed at them ends as if they fell: the
    /// returned events interrupt casts in progress (reason `TargetDead`) and
    /// held casts are dropped, so nothing aimed at the leaver can land on
    /// whoever takes the slot next. Their ground anchors close (`Dropped`,
    /// ADR 0117), flaring ones too. Their pets go with them, their slots
    /// vacant at once (no `Despawned`: no slot names them by the next
    /// snapshot), and whatever aimed at those ends too (ADR 0110 amended).
    /// `None` (and no change) unless `actor` holds a player.
    pub fn leave(&mut self, actor: usize) -> Option<Vec<ArenaEvent>> {
        if self.rules != Rules::Hub
            || self.slots.get(actor).map(|slot| slot.occupant) != Some(Occupant::Player)
        {
            return None;
        }
        let mut events = Vec::new();
        self.vacate(actor, &mut events);
        self.dismiss_pets(actor, &mut events);
        Some(events)
    }

    /// Hub worlds: every pet of the player at `owner` goes, its slot vacant
    /// at once (see [`Self::leave`]).
    fn dismiss_pets(&mut self, owner: usize, events: &mut Vec<ArenaEvent>) {
        for actor in 0..self.slots.len() {
            if self.slots[actor].occupant == Occupant::Summon
                && self.fighters[actor]
                    .unit
                    .is_some_and(|unit| unit.owner == owner)
            {
                self.vacate(actor, events);
            }
        }
    }

    /// Hub worlds: `actor`'s slot falls vacant, exactly as the rules leave
    /// one. Its ground anchors close (`Dropped`, ADR 0117), and nothing it
    /// cast lingers for whoever takes the slot next and nothing aims at it
    /// ([`Self::clear_place`]: casts at it end, `TargetDead`; orders,
    /// engagements and zone places forget it).
    pub(super) fn vacate(&mut self, actor: usize, events: &mut Vec<ArenaEvent>) {
        events.extend(
            self.fighters[actor]
                .anchors
                .iter()
                .map(|anchor| ArenaEvent::Anchor {
                    actor,
                    kind: anchor.kind,
                    at: anchor.centre,
                    change: AnchorChange::Dropped,
                }),
        );
        self.slots[actor] = Slot::VACANT;
        self.fighters[actor] = vacant_fighter();
        self.forget_cheats(actor);
        self.clear_place(actor, Position { x: 0, z: 0 }, events);
    }

    /// The player in `actor`'s slot of this hub world changes class (ADR
    /// 0128): they start over as a fresh fighter of `class` where they
    /// stand, facing as they face, with full health, the class's starting
    /// resources, nothing cooling down and no auras, cast, held spell or
    /// move; a fallen player stands up at once. Their zones close (holders
    /// let go of the inside auras), their ground anchors close (`Dropped`,
    /// in the returned events) and their auras on others end, as when they
    /// leave, so nothing of the old kit lingers. Casts others aim at them
    /// go on. `None` (and no change) for a match, a slot without a player,
    /// a class no seat may play, or the class they already play. Call
    /// between ticks; the new class acts from the next one. Its stat points
    /// are cleared too: a build belongs to a class, and the caller sets the
    /// new one's (ADR 0168, [`Self::set_stats`]).
    pub fn change_class(&mut self, actor: usize, class: Class) -> Option<Vec<ArenaEvent>> {
        if self.rules != Rules::Hub
            || self.slots.get(actor).map(|slot| slot.occupant) != Some(Occupant::Player)
            || !class_kit(class).playable
            || self.fighters[actor].class == class
        {
            return None;
        }
        let mut events: Vec<ArenaEvent> = self.fighters[actor]
            .anchors
            .iter()
            .map(|anchor| ArenaEvent::Anchor {
                actor,
                kind: anchor.kind,
                at: anchor.centre,
                change: AnchorChange::Dropped,
            })
            .collect();
        zone_step::drop_all(&mut self.fighters, actor, &mut events);
        for fighter in &mut self.fighters {
            fighter.auras.remove_where(|aura| aura.caster == actor);
        }
        self.forget_in_zones(actor);
        // The old class's pets go too (ADR 0110 amended); a companion of
        // the new class rises as the next tick begins.
        self.dismiss_pets(actor, &mut events);
        let (position, facing) = (self.fighters[actor].position, self.fighters[actor].facing);
        self.slots[actor].respawn_at = None;
        self.fighters[actor] = Combatant::of_class(class, position, facing);
        self.position_history.reset_actor(actor, position);
        Some(events)
    }

    /// Gives the player in `actor`'s seat the build `stats` (ADR 0168): when
    /// a match is seated, or at any time in a hub world. The fighter keeps
    /// everything else, a cast in progress included. `false` (and no
    /// change) for a build over the budget or a seat without a player, and
    /// for a match whose first tick has run. Call between ticks.
    pub fn set_stats(&mut self, actor: usize, stats: crate::stats::StatPoints) -> bool {
        (self.rules == Rules::Hub || self.tick == 0) && self.set_practice_stats(actor, stats)
    }

    /// [`Self::set_stats`] at any tick of a match too, for local practice
    /// only: a build applies there at once. A server never calls it, as a
    /// build cannot change during a match (ADR 0168).
    pub fn set_practice_stats(&mut self, actor: usize, stats: crate::stats::StatPoints) -> bool {
        let player = match self.rules {
            Rules::Match => actor < self.fighters.len(),
            Rules::Hub => self.slots.get(actor).map(|slot| slot.occupant) == Some(Occupant::Player),
        };
        if !player || self.fighters[actor].unit.is_some() || !stats.is_valid() {
            return false;
        }
        self.fighters[actor].stats = stats;
        true
    }

    /// Ends whatever `caster` has aimed at `target` in this hub world: a
    /// cast in progress (the returned event, reason `TargetDead`, as when
    /// the target leaves), a held spell, and `caster`'s auras on `target`.
    /// For players who may no longer reach each other (a block). Nothing
    /// for a match or other aims.
    pub fn drop_aims(&mut self, caster: usize, target: usize) -> Option<ArenaEvent> {
        if self.rules != Rules::Hub {
            return None;
        }
        if let Some(bearer) = self.fighters.get_mut(target) {
            bearer.auras.remove_where(|aura| aura.caster == caster);
        }
        let fighter = self.fighters.get_mut(caster)?;
        if fighter
            .buffered_cast
            .is_some_and(|held| held.target == Some(target))
        {
            fighter.buffered_cast = None;
        }
        let cast = fighter
            .active_cast
            .filter(|cast| cast.target == Some(target))?;
        fighter.end_cast_early();
        Some(ArenaEvent::CastInterrupted {
            actor: caster,
            spell: cast.spell,
            reason: InterruptReason::TargetDead,
            by: None,
        })
    }

    /// Puts a new occupant in the first vacant slot, or a new slot.
    pub(super) fn occupy(
        &mut self,
        occupant: Occupant,
        home: Position,
        facing: u16,
    ) -> Option<usize> {
        // Ids first, so a world out of ids changes nothing.
        let id = self.next_id;
        let next_id = id.checked_add(1)?;
        let index = match self
            .slots
            .iter()
            .position(|slot| slot.occupant == Occupant::Vacant)
        {
            Some(index) => index,
            None if self.slots.len() < MAX_ROSTER => {
                self.slots.push(Slot::VACANT);
                self.fighters.push(vacant_fighter());
                self.slots.len() - 1
            }
            None => return None,
        };
        self.next_id = next_id;
        self.slots[index] = Slot {
            occupant,
            id,
            home,
            home_facing: facing,
            respawn_at: None,
        };
        self.fighters[index] = Combatant::new(home, facing);
        self.position_history.reset_actor(index, home);
        self.forget_in_zones(index);
        Some(index)
    }

    /// Clears `actor` from every zone's slots and once-per-cast record
    /// (ADR 0102): someone new holds the slot, or nobody.
    pub(super) fn forget_in_zones(&mut self, actor: usize) {
        let Some(bit) = 1u64.checked_shl(actor as u32) else {
            return;
        };
        for fighter in &mut self.fighters {
            for area in &mut fighter.areas {
                area.holders &= !bit;
                area.entered &= !bit;
            }
        }
    }

    /// Hub worlds only: fallen occupants whose time is up stand up at home
    /// as the class they play (ADR 0128), their telegraphs and zones gone
    /// (whoever held one of their zones lets go of its inside auras, ADR
    /// 0102). A healing dummy whose time at full is up starts over the
    /// same way, at 1 health, its auras gone but its bonds kept (ADR 0075
    /// amended).
    pub(super) fn stand_up_the_fallen(&mut self, events: &mut Vec<ArenaEvent>) {
        for (actor, slot) in self.slots.iter_mut().enumerate() {
            if slot.respawn_at.is_some_and(|at| self.tick >= at) {
                slot.respawn_at = None;
                zone_step::drop_all(&mut self.fighters, actor, events);
                // The class and the build (ADR 0168) are the player's.
                let Combatant { class, stats, .. } = self.fighters[actor];
                // A healing dummy keeps the bonds on it (the user's report
                // of 2026-12-21: Kinbond on a dummy vanished a second after
                // heals filled it); its other auras go.
                let wall = self.fighters[actor].wall;
                let mut bonds = self.fighters[actor].auras;
                bonds.remove_where(|aura| !crate::links::is_link_aura(aura.spell, aura.effect));
                self.fighters[actor] = Combatant {
                    stats,
                    // It stands out its time (ADR 0232).
                    wall,
                    ..Combatant::of_class(class, slot.home, slot.home_facing)
                };
                if slot.occupant == Occupant::HealingDummy {
                    self.fighters[actor].health = 1;
                    self.fighters[actor].auras = bonds;
                }
                self.position_history.reset_actor(actor, slot.home);
            }
        }
    }

    /// Whether `actor` is a hub world's practice post (a training enemy or
    /// a healing dummy); in the testing zone, one held still (ADR 0194).
    pub(super) fn is_post(&self, actor: usize) -> bool {
        self.slots
            .get(actor)
            .is_some_and(|slot| slot.occupant.is_post())
            && self.stands_fast(actor)
    }

    /// Hub worlds only: every practice post (a training enemy or a healing
    /// dummy) stands on its post, on the ground with no momentum, facing as
    /// placed (ADR 0075). The rules give nothing that moves them, but a
    /// later effect that pushes, pulls or carries bodies (a knockback, a
    /// grip, a charge) cannot either.
    pub(super) fn pin_posts(&mut self) {
        for actor in 0..self.slots.len() {
            if self.is_post(actor) {
                let (slot, fighter) = (&self.slots[actor], &mut self.fighters[actor]);
                fighter.set_motion(crate::motion::Motion::standing(slot.home));
                fighter.motion = None;
                fighter.facing = slot.home_facing;
            }
        }
    }

    /// Hub worlds only: a practice post (a training enemy or a healing
    /// dummy) brought to 0 health this tick keeps 1, so it never falls,
    /// gives no kill and never stands up again (the user's request of
    /// 2026-12-15). Blows already stop at 1 where they land (`spared` in
    /// the damage step); this catches any other loss of health before
    /// deaths are counted.
    pub(super) fn spare_posts(&mut self) {
        for actor in 0..self.slots.len() {
            if self.never_falls(actor) && self.fighters[actor].health == 0 {
                self.fighters[actor].health = 1;
            }
        }
    }

    /// Hub worlds only: a training enemy out of combat (ADR 0112: no blow
    /// given or taken for `resources.out_of_combat_ms`) heals to full, as
    /// it did by falling and standing up before it was spared.
    pub(super) fn heal_resting_training_enemies(&mut self) {
        for actor in 0..self.slots.len() {
            if matches!(
                self.slots[actor].occupant,
                Occupant::TrainingEnemy | Occupant::TankDummy
            ) && !self.fighters[actor].tempo.in_combat()
            {
                self.fighters[actor].health = self.rested_health(actor);
            }
        }
    }

    /// Hub worlds only: occupants who fell this tick start their wait. A
    /// pet never stands up again: a fallen one is gone (ADR 0110 amended).
    pub(super) fn count_the_fallen(&mut self) {
        let back = self.tick.saturating_add(HUB_RESPAWN_TICKS);
        for (slot, fighter) in self.slots.iter_mut().zip(&self.fighters) {
            if matches!(slot.occupant, Occupant::Player | Occupant::TrainingEnemy)
                && fighter.health == 0
                && slot.respawn_at.is_none()
            {
                slot.respawn_at = Some(back);
            }
        }
    }
}

/// Healing dummies (ADR 0075 amended, 2026-12-15).
impl Arena {
    /// Hub worlds only, as the tick's last step: a healing dummy full as
    /// the tick ends starts its wait to drop back to 1, and one no longer
    /// full (a health swap, a share of a link's damage, anything that took
    /// health after it filled) stops waiting; the wait starts over the
    /// next time it is full. Run after every other step that may change
    /// health, so a dummy waits exactly while it is full.
    pub(super) fn time_healing_dummies(&mut self) {
        let reset = self.tick.saturating_add(
            crate::data::CombatData::embedded()
                .rules()
                .hub
                .healing_dummy_reset_ticks(),
        );
        for (slot, fighter) in self.slots.iter_mut().zip(&self.fighters) {
            if slot.occupant != Occupant::HealingDummy {
                continue;
            }
            if fighter.health < fighter.max_health() {
                slot.respawn_at = None;
            } else if slot.respawn_at.is_none() {
                slot.respawn_at = Some(reset);
            }
        }
    }
}
