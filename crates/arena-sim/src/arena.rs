//! Planar arena rules; positions are integer millimetres. No rendering,
//! networking, floating point, or OS time.
//!
//! Each tick takes one [`ActorInput`] slot per actor. The slot index is the
//! actor, so an input cannot act for someone else, and one slot carries at
//! most one movement, one facing, one jump and one combat action (the per-tick
//! budget). Slots resolve in phases, never in caller order (ADR 0044, ADR 0048):
//!
//! 1. airborne momentum carries every jumping body;
//! 2. ground movement, then facing, for every actor;
//! 3. jumps for every actor;
//! 4. combat: explicit cancellations and active timed casts resolve against one
//!    shared post-movement state (re-checking range, line of sight and target
//!    life at completion, then charging the cast's cost), new spell intents
//!    validate through `casting` and `combat_state` against that pre-damage
//!    state (instants pay at once, timed casts pay only on completion), and
//!    interrupts, damage, healing, death-interrupts and round completion land
//!    together; damage and healing over time pulse with them, weapons swing
//!    with them (auto attacks, ADR 0099: a fighter with a weapon whose swing
//!    timer is ready hits the enemy its auto attack is on at and no other,
//!    pausing while that one is under a control damage breaks, unless it is
//!    casting, disarmed or out of control), damage breaks incapacitates, and
//!    new auras (buffs and debuffs, ADR 0064) land after;
//! 5. vertical motion;
//! 6. end-of-tick GCD, cooldown, lockout, swing timer and aura decay plus
//!    passive resource regen.
//!
//! Crowd control (ADR 0064) gates phases 2–4: a stunned, incapacitated or
//! feared fighter's movement and facing are ignored (a feared one runs from
//! its fearer instead), a rooted one's walking is ignored, and casts and jumps
//! they may not make are rejected. A hub world's training enemies never move
//! (ADR 0075): a fear lands on them but does not make them run, and the end
//! of every tick puts each back on its post, still and facing as placed.
//!
//! Movement and jumps never depend on another actor (bodies do not collide
//! with each other), so phases 2 and 3 are order independent too.

use std::collections::BTreeMap;

use crate::TICKS_PER_SECOND;
use crate::auras::{Aura, AuraEffect, Auras, Landed, modified_damage};
pub use crate::auto_attacks::Engaged;
use crate::auto_attacks::{Candidate, swing_reaches};
use crate::casting::{
    CastError, CasterContext, CastingState, GroundContext, PreparedCast, TargetContext,
};
use crate::classes::{Class, Resource};
use crate::combat_state::{ActiveCast, CastStateError, CombatState};
use crate::conditions::{self, UnitView};
use crate::data::CombatRules;
use crate::diminishing::Diminishing;
use crate::effects;
use crate::forced::{ForcedMotion, MotionGoal, Pace};
use crate::map::{Layout, MAX_TEAM};
pub use crate::resources::Tempo;
use crate::schools::Lockouts;
use crate::specs::Specialisation;
use crate::spells::Control;
use crate::spells::{Attack, GcdType, MAX_RESOURCES, Spell, SpellEffect, SpellId, class_kit};
use crate::zones::GroundArea;

mod position;
pub use position::*;
mod roster;
pub use roster::*;
mod combatant;
pub use combatant::*;
mod input;
pub use input::*;
mod events;
pub use events::*;
mod hub_world;
pub use hub_world::*;
mod summon_step;
pub use summon_step::*;
mod round;
pub use round::*;
mod cast_checks;
pub use cast_checks::*;
mod targeting;
pub use targeting::*;
mod rolls;
mod tick;
use rolls::*;
mod effect_queue;
use effect_queue::*;
mod damage;
pub use damage::*;
mod movement;
pub use movement::*;
mod aura_step;
use aura_step::*;
mod hash;
mod level_step;
mod resource_step;
use hash::*;

pub const BODY_RADIUS: i32 = 450;

/// Pulse's range (the original attack), from combat data.
pub fn attack_range() -> i32 {
    i32::from(SpellId::attack().spell().range)
}

/// Pulse's cooldown in ticks, from combat data.
pub fn attack_cooldown() -> u64 {
    u64::from(SpellId::attack().spell().cooldown_ticks)
}

/// Pulse's damage, from combat data.
pub fn attack_damage() -> u32 {
    SpellId::attack().spell().damage()
}

/// Health of a fighter of `class`: its pool in combat data (`health_pool`,
/// one per class: pools may differ, the user's decision 2026-12-12; kit
/// percentages are written against the 30,000 reference pool, while an
/// effect sized by a unit's health reads that unit's own pool).
pub fn max_health(class: Class) -> u32 {
    #[cfg(test)]
    if let Some(pool) = test_pools::pool(class) {
        return pool;
    }
    class_kit(class).max_health
}

/// Per-thread class pools for tests that need two classes with different
/// health in one match while every shipped pool is the same (Phase 3a sets
/// them); a test sets them before seating and they end with its thread.
#[cfg(test)]
pub(crate) mod test_pools {
    use std::cell::RefCell;

    use crate::classes::Class;

    thread_local! {
        static POOLS: RefCell<Vec<(Class, u32)>> = const { RefCell::new(Vec::new()) };
    }

    /// Gives `class` a pool of `pool` on this thread.
    pub fn set(class: Class, pool: u32) {
        POOLS.with(|pools| {
            let mut pools = pools.borrow_mut();
            pools.retain(|&(held, _)| held != class);
            pools.push((class, pool));
        });
    }

    pub(super) fn pool(class: Class) -> Option<u32> {
        POOLS.with(|pools| {
            pools
                .borrow()
                .iter()
                .find(|&&(held, _)| held == class)
                .map(|&(_, pool)| pool)
        })
    }
}
/// Movement axes are quantized to this magnitude on each axis.
pub const AXIS_LIMIT: i16 = 1000;
/// Binary angle of team 1's spawn heading: half a turn from team 0.
pub const HALF_TURN: u16 = 0x8000;
/// Equalized starter haste percentage used for normal GCD calculation (29 ticks at 23%).
pub const ARENA_HASTE_PERCENTAGE: u32 = Specialisation::Toxicologist.stat_template().haste() as u32;
/// Maximum ticks of authoritative target-position history retained for bounded
/// server-side targeting lag compensation (6 ticks = 200 ms at 30 Hz; ADR 0049).
pub const MAX_LAG_COMP_TICKS: u8 = 6;
/// Most fighters one arena holds: a match's roster ([`MAX_MATCH_ROSTER`]),
/// or a hub world's players, practice posts and pets (ADR 0057, ADR 0110
/// amended 2026-12-15: 20 players, 9 posts (4 training enemies, 4
/// healing dummies and, since 2026-12-21, a tank dummy) and 35 places only
/// pets use). Per-tick scratch arrays are this long, so the
/// rules never allocate per fighter.
pub const MAX_ROSTER: usize = 64;
// Zones keep who holds a place in them and who entered as `u64` bitsets by
// actor (ADR 0102), and stealth and teleport masks are `u64` by actor too,
// so no roster may pass 64.
const _: () = assert!(MAX_ROSTER <= 64);
// Actor indices travel as `u8` on the wire and in the state hash.
const _: () = assert!(MAX_ROSTER <= 256);
/// Most fighters a match holds (ADR 0110): two teams of [`MAX_TEAM`] and
/// two teams of summons within `summons.max_per_team`. Unchanged when the
/// hub's roster grew to [`MAX_ROSTER`] (2026-12-15): a match raises and
/// accepts no more than before.
pub const MAX_MATCH_ROSTER: usize = 44;
const _: () = assert!(MAX_MATCH_ROSTER >= MAX_TEAM * 2);
const _: () = assert!(MAX_MATCH_ROSTER <= MAX_ROSTER);
// A match's players and two teams of summons fit the roster (ADR 0110).
const _: () =
    assert!(MAX_TEAM * 2 + 2 * crate::data::MAX_SUMMONS_PER_TEAM as usize <= MAX_MATCH_ROSTER);

#[derive(Clone, Debug)]
pub struct Arena {
    tick: u64,
    max_round_ticks: u64,
    /// The round's preparation phase (ADR 0119): a match's first ticks,
    /// `0..preparation_ticks`, before the round clock runs. 0 (none)
    /// unless set; a world server sets it from the data. Fixed per match
    /// like the round limit, so not part of the state hash.
    preparation_ticks: u64,
    layout: Layout,
    fighters: Vec<Combatant>,
    result: Option<RoundResult>,
    position_history: PositionHistory,
    rules: Rules,
    /// One per fighter under [`Rules::Hub`]; empty for a match, whose teams
    /// are actor parity.
    slots: Vec<Slot>,
    /// The next fighter id a hub world hands out (ids start at 1).
    next_id: u32,
    /// The match's random seed (ADR 0098): critical strikes and resilience,
    /// when the data enables them, roll from it, the tick and the hit, so a
    /// replay with the same seed rolls the same. Fixed per match like the
    /// layout, so not part of the state hash. 0 unless set.
    seed: u64,
    /// Whether weapons swing (ADR 0099): always on a server, in a match
    /// and in a hub world (where a player's weapon goes only to an enemy
    /// the player chose); a client replaying its own
    /// movement turns them off, as it strips casts, so a replay never
    /// predicts swing damage or a kill. Not part of the state hash.
    auto_attacks: bool,
    /// Whether this is a client replaying its own movement (ADR 0044):
    /// a channel kept to slow its walk (ADR 0115) only counts down, never
    /// pulses or completes. Off on the server. Not part of the state hash.
    replaying: bool,
    /// Permille of maximum health a second a fighter regains out of combat
    /// (ADR 0191): the data's for a match or, in a hub world and a client's
    /// local practice, for a world. Fixed by the rules, so not part of the
    /// state hash.
    health_permille: u32,
    /// The testing zone's switches (ADR 0194, [`sandbox`]); `None`, and
    /// every cheat refused, for a match and a hub world.
    sandbox: Option<Box<sandbox::Sandbox>>,
}

/// What `[health_regen]` gives back a second under `rules` (ADR 0191).
fn health_permille(rules: Rules) -> u32 {
    let regen = &crate::data::CombatData::embedded().rules().health_regen;
    match rules {
        Rules::Match => regen.match_permille,
        Rules::Hub => regen.world_permille,
    }
}

impl PartialEq for Arena {
    fn eq(&self, other: &Self) -> bool {
        self.tick == other.tick
            && self.max_round_ticks == other.max_round_ticks
            && self.preparation_ticks == other.preparation_ticks
            && self.layout == other.layout
            && self.fighters == other.fighters
            && self.result == other.result
            && self.rules == other.rules
            && self.slots == other.slots
            && self.next_id == other.next_id
            && self.seed == other.seed
            && self.auto_attacks == other.auto_attacks
            && self.replaying == other.replaying
            && self.sandbox == other.sandbox
    }
}

impl Eq for Arena {}

impl Arena {
    /// Rebuilds an arena from authoritative state, as a client presenting a
    /// server's snapshot does. `None` unless there are 2–6 players in teams
    /// of equal size, then their summons ([`valid_match_roster`], ADR 0110),
    /// with valid health, resource, and cast invariants.
    pub fn restore(
        layout: Layout,
        tick: u64,
        fighters: Vec<Combatant>,
        result: Option<RoundResult>,
    ) -> Option<Self> {
        // Anchors lie on open floor (ADR 0117).
        if !valid_fighters(&fighters) || !crate::anchors::valid_places(&layout, &fighters) {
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
            result,
            position_history: PositionHistory::default(),
            rules: Rules::Match,
            slots: Vec::new(),
            next_id: 1,
            seed: 0,
            auto_attacks: true,
            replaying: false,
            health_permille: health_permille(Rules::Match),
            sandbox: None,
        })
    }
    /// Updates a match's state without reallocating its layout or fighter
    /// buffer. Returns `false` and leaves the arena unchanged unless this is
    /// a match and there are 2–6 fighters in teams of equal size with valid
    /// invariants.
    pub fn restore_in_place(
        &mut self,
        tick: u64,
        fighters: &[Combatant],
        result: Option<RoundResult>,
    ) -> bool {
        if self.rules != Rules::Match
            || !valid_fighters(fighters)
            || !crate::anchors::valid_places(&self.layout, fighters)
        {
            return false;
        }
        self.tick = tick;
        self.fighters.clear();
        self.fighters.extend_from_slice(fighters);
        self.result = result;
        self.position_history.clear();
        crate::walls::set_standing(&mut self.layout, &self.fighters, tick);
        true
    }
    pub fn tick(&self) -> u64 {
        self.tick
    }
    /// The seed critical strikes and resilience roll from (ADR 0098).
    pub fn seed(&self) -> u64 {
        self.seed
    }
    /// Sets the seed critical strikes and resilience roll from.
    pub fn set_seed(&mut self, seed: u64) {
        self.seed = seed;
    }
    /// [`Self::set_seed`] for a builder chain.
    pub fn with_seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }
    /// Whether weapons swing (ADR 0099); on unless turned off.
    pub fn auto_attacks(&self) -> bool {
        self.auto_attacks
    }
    /// Turns auto attacks on or off: a client replaying its own movement
    /// turns them off so it never predicts swing damage (ADR 0099).
    pub fn set_auto_attacks(&mut self, on: bool) {
        self.auto_attacks = on;
    }
    /// Marks a client's replay of its own movement (ADR 0044, ADR 0115): a
    /// channel kept in it only counts down, so it slows the replayed walk
    /// as on the server and never acts.
    pub fn set_replaying(&mut self, on: bool) {
        self.replaying = on;
    }
    /// Marks a client's local practice (ADR 0191): health comes back at a
    /// hub world's rate. A server never calls it.
    pub fn set_practice(&mut self, on: bool) {
        self.health_permille = health_permille(if on { Rules::Hub } else { self.rules });
    }
    pub fn fighters(&self) -> &[Combatant] {
        &self.fighters
    }
    /// The map, with the walls that stand on the tick to come (ADR 0232).
    pub fn layout(&self) -> &Layout {
        &self.layout
    }
    /// Whether `actor` is in the air: above the surface under it (the
    /// floor, or a block it can stand on, ADR 0141) or rising from it. A
    /// unit that does not exist is not.
    pub fn airborne(&self, actor: usize) -> bool {
        self.fighters
            .get(actor)
            .is_some_and(|fighter| fighter.motion().airborne_in(&self.layout))
    }
    /// The surface under `actor` (millimetres above the floor): the floor, or
    /// the top of the block it stands on or will land on (ADR 0141).
    pub fn ground_under(&self, actor: usize) -> i32 {
        self.fighters.get(actor).map_or(0, |fighter| {
            self.layout.ground(fighter.position, fighter.height)
        })
    }
    /// Swaps in an edited, already validated layout mid-round, as the map
    /// editor's live preview does. Succeeds only when every fighter still
    /// stands in walkable space; otherwise nothing changes and the caller
    /// should start a fresh round. Health, cooldowns and the tick carry over.
    /// Hub worlds keep the plaza (always `false`).
    pub fn relayout(&mut self, layout: Layout) -> bool {
        // A hub world's map is the plaza.
        if self.rules != Rules::Match {
            return false;
        }
        // A summon that is gone (ADR 0110) stands nowhere.
        if !self
            .fighters
            .iter()
            .filter(|fighter| fighter.unit.is_none() || fighter.health > 0)
            .all(|fighter| layout.walkable_at(fighter.position, fighter.height))
        {
            return false;
        }
        self.layout = layout;
        crate::walls::set_standing(&mut self.layout, &self.fighters, self.tick);
        self.position_history.clear();
        true
    }
    pub fn result(&self) -> Option<RoundResult> {
        self.result
    }
}

/// Turns `actor` to face `target`, as a player does before a melee blow
/// (ADR 0167).
#[cfg(test)]
fn turn_to(arena: &mut Arena, actor: usize, target: usize) {
    let (from, to) = (
        arena.fighters[actor].position,
        arena.fighters[target].position,
    );
    if from != to {
        let yaw = f64::from(from.x - to.x).atan2(f64::from(from.z - to.z));
        arena.fighters[actor].facing =
            ((yaw / std::f64::consts::TAU).rem_euclid(1.0) * 65_536.0).round() as u32 as u16;
    }
}

#[cfg(test)]
mod tests;

mod zone_step;

mod anchor_step;

mod wall_step;

mod proc_step;

mod spread_step;

pub mod sandbox;

mod preview;
pub use preview::Preview;

#[cfg(test)]
mod sandbox_tests;

#[cfg(test)]
mod effects_tests;

#[cfg(test)]
mod spread_tests;

#[cfg(test)]
mod events_tests;

#[cfg(test)]
mod mechanics_tests;

#[cfg(test)]
mod auto_attack_tests;

#[cfg(test)]
mod area_tests;

#[cfg(test)]
mod ground_tests;

#[cfg(test)]
mod zone_tests;

#[cfg(test)]
mod shield_tests;

#[cfg(test)]
mod immunity_tests;

#[cfg(test)]
mod dispel_tests;

#[cfg(test)]
mod movement_tests;

#[cfg(test)]
mod ledge_tests;

#[cfg(test)]
mod school_tests;

#[cfg(test)]
mod regen_tests;

#[cfg(test)]
mod resource_tests;

#[cfg(test)]
mod summon_tests;

#[cfg(test)]
mod companion_tests;

#[cfg(test)]
mod stealth_tests;

#[cfg(test)]
mod link_tests;

#[cfg(test)]
mod proc_tests;

#[cfg(test)]
mod kit_rules_tests;

#[cfg(test)]
mod channel_tests;

#[cfg(test)]
mod anchor_tests;

#[cfg(test)]
mod wall_tests;

#[cfg(test)]
mod control_tests;

#[cfg(test)]
mod preparation_tests;

#[cfg(test)]
mod gladiator_tests;

#[cfg(test)]
mod nightblade_tests;

#[cfg(test)]
mod sunwarden_balance_tests;

#[cfg(test)]
mod sunwarden_tests;

#[cfg(test)]
mod necromancer_tests;

#[cfg(test)]
mod plaguedoctor_tests;

#[cfg(test)]
mod riftcaller_tests;

#[cfg(test)]
mod bloodbinder_tests;

#[cfg(test)]
mod tidesinger_tests;

#[cfg(test)]
mod wildkeeper_tests;

#[cfg(test)]
mod class_change_tests;

#[cfg(test)]
mod cancel_tests;

#[cfg(test)]
mod stat_tests;
