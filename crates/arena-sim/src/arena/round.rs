//! The round: its length, the preparation phase and its gates (ADR 0119),
//! its start and its end.

use super::*;

/// Longest a round may last: twenty minutes of ticks. A round still running
/// at its last tick ends in a draw, so passive play cannot hold a match (and
/// the server hosting it) open indefinitely.
pub const MAX_ROUND_TICKS: u64 = 20 * 60 * TICKS_PER_SECOND;
/// Longest preparation phase before a round (ADR 0119): a minute of
/// ticks, the data's bound ([`crate::data::MAX_PREPARATION_MS`]) and the
/// wire's (`Welcome.preparation_ticks`).
pub const MAX_PREPARATION_TICKS: u64 = 60 * TICKS_PER_SECOND;
const _: () =
    assert!(MAX_PREPARATION_TICKS == crate::data::ticks(crate::data::MAX_PREPARATION_MS) as u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RoundResult {
    /// Every member of the other team is defeated. Teams are actor parity.
    Won { team: usize },
    /// Both teams were eliminated on the same tick.
    Draw,
    /// The round clock ran out while both teams still had standing fighters.
    TimeLimitDraw,
}

impl RoundResult {
    /// Whether the round ended without a winner (mutual elimination or time limit).
    pub fn is_draw(self) -> bool {
        matches!(self, Self::Draw | Self::TimeLimitDraw)
    }
}

impl Arena {
    /// Sets this round's tick limit (`1..=MAX_ROUND_TICKS`), returning `None`
    /// if the limit is out of bounds.
    pub fn with_round_limit(mut self, max_round_ticks: u64) -> Option<Self> {
        self.set_round_limit(max_round_ticks).then_some(self)
    }
    /// Updates this round's tick limit (`1..=MAX_ROUND_TICKS`) in place.
    /// Returns `false` and leaves the arena unchanged if out of bounds.
    pub fn set_round_limit(&mut self, max_round_ticks: u64) -> bool {
        if max_round_ticks == 0 || max_round_ticks > MAX_ROUND_TICKS {
            return false;
        }
        self.max_round_ticks = max_round_ticks;
        true
    }
    /// Gives this match a preparation phase of `ticks` before its round
    /// (`0..=MAX_PREPARATION_TICKS`, ADR 0119), returning `None` if out of
    /// bounds or for a hub world (which has no rounds).
    pub fn with_preparation(mut self, ticks: u64) -> Option<Self> {
        self.set_preparation(ticks).then_some(self)
    }
    /// Updates this match's preparation phase in place (ADR 0119).
    /// Returns `false` and leaves the arena unchanged if out of bounds, or
    /// for a hub world unless `ticks` is 0.
    pub fn set_preparation(&mut self, ticks: u64) -> bool {
        if ticks > MAX_PREPARATION_TICKS || (self.rules == Rules::Hub && ticks > 0) {
            return false;
        }
        self.preparation_ticks = ticks;
        true
    }
    /// The length of this match's preparation phase in ticks (ADR 0119);
    /// 0 for none.
    pub fn preparation_ticks(&self) -> u64 {
        self.preparation_ticks
    }
    /// Whether the round has yet to start (ADR 0119): the next tick is
    /// one of the preparation phase's.
    pub fn preparing(&self) -> bool {
        self.rules == Rules::Match && self.tick < self.preparation_ticks
    }
    /// Ticks left before the gates open (ADR 0119); 0 once the round runs.
    pub fn preparation_left(&self) -> u64 {
        match self.rules {
            Rules::Match => self.preparation_ticks.saturating_sub(self.tick),
            Rules::Hub => 0,
        }
    }
    /// Total ticks allowed in this round before a [`RoundResult::TimeLimitDraw`].
    pub fn max_round_ticks(&self) -> u64 {
        self.max_round_ticks
    }
    /// Authoritative ticks remaining before the round clock expires. A hub
    /// world has no clock: always the whole limit. The clock runs once the
    /// preparation phase is over (ADR 0119): the whole limit until then.
    pub fn remaining_ticks(&self) -> u64 {
        match self.rules {
            Rules::Match => self
                .max_round_ticks
                .saturating_sub(self.tick.saturating_sub(self.preparation_ticks)),
            Rules::Hub => self.max_round_ticks,
        }
    }

    /// Holds every unit behind its closed gate (ADR 0119; `gates` by actor,
    /// `None` for a unit no gate holds) wherever the tick moved it, and
    /// makes the tick's `Displaced` events say where each was held, not
    /// where its move aimed.
    pub(super) fn hold_behind_gates(
        &mut self,
        gates: &[Option<crate::map::Rect>],
        events: &mut [ArenaEvent],
    ) {
        for (fighter, &gate) in self.fighters.iter_mut().zip(gates) {
            fighter.position = behind(gate, fighter.position);
        }
        for event in events {
            if let ArenaEvent::Displaced { target, to, .. } = event
                && let Some(&gate) = gates.get(*target)
            {
                *to = behind(gate, *to);
            }
        }
    }

    /// The round starts as the preparation phase ends (ADR 0119): every
    /// unit's cooldowns (charges full), global cooldown, school lockouts,
    /// diminishing returns and swing timer reset, and each player's
    /// health, resources and resource timing return to its class's start.
    /// Only long buffs carry on (the user's decision 2026-12-13,
    /// [`carries_into_the_round`]): every other aura ends (`AuraRemoved`
    /// reason `Expired`, its `OnExpire` procs not fired: the phase took it,
    /// not its time). Summons, ground areas, anchors, casts in progress
    /// and the proc ledger carry on.
    pub(super) fn start_round(&mut self, events: &mut Vec<ArenaEvent>) {
        let carry_min = crate::data::CombatData::embedded()
            .rules()
            .round
            .carry_min_ticks();
        for (target, fighter) in self.fighters.iter_mut().enumerate() {
            fighter.cooldowns.fill(0);
            fighter.gcd_remaining = 0;
            fighter.lockouts = Lockouts::EMPTY;
            fighter.diminishing = Diminishing::EMPTY;
            fighter.swing_remaining = 0;
            if fighter.unit.is_none() {
                fighter.health = fighter.max_health();
                fighter.resources = Resources::start(fighter.class);
                fighter.tempo = Tempo::start(fighter.class);
            }
            for aura in fighter.auras.iter() {
                if !carries_into_the_round(aura, carry_min) {
                    events.push(ArenaEvent::AuraRemoved {
                        actor: aura.caster,
                        target,
                        spell: aura.spell,
                        effect: aura.effect,
                        reason: AuraRemoval::Expired,
                    });
                }
            }
            fighter
                .auras
                .remove_where(|aura| !carries_into_the_round(aura, carry_min));
        }
    }

    /// A match's round ends when a team is down or the clock runs out.
    pub(super) fn finish_round_if_over(&mut self, events: &mut Vec<ArenaEvent>) {
        // Only players decide a round (ADR 0110): summons standing do not
        // keep a team in it.
        let standing = |team: usize| {
            self.fighters.iter().enumerate().any(|(index, fighter)| {
                index % 2 == team && fighter.unit.is_none() && fighter.health > 0
            })
        };
        self.result = match (standing(0), standing(1)) {
            // Time is up after this tick: nobody won. The round clock
            // starts once the preparation phase is over (ADR 0119).
            (true, true)
                if self
                    .tick
                    .saturating_add(1)
                    .saturating_sub(self.preparation_ticks)
                    >= self.max_round_ticks =>
            {
                Some(RoundResult::TimeLimitDraw)
            }
            (true, true) => None,
            (true, false) => Some(RoundResult::Won { team: 0 }),
            (false, true) => Some(RoundResult::Won { team: 1 }),
            (false, false) => Some(RoundResult::Draw),
        };
        if let Some(result) = self.result {
            events.push(ArenaEvent::Finished(result));
        }
    }
}

/// Whether an aura cast in the preparation phase carries into the round
/// (ADR 0119, the user's decision 2026-12-13: long buffs only): one whose
/// full duration is at least `carry_min` ticks, untimed ones (bonds,
/// stealth) included; never a shield or a heal over time.
pub fn carries_into_the_round(aura: &Aura, carry_min: u32) -> bool {
    aura.spec().is_some_and(|spec| {
        !matches!(
            spec.effect,
            AuraEffect::Shield | AuraEffect::HealOverTime { .. }
        ) && spec.duration_ticks >= carry_min
    })
}

/// `at` kept within a closed gate's region (ADR 0119), if there is one.
pub(super) fn behind(gate: Option<crate::map::Rect>, at: Position) -> Position {
    gate.map_or(at, |region| region.nearest(at))
}
