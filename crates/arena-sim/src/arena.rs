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

/// 7.2 m/s at 30 Hz.
pub const MOVE_PER_TICK: i32 = 240;
/// Millimetres/tick and millimetres/tick² (30 Hz): 0.83 s airtime, 1.56 m apex
/// (ADR 0175).
pub const JUMP_SPEED: i32 = 240;
pub const GRAVITY: i32 = 20;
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
/// Most absorb a unit with `max_health` holds from all its shields
/// together (ADR 0103): `shields.max_absorb_percent` of it.
pub fn shield_cap(max_health: u32) -> u32 {
    let percent = crate::data::CombatData::embedded()
        .rules()
        .shields
        .max_absorb_percent;
    (u64::from(max_health) * u64::from(percent) / 100).min(u64::from(u32::MAX)) as u32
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
/// Movement axes are quantized to this magnitude on each axis.
pub const AXIS_LIMIT: i16 = 1000;
/// Binary angle of team 1's spawn heading: half a turn from team 0.
pub const HALF_TURN: u16 = 0x8000;
/// Equalized starter haste percentage used for normal GCD calculation (29 ticks at 23%).
pub const ARENA_HASTE_PERCENTAGE: u32 = Specialisation::Toxicologist.stat_template().haste() as u32;
/// Maximum ticks of authoritative target-position history retained for bounded
/// server-side targeting lag compensation (6 ticks = 200 ms at 30 Hz; ADR 0049).
pub const MAX_LAG_COMP_TICKS: u8 = 6;
/// Longest cast buffer in ticks (`cast_buffer_ms` in combat data; 400 ms is
/// 12 ticks at 30 Hz). A cast intent sent this close to the end of the
/// sender's GCD or active cast is held and fires on the tick they end (ADR 0058).
pub fn max_cast_buffer_ticks() -> u8 {
    crate::data::CombatData::embedded()
        .rules()
        .cast_buffer_ticks()
}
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
const POSITION_HISTORY_LEN: usize = MAX_LAG_COMP_TICKS as usize;

/// Which rules an arena runs (ADR 0057). A match is two teams of equal size
/// (even actors against odd), a fixed roster and a round that ends; a hub
/// world has no rounds and no end, players join and leave by slot, every
/// player and their pets are on one friendly team and the only enemies are
/// training enemies that never act.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Rules {
    Match,
    Hub,
}

/// Who holds a hub world's slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Occupant {
    /// Nobody: the slot's fighter is a fallen placeholder that nothing can
    /// target, and inputs for it are refused.
    Vacant,
    /// A connected player, on the friendly team (team 0).
    Player,
    /// A training enemy (team 1): takes harmful spells and never acts.
    TrainingEnemy,
    /// A player's summon or companion (ADR 0110, amended 2026-12-15), on
    /// the friendly team (team 0): its fighter's `unit` names its owner,
    /// always a player's slot. One that is gone (fallen, dissolved,
    /// replaced or consumed) keeps the slot to the end of its tick; the
    /// slot falls vacant as the next tick begins. A companion waiting to
    /// regrow keeps it (ADR 0111).
    Summon,
    /// A healing dummy (team 0, ADR 0075 amended 2026-12-15): a friendly
    /// post to heal. It never acts, moves or falls and has no natural
    /// regeneration; it starts at 1 health, and once full it drops back to
    /// 1 after `hub.healing_dummy_reset_ms` (its `respawn_at` is the tick
    /// it does).
    HealingDummy,
    /// A tank dummy (team 1, the user's request of 2026-12-21): a training
    /// enemy that hits back. It never casts, moves or falls, and heals to
    /// full out of combat like a training enemy; every
    /// `hub.tank_dummy_swing_ms` of the world's clock it swings at the
    /// nearest enemy of it within `hub.tank_dummy_reach_mm` (a player or a
    /// pet), a Physical blow of `hub.tank_dummy_damage` before modifiers,
    /// and it is never engaged with anyone.
    TankDummy,
}

impl Occupant {
    /// A practice post (a training enemy, a healing dummy or a tank
    /// dummy): it never casts or moves, stands on its post and never
    /// falls.
    pub const fn is_post(self) -> bool {
        matches!(
            self,
            Self::TrainingEnemy | Self::HealingDummy | Self::TankDummy
        )
    }
}

/// A hub world's slot: who holds it and where they return when they fall.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub occupant: Occupant,
    /// The occupant's fighter id, stable while they stay and never given to
    /// anyone else in this world, so a client can tell a newcomer in a
    /// reused slot from whoever held it before. `0` for a vacant slot.
    pub id: u32,
    /// Where the occupant stands up again after falling, facing `home_facing`.
    pub home: Position,
    pub home_facing: u16,
    /// The tick a fallen occupant stands up again, if they are down.
    pub respawn_at: Option<u64>,
}
impl Slot {
    /// An empty slot, as the rules leave it.
    pub const VACANT: Self = Self {
        occupant: Occupant::Vacant,
        id: 0,
        home: Position { x: 0, z: 0 },
        home_facing: 0,
        respawn_at: None,
    };

    /// The team this slot's occupant fights for, `None` when vacant.
    pub const fn team(&self) -> Option<usize> {
        match self.occupant {
            Occupant::Vacant => None,
            Occupant::Player | Occupant::Summon | Occupant::HealingDummy => Some(0),
            Occupant::TrainingEnemy | Occupant::TankDummy => Some(1),
        }
    }
}

/// Players one hub world holds at once (ADR 0057): 40 at first, as ADR
/// 0056 planned; 20 since the user's decision of 2026-12-15 (ADR 0110
/// amended), so their pets have room of their own ([`HUB_PET_PLACES`]).
pub const HUB_PLAYER_CAP: usize = 20;
/// Places of a full hub world that only pets use (ADR 0110 amended,
/// 2026-12-15): the roster left after [`HUB_PLAYER_CAP`] players and the
/// practice posts (36). Pets may also take places players leave empty.
pub const HUB_PET_PLACES: usize = MAX_ROSTER - HUB_PLAYER_CAP - crate::hub::POSTS;
/// Ticks a fallen fighter in a hub world stays down before standing up again
/// at home with full health and resources (5 s).
pub const HUB_RESPAWN_TICKS: u64 = 5 * TICKS_PER_SECOND;
const _: () = assert!(HUB_PLAYER_CAP + crate::hub::POSTS <= MAX_ROSTER);
// Every player can keep a pet out of a full world, a companion included
// (ADR 0110 amended: 35 places for 20 players since the tank dummy).
const _: () = assert!(HUB_PET_PLACES >= HUB_PLAYER_CAP);
// Every player of a full world has an arrival place of their own.
const _: () = assert!(HUB_PLAYER_CAP <= crate::hub::MAX_HUB_PLAYERS);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    pub x: i32,
    pub z: i32,
}
impl Position {
    pub fn distance_squared(self, other: Self) -> i64 {
        let x = i64::from(self.x) - i64::from(other.x);
        let z = i64::from(self.z) - i64::from(other.z);
        x * x + z * z
    }
}

/// Farthest a ground point may lie from the origin on either axis (mm,
/// ADR 0101): 1 km, far beyond any map the layout validator accepts (a
/// floor at most 200 m from its middle, rooms at most 60 m deep). The wire
/// refuses points beyond it; the rules then judge the point against the
/// map and the caster's range.
pub const MAX_GROUND_COORD: i32 = 1_000_000;

/// Whether `point` lies within [`MAX_GROUND_COORD`] on both axes.
pub const fn ground_point_in_bounds(point: Position) -> bool {
    // `unsigned_abs`: `i32::MIN.abs()` overflows.
    point.x.unsigned_abs() <= MAX_GROUND_COORD as u32
        && point.z.unsigned_abs() <= MAX_GROUND_COORD as u32
}

/// A cast intent held until the caster's GCD or active cast ends (ADR 0058).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BufferedCast {
    pub spell: SpellId,
    pub target: Option<usize>,
    /// The point of a ground spell (ADR 0101), `None` for every other.
    pub point: Option<Position>,
}

/// Authoritative in-progress timed cast on a [`Combatant`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActiveCastState {
    pub spell: SpellId,
    pub target: Option<usize>,
    /// The point of a ground spell (ADR 0101), or where a channel whose
    /// pulses stay put began (ADR 0115); `None` for every other.
    pub point: Option<Position>,
    pub remaining_ticks: u32,
    pub total_ticks: u32,
}

/// A fighter's resources (ADR 0094): one value per resource of its class,
/// in the order the class file lists them ([`crate::spells::ClassKit::resources`]),
/// at most [`MAX_RESOURCES`]. Stored inline, so a fighter never allocates
/// for them; slots past `len` are always 0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Resources {
    len: u8,
    values: [u32; MAX_RESOURCES],
}
impl Resources {
    /// `values` in slot order, or `None` if there are more than
    /// [`MAX_RESOURCES`].
    pub fn from_slice(values: &[u32]) -> Option<Self> {
        if values.len() > MAX_RESOURCES {
            return None;
        }
        let mut out = Self {
            len: values.len() as u8,
            values: [0; MAX_RESOURCES],
        };
        out.values[..values.len()].copy_from_slice(values);
        Some(out)
    }

    /// `class`'s resources at their starting values.
    pub fn start(class: Class) -> Self {
        let resources = &class_kit(class).resources;
        let mut out = Self {
            len: u8::try_from(resources.len()).expect("validation caps a class's resources"),
            values: [0; MAX_RESOURCES],
        };
        for (value, resource) in out.values.iter_mut().zip(resources) {
            *value = resource.start;
        }
        out
    }

    pub fn as_slice(&self) -> &[u32] {
        &self.values[..usize::from(self.len)]
    }

    pub fn as_mut_slice(&mut self) -> &mut [u32] {
        &mut self.values[..usize::from(self.len)]
    }

    pub const fn len(&self) -> usize {
        self.len as usize
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Every value set to 0 (a vacant hub slot's fighter).
    pub fn emptied(self) -> Self {
        Self {
            len: self.len,
            values: [0; MAX_RESOURCES],
        }
    }

    /// Whether these are `class`'s resources: one value per resource of
    /// the class, each within its maximum.
    pub fn is_valid(&self, class: Class) -> bool {
        let kits = &class_kit(class).resources;
        self.len() == kits.len()
            && self
                .as_slice()
                .iter()
                .zip(kits)
                .all(|(&value, kit)| value <= kit.max)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Combatant {
    /// The fighter's class (ADR 0095), fixed when it is seated: its health
    /// pool, its resources and its kit, the only spells it may cast.
    pub class: Class,
    pub position: Position,
    pub height: i32,
    pub vertical_velocity: i32,
    /// Actual ground displacement at takeoff; no air steering or speed stacking.
    pub momentum: Position,
    /// Health, `0..=` its class's pool (ADR 0094: 32-bit, pools in the tens
    /// of thousands).
    pub health: u32,
    /// Every resource of the fighter's class, each `0..=` its maximum.
    pub resources: Resources,
    /// Remaining ticks on the global cooldown.
    pub gcd_remaining: u32,
    /// Interrupt lockouts (ADR 0107): ticks left on each spell school an
    /// interrupt locked. A locked school's spells cannot be cast; other
    /// schools and schoolless abilities can.
    pub lockouts: Lockouts,
    /// Remaining personal cooldown ticks indexed by [`SpellId::index`], one
    /// per spell of the combat data ([`SpellId::count`]).
    pub cooldowns: Vec<u32>,
    /// In-progress timed cast, if any.
    pub active_cast: Option<ActiveCastState>,
    /// Cast intent waiting for the GCD or the active cast to end, if any.
    pub buffered_cast: Option<BufferedCast>,
    /// Heading as a binary angle: 65536 units per turn, 0 faces −Z and
    /// angles grow counter-clockwise seen from above (a yaw about +Y). Every
    /// value is valid; no rule reads it yet, but it is authoritative state
    /// that snapshots relay to other players.
    pub facing: u16,
    /// Timed buffs and debuffs on this fighter (ADR 0064).
    pub auras: Auras,
    /// Diminishing returns on crowd control and displacement landed on this
    /// fighter, per DR kind (ADR 0098).
    pub diminishing: Diminishing,
    /// Ticks until the fighter's weapon may swing again (ADR 0099): 0 is
    /// ready, a swing sets its class's full swing time, and it counts down
    /// every tick. Always 0 for a class without a weapon.
    pub swing_remaining: u32,
    /// The enemy the fighter's weapon swings at (ADR 0099): its player's
    /// auto attack is on at it, following [`ActorInput::selected`], or a
    /// summon's AI chose it. Only a class with a weapon engages; the fallen
    /// engage nobody.
    pub engaged: Option<Engaged>,
    /// The telegraphs and ground zones this fighter's casts left (ADR
    /// 0102), at most [`crate::zones::MAX_FIGHTER_AREAS`] and one per spell,
    /// in the order they landed. They outlive a fallen caster, as its
    /// auras on others do.
    pub areas: Vec<GroundArea>,
    /// Its ground anchors (ADR 0117), at most
    /// [`crate::anchors::MAX_FIGHTER_ANCHORS`], oldest first. Everyone sees
    /// them.
    pub anchors: Vec<crate::anchors::Anchor>,
    /// A timed move in progress (ADR 0106): a knockback or pull on it, or
    /// its own charge, leap or dash. Its own walking and jumping wait.
    pub motion: Option<ForcedMotion>,
    /// Its resources' timing (ADR 0108): the hold on each waiting decay,
    /// and its beat.
    pub tempo: Tempo,
    /// What makes it a summon (ADR 0110); `None` for a player's fighter.
    pub unit: Option<crate::summons::Unit>,
    /// What the rules remember of it (ADR 0114): procs' internal
    /// cooldowns and units fired on, free casts spent, refunds waiting on
    /// a kill, capped gains this second. Hashed, never in a snapshot.
    pub ledger: crate::procs::Ledger,
    /// Its player's stat points (ADR 0168): none for a summon or a dummy.
    pub stats: crate::stats::StatPoints,
}
impl Combatant {
    /// A fresh standing fighter of the default class ([`Class::DEFAULT`])
    /// at `position` with full health and resources.
    pub fn new(position: Position, facing: u16) -> Self {
        Self::of_class(Class::DEFAULT, position, facing)
    }

    /// A fresh standing fighter of `class` at `position` with full health
    /// and its class's starting resources.
    pub fn of_class(class: Class, position: Position, facing: u16) -> Self {
        Self {
            class,
            position,
            height: 0,
            vertical_velocity: 0,
            momentum: Position { x: 0, z: 0 },
            health: max_health(class),
            resources: Resources::start(class),
            gcd_remaining: 0,
            lockouts: Lockouts::EMPTY,
            cooldowns: vec![0; SpellId::count()],
            active_cast: None,
            buffered_cast: None,
            facing,
            auras: Auras::EMPTY,
            diminishing: Diminishing::EMPTY,
            swing_remaining: 0,
            engaged: None,
            areas: Vec::new(),
            anchors: Vec::new(),
            motion: None,
            tempo: Tempo::start(class),
            unit: None,
            ledger: crate::procs::Ledger::default(),
            stats: crate::stats::StatPoints::NONE,
        }
    }

    /// A fresh summon of `kind` for `owner` (a player of `class`) rising
    /// at `position` facing `facing` on `tick` (ADR 0110): its kind's full
    /// health, no resources, nothing cooling down.
    pub fn summoned(
        kind: crate::spells::SummonId,
        owner: usize,
        class: Class,
        (position, facing): (Position, u16),
        tick: u64,
    ) -> Self {
        Self {
            health: kind.unit().max_health,
            resources: Resources::default(),
            tempo: Tempo::IDLE,
            unit: Some(crate::summons::Unit::new(kind, owner, tick)),
            ..Self::of_class(class, position, facing)
        }
    }

    /// The class kit it plays by: its class's, or for a summon none (ADR
    /// 0110: no spells, resources, passives or weapon).
    pub fn class_kit(&self) -> &'static crate::spells::ClassKit {
        if self.unit.is_some() {
            &crate::summons::UNIT_KIT
        } else {
            class_kit(self.class)
        }
    }

    /// Its walking speed in percent: its auras', times a summon's own
    /// speed (ADR 0110).
    pub fn speed_percent(&self) -> i32 {
        let auras = self.auras.speed_percent();
        let speed = match self.unit {
            Some(unit) => auras * unit.kind.unit().speed_percent / 100,
            None => auras,
        };
        // A channel cast while moving may slow its caster (ADR 0115).
        match self.channel().map(|channel| channel.move_percent) {
            Some(percent) if percent < 100 => speed * percent as i32 / 100,
            _ => speed,
        }
    }

    /// Its speed in percent for a step it chooses along `axes` while looking
    /// `facing`: slower backwards (ADR 0174). A summon's own mind picks its
    /// steps, at one pace.
    pub fn pace_percent(&self, axes: Axes, facing: u16) -> i32 {
        let rules = crate::data::CombatData::embedded().rules();
        let still = axes.x == 0 && axes.z == 0;
        let backwards = !still
            && self.unit.is_none()
            && crate::area::in_arc(
                Position { x: 0, z: 0 },
                facing.wrapping_add(1 << 15),
                Position {
                    x: axes.x.into(),
                    z: axes.z.into(),
                },
                crate::area::half_angle_from_degrees(rules.backward_arc_degrees),
            );
        let speed = self.speed_percent();
        if backwards {
            speed * rules.backward_percent as i32 / 100
        } else {
            speed
        }
    }

    /// The channel it is casting, if any (ADR 0115).
    pub fn channel(&self) -> Option<&'static crate::spells::Channel> {
        self.active_cast
            .and_then(|cast| cast.spell.spell().channel.as_ref())
    }

    /// Its channel while casting another spell would end it (ADR 0115):
    /// one with more than the cast buffer left. In its last
    /// `cast_buffer_ms` a channel blocks like a cast, so a press then is
    /// held until it completes.
    pub fn breakable_channel(&self) -> Option<ActiveCastState> {
        self.active_cast.filter(|cast| {
            cast.spell.spell().channel.is_some()
                && cast.remaining_ticks > u32::from(max_cast_buffer_ticks())
        })
    }

    /// Whether enemies cannot target it (ADR 0104): an untargetable
    /// immunity, a move that makes it so (a dash's flight, ADR 0106), or
    /// an untargetable unit (a shade, ADR 0111).
    pub fn untargetable(&self) -> bool {
        self.auras.immunity().untargetable
            || self.motion.is_some_and(|motion| motion.untargetable)
            || self.unit.is_some_and(|unit| unit.kind.unit().untargetable)
    }

    /// Whether no one, ally or enemy, may target or pick it (ADR 0111):
    /// an untargetable unit (a shade).
    pub fn untargetable_by_all(&self) -> bool {
        self.unit.is_some_and(|unit| unit.kind.unit().untargetable)
    }

    /// Whether `spell`'s own movement lets this fighter cast it now
    /// (ADR 0106): a movement ability a root stops is refused while
    /// rooted, and a charge, leap or dash while a timed move still carries
    /// the fighter; teleports and swaps are not (unless their data says a
    /// root stops them).
    pub fn movement_gate(&self, spell: SpellId) -> Result<(), Rejection> {
        if self.health == 0 {
            return Ok(());
        }
        let rules = spell.spell();
        if rules.blocked_by_root() && self.auras.controls().has(Control::Root) {
            return Err(Rejection::Rooted);
        }
        if matches!(rules.caster_move(), Some(SpellEffect::SelfMove { .. }))
            && self.motion.is_some()
        {
            return Err(Rejection::Moving);
        }
        Ok(())
    }

    /// Position, height and momentum: the part `crate::motion` moves.
    pub const fn motion(&self) -> crate::motion::Motion {
        crate::motion::Motion {
            position: self.position,
            height: self.height,
            vertical: self.vertical_velocity,
            momentum: self.momentum,
        }
    }

    pub const fn set_motion(&mut self, motion: crate::motion::Motion) {
        self.position = motion.position;
        self.height = motion.height;
        self.vertical_velocity = motion.vertical;
        self.momentum = motion.momentum;
    }

    /// Ticks until `spell` may be cast again for its cooldown. A spell
    /// with charges (ADR 0114) keeps in its slot the time until every
    /// charge is back; it waits only while none is left.
    pub fn cooldown_remaining(&self, spell: SpellId) -> u32 {
        let debt = self.cooldowns[spell.index()];
        let def = spell.spell();
        match def.charges {
            0 => debt,
            charges => debt.saturating_sub((charges - 1).saturating_mul(def.cooldown_ticks)),
        }
    }

    /// The ticks `spell`'s charges still owe before all are back (ADR
    /// 0114); for a spell without charges, its cooldown.
    pub fn cooldowns_owed(&self, spell: SpellId) -> u32 {
        self.cooldowns[spell.index()]
    }

    /// The charges of `spell` this fighter holds now (ADR 0114); 0 for a
    /// spell without charges.
    pub fn charges(&self, spell: SpellId) -> u32 {
        let def = spell.spell();
        let per = def.cooldown_ticks.max(1);
        def.charges
            .saturating_sub(self.cooldowns[spell.index()].div_ceil(per))
    }

    /// Starts `spell`'s cooldown after a cast whose cooldown came out at
    /// `fresh` ticks: a spell with charges adds it to what its charges
    /// still need (ADR 0114).
    fn store_cooldown(&mut self, spell: SpellId, fresh: u32) {
        let slot = &mut self.cooldowns[spell.index()];
        *slot = match spell.spell().charges {
            0 => fresh,
            _ => slot.saturating_add(fresh),
        };
    }

    /// Makes `spell` wait at least `ticks` (ADR 0114: a shared cooldown);
    /// a spell with charges then has none left for that long.
    fn hold_cooldown(&mut self, spell: SpellId, ticks: u32) {
        let def = spell.spell();
        let held = def
            .charges
            .saturating_sub(1)
            .saturating_mul(def.cooldown_ticks)
            .saturating_add(ticks);
        let slot = &mut self.cooldowns[spell.index()];
        *slot = (*slot).max(held);
    }

    /// This fighter's class's health pool, or a summon's kind's.
    pub fn max_health(&self) -> u32 {
        match self.unit {
            Some(unit) => unit.kind.unit().max_health,
            None => max_health(self.class),
        }
    }

    /// The spells this fighter may cast: its class's kit (ADR 0095).
    pub fn kit(&self) -> &'static [SpellId] {
        &self.class_kit().spells
    }

    /// Whether `spell` is in this fighter's kit.
    pub fn knows(&self, spell: SpellId) -> bool {
        self.class_kit().knows(spell)
    }

    /// `spell` as this fighter casts it: its definition with the class's
    /// passives applied (ADR 0098; today only casting while moving changes
    /// the definition, damage passives apply as it resolves). Its
    /// `cast_ticks` are the base, before the build's cast speed (ADR
    /// 0164): [`Self::cast_ticks`] is the time a cast takes.
    pub fn spell(&self, spell: SpellId) -> Spell {
        let mut def = spell.definition();
        if self.class_kit().passives.casts_while_moving(spell) {
            def.can_cast_while_moving = true;
        }
        // Its auras that modify the spell (ADR 0114).
        crate::procs::modified(&mut def, &self.auras);
        def
    }

    /// [`Self::spell`] as a cast started now plays it, with stealth's own
    /// rules of an ability (ADR 0112): instant while stealthed, and a
    /// cooldown of its own in combat. Its `cast_ticks` are still the base.
    fn spell_now(&self, spell: SpellId) -> Spell {
        let mut def = self.spell(spell);
        if def.instant_in_stealth && crate::stealth::is_stealthed(&self.auras) {
            def.cast_ticks = 0;
        }
        if let Some(ticks) = def.combat_cooldown_ticks
            && self.tempo.in_combat()
        {
            def.cooldown_ticks = ticks;
        }
        def
    }

    /// Its casting timers with nothing running, at the speed of its build
    /// (ADR 0168) and its class's passives (ADR 0098): the one place both
    /// join the rules.
    fn casting_speed(&self) -> CombatState {
        let rules = crate::data::CombatData::embedded().rules();
        let mut combat = CombatState::new();
        combat.set_haste_percentage(self.stats.haste_percentage(rules));
        combat.set_gcd_multiplier_percentage(self.class_kit().passives.gcd_percent());
        combat.set_cast_speed_permille(self.stats.cast_speed_permille(rules));
        combat
    }

    /// A full normal global cooldown of this fighter, in ticks: with its
    /// build's cast speed (ADR 0168) and its class's passives.
    pub fn gcd_ticks(&self) -> u32 {
        self.casting_speed().normal_gcd_ticks()
    }

    /// How long a cast of `spell` this fighter started now would take, in
    /// ticks: shortened by its build's cast speed (ADR 0168), 0 when it
    /// would be instant, a channel its whole length.
    pub fn cast_ticks(&self, spell: SpellId) -> u32 {
        self.casting_speed().cast_ticks_for(&self.spell_now(spell))
    }

    /// How much of `resource` this fighter holds (0 if its class lacks it).
    pub fn resource(&self, resource: Resource) -> u32 {
        self.class_kit()
            .slot(resource)
            .and_then(|slot| self.resources.as_slice().get(slot).copied())
            .unwrap_or(0)
    }

    /// Sets `resource` to `value` (clamped to its maximum); does nothing if
    /// the fighter's class lacks it.
    pub fn set_resource(&mut self, resource: Resource, value: u32) {
        let kit = self.class_kit();
        if let Some(slot) = kit.slot(resource)
            && let Some(current) = self.resources.as_mut_slice().get_mut(slot)
        {
            *current = value.min(kit.resources[slot].max);
        }
    }

    /// Every resource as a map, for `casting` to check and charge costs.
    fn resource_map(&self) -> BTreeMap<Resource, u32> {
        self.class_kit()
            .resources
            .iter()
            .map(|kit| kit.resource)
            .zip(self.resources.as_slice().iter().copied())
            .collect()
    }

    /// Writes back what `casting` left in a map from [`Self::resource_map`].
    fn store_resource_map(&mut self, map: &BTreeMap<Resource, u32>) {
        for (slot, kit) in self.class_kit().resources.iter().enumerate() {
            if let Some(value) = self.resources.as_mut_slice().get_mut(slot) {
                *value = map.get(&kit.resource).copied().unwrap_or(0).min(kit.max);
            }
        }
    }

    pub const fn is_casting(&self) -> bool {
        self.active_cast.is_some()
    }

    /// Whether an interrupt has any of its schools locked (ADR 0107).
    pub fn is_locked_out(&self) -> bool {
        !self.lockouts.is_empty()
    }

    /// Ends a timed cast that will not complete (cancelled, moved out of,
    /// failed a re-check, interrupted or killed). Only completed casts keep
    /// their GCD, so a cast that started one refunds it (ADR 0048, 2026-11-26
    /// amendment). Casting blocks every other spell, so the whole running GCD
    /// is the cast's; an off-GCD cast leaves an earlier spell's GCD alone.
    /// A buffered spell is dropped with it.
    /// A channel keeps its GCD (ADR 0115): it acted before it ended.
    pub fn end_cast_early(&mut self) -> Option<ActiveCastState> {
        let cast = self.active_cast.take()?;
        self.buffered_cast = None;
        let def = cast.spell.spell();
        if !matches!(def.gcd, GcdType::OffGcd) && def.channel.is_none() {
            self.gcd_remaining = 0;
        }
        Some(cast)
    }

    /// Ticks until `spell` is no longer blocked by the active cast, the GCD
    /// or its own cooldown, counted from the new-intent phase: an active cast
    /// with `r` remaining ticks completes `r` ticks later, freeing that tick's
    /// intents, and a GCD or cooldown of `g` reaches zero `g` ticks later.
    /// Off-GCD spells ignore the GCD.
    pub fn ticks_until_free(&self, spell: SpellId) -> u32 {
        self.ticks_until_free_of_cooldown(spell)
            .max(self.cooldown_remaining(spell))
    }

    /// [`Self::ticks_until_free`] without its cooldown (ADR 0114: a free
    /// cast).
    fn ticks_until_free_of_cooldown(&self, spell: SpellId) -> u32 {
        // A channel another cast may end does not hold a spell (ADR 0115).
        let cast = match self.breakable_channel() {
            Some(_) => 0,
            None => self.active_cast.map_or(0, |cast| cast.remaining_ticks),
        };
        let gcd = if matches!(spell.definition().gcd, GcdType::OffGcd) {
            0
        } else {
            self.gcd_remaining
        };
        cast.max(gcd)
    }

    /// [`Self::is_valid`] for a summon (ADR 0110): its kind's health, no
    /// resources, resource timing, cooldowns, lock, cast or areas (it casts
    /// nothing), its swing within its kind's time, the fallen bearing
    /// nothing, and its own state valid.
    fn is_valid_unit(&self, unit: crate::summons::Unit, roster_len: usize) -> bool {
        if !unit.is_valid(roster_len) {
            return false;
        }
        let def = unit.kind.unit();
        let dr = &crate::data::CombatData::embedded()
            .rules()
            .diminishing_returns;
        self.health <= def.max_health
            // Only a player has stat points (ADR 0168).
            && self.stats == crate::stats::StatPoints::NONE
            && self.resources.is_empty()
            && self.tempo == Tempo::IDLE
            && self.gcd_remaining == 0
            && self.lockouts.is_empty()
            && self.cooldowns.len() == SpellId::count()
            && self.cooldowns.iter().all(|&ticks| ticks == 0)
            && self.active_cast.is_none()
            && self.buffered_cast.is_none()
            && self.areas.is_empty()
            && self.anchors.is_empty()
            && self.swing_remaining <= def.swing_ticks
            && self
                .engaged
                .is_none_or(|engaged| self.health > 0 && engaged.actor < roster_len)
            && self.auras.is_valid(roster_len)
            && self.auras.thresholds_hold(def.max_health)
            && (self.health > 0 || self.auras.is_empty())
            && self.auras.absorb_total() <= shield_cap(def.max_health)
            && self.diminishing.is_valid(dr)
            && (self.health > 0 || self.diminishing.is_empty())
            && self
                .motion
                .is_none_or(|motion| self.health > 0 && motion.is_valid(roster_len))
            && self.ledger.is_valid(roster_len)
    }

    /// Canonical combatant state invariant check shared by `Arena::restore`
    /// and wire-protocol snapshot decoding.
    pub fn is_valid(&self, roster_len: usize) -> bool {
        if let Some(unit) = self.unit {
            return self.is_valid_unit(unit, roster_len);
        }
        // A seat plays only a playable class (ADR 0095).
        if !class_kit(self.class).playable
            || self.health > self.max_health()
            || !self.stats.is_valid()
            || !self.resources.is_valid(self.class)
            || !self.tempo.is_valid(self.class)
        {
            return false;
        }
        // One cooldown per spell of the combat data.
        if self.cooldowns.len() != SpellId::count() {
            return false;
        }
        // A swing timer runs within its class's swing time (ADR 0099).
        let swing = class_kit(self.class)
            .auto_attack
            .map_or(0, |attack| attack.swing_ticks);
        if self.swing_remaining > swing {
            return false;
        }
        // An engagement needs a weapon, a living fighter and an actor in
        // the roster (an enemy: checked with the roster, `valid_fighters`).
        if let Some(engaged) = self.engaged
            && (swing == 0 || self.health == 0 || engaged.actor >= roster_len)
        {
            return false;
        }
        // The fallen carry no auras and no diminishing returns.
        if !self.auras.is_valid(roster_len)
            || !self.auras.thresholds_hold(self.max_health())
            || (self.health == 0 && !self.auras.is_empty())
        {
            return false;
        }
        // Its shields hold at most their cap together (ADR 0103).
        if self.auras.absorb_total() > shield_cap(self.max_health()) {
            return false;
        }
        let dr = &crate::data::CombatData::embedded()
            .rules()
            .diminishing_returns;
        if !self.diminishing.is_valid(dr) || (self.health == 0 && !self.diminishing.is_empty()) {
            return false;
        }
        // A lock lies only on the school of a timed spell of its kit (only
        // its own casts are interrupted), for no longer than the data's
        // longest time (ADR 0107).
        let longest = crate::data::ticks(crate::data::MAX_TIME_MS);
        for (school, ticks) in self.lockouts.active() {
            if ticks > longest || !lockable(self.kit(), school) {
                return false;
            }
        }
        if let Some(cast) = self.active_cast {
            let def = cast.spell.definition();
            if self.health == 0
                || !self.knows(cast.spell)
                || def.cast_ticks == 0
                || !valid_cast_total(&def, cast.total_ticks)
                || cast.remaining_ticks == 0
                || cast.remaining_ticks > cast.total_ticks
                || cast.target.is_some_and(|t| t >= roster_len)
                || !valid_cast_point(cast.spell, cast.target, cast.point)
            {
                return false;
            }
        }
        if let Some(buffered) = self.buffered_cast
            && (self.health == 0
                || !self.knows(buffered.spell)
                || buffered.target.is_some_and(|t| t >= roster_len)
                || !valid_point(buffered.spell, buffered.target, buffered.point))
        {
            return false;
        }
        // A timed move (ADR 0106) on the living only.
        if self
            .motion
            .is_some_and(|motion| self.health == 0 || !motion.is_valid(roster_len))
        {
            return false;
        }
        // What the rules remember of it (ADR 0114).
        if !self.ledger.is_valid(roster_len) {
            return false;
        }
        // Its telegraphs and zones (ADR 0102), of spells it knows.
        crate::zones::valid_areas(&self.areas, roster_len, |spell| self.knows(spell))
            // Its anchors (ADR 0117), flaring only for spells it knows.
            && crate::anchors::valid_anchors(&self.anchors, |spell| self.knows(spell))
    }
}

/// Whether a timed cast of `def` may last `total` ticks: from the time a
/// build with the whole budget in cast speed gives (ADR 0168) to the time
/// in the data, and a channel exactly its length. Not the caster's own
/// build alone: a hub player may change it while the cast runs on.
fn valid_cast_total(def: &Spell, total: u32) -> bool {
    let stats = &crate::data::CombatData::embedded().rules().stats;
    let fastest = if def.channel.is_some() {
        def.cast_ticks
    } else {
        crate::formulas::hastened_ticks(def.cast_ticks, stats.points * stats.cast_speed_permille)
    };
    (fastest..=def.cast_ticks).contains(&total)
}

/// Whether a cast of `spell` may carry `target` and `point` (ADR 0101): a
/// ground spell a point within [`MAX_GROUND_COORD`] and no unit, every
/// other spell no point.
pub fn valid_point(spell: SpellId, target: Option<usize>, point: Option<Position>) -> bool {
    match point {
        Some(point) => spell.targets_ground() && target.is_none() && ground_point_in_bounds(point),
        None => !spell.targets_ground(),
    }
}

/// [`valid_point`] for a cast in progress: a channel whose pulses stay
/// where it began (ADR 0115) holds that place as its point, its target
/// as any cast does.
pub fn valid_cast_point(spell: SpellId, target: Option<usize>, point: Option<Position>) -> bool {
    let fixed = spell
        .spell()
        .channel
        .as_ref()
        .is_some_and(|channel| !channel.follow);
    if fixed && !spell.targets_ground() {
        point.is_some_and(ground_point_in_bounds)
    } else {
        valid_point(spell, target, point)
    }
}

/// Planar movement intent. Each axis must lie in
/// `[-AXIS_LIMIT, AXIS_LIMIT]`; the rules normalize the length.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Axes {
    pub x: i16,
    pub z: i16,
}

/// One actor's combat intent for one tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CastAction {
    Cast {
        spell: SpellId,
        target: Option<usize>,
    },
    /// A ground spell cast at a point on the floor (ADR 0101).
    CastAt {
        spell: SpellId,
        point: Position,
    },
    Cancel,
    /// The attack input at `target` (ADR 0125): its class's `attack`. A
    /// class with a weapon engages `target` (its swings go to it, ADR
    /// 0099), with no cast; a caster casts its basic spell at it, exactly as
    /// a [`Self::Cast`] of that spell.
    Attack {
        target: usize,
    },
}

/// One actor's intent for one tick. `None`/`false` fields are idle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActorInput {
    pub movement: Option<Axes>,
    pub facing: Option<u16>,
    pub jump: bool,
    /// Spell cast or cast cancellation for this tick.
    pub action: Option<CastAction>,
    /// Server-derived bounded target-position rewind in ticks for cast-start
    /// geometry checks (`0` = present tick only; capped at [`MAX_LAG_COMP_TICKS`]
    /// inside [`Arena::advance`]). Never carries client coordinates.
    pub rewind_ticks: u8,
    /// The sender's cast buffer for this tick's `Cast`, in ticks (capped at
    /// [`max_cast_buffer_ticks()`]; `0` = off). A cast pressed while an active
    /// cast, the GCD or its own cooldown still blocks it, ending within this
    /// many ticks, is held and validated on the tick it fires (ADR 0058).
    pub cast_buffer_ticks: u8,
    /// The unit the player has selected, or nobody (`Some(None)`): an auto
    /// attack that is on follows it, and ends with nobody selected (ADR 0099
    /// amended 2026-12-18). `None` says nothing (no input came this tick),
    /// and the auto attack stays as it was.
    pub selected: Option<Option<usize>>,
    /// Cancel the actor's own buffs of this spell (ADR 0146): a
    /// right-click on its buff. Beside the action, so a cast on the same
    /// tick still goes.
    pub cancel_aura: Option<SpellId>,
}
impl ActorInput {
    pub fn is_idle(&self) -> bool {
        self.movement.is_none()
            && self.facing.is_none()
            && !self.jump
            && self.action.is_none()
            && self.cancel_aura.is_none()
    }

    /// Commands this input carries (movement, facing, jump, action, aura
    /// cancel).
    pub fn command_count(&self) -> usize {
        usize::from(self.movement.is_some())
            + usize::from(self.facing.is_some())
            + usize::from(self.jump)
            + usize::from(self.action.is_some())
            + usize::from(self.cancel_aura.is_some())
    }

    /// The attack input at `target` (ADR 0125): its class's `attack`.
    pub fn attack(target: usize) -> Option<CastAction> {
        Some(CastAction::Attack { target })
    }

    /// A cast of the default class's basic spell ([`SpellId::attack`]) at
    /// `target`, whatever the fighter's class.
    pub fn pulse(target: usize) -> Option<CastAction> {
        Some(CastAction::Cast {
            spell: SpellId::attack(),
            target: Some(target),
        })
    }
}

/// Convenience command list for scripts and tests; [`Arena::step`] bins it
/// into per-actor [`ActorInput`] slots. A network server builds the slots
/// itself from authenticated connections and calls [`Arena::advance`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArenaCommand {
    /// Axes are quantized to [-1000, 1000] and normalized by the rules.
    Move {
        actor: usize,
        x: i16,
        z: i16,
    },
    Face {
        actor: usize,
        facing: u16,
    },
    /// The attack input (ADR 0125, [`CastAction::Attack`]): engages
    /// `target` for a class with a weapon, else casts the class's basic
    /// spell at it.
    Attack {
        actor: usize,
        target: usize,
    },
    Cast {
        actor: usize,
        spell: SpellId,
        target: Option<usize>,
    },
    /// A ground spell cast at `point` (ADR 0101).
    CastAt {
        actor: usize,
        spell: SpellId,
        point: Position,
    },
    CancelCast {
        actor: usize,
    },
    Jump {
        actor: usize,
    },
    /// Ends the actor's own buffs of `spell` (ADR 0146): those it may
    /// cancel ([`crate::auras::cancellable`]), whoever cast them.
    CancelAura {
        actor: usize,
        spell: SpellId,
    },
}
impl ArenaCommand {
    pub fn actor(self) -> usize {
        match self {
            Self::Move { actor, .. }
            | Self::Face { actor, .. }
            | Self::Attack { actor, .. }
            | Self::Cast { actor, .. }
            | Self::CastAt { actor, .. }
            | Self::CancelCast { actor }
            | Self::Jump { actor }
            | Self::CancelAura { actor, .. } => actor,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rejection {
    InvalidActor,
    InvalidTarget,
    InvalidMovement,
    /// A second command of the same kind for one actor in one tick.
    Duplicate,
    Airborne,
    MatchOver,
    Cooldown,
    GlobalCooldown,
    AlreadyCasting,
    NotEnoughResource,
    Moving,
    Silenced,
    NotCasting,
    /// Stunned, incapacitated or feared (ADR 0064).
    Stunned,
    /// A weapon blow under a disarm (ADR 0064).
    Disarmed,
    OutOfRange,
    LineOfSight,
    /// A melee blow at an enemy the fighter does not face (ADR 0167).
    NotFacing,
    /// The spell is not in the caster's class kit (ADR 0095).
    NotInKit,
    /// A ground cast's point is off the map or not open floor (ADR 0101).
    InvalidPoint,
    /// The target is an enemy that may not be targeted (ADR 0104).
    Untargetable,
    /// An immunity keeps the fighter from acting (ADR 0104): no casts but
    /// a recast that ends it, and no jumps when it cannot move.
    CannotAct,
    /// A root stops this movement ability (ADR 0106).
    Rooted,
    /// The target or point is nearer than the spell's minimum range
    /// (ADR 0106).
    TooClose,
    /// The spell needs more of the caster's summons than it has (ADR
    /// 0110).
    NoSummons,
    /// The spell resolves through the caster's companion, which is down,
    /// has lost control or stands too far (ADR 0111).
    NoCompanion,
    /// The spell targets the caster's bond partner, and it has none (ADR
    /// 0113: Threadwalk without a Kinbond).
    NoBond,
    /// The spell needs one of the caster's anchors, and none is in reach
    /// (ADR 0117: Misplace with no Tear within 20 m of its target).
    NoAnchor,
    /// The round has not started: only friendly spells may be cast in its
    /// preparation phase, and no attack (ADR 0119).
    Preparation,
    /// The attack input of a class with a weapon where auto attacks are
    /// turned off (ADR 0125; a client's replay).
    NoSwings,
}
/// What happened to a ground anchor (ADR 0117).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnchorChange {
    /// `spell` opened it.
    Opened(SpellId),
    /// Its lifetime ran out.
    Expired,
    /// A newer one took its place under the cap.
    Replaced,
    /// `spell` used it up: a unit teleported onto it, or its area acted.
    Consumed(SpellId),
    /// Its owner fell (an idle anchor, the next tick), or left a hub
    /// world (every one, at once).
    Dropped,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterruptReason {
    Cancelled,
    Moved,
    Interrupted,
    Silenced,
    OutOfRange,
    LineOfSight,
    TargetDead,
    CasterDead,
    /// Stunned, incapacitated or feared mid-cast (ADR 0064).
    Stunned,
    /// Disarmed mid-cast (ADR 0064).
    Disarmed,
    /// The target became an enemy that may not be targeted (ADR 0104).
    Untargetable,
    /// The caster turned its back on a melee cast's target (ADR 0167).
    NotFacing,
}
/// Why a summon is gone without being killed (ADR 0110).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Despawn {
    /// Its lifetime ran out.
    Expired,
    /// Its owner raised one past a cap, and it was the oldest.
    Replaced,
    /// Its owner's cast spent it.
    Consumed,
    /// Its owner fell (or left).
    OwnerDied,
}

/// What dealt a hit, a heal or an absorbed blow (ADR 0096).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// A spell's direct effect.
    Spell(SpellId),
    /// One pulse of the damage or healing over time a spell left as an aura.
    Periodic(SpellId),
    /// A weapon swing between casts (auto attacks, ADR 0099): only from a
    /// fighter whose class has a weapon.
    AutoAttack,
    /// The world itself (a fall, a hazard). Reserved: nothing emits it yet.
    Environment,
}
impl Source {
    /// The spell behind it, direct or over time.
    pub const fn spell(self) -> Option<SpellId> {
        match self {
            Self::Spell(spell) | Self::Periodic(spell) => Some(spell),
            Self::AutoAttack | Self::Environment => None,
        }
    }

    /// Whether it is a pulse of an over-time aura.
    pub const fn is_periodic(self) -> bool {
        matches!(self, Self::Periodic(_))
    }
}
/// Who stopped a cast with an interrupt, with which spell, and the lockout
/// it imposed: the interrupting spell's (the longest, when several stop one
/// cast), on the stopped spell's school (ADR 0107; none for a schoolless
/// spell).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interrupter {
    pub actor: usize,
    pub spell: SpellId,
    pub lockout_ticks: u32,
}
/// Why an aura left its bearer (ADR 0096). A death clears every aura of the
/// fallen without an `AuraRemoved` each: [`ArenaEvent::Died`] says it, and
/// an [`ArenaEvent::AuraCleared`] after it lists each (ADR 0123).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuraRemoval {
    /// Its time ran out.
    Expired,
    /// An effect took it: a shield strip (ADR 0103), or removing controls,
    /// slows or damage over time (ADR 0104). Dispels come with slice 1.6.
    Dispelled,
    /// Damage broke it (a control damage may break, ADR 0118), a shield
    /// drained, a stealth or a leashed link broke.
    Broken,
    /// A new aura took its slot on a bearer with every slot full.
    Replaced,
    /// It ended early (ADR 0104): its caster cast its spell again
    /// (`cancel_on_recast`), or its bearer acted with hostility
    /// (`ends_on_hostile`).
    Cancelled,
    /// Its caster's `ConsumeAura` took it, dealing what it had left at
    /// once (ADR 0116), or its bearer's cast spent it (a `consume`
    /// modifier, 2026-12-21).
    Consumed,
}
/// Why crowd control did not land (ADR 0098).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resisted {
    /// The target's diminishing returns for its kind are at the immune step.
    Diminished,
    /// The target is immune to crowd control (ADR 0104).
    Immune,
    /// A root holds the target: knockbacks and pulls do not move it (ADR
    /// 0106, changed by the user 2026-12-12). Displacements only.
    Rooted,
}
/// How a displacement moved its target (ADR 0106).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Displacement {
    Knockback,
    Pull,
    /// Instant: a teleport or a swap.
    Teleport,
    /// The caster rushing to its target along the ground.
    Charge,
    /// The caster leaping to a point or in its movement direction.
    Leap,
    /// The caster dashing in its movement direction.
    Dash,
}
impl Displacement {
    /// Its number in the state hash and on the wire.
    pub const fn index(self) -> u8 {
        match self {
            Self::Knockback => 0,
            Self::Pull => 1,
            Self::Teleport => 2,
            Self::Charge => 3,
            Self::Leap => 4,
            Self::Dash => 5,
        }
    }

    /// Whether the caster moves itself (no diminishing returns, no
    /// immunity).
    pub const fn is_own(self) -> bool {
        matches!(self, Self::Charge | Self::Leap | Self::Dash)
    }
}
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArenaEvent {
    Jumped {
        actor: usize,
    },
    Moved {
        actor: usize,
    },
    CastStarted {
        actor: usize,
        spell: SpellId,
        target: Option<usize>,
        duration_ticks: u32,
    },
    /// Every cast that goes off, an instant one too, whatever it then hits
    /// or moves: the only sign of one that reaches nobody.
    CastCompleted {
        actor: usize,
        spell: SpellId,
        target: Option<usize>,
    },
    /// `by` is set for an interrupt (`reason` `Interrupted`).
    CastInterrupted {
        actor: usize,
        spell: SpellId,
        reason: InterruptReason,
        by: Option<Interrupter>,
    },
    /// `damage` is this hit's own amount against the target's health before
    /// the combat phase; simultaneous hits never see each other.
    Hit {
        actor: usize,
        target: usize,
        damage: u32,
        source: Source,
        /// The blow struck critically (ADR 0168), for the combat log.
        critical: bool,
    },
    Healed {
        actor: usize,
        target: usize,
        amount: u32,
        source: Source,
        /// The heal struck critically (ADR 0168), its echoes with it.
        critical: bool,
    },
    /// `actor`'s aura from `spell`'s effect number `effect` landed on
    /// `target`, new, for `duration_ticks`.
    AuraApplied {
        actor: usize,
        target: usize,
        spell: SpellId,
        effect: u8,
        duration_ticks: u32,
    },
    /// The same caster's aura from the same spell effect landed again and
    /// starts over at `duration_ticks`.
    AuraRefreshed {
        actor: usize,
        target: usize,
        spell: SpellId,
        effect: u8,
        duration_ticks: u32,
    },
    /// `actor`'s aura left `target`.
    AuraRemoved {
        actor: usize,
        target: usize,
        spell: SpellId,
        effect: u8,
        reason: AuraRemoval,
    },
    /// Crowd control landed (or landed again): sent with the aura's own
    /// `AuraApplied` or `AuraRefreshed`.
    ControlApplied {
        actor: usize,
        target: usize,
        spell: SpellId,
        control: Control,
        duration_ticks: u32,
    },
    /// Damage from `by` broke `actor`'s crowd control on `target` early.
    ControlBroken {
        actor: usize,
        target: usize,
        spell: SpellId,
        control: Control,
        by: Option<usize>,
    },
    /// `actor`'s crowd control from `spell` did not land on `target`
    /// (ADR 0098): no aura, no `ControlApplied`.
    ControlResisted {
        actor: usize,
        target: usize,
        spell: SpellId,
        control: Control,
        reason: Resisted,
    },
    /// A shield (`shield_caster`'s `shield`) took `amount` of a blow from
    /// `actor` to `target`. Reserved: no absorbs yet (slice 1.4).
    Absorbed {
        actor: usize,
        target: usize,
        amount: u32,
        source: Source,
        shield_caster: usize,
        shield: SpellId,
    },
    /// `actor`'s `spell` removed `aura_caster`'s `aura` from `target`.
    /// Reserved: no dispels yet (slice 1.6).
    Dispelled {
        actor: usize,
        target: usize,
        spell: SpellId,
        aura_caster: usize,
        aura: SpellId,
    },
    /// `actor`'s `spell` moved `target` (ADR 0106) as `kind`: a timed move
    /// starting at `from` toward `to` (where its target stood, for a
    /// charge; walls may end it sooner), or a teleport or swap from `from`
    /// to `to`.
    Displaced {
        actor: usize,
        target: usize,
        spell: SpellId,
        kind: Displacement,
        from: Position,
        to: Position,
    },
    /// `actor`'s `spell` would have moved `target` (ADR 0106), which did
    /// not move: immune to displacement, or at the immune step of its
    /// Displacement diminishing returns.
    DisplacementResisted {
        actor: usize,
        target: usize,
        spell: SpellId,
        reason: Resisted,
    },
    /// `actor`'s `spell` raised `unit`, a summon of kind `kind` (ADR
    /// 0110).
    Summoned {
        actor: usize,
        unit: usize,
        spell: SpellId,
        kind: crate::spells::SummonId,
    },
    /// The summon `actor` is gone without being killed (ADR 0110): `why`.
    Despawned {
        actor: usize,
        why: Despawn,
    },
    /// `actor`'s companion `unit` stood up again beside it (ADR 0111): at
    /// round start it is there already, and after it was killed it regrows
    /// once its time is up.
    Regrown {
        actor: usize,
        unit: usize,
    },
    /// `actor`'s blow or harmful effect (`source`) did nothing to `target`,
    /// who is immune to it (ADR 0104): a hit, a pulse or a swing that dealt
    /// no damage, or a debuff, interrupt or strip refused. Refused crowd
    /// control is a `ControlResisted` instead.
    Immune {
        actor: usize,
        target: usize,
        source: Source,
    },
    /// `target`'s parry stance took `actor`'s weapon blow (`source`: a
    /// weapon ability or a swing) from its front, for no damage
    /// (ADR 0104).
    Parried {
        actor: usize,
        target: usize,
        source: Source,
    },
    /// `actor`'s telegraph of `spell` acted (ADR 0102): its delay ended and
    /// its effects reached the units inside it now (each as its own `Hit`,
    /// `Healed` or aura event), for a visual to flash its marker.
    AreaResolved {
        actor: usize,
        spell: SpellId,
    },
    /// A link moved part of `actor`'s blow or heal (ADR 0113): `amount`
    /// went from `from` to `to` as `kind` says, by the link of `link`
    /// (`None` for a unit's guard share). The damage or healing itself
    /// follows as the receiver's own `Hit` (credited to `actor`), `Immune`
    /// or `Healed`. A swap's `actor` is its caster: `from` lost health and
    /// `to` gained `amount`.
    Transferred {
        actor: usize,
        from: usize,
        to: usize,
        amount: u32,
        kind: crate::links::Transfer,
        link: Option<SpellId>,
    },
    /// `actor`'s strain of `spell` jumped from `from` to `to` (ADR 0116):
    /// copies of its auras there follow as `AuraApplied`.
    Spread {
        actor: usize,
        from: usize,
        to: usize,
        spell: SpellId,
    },
    /// One of `actor`'s ground anchors (ADR 0117) of `kind` at `at` opened
    /// or closed, as `change` says. Everyone sees it.
    Anchor {
        actor: usize,
        kind: crate::anchors::AnchorKind,
        at: Position,
        change: AnchorChange,
    },
    /// `actor` fell this tick. `killer` and `source` name the killing blow:
    /// the hit that took the last of its health, in event order.
    Died {
        actor: usize,
        killer: Option<usize>,
        source: Option<Source>,
    },
    /// `actor`'s aura from `spell`'s effect number `effect` was on `target`
    /// when it fell this tick, with `remaining_ticks` left (ADR 0123): one
    /// after `target`'s `Died` for each aura the death cleared, in the
    /// order they landed. `concealed_from` holds a bit for each enemy the
    /// fallen was hidden from (stealthed beyond its detection radius, ADR
    /// 0112) as the tick began or as it fell: those never saw its auras and
    /// are not told of them; teammates, spectators and the fallen are.
    AuraCleared {
        actor: usize,
        target: usize,
        spell: SpellId,
        effect: u8,
        remaining_ticks: u32,
        concealed_from: u64,
    },
    Finished(RoundResult),
    /// `actor` is the slot (or the actor a scripted command named) whose
    /// intent was refused, so a server can route it to that player only.
    Rejected {
        actor: usize,
        reason: Rejection,
    },
}
impl ArenaEvent {
    /// Every actor the event names (actor, target, interrupter, breaker,
    /// shield or aura caster, killer), for routing and filtering.
    pub fn actors(&self) -> [Option<usize>; 3] {
        match *self {
            Self::Jumped { actor }
            | Self::Moved { actor }
            | Self::Rejected { actor, .. }
            | Self::Despawned { actor, .. }
            | Self::Anchor { actor, .. }
            | Self::AreaResolved { actor, .. } => [Some(actor), None, None],
            Self::Summoned { actor, unit, .. } | Self::Regrown { actor, unit } => {
                [Some(actor), Some(unit), None]
            }
            Self::CastStarted { actor, target, .. } | Self::CastCompleted { actor, target, .. } => {
                [Some(actor), target, None]
            }
            Self::CastInterrupted { actor, by, .. } => [Some(actor), by.map(|by| by.actor), None],
            Self::Hit { actor, target, .. }
            | Self::Healed { actor, target, .. }
            | Self::AuraApplied { actor, target, .. }
            | Self::AuraRefreshed { actor, target, .. }
            | Self::AuraRemoved { actor, target, .. }
            | Self::ControlApplied { actor, target, .. }
            | Self::ControlResisted { actor, target, .. }
            | Self::Displaced { actor, target, .. }
            | Self::DisplacementResisted { actor, target, .. }
            | Self::Immune { actor, target, .. }
            | Self::Parried { actor, target, .. }
            | Self::AuraCleared { actor, target, .. } => [Some(actor), Some(target), None],
            Self::ControlBroken {
                actor, target, by, ..
            } => [Some(actor), Some(target), by],
            Self::Absorbed {
                actor,
                target,
                shield_caster,
                ..
            } => [Some(actor), Some(target), Some(shield_caster)],
            Self::Dispelled {
                actor,
                target,
                aura_caster,
                ..
            } => [Some(actor), Some(target), Some(aura_caster)],
            Self::Died { actor, killer, .. } => [Some(actor), killer, None],
            Self::Spread {
                actor, from, to, ..
            } => [Some(actor), Some(from), Some(to)],
            Self::Transferred {
                actor, from, to, ..
            } => [Some(actor), Some(from), Some(to)],
            Self::Finished(_) => [None, None, None],
        }
    }
}
/// Fixed-size ring buffer of past authoritative planar fighter positions for
/// bounded server-side targeting lag compensation (ADR 0049). Zero heap
/// allocations and strictly deterministic across replays.
#[derive(Clone, Debug, PartialEq, Eq)]
struct PositionHistory {
    entries: [[Position; MAX_ROSTER]; POSITION_HISTORY_LEN],
    next: usize,
    len: usize,
}
impl Default for PositionHistory {
    fn default() -> Self {
        Self {
            entries: [[Position { x: 0, z: 0 }; MAX_ROSTER]; POSITION_HISTORY_LEN],
            next: 0,
            len: 0,
        }
    }
}
impl PositionHistory {
    fn clear(&mut self) {
        *self = Self::default();
    }

    fn push(&mut self, fighters: &[Combatant]) {
        let slot = &mut self.entries[self.next];
        *slot = [Position { x: 0, z: 0 }; MAX_ROSTER];
        for (dst, fighter) in slot.iter_mut().zip(fighters) {
            *dst = fighter.position;
        }
        self.next = (self.next + 1) % POSITION_HISTORY_LEN;
        if self.len < POSITION_HISTORY_LEN {
            self.len += 1;
        }
    }

    /// Forgets where `actor` was: every recorded position becomes `at`, so a
    /// fighter who just arrived in a reused slot or stood up at home can never
    /// be hit where someone else stood (or where they fell).
    fn reset_actor(&mut self, actor: usize, at: Position) {
        if actor < MAX_ROSTER {
            for entry in &mut self.entries {
                entry[actor] = at;
            }
        }
    }

    /// Returns `actor`'s authoritative position from `ticks_ago` completed ticks
    /// prior (`1..=MAX_LAG_COMP_TICKS`), or `None` if unavailable.
    fn position(&self, ticks_ago: u8, actor: usize) -> Option<Position> {
        let back = usize::from(ticks_ago);
        if back == 0 || back > self.len || actor >= MAX_ROSTER {
            return None;
        }
        let index = (self.next + POSITION_HISTORY_LEN - back) % POSITION_HISTORY_LEN;
        Some(self.entries[index][actor])
    }
}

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
    /// Practice and match roster: even actors are team 0, odd actors team 1.
    /// Team `t`'s `k`th member starts at that team's `k`th room spawn, facing
    /// the other team's rooms. The layout must already be valid (see
    /// `Layout::validate`).
    /// Every fighter plays the default class ([`Class::DEFAULT`]).
    pub fn practice(layout: Layout, team_size: usize) -> Option<Self> {
        if !(1..=MAX_TEAM).contains(&team_size) {
            return None;
        }
        Self::seated(layout, &vec![Class::DEFAULT; team_size * 2])
    }

    /// A match whose actor `i` plays `classes[i]` (ADR 0095), otherwise as
    /// [`Self::practice`]: `None` unless there are 2–6 classes, an even
    /// count, every one playable, and the layout has the spawns.
    pub fn seated(layout: Layout, classes: &[Class]) -> Option<Self> {
        if !classes.iter().all(|&class| class_kit(class).playable) {
            return None;
        }
        Self::seat(layout, classes)
    }

    /// A trial of kits still in development (Phase 3 step b, ADR 0125: a
    /// class's headless scenario before it is playable): as
    /// [`Self::seated`], but a class the data defines with a kit may be
    /// seated whether or not a seat may play it yet.
    ///
    /// **For tests and the headless runner only**, never a server or
    /// client: such an arena is no match. Its fighters of an unplayable
    /// class do not restore or cross the wire, and a kit not yet playable
    /// lacks the shared abilities.
    #[doc(hidden)]
    pub fn trial(layout: Layout, classes: &[Class]) -> Option<Self> {
        if !classes.iter().all(|&class| {
            let kit = class_kit(class);
            kit.max_health > 0 && !kit.spells.is_empty()
        }) {
            return None;
        }
        Self::seat(layout, classes)
    }

    fn seat(layout: Layout, classes: &[Class]) -> Option<Self> {
        let team_size = classes.len() / 2;
        if !(1..=MAX_TEAM).contains(&team_size) || !classes.len().is_multiple_of(2) {
            return None;
        }
        let spawns = [layout.spawns(0), layout.spawns(1)];
        if spawns.iter().any(|team| team.len() < team_size) {
            return None;
        }
        let fighters: Vec<Combatant> = classes
            .iter()
            .enumerate()
            .map(|(index, &class)| {
                // Team 0's rooms lie toward +Z, so it faces −Z (angle 0).
                let facing = if index % 2 == 0 { 0 } else { HALF_TURN };
                Combatant::of_class(class, spawns[index % 2][index / 2], facing)
            })
            .collect();
        let mut position_history = PositionHistory::default();
        position_history.push(&fighters);
        let mut arena = Self {
            tick: 0,
            max_round_ticks: MAX_ROUND_TICKS,
            preparation_ticks: 0,
            layout,
            fighters,
            result: None,
            position_history,
            rules: Rules::Match,
            slots: Vec::new(),
            next_id: 1,
            seed: 0,
            auto_attacks: true,
            replaying: false,
            health_permille: health_permille(Rules::Match),
            sandbox: None,
        };
        // Companions stand beside their owners from the start (ADR 0111).
        arena.raise_companions();
        Some(arena)
    }
}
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
    fn vacate(&mut self, actor: usize, events: &mut Vec<ArenaEvent>) {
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
    fn occupy(&mut self, occupant: Occupant, home: Position, facing: u16) -> Option<usize> {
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
    fn forget_in_zones(&mut self, actor: usize) {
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
    fn stand_up_the_fallen(&mut self, events: &mut Vec<ArenaEvent>) {
        for (actor, slot) in self.slots.iter_mut().enumerate() {
            if slot.respawn_at.is_some_and(|at| self.tick >= at) {
                slot.respawn_at = None;
                zone_step::drop_all(&mut self.fighters, actor, events);
                // The class and the build (ADR 0168) are the player's.
                let Combatant { class, stats, .. } = self.fighters[actor];
                // A healing dummy keeps the bonds on it (the user's report
                // of 2026-12-21: Kinbond on a dummy vanished a second after
                // heals filled it); its other auras go.
                let mut bonds = self.fighters[actor].auras;
                bonds.remove_where(|aura| !crate::links::is_link_aura(aura.spell, aura.effect));
                self.fighters[actor] = Combatant {
                    stats,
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
    fn is_post(&self, actor: usize) -> bool {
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
    fn pin_posts(&mut self) {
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
    fn spare_posts(&mut self) {
        for actor in 0..self.slots.len() {
            if self.never_falls(actor) && self.fighters[actor].health == 0 {
                self.fighters[actor].health = 1;
            }
        }
    }

    /// Hub worlds only: a training enemy out of combat (ADR 0112: no blow
    /// given or taken for `resources.out_of_combat_ms`) heals to full, as
    /// it did by falling and standing up before it was spared.
    fn heal_resting_training_enemies(&mut self) {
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
    fn count_the_fallen(&mut self) {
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
    fn time_healing_dummies(&mut self) {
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

/// Pets in hub worlds (ADR 0110 amended, 2026-12-15).
impl Arena {
    /// Hub worlds only, as a tick begins: the slot of each pet gone by the
    /// last tick (fallen, dissolved, replaced or consumed; not a companion
    /// waiting to regrow) falls vacant, and whatever aimed at it ends.
    fn release_gone_pets(&mut self, events: &mut Vec<ArenaEvent>) {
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
    fn raise_hub_companions(&mut self, events: &mut Vec<ArenaEvent>) {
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
    fn crowded_pet(&self, raiser: Option<usize>) -> Option<usize> {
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
fn pets_per_owner() -> usize {
    crate::data::CombatData::embedded()
        .rules()
        .summons
        .max_per_team as usize
}

/// Summons (ADR 0110): who has them, raising, ordering and losing them.
impl Arena {
    /// How many players the match seats (its fighters before the first
    /// summon place); every fighter of a hub world.
    pub fn seats(&self) -> usize {
        match self.rules {
            Rules::Match => seats_of(&self.fighters),
            Rules::Hub => self.fighters.len(),
        }
    }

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
    fn despawn(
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
    fn raise(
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
            self.fighters[owner].resources.as_mut_slice()[slot] -= amount;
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
    fn clear_place(&mut self, actor: usize, at: Position, events: &mut Vec<ArenaEvent>) {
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
    fn command(&mut self, command: &QueuedCommand) {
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
}

impl Arena {
    /// The waiting companion at `actor` regrows beside its owner on
    /// `tick` (ADR 0111): a fresh unit of its kind in its place, with no
    /// order, and `Regrown` says so.
    fn regrow(&mut self, actor: usize, tick: u64, events: &mut Vec<ArenaEvent>) {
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
    fn raise_companions(&mut self) {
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

/// Whether a summon place is held (ADR 0110, ADR 0111): by a standing
/// summon, or a companion waiting to regrow.
fn holds_place(fighter: &Combatant) -> bool {
    fighter
        .unit
        .is_some_and(|unit| fighter.health > 0 || unit.awaits_regrowth(fighter.health))
}

/// How many players lead `fighters` (ADR 0110): the fighters before the
/// first summon.
pub fn seats_of(fighters: &[Combatant]) -> usize {
    fighters
        .iter()
        .take_while(|fighter| fighter.unit.is_none())
        .count()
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

/// A vacant hub slot's fighter: fallen, so nothing acts for it, and never
/// targeted because its slot is vacant.
pub fn vacant_fighter() -> Combatant {
    let mut fighter = Combatant::new(Position { x: 0, z: 0 }, 0);
    fighter.health = 0;
    fighter.resources = fighter.resources.emptied();
    fighter
}

fn count_players(slots: &[Slot]) -> usize {
    slots
        .iter()
        .filter(|slot| slot.occupant == Occupant::Player)
        .count()
}

/// Whether a hub world's roster is one the rules could have produced, so a
/// restored world (a client's, from a snapshot) obeys the rules: one slot
/// per fighter, at most [`MAX_ROSTER`] and [`HUB_PLAYER_CAP`] players,
/// distinct ids in `1..next_id`, vacant slots exactly as the rules leave
/// them, training enemies on the ground with no cast, and nothing aimed at
/// a vacant slot. Pets (ADR 0110 amended): a fighter is a summon exactly
/// when its slot is a pet's, owned by a player's slot, never waiting to
/// stand up, each player within their limit; only a pet (its claws) or a
/// player (a weapon, at an enemy it chose, ADR 0099 amended) is engaged,
/// each with an enemy, and no order or focus names a vacant slot. Shared
/// with the wire decoder.
pub fn valid_hub_roster(slots: &[Slot], fighters: &[Combatant], next_id: u32) -> bool {
    if next_id == 0
        || slots.len() != fighters.len()
        || slots.len() > MAX_ROSTER
        || count_players(slots) > HUB_PLAYER_CAP
    {
        return false;
    }
    let vacant = |slot: usize| {
        slots
            .get(slot)
            .is_none_or(|s| s.occupant == Occupant::Vacant)
    };
    let mut ids: Vec<u32> = Vec::with_capacity(slots.len());
    let mut pets = vec![0usize; slots.len()];
    for (actor, (slot, fighter)) in slots.iter().zip(fighters).enumerate() {
        let pet = slot.occupant == Occupant::Summon;
        if !fighter.is_valid(fighters.len()) || pet != fighter.unit.is_some() {
            return false;
        }
        // A pet's claws are at an enemy, and so is a player's weapon, at
        // one it chose: it never picks one here (ADR 0099 amended).
        if let Some(engaged) = fighter.engaged
            && (friendly(slots, actor, engaged.actor) != Some(false)
                || !(pet || (slot.occupant == Occupant::Player && engaged.chosen)))
        {
            return false;
        }
        if slot.occupant == Occupant::Vacant {
            if *slot != Slot::VACANT || *fighter != vacant_fighter() {
                return false;
            }
            continue;
        }
        if let Some(unit) = fighter.unit {
            let aims = [
                match unit.order {
                    crate::summons::Order::Free => None,
                    crate::summons::Order::Attack { target }
                    | crate::summons::Order::Hold { target } => Some(target),
                    crate::summons::Order::Guard { ally } => Some(ally),
                },
                unit.focus,
            ];
            if slots[unit.owner].occupant != Occupant::Player
                || slot.respawn_at.is_some()
                || aims.into_iter().flatten().any(vacant)
            {
                return false;
            }
            if holds_place(fighter) {
                pets[unit.owner] += 1;
            }
        }
        // Practice posts never act or move: no cast, no held spell, no stat
        // points (ADR 0168), and they stand on their posts, still and
        // facing as placed (ADR 0075).
        if slot.occupant.is_post()
            && (fighter.active_cast.is_some()
                || fighter.stats != crate::stats::StatPoints::NONE
                || fighter.buffered_cast.is_some()
                || fighter.motion() != crate::motion::Motion::standing(slot.home)
                || fighter.facing != slot.home_facing)
        {
            return false;
        }
        // A healing dummy never falls, and waits to drop back to 1 only
        // while full (ADR 0075 amended).
        if slot.occupant == Occupant::HealingDummy
            && (fighter.health == 0
                || slot
                    .respawn_at
                    .is_some_and(|_| fighter.health < fighter.max_health()))
        {
            return false;
        }
        if slot.id == 0 || slot.id >= next_id || ids.contains(&slot.id) {
            return false;
        }
        ids.push(slot.id);
    }
    if pets.iter().any(|&count| count > pets_per_owner()) || !valid_zone_sides(slots, fighters) {
        return false;
    }
    // Nothing may aim at a vacant slot, and no aura comes from one.
    if fighters
        .iter()
        .any(|fighter| fighter.auras.iter().any(|aura| vacant(aura.caster)))
    {
        return false;
    }
    fighters.iter().all(|fighter| {
        let aims = [
            fighter.active_cast.and_then(|cast| cast.target),
            fighter.buffered_cast.and_then(|held| held.target),
        ];
        aims.into_iter().flatten().all(|target| !vacant(target))
    })
}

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
    pub fn fighters(&self) -> &[Combatant] {
        &self.fighters
    }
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
        self.position_history.clear();
        true
    }
    pub fn result(&self) -> Option<RoundResult> {
        self.result
    }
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
        self.check_cast(actor, spell, target, None)
    }

    /// Read-only validation of `actor` casting the ground spell `spell` at
    /// `point` (standing still, ADR 0101).
    pub fn can_cast_at(
        &self,
        actor: usize,
        spell: SpellId,
        point: Position,
    ) -> Result<(), Rejection> {
        self.check_cast(actor, spell, None, Some(point))
    }

    /// The read-only check behind [`Self::can_cast`], with `moving` this
    /// tick's movement (`None`: only a jump or a timed move counts). A
    /// channel another cast would end (ADR 0115) is judged gone.
    fn check_cast(
        &self,
        actor: usize,
        spell: SpellId,
        target: Option<usize>,
        point: Option<Position>,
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
            ground: point.map(|point| ground_context(&self.layout, fighter.position, point)),
        };
        let target_ctx = target.and_then(|t| {
            if around_summon(spell).is_some() {
                summon_area_context(&self.fighters, (&self.slots, &self.layout), actor, t)
            } else {
                relayed_context(&self.fighters, (&self.slots, &self.layout), actor, t, spell)
            }
        });
        casting
            .can_cast(&combat, &caster, &def, target_ctx.as_ref())
            .map(|_| ())
            .map_err(rejection_from)
    }
    /// Whether `actor` may cast `spell` at `target` or `point` in the
    /// preparation phase (ADR 0119): a friendly spell
    /// ([`Spell::friendly_only`]), not at an enemy (a spell that takes
    /// either side), and a ground point only inside the start room the
    /// caster stands in (no anchor or zone out on the floor before the
    /// gates open).
    fn preparation_gate(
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

    /// Bins a scripted command list into per-actor slots, then advances one
    /// tick. Commands naming a missing actor and second commands of a kind
    /// for the same actor are rejected first, in list order; everything else
    /// resolves exactly as [`Arena::advance`].
    pub fn step(&mut self, commands: &[ArenaCommand]) -> Vec<ArenaEvent> {
        let mut events = Vec::new();
        let count = self.fighters.len();
        let mut inputs = [ActorInput::default(); MAX_ROSTER];
        let inputs = &mut inputs[..count];
        for &command in commands {
            let actor = command.actor();
            let Some(slot) = inputs.get_mut(actor) else {
                events.push(ArenaEvent::Rejected {
                    actor,
                    reason: Rejection::InvalidActor,
                });
                continue;
            };
            let fresh = match command {
                ArenaCommand::Move { x, z, .. } => {
                    slot.movement.is_none() && {
                        slot.movement = Some(Axes { x, z });
                        true
                    }
                }
                ArenaCommand::Face { facing, .. } => {
                    slot.facing.is_none() && {
                        slot.facing = Some(facing);
                        true
                    }
                }
                ArenaCommand::Jump { .. } => {
                    !slot.jump && {
                        slot.jump = true;
                        true
                    }
                }
                ArenaCommand::Attack { target, .. } => {
                    slot.action.is_none() && {
                        slot.action = ActorInput::attack(target);
                        true
                    }
                }
                ArenaCommand::Cast { spell, target, .. } => {
                    slot.action.is_none() && {
                        slot.action = Some(CastAction::Cast { spell, target });
                        true
                    }
                }
                ArenaCommand::CastAt { spell, point, .. } => {
                    slot.action.is_none() && {
                        slot.action = Some(CastAction::CastAt { spell, point });
                        true
                    }
                }
                ArenaCommand::CancelCast { .. } => {
                    slot.action.is_none() && {
                        slot.action = Some(CastAction::Cancel);
                        true
                    }
                }
                ArenaCommand::CancelAura { spell, .. } => {
                    slot.cancel_aura.is_none() && {
                        slot.cancel_aura = Some(spell);
                        true
                    }
                }
            };
            if !fresh {
                events.push(ArenaEvent::Rejected {
                    actor,
                    reason: Rejection::Duplicate,
                });
            }
        }
        events.extend(self.advance(inputs));
        events
    }

    /// Advances one tick. `inputs[i]` is actor `i`'s intent; missing slots
    /// are idle and extra non-idle slots are rejected as invalid actors.
    /// Events are ordered by phase, then actor index.
    pub fn advance(&mut self, inputs: &[ActorInput]) -> Vec<ArenaEvent> {
        let mut events = Vec::new();
        // A hub world's roster changes as the tick begins, before anything
        // counts it: the fallen whose time is up stand up, pets gone by the
        // last tick leave their slots, then players who lack their
        // companion get it (ADR 0110 amended).
        if self.rules == Rules::Hub && self.result.is_none() {
            self.stand_up_the_fallen(&mut events);
            self.release_gone_pets(&mut events);
            self.raise_hub_companions(&mut events);
        }
        // Who is in a toggle's own stealth as the tick starts (ADR 0146
        // amended): however it ends this tick (pressed again, cancelled,
        // broken, run out), the toggle then waits its toggle cooldown in
        // place of any other.
        let toggled: Vec<(usize, SpellId)> = self
            .fighters
            .iter()
            .enumerate()
            .flat_map(|(actor, fighter)| {
                fighter
                    .auras
                    .iter()
                    .filter(move |aura| aura.caster == actor && aura.spell.spell().toggle.is_some())
                    .filter(move |aura| own_stealth_age(fighter, actor, aura.spell).is_some())
                    .map(move |aura| (actor, aura.spell))
            })
            .collect();
        let count = self.fighters.len();
        for (actor, input) in inputs.iter().enumerate().skip(count) {
            if !input.is_idle() {
                events.push(ArenaEvent::Rejected {
                    actor,
                    reason: Rejection::InvalidActor,
                });
            }
        }
        let inputs = &inputs[..inputs.len().min(count)];
        let reject = |events: &mut Vec<ArenaEvent>, actor, reason| {
            events.push(ArenaEvent::Rejected { actor, reason });
        };
        if self.result.is_some() {
            for (actor, input) in inputs.iter().enumerate() {
                for _ in 0..input.command_count() {
                    reject(&mut events, actor, Rejection::MatchOver);
                }
            }
            self.tick = self.tick.saturating_add(1);
            return events;
        }
        // In a hub world only players act: inputs for training enemies and
        // vacant slots are refused, command by command.
        let mut accepted = [ActorInput::default(); MAX_ROSTER];
        let inputs = if self.rules == Rules::Hub {
            for (actor, input) in inputs.iter().enumerate() {
                if self.acts(actor) {
                    accepted[actor] = *input;
                } else {
                    for _ in 0..input.command_count() {
                        reject(&mut events, actor, Rejection::InvalidActor);
                    }
                }
            }
            &accepted[..inputs.len()]
        } else {
            inputs
        };
        // Summons (ADR 0110) take no inputs: the pet AI steers them, by the
        // state as the tick begins, and engages their swings.
        let mut steered = [ActorInput::default(); MAX_ROSTER];
        let inputs = if self.fighters.iter().any(|fighter| fighter.unit.is_some()) {
            steered[..inputs.len()].copy_from_slice(inputs);
            let enemies = |a: usize, b: usize| friendly(&self.slots, a, b) == Some(false);
            let steers: Vec<(usize, crate::summons::Steer)> = (0..count)
                .filter(|&actor| self.fighters[actor].unit.is_some())
                .map(|actor| {
                    (
                        actor,
                        crate::summons::steer(&self.fighters, actor, self.tick, enemies),
                    )
                })
                .collect();
            for (actor, steer) in steers {
                for _ in 0..steered[actor].command_count() {
                    reject(&mut events, actor, Rejection::InvalidActor);
                }
                steered[actor] = ActorInput {
                    movement: steer.movement,
                    facing: steer.facing,
                    ..ActorInput::default()
                };
                if self.auto_attacks && self.fighters[actor].health > 0 {
                    self.fighters[actor].engaged = steer.engaged;
                }
            }
            &steered[..count]
        } else {
            inputs
        };

        // Closed gates (ADR 0119): in a round's preparation phase each unit
        // standing in a start room as the tick begins stays behind its
        // gate, in the room's gated region, through every move of the tick.
        let preparing = self.preparing();
        let mut gates = [None::<crate::map::Rect>; MAX_ROSTER];
        if preparing {
            for (gate, fighter) in gates.iter_mut().zip(&self.fighters) {
                *gate = self
                    .layout
                    .room_holding(fighter.position)
                    .map(|room| self.layout.gated_region(room));
            }
        }

        let mut moving = [false; MAX_ROSTER];
        // Where everyone stands once airborne bodies have carried: a feared
        // fighter runs from where its fearer stood then, so phase 2 stays
        // order independent.
        let mut carried = [Position { x: 0, z: 0 }; MAX_ROSTER];

        // 1. Timed moves (ADR 0106) go one step toward their goals, a
        // charge's goal read where its target stood as the tick began (so
        // actor order never matters); a unit moved so carries no momentum
        // and walks, flees and jumps nowhere this tick. Then existing
        // airborne momentum resolves. Ground momentum expires without a
        // Move, preventing stale running jumps. The motion itself is
        // shared with the hub (`crate::motion`).
        let mut forced = [false; MAX_ROSTER];
        let mut goals = [None::<Position>; MAX_ROSTER];
        for (actor, fighter) in self.fighters.iter().enumerate() {
            let Some(motion) = fighter.motion else {
                continue;
            };
            forced[actor] = true;
            // A charge, leap or dash a root stops ends when a root, or a
            // control that stops walking, holds its unit (ADR 0106); a
            // knockback or pull a root refuses at its start (`apply_move`,
            // the user's decision 2026-12-12) carries on through one that
            // lands during it, its own cast's `after_move` root included.
            if motion.kind.is_own()
                && motion.spell.spell().blocked_by_root()
                && fighter.auras.controls().cannot_walk()
            {
                continue;
            }
            goals[actor] = match motion.goal {
                MotionGoal::Point(point) => Some(point),
                // A charge ends when its target falls or turns
                // untargetable to it.
                MotionGoal::Unit {
                    actor: unit,
                    stop_mm,
                } => self
                    .fighters
                    .get(unit)
                    .filter(|target| {
                        target.health > 0
                            && !(friendly(&self.slots, actor, unit) == Some(false)
                                && (target.untargetable()
                                    || crate::stealth::hidden_from(fighter, target)))
                    })
                    .map(|target| {
                        crate::forced::short_of(fighter.position, target.position, stop_mm)
                    }),
            };
        }
        let layout = &self.layout;
        for (actor, fighter) in self.fighters.iter_mut().enumerate() {
            if let Some(mut motion) = fighter.motion {
                let ended = match goals[actor] {
                    None => true,
                    Some(goal) => {
                        // The last tick of a move to a point takes up to a
                        // second step, so per-tick rounding never leaves it
                        // short of its point.
                        let step = if motion.remaining_ticks == 1
                            && matches!(motion.goal, MotionGoal::Point(_))
                        {
                            (motion.step_mm * 2).min(crate::forced::MAX_MOTION_STEP_MM)
                        } else {
                            motion.step_mm
                        };
                        let (next, arrived) =
                            crate::forced::advance(layout, fighter.position, goal, step);
                        if next != fighter.position {
                            moving[actor] = true;
                        }
                        fighter.position = next;
                        arrived
                    }
                };
                fighter.momentum = Position { x: 0, z: 0 };
                motion.remaining_ticks = motion.remaining_ticks.saturating_sub(1);
                fighter.motion = (!ended && motion.remaining_ticks > 0).then_some(motion);
                carried[actor] = fighter.position;
                continue;
            }
            let mut motion = fighter.motion();
            let gate = gates[actor];
            let slides = slides_round(fighter);
            if motion.carry(&Gated {
                layout,
                gate,
                slides,
            }) {
                moving[actor] = true;
            }
            fighter.set_motion(motion);
            carried[actor] = fighter.position;
        }

        // 2. Movement and facing. Crowd control (ADR 0064) silently ignores
        // what it stops, since held keys keep sending: a stunned,
        // incapacitated or feared fighter neither walks nor turns, a rooted
        // one does not walk, and a feared one runs from its fearer instead.
        for (actor, moved) in moving.iter_mut().enumerate().take(count) {
            let input = inputs.get(actor).copied().unwrap_or_default();
            let alive = self.fighters[actor].health > 0;
            let controls = self.fighters[actor].auras.controls();
            // Whom a control makes it run from (ADR 0118), unless another
            // holds it still.
            let fear = self.fighters[actor]
                .auras
                .flight()
                .copied()
                .filter(|_| !self.fighters[actor].auras.held_still())
                .map(|flight| flees_from(&self.fighters, &flight));
            // An immunity may hold its bearer in place (ADR 0104).
            let held = self.fighters[actor].auras.immunity().cannot_move;
            if let Some(Axes { x, z }) = input.movement {
                // The way it looks once this tick is over: what is behind it
                // is settled by the heading sent with the step (ADR 0174).
                let facing = input
                    .facing
                    .filter(|_| !controls.lost_control())
                    .unwrap_or(self.fighters[actor].facing);
                let speed = self.paced(
                    actor,
                    self.fighters[actor].pace_percent(Axes { x, z }, facing),
                );
                if !alive {
                    reject(&mut events, actor, Rejection::InvalidActor);
                } else if !(-AXIS_LIMIT..=AXIS_LIMIT).contains(&x)
                    || !(-AXIS_LIMIT..=AXIS_LIMIT).contains(&z)
                {
                    reject(&mut events, actor, Rejection::InvalidMovement);
                } else if !self.airborne(actor)
                    && !controls.cannot_walk()
                    && !held
                    && !forced[actor]
                {
                    if self.walk(actor, Axes { x, z }, speed, gates[actor]) {
                        *moved = true;
                    }
                    events.push(ArenaEvent::Moved { actor });
                } else if !controls.cannot_walk()
                    && !held
                    && !forced[actor]
                    && self.nudge(actor, Axes { x, z }, speed, gates[actor])
                {
                    // A standing jump moves while a direction is held (ADR 0141).
                    *moved = true;
                    events.push(ArenaEvent::Moved { actor });
                }
            }
            // A control holding it still (a stun, incapacitate or root by
            // default) keeps a feared fighter in place (above), and a
            // training enemy never runs (ADR 0075).
            if let Some(from) = fear
                && alive
                && !self.is_post(actor)
                && !self.airborne(actor)
                && !held
                && !forced[actor]
            {
                let at = self.fighters[actor].position;
                let away = carried
                    .get(from)
                    .copied()
                    .filter(|_| from < count)
                    .unwrap_or(at);
                if let Some((axes, facing)) = flee(away, at) {
                    // Driven, not chosen: it runs, whichever way it looked.
                    let speed = self.fighters[actor].speed_percent();
                    if self.walk(actor, axes, speed, gates[actor]) {
                        *moved = true;
                    }
                    self.fighters[actor].facing = facing;
                    events.push(ArenaEvent::Moved { actor });
                }
            }
            // Turning is free while alive and in control, including in the
            // air; the dead keep the heading they fell with.
            if let Some(facing) = input.facing
                && alive
                && !controls.lost_control()
            {
                self.fighters[actor].facing = facing;
            }
        }

        // 3. Jumps.
        for (actor, input) in inputs.iter().enumerate() {
            if !input.jump {
                continue;
            }
            let fighter = &mut self.fighters[actor];
            if fighter.health == 0 {
                reject(&mut events, actor, Rejection::InvalidActor);
            } else if fighter.auras.controls().lost_control() {
                reject(&mut events, actor, Rejection::Stunned);
            } else if fighter.auras.immunity().cannot_move {
                reject(&mut events, actor, Rejection::CannotAct);
            } else if forced[actor] {
                // A unit under a timed move (ADR 0106) does not jump; the
                // key held through it is ignored, as crowd control ignores
                // walking.
            } else {
                let mut motion = fighter.motion();
                if motion.jump(&self.layout) {
                    fighter.set_motion(motion);
                    moving[actor] = true;
                    events.push(ArenaEvent::Jumped { actor });
                } else {
                    reject(&mut events, actor, Rejection::Airborne);
                }
            }
        }

        // 3b. Buffs cancelled by their bearers (ADR 0146), before combat
        // judges anything: a stealth cancelled now is gone for this tick's
        // casts. Only what the bearer may cancel ends; anything else (a
        // debuff, a link, a `no_cancel` buff, or nothing of the spell) is
        // left as it is, without a refusal.
        for (actor, input) in inputs.iter().enumerate() {
            let Some(spell) = input.cancel_aura else {
                continue;
            };
            if self.fighters[actor].health == 0 {
                reject(&mut events, actor, Rejection::InvalidActor);
                continue;
            }
            cancel_auras(
                &mut self.fighters[actor],
                actor,
                |aura| aura.spell == spell && crate::auras::cancellable(aura.spell, aura.effect),
                &mut events,
            );
        }

        // 4. Combat, validated against one shared post-movement state and
        // applied together so actor order never breaks ties.
        let pre_combat = self.fighters.clone();
        let pre_combat = &pre_combat[..count];

        let mut queued = Queued::default();
        // Every heal of this tick's casts (an area heal one per ally it
        // reaches, ADR 0100) and every healing-over-time pulse, in order.
        let mut heals: Vec<QueuedHeal> = Vec::new();
        let mut applications: Vec<(usize, Aura)> = Vec::new();
        let mut still_casting_after_4a = [false; MAX_ROSTER];
        let mut interrupts = [None::<Interrupter>; MAX_ROSTER];

        // Health paid for spells (ADR 0108: Lifeprice's Blood) and every
        // spell completed this tick (the beat, `NoSpellCompleted` decay and
        // `OnSpellCompleted`), in order.
        let mut paid: Vec<(usize, SpellId, u32)> = Vec::new();
        // (actor, spell, ticks the cast took: 0 for an instant one).
        let mut completed: Vec<(usize, SpellId, u32)> = Vec::new();

        // 4a. Explicit cancellations and in-progress timed casts.
        // Collect completed casts first so `still_casting_after_4a` is finalized
        // across every actor before any completion effects are queued.
        let mut completed_casts: Vec<(usize, PreparedCast, u32)> = Vec::new();
        // Channels acting this tick (ADR 0115): `(actor, cast, pulse,
        // complete)`, queued after the completed casts.
        let mut channel_acts: Vec<(usize, PreparedCast, bool, bool)> = Vec::new();
        for actor in 0..count {
            if inputs
                .get(actor)
                .is_some_and(|input| matches!(input.action, Some(CastAction::Cancel)))
            {
                if self.fighters[actor].health == 0 {
                    reject(&mut events, actor, Rejection::InvalidActor);
                } else if let Some(active) = self.fighters[actor].end_cast_early() {
                    events.push(ArenaEvent::CastInterrupted {
                        actor,
                        spell: active.spell,
                        reason: InterruptReason::Cancelled,
                        by: None,
                    });
                } else if self.fighters[actor].buffered_cast.take().is_some() {
                    // Cancelling with only a buffered spell drops it.
                } else {
                    reject(&mut events, actor, Rejection::NotCasting);
                }
                continue;
            }

            let Some(active) = self.fighters[actor].active_cast else {
                continue;
            };
            // A channel (ADR 0115) pulses as it runs and ends early only
            // for what stops its caster: its target, range and costs were
            // judged as it began.
            if let Some(channel) = active.spell.spell().channel.as_ref() {
                let remaining = active.remaining_ticks.saturating_sub(1);
                // A client replaying its own movement only counts it down.
                if self.replaying {
                    self.fighters[actor].active_cast = (remaining > 0).then_some(ActiveCastState {
                        remaining_ticks: remaining,
                        ..active
                    });
                    continue;
                }
                let def = self.fighters[actor].spell(active.spell);
                let mut health = self.fighters[actor].health;
                let mut resources = self.fighters[actor].resource_map();
                let caster_auras = self.fighters[actor].auras;
                let caster = CasterContext {
                    id: actor,
                    health: &mut health,
                    max_health: self.fighters[actor].max_health(),
                    resources: &mut resources,
                    known_spells: self.fighters[actor].kit(),
                    auras: &caster_auras,
                    is_stunned: self.fighters[actor]
                        .auras
                        .controls()
                        .against(active.spell)
                        .lost_control(),
                    cannot_cast: self.fighters[actor].auras.immunity().cannot_cast,
                    silence_blocks_spell: silence_blocks(&self.fighters[actor], active.spell),
                    disarm_blocks_spell: disarm_blocks(&self.fighters[actor], active.spell),
                    is_moving: moving[actor],
                    ground: None,
                };
                if let Err(error) = crate::casting::check_channel(&def, &caster) {
                    self.fighters[actor].end_cast_early();
                    events.push(ArenaEvent::CastInterrupted {
                        actor,
                        spell: active.spell,
                        reason: interrupt_reason_from(error),
                        by: None,
                    });
                    continue;
                }
                let pulse = channel.pulses_at(remaining, active.total_ticks);
                let prepared = PreparedCast {
                    spell: def,
                    caster_id: actor,
                    target_id: active.target,
                    point: active.point,
                    spent: 0,
                    consumed: 0,
                };
                if remaining == 0 {
                    // Run its full length: it completes (the beat, gains
                    // on completed spells) and its `on_complete` acts.
                    completed.push((actor, active.spell, active.total_ticks));
                    self.fighters[actor].active_cast = None;
                    events.push(ArenaEvent::CastCompleted {
                        actor,
                        spell: active.spell,
                        target: active.target,
                    });
                    channel_acts.push((actor, prepared, pulse, true));
                } else {
                    self.fighters[actor].active_cast = Some(ActiveCastState {
                        remaining_ticks: remaining,
                        ..active
                    });
                    still_casting_after_4a[actor] = true;
                    if pulse {
                        channel_acts.push((actor, prepared, true, false));
                    }
                }
                continue;
            }
            let (mut combat, mut casting) = hydrate_casting(&self.fighters[actor], actor);
            let mut health = self.fighters[actor].health;
            let mut resources = self.fighters[actor].resource_map();
            let caster_auras = self.fighters[actor].auras;
            let mut caster = CasterContext {
                id: actor,
                health: &mut health,
                max_health: self.fighters[actor].max_health(),
                resources: &mut resources,
                known_spells: self.fighters[actor].kit(),
                auras: &caster_auras,
                is_stunned: self.fighters[actor]
                    .auras
                    .controls()
                    .against(active.spell)
                    .lost_control(),
                cannot_cast: self.fighters[actor].auras.immunity().cannot_cast,
                silence_blocks_spell: silence_blocks(&self.fighters[actor], active.spell),
                disarm_blocks_spell: disarm_blocks(&self.fighters[actor], active.spell),
                is_moving: moving[actor],
                // The point is rechecked from where the caster stands now.
                ground: active.point.map(|point| {
                    ground_context(&self.layout, self.fighters[actor].position, point)
                }),
            };
            // A relayed cast is checked from the companion again (ADR 0111),
            // an area around a summon by the summon's reach.
            let target_ctx = active.target.and_then(|t| {
                if around_summon(active.spell).is_some() {
                    summon_area_context(pre_combat, (&self.slots, &self.layout), actor, t)
                } else {
                    relayed_context(
                        pre_combat,
                        (&self.slots, &self.layout),
                        actor,
                        t,
                        active.spell,
                    )
                }
            });
            // A veil put on its enemy target since the cast began dropped
            // the caster's aim (ADR 0112): it fails as it would complete.
            let target_ctx = target_ctx.map(|mut ctx| {
                if !ctx.is_friendly
                    && crate::stealth::veiled_since(
                        ctx.auras,
                        active.total_ticks.saturating_sub(active.remaining_ticks),
                    )
                {
                    ctx.untargetable = true;
                }
                ctx
            });
            let ticked = casting.tick(&mut combat, &mut caster, target_ctx.as_ref());
            // A cast that must go through its companion fails as it would
            // complete when the companion is gone or out of reach (ADR
            // 0111): the relay is out of range.
            let ticked = match ticked {
                Ok(Some(_)) if companion_refusal(pre_combat, actor, active.spell).is_some() => {
                    Err(CastError::OutOfRange)
                }
                other => other,
            };
            match ticked {
                Ok(Some(prepared)) => {
                    // Timed casts pay their costs only when they complete.
                    let cost = self.fighters[actor].health.saturating_sub(health);
                    if cost > 0 {
                        paid.push((actor, active.spell, cost));
                    }
                    completed.push((actor, active.spell, active.total_ticks));
                    self.fighters[actor].health = health;
                    self.fighters[actor].store_resource_map(&resources);
                    self.fighters[actor].active_cast = None;
                    let at_enemy = prepared
                        .target_id
                        .filter(|&target| friendly(&self.slots, actor, target) == Some(false));
                    after_cast(
                        &mut self.fighters[actor],
                        &prepared.spell,
                        combat.cooldown_remaining(active.spell),
                        at_enemy,
                        None,
                    );
                    events.push(ArenaEvent::CastCompleted {
                        actor,
                        spell: active.spell,
                        target: prepared.target_id,
                    });
                    completed_casts.push((actor, prepared, active.total_ticks));
                }
                Ok(None) => {
                    if let Some(updated) = combat.active_cast() {
                        self.fighters[actor].active_cast = Some(ActiveCastState {
                            spell: active.spell,
                            target: active.target,
                            point: active.point,
                            remaining_ticks: updated.remaining_ticks,
                            total_ticks: updated.total_ticks,
                        });
                        still_casting_after_4a[actor] = true;
                    } else {
                        self.fighters[actor].active_cast = None;
                    }
                }
                Err(error) => {
                    self.fighters[actor].end_cast_early();
                    events.push(ArenaEvent::CastInterrupted {
                        actor,
                        spell: active.spell,
                        reason: interrupt_reason_from(error),
                        by: None,
                    });
                }
            }
        }
        let rolls = Rolls {
            seed: self.seed,
            tick: self.tick,
        };
        // Telegraphs and zones this tick's casts put down (ADR 0102): they
        // join their casters' areas after the zone step, so they first act
        // on the next tick.
        let mut placed: Vec<(usize, GroundArea)> = Vec::new();
        let from_behind_4a: Vec<(usize, SpellId)> = completed_casts
            .iter()
            .filter(|(actor, prepared, _)| {
                prepared.target_id.is_some_and(|target| {
                    friendly(&self.slots, *actor, target) == Some(false)
                        && behind_target(pre_combat, *actor, target)
                })
            })
            .map(|(actor, prepared, _)| (*actor, prepared.spell.id))
            .collect();
        for (actor, prepared, took) in &completed_casts {
            let before = Before {
                pre_combat,
                slots: &self.slots,
                layout: &self.layout,
                rolls,
                still_casting: &still_casting_after_4a,
                anchor: None,
                spent: 0,
                consumed: 0,
                ambush: false,
                percent: 0,
                trigger: 0,
                fired: false,
                cast_target: None,
                cast_ticks: *took,
            };
            let mut out = Outcome {
                queued: &mut queued,
                heals: &mut heals,
                interrupts: &mut interrupts,
                applications: &mut applications,
                events: &mut events,
            };
            queue_spell_effects(*actor, prepared, before, &mut out, &mut placed);
        }
        for (actor, prepared, pulse, complete) in &channel_acts {
            let before = Before {
                pre_combat,
                slots: &self.slots,
                layout: &self.layout,
                rolls,
                still_casting: &still_casting_after_4a,
                anchor: None,
                spent: 0,
                consumed: 0,
                ambush: false,
                percent: 0,
                trigger: 0,
                fired: false,
                cast_target: None,
                cast_ticks: 0,
            };
            let mut out = Outcome {
                queued: &mut queued,
                heals: &mut heals,
                interrupts: &mut interrupts,
                applications: &mut applications,
                events: &mut events,
            };
            queue_channel_effects(*actor, prepared, (*pulse, *complete), before, &mut out);
        }

        // Summons this tick's casts spend (ADR 0110), and the enemies
        // players cast hostile spells at (their summons' focus).
        let mut consumed: Vec<usize> = Vec::new();
        let mut focused: Vec<(usize, usize)> = Vec::new();
        // Ambushes and casts at an enemy's back (ADR 0112), for the gain
        // rules.
        let mut ambushes: Vec<(usize, SpellId)> = Vec::new();
        let mut from_behind: Vec<(usize, SpellId)> = from_behind_4a;
        // 4b. New spell intents, and buffered spells whose wait is over. A
        // press replaces any buffered spell; a buffered spell fires only on a
        // tick with no press (one combat action per tick). Every fighter is
        // visited: a held spell fires on ticks its player sends nothing.
        for (actor, &actor_moving) in moving.iter().enumerate().take(count) {
            let input = inputs.get(actor).copied().unwrap_or_default();
            // The attack input (ADR 0125): a caster's casts its basic
            // spell, exactly as a press of it; a weapon's engages the
            // target (the swings of 4s go to it) and casts nothing: for the
            // rest of this tick it is no press, so a buffered spell whose
            // wait is over still fires.
            let action = match input.action {
                Some(CastAction::Attack { target }) => {
                    match self.fighters[actor].class_kit().attack {
                        Some(Attack::Spell(spell)) => Some(CastAction::Cast {
                            spell,
                            target: Some(target),
                        }),
                        Some(Attack::Weapon) => {
                            match self.engagement_refusal(actor, target) {
                                Some(reason) => reject(&mut events, actor, reason),
                                None => {
                                    self.fighters[actor].engaged = Some(Engaged {
                                        actor: target,
                                        chosen: true,
                                    });
                                }
                            }
                            None
                        }
                        None => {
                            reject(&mut events, actor, Rejection::NotInKit);
                            None
                        }
                    }
                }
                other => other,
            };
            // An auto attack follows its player's selection (ADR 0099
            // amended): to the enemy it selects now, and off with nobody
            // it may attack selected. Selecting alone never turns it on. After
            // the attack input: inputs folded into one tick leave the last
            // selection standing.
            if let Some(selected) = input.selected
                && let Some(engaged) = self.fighters[actor].engaged
                && self.fighters[actor].unit.is_none()
                && selected != Some(engaged.actor)
            {
                self.fighters[actor].engaged = selected
                    .filter(|&target| self.engagement_refusal(actor, target).is_none())
                    .map(|target| Engaged {
                        actor: target,
                        chosen: true,
                    });
            }
            let (spell, target, point, rewind_ticks, buffer_ticks) = match action {
                Some(CastAction::Cast { spell, target }) => {
                    self.fighters[actor].buffered_cast = None;
                    let buffer = input.cast_buffer_ticks.min(max_cast_buffer_ticks());
                    (spell, target, None, input.rewind_ticks, buffer)
                }
                // A ground cast (ADR 0101): a point, never a unit; the point
                // stands still, so no rewind applies to it.
                Some(CastAction::CastAt { spell, point }) => {
                    self.fighters[actor].buffered_cast = None;
                    let buffer = input.cast_buffer_ticks.min(max_cast_buffer_ticks());
                    (spell, None, Some(point), 0, buffer)
                }
                _ => match self.fighters[actor].buffered_cast {
                    Some(buffered)
                        if self.fighters[actor].ticks_until_free(buffered.spell) == 0 =>
                    {
                        self.fighters[actor].buffered_cast = None;
                        (buffered.spell, buffered.target, buffered.point, 0, 0)
                    }
                    _ => continue,
                },
            };
            // A spell outside the fighter's kit is refused at once, never held
            // (ADR 0095): a held spell is always one the fighter may cast.
            if !self.fighters[actor].knows(spell) {
                reject(&mut events, actor, Rejection::NotInKit);
                continue;
            }
            // A spell at the bond partner (ADR 0113: Threadwalk) targets the
            // caster's partner, whatever the cast named.
            let target = if spell.spell().bond_partner {
                match crate::links::bond_partner(&self.fighters, actor) {
                    Some(partner) => Some(partner),
                    None => {
                        reject(&mut events, actor, Rejection::NoBond);
                        continue;
                    }
                }
            } else {
                target
            };
            // Before the round only friendly spells, at friends (ADR 0119);
            // nothing else is held for the round either.
            if preparing && let Err(reason) = self.preparation_gate(actor, spell, target, point) {
                reject(&mut events, actor, reason);
                continue;
            }
            // A recast of an immunity that cancels (ADR 0104) ends the
            // caster's own auras of the spell instead: no cooldown, GCD or
            // cost, and nothing that stops casting stops it.
            if spell.spell().cancels_on_recast()
                && self.fighters[actor].health > 0
                && self.fighters[actor].auras.iter().any(|aura| {
                    aura.spell == spell
                        && aura.caster == actor
                        && matches!(
                            aura.spec().map(|spec| spec.effect),
                            Some(AuraEffect::Immunity(_))
                        )
                })
            {
                cancel_auras(
                    &mut self.fighters[actor],
                    actor,
                    |aura| aura.spell == spell && aura.caster == actor,
                    &mut events,
                );
                continue;
            }
            // A toggle pressed in its own stealth (ADR 0146: Draw the Veil)
            // ends that stealth the way a cancel does, once it has lasted
            // long enough (refused `Cooldown` before): no GCD, cost or cast,
            // and nothing that stops casting stops it. The end of the tick
            // gives it its toggle cooldown, as for every other way out.
            if let Some(toggle) = spell.spell().toggle
                && self.fighters[actor].health > 0
                && let Some(age) = own_stealth_age(&self.fighters[actor], actor, spell)
            {
                if age < toggle.after_ticks {
                    reject(&mut events, actor, Rejection::Cooldown);
                } else {
                    let fighter = &mut self.fighters[actor];
                    cancel_auras(
                        fighter,
                        actor,
                        |aura| aura.spell == spell && aura.caster == actor,
                        &mut events,
                    );
                }
                continue;
            }
            // Held when only the GCD or the active cast blocks it now and that
            // wait ends within the sender's buffer. Nothing else is judged yet:
            // range, movement, costs and the rest are checked when it fires,
            // as for a press made on that tick.
            // A cast that ignores its cooldown at a marked unit (ADR 0114)
            // waits only for the cast and the GCD.
            let free = free_cast(&self.fighters, actor, spell, target);
            let wait = if free.is_some() {
                self.fighters[actor].ticks_until_free_of_cooldown(spell)
            } else {
                self.fighters[actor].ticks_until_free(spell)
            };
            // Only a well-formed cast is held: a point for a ground spell
            // alone, within the bounds (the wire checks the same).
            if self.fighters[actor].health > 0
                && wait > 0
                && wait <= u32::from(buffer_ticks)
                && valid_point(spell, target, point)
            {
                self.fighters[actor].buffered_cast = Some(BufferedCast {
                    spell,
                    target,
                    point,
                });
                // A press at the selected enemy turns the auto attack on at
                // once (ADR 0099): the spell may fire on a tick with no
                // input, which says nothing of the selection.
                if self.auto_attacks
                    && class_kit(self.fighters[actor].class).auto_attack.is_some()
                    && !spell.spell().applies_breakable_control()
                    && input.selected == Some(target)
                    && let Some(enemy) = target
                    && self.engagement_refusal(actor, enemy).is_none()
                {
                    self.fighters[actor].engaged = Some(Engaged {
                        actor: enemy,
                        chosen: true,
                    });
                }
                continue;
            }
            if let Err(reason) = self.fighters[actor].movement_gate(spell) {
                reject(&mut events, actor, reason);
                continue;
            }
            let def = self.fighters[actor].spell_now(spell);
            // A press the rules accept, judged as if its caster's channel
            // were not running, ends that channel (ADR 0115); one they
            // refuse leaves it running. In its last cast buffer a channel
            // blocks like a cast instead (held above, or refused below).
            let breaking = self.fighters[actor].breakable_channel().is_some();
            let (mut combat, mut casting) = if breaking {
                hydrate_casting(
                    &Combatant {
                        active_cast: None,
                        ..self.fighters[actor].clone()
                    },
                    actor,
                )
            } else {
                hydrate_casting(&self.fighters[actor], actor)
            };
            if free.is_some() {
                combat.reset_spell_cooldown(spell);
            }
            let mut health = self.fighters[actor].health;
            let mut resources = self.fighters[actor].resource_map();
            let caster_auras = self.fighters[actor].auras;
            let mut caster = CasterContext {
                id: actor,
                health: &mut health,
                max_health: self.fighters[actor].max_health(),
                resources: &mut resources,
                known_spells: self.fighters[actor].kit(),
                auras: &caster_auras,
                is_stunned: self.fighters[actor]
                    .auras
                    .controls()
                    .against(spell)
                    .lost_control(),
                cannot_cast: self.fighters[actor].auras.immunity().cannot_cast,
                silence_blocks_spell: silence_blocks(&self.fighters[actor], spell),
                disarm_blocks_spell: disarm_blocks(&self.fighters[actor], spell),
                is_moving: actor_moving,
                ground: point.map(|point| {
                    ground_context(&self.layout, self.fighters[actor].position, point)
                }),
            };
            // A relayed spell sees from its companion where it actually
            // reaches through it (ADR 0111), as things stand now; an area
            // around a summon measures its range to the summon, not the
            // target. Otherwise the lag-compensated view.
            let target_ctx = target.and_then(|t| {
                if around_summon(spell).is_some() {
                    summon_area_context(pre_combat, (&self.slots, &self.layout), actor, t)
                } else if relay_via(pre_combat, &self.layout, actor, t, spell).is_some() {
                    relayed_context(pre_combat, (&self.slots, &self.layout), actor, t, spell)
                } else {
                    target_context_with_lag_comp(
                        pre_combat,
                        &self.slots,
                        &self.position_history,
                        &self.layout,
                        actor,
                        t,
                        (def.range, def.must_face),
                        rewind_ticks,
                    )
                }
            });
            // A spell cast at an enemy turns the auto attack on at it (ADR
            // 0099), if it is the one the player has selected: a buffered
            // spell may fire after the player turned elsewhere. One that
            // applies a control damage breaks (an incapacitate) turns it
            // off instead, so the fighter's own swings do not break it.
            let pressed = matches!(
                action,
                Some(CastAction::Cast { .. } | CastAction::CastAt { .. })
            );
            let engage = (self.auto_attacks
                && class_kit(self.fighters[actor].class).auto_attack.is_some())
            .then_some(target_ctx.as_ref())
            .flatten()
            .filter(|seen| !seen.is_friendly)
            .and_then(|seen| {
                let aimed = match input.selected {
                    Some(selected) => selected == Some(seen.id),
                    None => pressed,
                };
                if spell.spell().applies_breakable_control() {
                    let engaged = self.fighters[actor].engaged;
                    engaged
                        .is_some_and(|engaged| engaged.actor == seen.id)
                        .then_some(None)
                } else {
                    aimed.then_some(Some(Engaged {
                        actor: seen.id,
                        chosen: true,
                    }))
                }
            });
            // A two-sided spell is hostile at an enemy only (ADR 0106).
            let at_enemy = target_ctx.as_ref().is_some_and(|seen| !seen.is_friendly);
            // A spell that needs the caster's summons (ADR 0110) is refused
            // without enough of them, before anything is paid.
            if let Some(uses) = def.summons
                && self.owned(actor, uses.summon).count() < uses.at_least as usize
            {
                reject(&mut events, actor, Rejection::NoSummons);
                continue;
            }
            // A relayed spell needs its companion, an area around a summon
            // one in range (ADR 0111), before anything is paid.
            if let Some(reason) = companion_refusal(pre_combat, actor, spell) {
                reject(&mut events, actor, reason);
                continue;
            }
            let anchor = area_anchor(pre_combat, actor, spell, target);
            if around_summon(spell).is_some() && anchor.is_none() {
                reject(&mut events, actor, Rejection::NoSummons);
                continue;
            }
            // A spell that needs one of the caster's ground anchors (ADR
            // 0117) is refused without one in reach, before anything is
            // paid.
            if let Some(reason) =
                anchor_refusal(pre_combat, actor, spell, target, &queued.taken_anchors)
            {
                reject(&mut events, actor, reason);
                continue;
            }
            let tried = casting.try_cast(&mut combat, &mut caster, &def, target_ctx.as_ref());
            if breaking
                && tried.is_ok()
                && let Some(active) = self.fighters[actor].end_cast_early()
            {
                events.push(ArenaEvent::CastInterrupted {
                    actor,
                    spell: active.spell,
                    reason: InterruptReason::Cancelled,
                    by: None,
                });
            }
            match tried {
                Err(error) => {
                    reject(&mut events, actor, rejection_from(error));
                }
                Ok(None) => {
                    let pending_target = casting.pending_target_id();
                    let active = combat.active_cast().copied().expect("timed cast started");
                    if at_enemy && let Some(target) = pending_target {
                        focused.push((actor, target));
                    }
                    let fighter = &mut self.fighters[actor];
                    if def.is_hostile_at(at_enemy) {
                        end_on_hostile(fighter, actor, &mut events);
                        // A hostile cast breaks stealth as it starts (ADR
                        // 0112); only an instant one is an ambush.
                        if !def.keeps_stealth {
                            break_stealth(fighter, actor, &mut events);
                        }
                    }
                    if let Some(engaged) = engage {
                        fighter.engaged = engaged;
                    }
                    // A channel (ADR 0115) pays, and starts its cooldown,
                    // as it starts; one whose pulses stay keeps where its
                    // caster stood as its point.
                    let mut point = point;
                    if let Some(channel) = def.channel.as_ref() {
                        let cost = fighter.health.saturating_sub(health);
                        if cost > 0 {
                            paid.push((actor, spell, cost));
                        }
                        after_cast(
                            fighter,
                            &def,
                            combat.cooldown_remaining(spell),
                            pending_target.filter(|_| at_enemy),
                            None,
                        );
                        if !channel.follow && point.is_none() {
                            point = Some(fighter.position);
                        }
                    }
                    fighter.health = health;
                    fighter.store_resource_map(&resources);
                    fighter.gcd_remaining = combat.gcd_remaining();
                    fighter.active_cast = Some(ActiveCastState {
                        spell,
                        target: pending_target,
                        point,
                        remaining_ticks: active.remaining_ticks,
                        total_ticks: active.total_ticks,
                    });
                    events.push(ArenaEvent::CastStarted {
                        actor,
                        spell,
                        target: pending_target,
                        duration_ticks: active.total_ticks,
                    });
                }
                Ok(Some(mut prepared)) => {
                    // It spends the caster's summons as it is cast (ADR
                    // 0110: such a spell is instant), the nearest first;
                    // they go in 4c and their count scales its effects.
                    // Like every scaling, the count is of the state as the
                    // tick began: a summon killed this same tick counts,
                    // then dies (scored, `OnPetDeath`) rather than going.
                    if let Some(uses) = def.summons
                        && uses.consume > 0
                    {
                        let at = self.fighters[actor].position;
                        let mut owned: Vec<usize> = self.owned(actor, uses.summon).collect();
                        owned.sort_by_key(|&unit| {
                            (at.distance_squared(self.fighters[unit].position), unit)
                        });
                        owned.truncate(uses.consume.min(MAX_ROSTER as u32) as usize);
                        prepared.consumed = owned.len() as u32;
                        consumed.extend(owned);
                    }
                    // An area around a summon that acts at once spends it
                    // (ADR 0111); a telegraph spends it as it acts.
                    if around_summon(spell) == Some(true)
                        && spell
                            .spell()
                            .area
                            .as_ref()
                            .is_some_and(|area| !area.lingers())
                    {
                        consumed.extend(anchor);
                    }
                    if at_enemy && let Some(target) = prepared.target_id {
                        focused.push((actor, target));
                    }
                    let fighter = &mut self.fighters[actor];
                    // An instant hostile ability that breaks its caster's
                    // stealth is an ambush (ADR 0112, M48).
                    let mut ambush = false;
                    if def.is_hostile_at(at_enemy) {
                        end_on_hostile(fighter, actor, &mut events);
                        if !def.keeps_stealth && break_stealth(fighter, actor, &mut events) {
                            ambush = true;
                            ambushes.push((actor, spell));
                        }
                    }
                    if at_enemy
                        && let Some(target) = prepared.target_id
                        && behind_target(pre_combat, actor, target)
                    {
                        from_behind.push((actor, spell));
                    }
                    if let Some(engaged) = engage {
                        fighter.engaged = engaged;
                    }
                    let cost = fighter.health.saturating_sub(health);
                    if cost > 0 {
                        paid.push((actor, spell, cost));
                    }
                    completed.push((actor, spell, 0));
                    fighter.health = health;
                    fighter.store_resource_map(&resources);
                    fighter.gcd_remaining = combat.gcd_remaining();
                    after_cast(
                        fighter,
                        &def,
                        combat.cooldown_remaining(spell),
                        prepared.target_id.filter(|_| at_enemy),
                        free,
                    );
                    events.push(ArenaEvent::CastCompleted {
                        actor,
                        spell,
                        target: prepared.target_id,
                    });
                    let before = Before {
                        pre_combat,
                        slots: &self.slots,
                        layout: &self.layout,
                        rolls,
                        still_casting: &still_casting_after_4a,
                        anchor: None,
                        spent: 0,
                        consumed: 0,
                        ambush,
                        percent: 0,
                        trigger: 0,
                        fired: false,
                        cast_target: None,
                        cast_ticks: 0,
                    };
                    let mut out = Outcome {
                        queued: &mut queued,
                        heals: &mut heals,
                        interrupts: &mut interrupts,
                        applications: &mut applications,
                        events: &mut events,
                    };
                    queue_spell_effects(actor, &prepared, before, &mut out, &mut placed);
                }
            }
        }

        // A player's summons take the enemy it cast at as their focus (ADR
        // 0110).
        for &(owner, target) in &focused {
            for fighter in &mut self.fighters {
                if let Some(unit) = &mut fighter.unit
                    && unit.owner == owner
                    && fighter.health > 0
                {
                    unit.focus = Some(target);
                }
            }
        }

        // 4p. Damage and healing over time pulse from auras already on their
        // bearers (ADR 0064), against the same pre-damage state.
        for (target, bearer) in pre_combat.iter().enumerate() {
            if bearer.health == 0 {
                continue;
            }
            // An immunity may pause damage over time (ADR 0104): it does
            // not pulse, and its time stands still (phase 6).
            let immunity = bearer.auras.immunity();
            for aura in bearer.auras.iter() {
                match aura.spec().map(|spec| spec.effect) {
                    Some(AuraEffect::DamageOverTime {
                        per_pulse,
                        interval,
                    }) if aura.remaining_ticks.is_multiple_of(interval)
                        && !immunity.pause_periodic =>
                    {
                        // The caster's damage-done auras and passives
                        // (ADR 0098) and the bearer's damage-taken auras
                        // that count the pulse (ADR 0103) scale it.
                        let categories = aura
                            .spell
                            .spell()
                            .leaves()
                            .get(usize::from(aura.effect))
                            .map_or(&[][..], |effect| match effect {
                                SpellEffect::DamageOverTime { categories, .. } => categories,
                                _ => &[],
                            });
                        // An immune bearer takes nothing (ADR 0104).
                        if immunity.refuses_damage(categories) {
                            events.push(ArenaEvent::Immune {
                                actor: aura.caster,
                                target,
                                source: Source::Periodic(aura.spell),
                            });
                            continue;
                        }
                        // A finisher's damage over time holds its own
                        // pulse (ADR 0108).
                        let per_pulse = if aura.amount > 0 {
                            aura.amount
                        } else {
                            per_pulse
                        };
                        // A non-lethal pulse spares the last health
                        // (ADR 0108, Brimming); links move part of it
                        // (ADR 0113).
                        let non_lethal =
                            aura.spell.spell().leaf(usize::from(aura.effect)).non_lethal;
                        land_blow(
                            pre_combat,
                            self.tick,
                            Landing {
                                dealer: aura.caster,
                                taker: target,
                                spell: Some(aura.spell),
                                extra: 0,
                                categories,
                                amount: per_pulse,
                                source: Source::Periodic(aura.spell),
                                roll: None,
                                spare: non_lethal.then(|| bearer.health.saturating_sub(1)),
                                modified: false,
                                zero_hits: false,
                            },
                            &mut events,
                            &mut queued.hit_categories,
                        );
                    }
                    Some(AuraEffect::HealOverTime {
                        per_pulse,
                        interval,
                    }) if aura.remaining_ticks.is_multiple_of(interval) => {
                        heals.push(QueuedHeal {
                            actor: aura.caster,
                            target,
                            amount: per_pulse,
                            done: healing_done(pre_combat, aura.caster),
                            source: Source::Periodic(aura.spell),
                            echoes: true,
                            critical: false,
                        });
                    }
                    _ => {}
                }
            }
        }

        // 4z. Telegraphs and ground zones (ADR 0102), by caster then in the
        // order they landed, against the same pre-damage state; then the
        // areas this tick's casts put down join their casters.
        {
            let before = Before {
                pre_combat,
                slots: &self.slots,
                layout: &self.layout,
                rolls,
                still_casting: &still_casting_after_4a,
                anchor: None,
                spent: 0,
                consumed: 0,
                ambush: false,
                percent: 0,
                trigger: 0,
                fired: false,
                cast_target: None,
                cast_ticks: 0,
            };
            let mut out = Outcome {
                queued: &mut queued,
                heals: &mut heals,
                interrupts: &mut interrupts,
                applications: &mut applications,
                events: &mut events,
            };
            zone_step::step(&mut self.fighters, before, &mut out);
            zone_step::place(&mut self.fighters, placed, &mut out);
            // Ground anchors (ADR 0117): they count down, flares act, and
            // what this tick's casts did to anchors lands.
            anchor_step::step(&mut self.fighters, before, &mut out);
            let changes = std::mem::take(&mut out.queued.anchors);
            anchor_step::apply(&mut self.fighters, changes, out.applications, out.events);
        }

        // 4s. Auto attacks (ADR 0099): every fighter whose class has a weapon
        // and whose timer is ready swings at the enemy it is engaged with
        // (its player's auto attack is on at it, or a summon's AI chose it)
        // and at no other (a summon with nobody to go for strikes the
        // nearest in reach), against the same pre-damage state, unless it is
        // casting after this tick's casts, disarmed or out of control. An
        // enemy under a control a swing would break (anyone's) pauses the
        // swings, still engaged (the user's decision, 2026-12-12). Nobody
        // swings before the round starts (ADR 0119).
        if self.auto_attacks && !preparing {
            let reach = crate::data::CombatData::embedded().rules().melee_reach_mm;
            let state = Before {
                pre_combat,
                slots: &self.slots,
                layout: &self.layout,
                rolls,
                still_casting: &still_casting_after_4a,
                anchor: None,
                spent: 0,
                consumed: 0,
                ambush: false,
                percent: 0,
                trigger: 0,
                fired: false,
                cast_target: None,
                cast_ticks: 0,
            };
            let hub_rules = &crate::data::CombatData::embedded().rules().hub;
            for (actor, before) in pre_combat.iter().enumerate() {
                // A tank dummy swings on the world's clock, every
                // `hub.tank_dummy_swing_ms`, at whoever is nearest (the
                // user's request of 2026-12-21); it keeps no swing timer.
                let tank = self
                    .slots
                    .get(actor)
                    .is_some_and(|slot| slot.occupant == Occupant::TankDummy);
                if tank
                    && !self
                        .tick
                        .is_multiple_of(u64::from(hub_rules.tank_dummy_swing_ticks()))
                {
                    continue;
                }
                // A summon swings by its kind (ADR 0110): its reach, time,
                // damage and categories, an order's haste included.
                let (swing_ticks, damage, reach, categories): (u32, u32, u32, &[_]) = if tank {
                    (
                        0,
                        hub_rules.tank_dummy_damage,
                        hub_rules.tank_dummy_reach_mm,
                        &crate::auto_attacks::SWING_CATEGORIES,
                    )
                } else {
                    match before.unit {
                        Some(unit) => {
                            let def = unit.kind.unit();
                            (
                                unit.swing_ticks(self.tick),
                                def.damage,
                                def.reach_mm,
                                &def.categories,
                            )
                        }
                        None => match before.class_kit().auto_attack {
                            Some(attack) => (
                                attack.swing_ticks,
                                attack.damage,
                                reach,
                                &crate::auto_attacks::SWING_CATEGORIES,
                            ),
                            None => continue,
                        },
                    }
                };
                let owner = before.unit.map(|unit| unit.owner);
                // An enemy turning untargetable ends the engagement with
                // it (ADR 0104).
                // So does one hiding from it in stealth (ADR 0112).
                if let Some(engaged) = self.fighters[actor].engaged
                    && friendly(&self.slots, actor, engaged.actor) == Some(false)
                    && (pre_combat
                        .get(engaged.actor)
                        .is_some_and(Combatant::untargetable)
                        || hidden_from(&self.slots, pre_combat, actor, engaged.actor))
                {
                    self.fighters[actor].engaged = None;
                }
                if before.health == 0
                    || before.unit.is_some_and(|unit| !unit.swings(self.tick))
                    || self.fighters[actor].swing_remaining > 0
                    || self.fighters[actor].active_cast.is_some()
                    || before.auras.controls().blocks_swings()
                    || before.auras.immunity().stops_swings()
                    // A stealthed weapon waits (ADR 0112).
                    || crate::stealth::is_stealthed(&before.auras)
                {
                    continue;
                }
                let aim = self.fighters[actor].engaged.map(|engaged| engaged.actor);
                let in_reach = |target: usize| {
                    let seen = target_context(pre_combat, &self.slots, &self.layout, actor, target)
                        .filter(|_| target != actor)
                        // A player's swing waits until it faces its enemy
                        // (ADR 0167); a summon turns to its own, and a tank
                        // dummy, fixed to its post, strikes all round.
                        .filter(|seen| seen.faced || tank || before.unit.is_some())?;
                    let aimed = Candidate {
                        friendly: seen.is_friendly,
                        alive: seen.health > 0,
                        distance_squared: seen.distance_squared,
                        in_sight: seen.has_line_of_sight,
                        // A summon leaves alone what its owner holds under a
                        // fear or an incapacitate (ADR 0110).
                        breakable: seen.auras.under_breakable_control()
                            || owner.is_some_and(|owner| {
                                crate::summons::held_by(&pre_combat[target], owner)
                            }),
                        untargetable: seen.untargetable,
                    };
                    swing_reaches(aimed, reach).then_some((seen.distance_squared, target))
                };
                let target = match aim {
                    // A tank dummy is never engaged: it strikes the nearest
                    // enemy in reach, ties to the lowest actor.
                    _ if tank => (0..count).filter_map(in_reach).min(),
                    Some(target) => in_reach(target),
                    // A summon its AI sends at nobody (a guard, ADR 0110)
                    // strikes the nearest enemy in reach, ties to the lowest
                    // actor. A player's weapon never picks.
                    None if before.unit.is_some() => (0..count).filter_map(in_reach).min(),
                    None => None,
                };
                let Some((_, target)) = target else {
                    continue;
                };
                // An immune target or a parry facing the swing takes
                // nothing (ADR 0104); else a swing is a Physical blow
                // (ADR 0103) without passives (a summon's, of its kind's
                // categories, ADR 0110).
                let swing = categories;
                match blow_outcome(state, (actor, target), swing, true).event(
                    actor,
                    target,
                    Source::AutoAttack,
                ) {
                    Some(event) => events.push(event),
                    // Links move part of it (ADR 0113).
                    None => {
                        land_blow(
                            pre_combat,
                            self.tick,
                            Landing {
                                dealer: actor,
                                taker: target,
                                spell: None,
                                extra: 0,
                                categories: swing,
                                amount: damage,
                                source: Source::AutoAttack,
                                roll: Some(Roll::Swing(rolls)),
                                spare: None,
                                modified: false,
                                zero_hits: true,
                            },
                            &mut events,
                            &mut queued.hit_categories,
                        );
                    }
                }
                // The timer restarts and the target stays engaged; the
                // swing's `OnSwing` gains come with the tick's other gains
                // (ADR 0108).
                if tank {
                    continue;
                }
                let fighter = &mut self.fighters[actor];
                fighter.swing_remaining = swing_ticks;
                fighter.engaged = fighter.engaged.or(Some(Engaged {
                    actor: target,
                    chosen: false,
                }));
            }
        }

        // Record this tick's authoritative post-movement positions so subsequent
        // ticks can perform bounded server-side targeting lag compensation.
        self.position_history.push(pre_combat);

        // 4c. Apply interrupts, damage, healing, death interrupts, and check round end.
        for (target, pending) in interrupts[..count].iter().enumerate() {
            if let Some(by) = *pending
                && let Some(active) = self.fighters[target].end_cast_early()
            {
                // The stopped spell's school is locked (ADR 0107); a
                // schoolless cast is stopped but locks nothing.
                // A school no interrupt locks (Weapon, decided 2026-12-12)
                // is stopped but not locked.
                if let Some(school) = active.spell.spell().school
                    && school.lockable()
                {
                    self.fighters[target]
                        .lockouts
                        .lock(school, by.lockout_ticks);
                }
                events.push(ArenaEvent::CastInterrupted {
                    actor: target,
                    spell: active.spell,
                    reason: InterruptReason::Interrupted,
                    by: Some(by),
                });
            }
        }
        // 4c-s. Shields (ADR 0103): this tick's removals land first, in the
        // order queued (their events before the first hit on the unit);
        // then each hit, in event order, drains its target's shields before
        // health, and what reaches health is capped at the target's health
        // before this tick's damage. Depleted and removed shields fire
        // their triggers (not on a bearer this tick's damage fells), which
        // queue like any effect.
        let mut fired: Vec<(Aura, usize, Fired)> = Vec::new();
        let mut strips: Vec<(usize, ArenaEvent)> = Vec::new();
        // A purge's per-removal effects: (actor, spell, leaf, target).
        let mut purged: Vec<(usize, SpellId, usize, usize)> = Vec::new();
        for &(actor, spell, leaf, target) in &queued.purges {
            let fighter = &mut self.fighters[target];
            if fighter.health == 0 {
                continue;
            }
            let leaves = spell.spell().leaves();
            // A shield break (ADR 0105, the user's decision 2026-12-13):
            // every absorb shield, whatever its dispel type; not a dispel.
            if let Some(SpellEffect::BreakShields) = leaves.get(leaf).copied() {
                let broken: Vec<Aura> = fighter
                    .auras
                    .iter()
                    .copied()
                    .filter(|aura| aura.is_shield())
                    .collect();
                fighter.auras.remove_where(|aura| aura.is_shield());
                for aura in broken {
                    strips.push((
                        target,
                        ArenaEvent::AuraRemoved {
                            actor: aura.caster,
                            target,
                            spell: aura.spell,
                            effect: aura.effect,
                            reason: AuraRemoval::Broken,
                        },
                    ));
                    fired.push((aura, target, Fired::Removed));
                }
                continue;
            }
            let Some(SpellEffect::Purge { rule, .. }) = leaves.get(leaf).copied() else {
                continue;
            };
            let taken = rule.pick(&fighter.auras, |index| {
                rolls.draw(actor, target, spell, leaf, index)
            });
            fighter.auras.remove_where(|aura| taken.contains(aura));
            for aura in taken {
                purged.push((actor, spell, leaf, target));
                strips.push((
                    target,
                    ArenaEvent::AuraRemoved {
                        actor: aura.caster,
                        target,
                        spell: aura.spell,
                        effect: aura.effect,
                        reason: AuraRemoval::Dispelled,
                    },
                ));
                strips.push((
                    target,
                    ArenaEvent::Dispelled {
                        actor,
                        target,
                        spell,
                        aura_caster: aura.caster,
                        aura: aura.spell,
                    },
                ));
                if aura.is_shield() {
                    fired.push((aura, target, Fired::Removed));
                }
            }
        }
        let order = crate::data::CombatData::embedded()
            .rules()
            .shields
            .consume_order;
        let mut incoming_damage = [0u32; MAX_ROSTER];
        // A hub world's training enemies never fall (the user's request of
        // 2026-12-15): each blow's number is its whole amount, as on a
        // unit with health to spare, and their health stops at 1 below.
        let spared: [bool; MAX_ROSTER] =
            std::array::from_fn(|actor| self.rules == Rules::Hub && self.never_falls(actor));
        // The first unit whose blow struck each target, absorbed or not.
        let mut struck = [None::<usize>; MAX_ROSTER];
        // Whether an enemy's blow struck each target (stealth, ADR 0112:
        // its own or a friend's damage does not break it).
        let mut struck_by_enemy = [false; MAX_ROSTER];
        // What every other unit's blow on each target struck, absorbed or
        // not: a threshold control counts it (ADR 0118).
        let mut struck_damage = [0u32; MAX_ROSTER];
        // The part of it that was damage over time (counted toward a
        // control's `periodic_percent`, the user's decision 2026-12-21).
        let mut struck_periodic = [0u32; MAX_ROSTER];
        let mut drained = Vec::with_capacity(events.len());
        for event in events.drain(..) {
            let ArenaEvent::Hit {
                actor,
                target,
                damage,
                source,
                critical,
            } = event
            else {
                drained.push(event);
                continue;
            };
            // A strip on this unit reads before the first blow on it.
            if strips.iter().any(|&(unit, _)| unit == target) {
                let (theirs, rest): (Vec<_>, Vec<_>) =
                    strips.into_iter().partition(|&(unit, _)| unit == target);
                drained.extend(theirs.into_iter().map(|(_, event)| event));
                strips = rest;
            }
            // A unit's own damage never breaks or wears down the controls
            // on it (ADR 0118 amended, proposed): Brimming's burn.
            if actor != target {
                if damage > 0 && struck[target].is_none() {
                    struck[target] = Some(actor);
                }
                if source.is_periodic() {
                    struck_periodic[target] = struck_periodic[target].saturating_add(damage);
                } else {
                    struck_damage[target] = struck_damage[target].saturating_add(damage);
                }
            }
            if damage > 0 && friendly(&self.slots, actor, target) == Some(false) {
                struck_by_enemy[target] = true;
            }
            let auras = &mut self.fighters[target].auras;
            let mut left = damage;
            for slot in auras.shields_in_order(order) {
                if left == 0 {
                    break;
                }
                let shield = auras.get_mut(slot).expect("a shield's slot");
                let taken = left.min(shield.amount);
                shield.amount -= taken;
                left -= taken;
                drained.push(ArenaEvent::Absorbed {
                    actor,
                    target,
                    amount: taken,
                    source,
                    shield_caster: shield.caster,
                    shield: shield.spell,
                });
            }
            let mut depleted = Vec::new();
            auras.remove_where(|aura| {
                let gone = aura.is_shield() && aura.amount == 0;
                if gone {
                    depleted.push(*aura);
                }
                gone
            });
            for aura in depleted {
                drained.push(ArenaEvent::AuraRemoved {
                    actor: aura.caster,
                    target,
                    spell: aura.spell,
                    effect: aura.effect,
                    reason: AuraRemoval::Broken,
                });
                fired.push((aura, target, Fired::Depleted));
            }
            let damage = if spared[target] {
                left
            } else {
                left.min(pre_combat[target].health)
            };
            incoming_damage[target] = incoming_damage[target].saturating_add(damage);
            drained.push(ArenaEvent::Hit {
                actor,
                target,
                damage,
                source,
                critical,
            });
        }
        drained.extend(strips.into_iter().map(|(_, event)| event));
        events = drained;
        for (aura, bearer, why) in fired {
            // A bearer this tick's damage fells fires nothing: death clears
            // its auras without their triggers.
            if self.fighters[bearer].health <= incoming_damage[bearer] {
                continue;
            }
            let Some((trigger, first_leaf)) = shield_trigger(aura, why) else {
                continue;
            };
            let recipient = match trigger.to {
                crate::data::Recipient::Caster => aura.caster,
                crate::data::Recipient::Bearer => bearer,
            };
            if recipient >= count {
                continue;
            }
            let before = Before {
                pre_combat,
                slots: &self.slots,
                layout: &self.layout,
                rolls,
                still_casting: &still_casting_after_4a,
                anchor: None,
                spent: 0,
                consumed: 0,
                ambush: false,
                percent: 0,
                trigger: 0,
                fired: false,
                cast_target: None,
                cast_ticks: 0,
            };
            let mut out = Outcome {
                queued: &mut queued,
                heals: &mut heals,
                interrupts: &mut interrupts,
                applications: &mut applications,
                events: &mut events,
            };
            queue_effects_on(
                aura.caster,
                aura.spell,
                (&trigger.effects, first_leaf),
                recipient,
                Source::Spell(aura.spell),
                before,
                &mut out,
            );
        }
        // A purge's `on_each` fires once per aura it took (ADR 0105), for
        // a recipient this tick's damage does not fell.
        for (actor, spell, leaf, target) in purged {
            for (trigger, first_leaf) in dispel_triggers(spell, leaf) {
                let recipient = match trigger.to {
                    crate::data::Recipient::Caster => actor,
                    crate::data::Recipient::Bearer => target,
                };
                if self.fighters[recipient].health <= incoming_damage[recipient] {
                    continue;
                }
                let before = Before {
                    pre_combat,
                    slots: &self.slots,
                    layout: &self.layout,
                    rolls,
                    still_casting: &still_casting_after_4a,
                    anchor: None,
                    spent: 0,
                    consumed: 0,
                    ambush: false,
                    percent: 0,
                    trigger: 0,
                    fired: false,
                    cast_target: None,
                    cast_ticks: 0,
                };
                let mut out = Outcome {
                    queued: &mut queued,
                    heals: &mut heals,
                    interrupts: &mut interrupts,
                    applications: &mut applications,
                    events: &mut events,
                };
                queue_effects_on(
                    actor,
                    spell,
                    (&trigger.effects, first_leaf),
                    recipient,
                    Source::Spell(spell),
                    before,
                    &mut out,
                );
            }
        }
        // 4c-p. Procs (ADR 0114) answer the tick's blows, parries,
        // interrupts and controls; what they fire lands with the rest.
        {
            let before = Before {
                pre_combat,
                slots: &self.slots,
                layout: &self.layout,
                rolls,
                still_casting: &still_casting_after_4a,
                anchor: None,
                spent: 0,
                consumed: 0,
                ambush: false,
                percent: 0,
                trigger: 0,
                fired: false,
                cast_target: None,
                cast_ticks: 0,
            };
            let landing = applications.len();
            let mut out = Outcome {
                queued: &mut queued,
                heals: &mut heals,
                interrupts: &mut interrupts,
                applications: &mut applications,
                events: &mut events,
            };
            proc_step::fire_procs(
                &mut self.fighters,
                (before, self.tick),
                landing,
                &incoming_damage[..count],
                &mut out,
            );
        }
        for ((fighter, &damage), &spare) in self
            .fighters
            .iter_mut()
            .zip(&incoming_damage[..count])
            .zip(&spared[..count])
        {
            fighter.health = fighter.health.saturating_sub(damage);
            // A training enemy keeps its last health (see `spared`), so it
            // is never taken for fallen later in the tick: its auras still
            // land and its consumes and procs still run.
            if spare && damage > 0 {
                fighter.health = fighter.health.max(1);
            }
        }
        // Heals, in the order queued; each one's overflow and echoes
        // (ADR 0113) land right after it and never move again.
        for &heal in &heals {
            self.land_heal(pre_combat, heal, &mut events);
        }
        // Health swaps (ADR 0113), after the tick's damage and healing,
        // between two units still standing.
        let mut swapped: Vec<crate::resources::Paid> = Vec::new();
        for &(actor, target, spell, mode) in &queued.swaps {
            self.swap_health((actor, target, spell), mode, &mut swapped, &mut events);
        }
        // Stealth breaks (ADR 0112) on an enemy's blow struck once its
        // grace is over (a shield taking it or not), and on damage its bearer
        // deals to an enemy: not its damage over time, nor an ability that
        // keeps stealth.
        for unit in 0..count {
            if self.fighters[unit].health == 0
                || !crate::stealth::is_stealthed(&self.fighters[unit].auras)
            {
                continue;
            }
            let struck_late =
                struck_by_enemy[unit] && !crate::stealth::in_grace(&pre_combat[unit].auras);
            let dealt = events.iter().any(|event| match *event {
                ArenaEvent::Hit {
                    actor,
                    target,
                    source,
                    ..
                }
                | ArenaEvent::Absorbed {
                    actor,
                    target,
                    source,
                    ..
                } => {
                    actor == unit
                        && friendly(&self.slots, actor, target) == Some(false)
                        && match source {
                            Source::Spell(spell) => !spell.spell().keeps_stealth,
                            Source::Periodic(_) => false,
                            _ => true,
                        }
                }
                _ => false,
            });
            if struck_late || dealt {
                break_stealth(&mut self.fighters[unit], unit, &mut events);
            }
        }
        // Blows that struck, a shield taking them or not (ADR 0103), break
        // the controls they may break (ADR 0118): one breaking on any blow
        // goes; a threshold counts what struck once its grace is over and
        // goes when the count reaches its share of the bearer's health.
        // Then this tick's auras land, refreshing or adding. The fallen
        // lose every aura below, so nothing breaks or lands on them.
        for (target, &by) in struck[..count].iter().enumerate() {
            if by.is_none() || self.fighters[target].health == 0 {
                continue;
            }
            let max_health = self.fighters[target].max_health();
            let (direct, periodic) = (struck_damage[target], struck_periodic[target]);
            let auras = &mut self.fighters[target].auras;
            let mut broken = Vec::new();
            for slot in 0..auras.len() {
                let aura = auras.get_mut(slot).expect("a held slot");
                let Some(spec) = aura.spec() else {
                    continue;
                };
                let (AuraEffect::Control(control), Some(rules)) = (spec.effect, spec.hold) else {
                    continue;
                };
                match crate::auras::struck_control(aura, rules, direct, periodic, max_health) {
                    Some(amount) => aura.amount = amount,
                    None => broken.push((*aura, control)),
                }
            }
            auras.remove_where(|aura| broken.iter().any(|(gone, _)| gone == aura));
            for (aura, control) in broken {
                events.push(ArenaEvent::AuraRemoved {
                    actor: aura.caster,
                    target,
                    spell: aura.spell,
                    effect: aura.effect,
                    reason: AuraRemoval::Broken,
                });
                events.push(ArenaEvent::ControlBroken {
                    actor: aura.caster,
                    target,
                    spell: aura.spell,
                    control,
                    by,
                });
            }
        }
        // Crowd control diminishes per target and DR kind (ADR 0098), in
        // the fixed order the applications were queued (completed casts,
        // then new casts, each by actor): a later one of the same kind on
        // the same target this tick counts the earlier ones.
        // Direct casts of strains at their host cap move them (ADR 0116);
        // an aura an immunity refuses (as below) does not count.
        let refused: Vec<bool> = applications
            .iter()
            .map(|&(target, aura)| {
                aura.spec().is_some_and(|spec| {
                    friendly(&self.slots, aura.caster, target) == Some(false)
                        && pre_combat[target].auras.immunity().refuses(spec)
                })
            })
            .collect();
        self.cap_direct_casts(&applications, &refused, &mut events);
        let combat_rules = crate::data::CombatData::embedded().rules();
        let state = Before {
            pre_combat,
            slots: &self.slots,
            layout: &self.layout,
            rolls,
            still_casting: &still_casting_after_4a,
            anchor: None,
            spent: 0,
            consumed: 0,
            ambush: false,
            percent: 0,
            trigger: 0,
            fired: false,
            cast_target: None,
            cast_ticks: 0,
        };
        let mut entered: Vec<usize> = Vec::new();
        for &(target, mut aura) in &applications {
            if self.fighters[target].health == 0 {
                continue;
            }
            // An immune target refuses an enemy's harmful aura before it
            // counts toward diminishing returns (ADR 0104).
            if let Some(spec) = aura.spec()
                && refuses_aura(state, aura.caster, target, spec)
            {
                events.push(match spec.effect {
                    AuraEffect::Control(control) => ArenaEvent::ControlResisted {
                        actor: aura.caster,
                        target,
                        spell: aura.spell,
                        control,
                        reason: Resisted::Immune,
                    },
                    _ => ArenaEvent::Immune {
                        actor: aura.caster,
                        target,
                        source: Source::Spell(aura.spell),
                    },
                });
                continue;
            }
            if let Some(AuraEffect::Control(control)) = aura.spec().map(|spec| spec.effect) {
                let kind = combat_rules.diminishing_returns.kinds.of(control);
                match self.fighters[target].diminishing.apply(
                    kind,
                    aura.remaining_ticks,
                    combat_rules,
                ) {
                    Some(ticks) => {
                        // A refresh of the caster's own control never
                        // shortens it: a diminished reapplication keeps
                        // the longer of what is left and its new duration
                        // (it still counts toward diminishing returns).
                        let held = self.fighters[target]
                            .auras
                            .iter()
                            .find(|held| {
                                held.spell == aura.spell
                                    && held.effect == aura.effect
                                    && held.caster == aura.caster
                            })
                            .map_or(0, |held| held.remaining_ticks);
                        aura.remaining_ticks = ticks.max(held);
                    }
                    None => {
                        events.push(ArenaEvent::ControlResisted {
                            actor: aura.caster,
                            target,
                            spell: aura.spell,
                            control,
                            reason: Resisted::Diminished,
                        });
                        continue;
                    }
                }
                // A threshold's grace runs from the landing (ADR 0118).
                if let Some(rules) = aura.spec().and_then(|spec| spec.hold) {
                    aura.amount = crate::auras::landing_amount(rules, aura.remaining_ticks);
                }
            }
            if aura.is_shield() {
                // A recast of the caster's shield adds to what is left
                // (`Add`) or starts over (`Replace`), at most the shield's
                // own `max_percent`; then a unit's shields hold at most
                // their cap together (ADR 0103): a new one holds the room
                // left, a refreshed one the room beside the others; without
                // room it does not land. A refreshed shield moves to the
                // end of the list, so it drains as the newest.
                let fighter = &mut self.fighters[target];
                let max_health = fighter.max_health();
                let same = |held: &Aura| {
                    held.spell == aura.spell
                        && held.effect == aura.effect
                        && held.caster == aura.caster
                };
                let held = fighter.auras.iter().find(|held| same(held)).copied();
                let (stack, max_percent) = shield_stacking(aura);
                if let Some(held) = held
                    && stack == crate::data::ShieldStack::Add
                {
                    aura.amount = aura.amount.saturating_add(held.amount);
                }
                if let Some(percent) = max_percent {
                    aura.amount = aura.amount.min(percent_of_health(max_health, percent));
                }
                let others = fighter
                    .auras
                    .iter()
                    .filter(|held| held.is_shield() && !same(held))
                    .fold(0u32, |sum, held| sum.saturating_add(held.amount));
                aura.amount = aura
                    .amount
                    .min(shield_cap(max_health).saturating_sub(others))
                    .min(crate::data::MAX_AMOUNT);
                if aura.amount == 0 {
                    continue;
                }
                if held.is_some() {
                    fighter.auras.remove_where(same);
                    fighter.auras.apply(aura);
                    push_landed(&mut events, target, aura, Landed::Refreshed);
                    continue;
                }
            }
            // A bond is on one unit at a time (ADR 0113): landing on
            // another moves it, ending the caster's bond elsewhere.
            if crate::links::link_of(&aura).is_some_and(|link| link.one_per_caster) {
                for (unit, fighter) in self.fighters.iter_mut().enumerate() {
                    if unit != target {
                        cancel_auras(
                            fighter,
                            unit,
                            |held| {
                                held.caster == aura.caster
                                    && held.spell == aura.spell
                                    && held.effect == aura.effect
                            },
                            &mut events,
                        );
                    }
                }
            }
            // An aura on one unit at a time per caster (ADR 0118, M63:
            // Bloodless Swoon): landing ends the caster's auras of its spell
            // elsewhere.
            if aura.spell.spell().one_target {
                for (unit, fighter) in self.fighters.iter_mut().enumerate() {
                    if unit != target {
                        cancel_auras(
                            fighter,
                            unit,
                            |held| held.caster == aura.caster && held.spell == aura.spell,
                            &mut events,
                        );
                    }
                }
            }
            let landed = self.fighters[target].auras.apply(aura);
            push_landed(&mut events, target, aura, landed);
            // A control that cures its caster's own strains on landing
            // (ADR 0118, M63: Slumber Phial), so they do not break it: each
            // of the caster's damage over time on the unit, with the rest
            // of its spell's auras there.
            if aura
                .spec()
                .and_then(|spec| spec.hold)
                .is_some_and(|rules| rules.cure_own_periodic)
            {
                let strains: Vec<SpellId> = self.fighters[target]
                    .auras
                    .iter()
                    .filter(|held| {
                        held.caster == aura.caster
                            && matches!(
                                held.spec().map(|spec| spec.effect),
                                Some(AuraEffect::DamageOverTime { .. })
                            )
                    })
                    .map(|held| held.spell)
                    .collect();
                let mut cured = Vec::new();
                self.fighters[target].auras.remove_where(|held| {
                    let cures = held.caster == aura.caster && strains.contains(&held.spell);
                    if cures {
                        cured.push(*held);
                    }
                    cures
                });
                for held in cured {
                    events.push(ArenaEvent::AuraRemoved {
                        actor: held.caster,
                        target,
                        spell: held.spell,
                        effect: held.effect,
                        reason: AuraRemoval::Dispelled,
                    });
                }
            }
            if matches!(
                aura.spec().map(|spec| spec.effect),
                Some(AuraEffect::Stealth(_))
            ) {
                entered.push(target);
            }
        }
        // Stealth put on (ADR 0112) drops every enemy's aim at its bearer:
        // their weapons' engagements and their summons' focus and orders.
        // Casts at it fail as they go on (unseen beyond its radius).
        for &unit in &entered {
            drop_enemy_aims(&mut self.fighters, &self.slots, unit);
        }
        // An effect's refresh starts the caster's auras of its spell on the
        // target over at their full duration (ADR 0103), after this tick's
        // auras land.
        for &(target, caster, spell) in &queued.refreshes {
            let fighter = &mut self.fighters[target];
            if fighter.health == 0 {
                continue;
            }
            let mut refreshed = Vec::new();
            fighter.auras.refresh(
                |held| held.caster == caster && held.spell == spell,
                |held| refreshed.push(*held),
            );
            for aura in refreshed {
                push_landed(&mut events, target, aura, Landed::Refreshed);
            }
        }
        // Removal effects (ADR 0104) take crowd control, slows or damage
        // over time off their targets after this tick's auras land, so one
        // landing this tick goes too.
        // A cleanse (ADR 0105) picks by its rule; a transfer takes only
        // what its receiver, the caster, would take: nothing for a fallen
        // caster, nothing its immunity refuses (by the state as the tick
        // began). What it takes moves to the caster with part of its time;
        // `on_each` fires once per aura taken.
        let mut later_gains = Vec::new();
        for &(actor, spell, target, removal) in &queued.cleanses {
            if self.fighters[target].health == 0 {
                continue;
            }
            let taken: Vec<Aura> = match removal {
                Removal::Dispel { rule, leaf } => {
                    let receiver_down = self.fighters[actor].health == 0;
                    rule.pick(
                        &self.fighters[target].auras,
                        |aura| {
                            rule.transfer_percent.is_some()
                                && (receiver_down
                                    || aura.spec().is_some_and(|spec| {
                                        refuses_aura(state, aura.caster, actor, spec)
                                    }))
                        },
                        |index| rolls.draw(actor, target, spell, leaf, index),
                    )
                }
                _ => self.fighters[target]
                    .auras
                    .iter()
                    .filter(|aura| removal.takes(aura))
                    .copied()
                    .collect(),
            };
            self.fighters[target]
                .auras
                .remove_where(|aura| taken.contains(aura));
            for aura in &taken {
                events.push(ArenaEvent::AuraRemoved {
                    actor: aura.caster,
                    target,
                    spell: aura.spell,
                    effect: aura.effect,
                    reason: AuraRemoval::Dispelled,
                });
                events.push(ArenaEvent::Dispelled {
                    actor,
                    target,
                    spell,
                    aura_caster: aura.caster,
                    aura: aura.spell,
                });
            }
            let Removal::Dispel { rule, leaf } = removal else {
                continue;
            };
            if let Some(percent) = rule.transfer_percent {
                for &aura in &taken {
                    // Its caster stays its caster, so damage over time keeps
                    // ticking as theirs; an aura left no whole tick ends.
                    let moved = Aura {
                        remaining_ticks: crate::dispel::transferred_ticks(
                            aura.remaining_ticks,
                            percent,
                        ),
                        ..aura
                    };
                    if moved.remaining_ticks == 0 {
                        continue;
                    }
                    let auras = &mut self.fighters[actor].auras;
                    // The same caster's aura already there keeps the longer
                    // time.
                    let held = auras
                        .iter()
                        .find(|held| {
                            held.spell == moved.spell
                                && held.effect == moved.effect
                                && held.caster == moved.caster
                        })
                        .map(|held| held.remaining_ticks);
                    if held.is_some_and(|left| left >= moved.remaining_ticks) {
                        continue;
                    }
                    let landed = auras.apply(moved);
                    push_landed(&mut events, actor, moved, landed);
                }
            }
            for _ in &taken {
                for (trigger, _) in dispel_triggers(spell, leaf) {
                    let recipient = match trigger.to {
                        crate::data::Recipient::Caster => actor,
                        crate::data::Recipient::Bearer => target,
                    };
                    if self.fighters[recipient].health == 0 {
                        continue;
                    }
                    for effect in &trigger.effects {
                        match *effect {
                            SpellEffect::Heal { amount, .. } => {
                                let amount = healing(pre_combat, actor, recipient, amount);
                                let max = self.fighters[recipient].max_health();
                                let restored = effects::apply_heal(
                                    &mut self.fighters[recipient].health,
                                    max,
                                    amount,
                                );
                                if restored > 0 {
                                    events.push(ArenaEvent::Healed {
                                        actor,
                                        target: recipient,
                                        amount: restored,
                                        source: Source::Spell(spell),
                                        critical: false,
                                    });
                                }
                            }
                            SpellEffect::GainResource { resource, amount } => {
                                later_gains.push((recipient, resource, amount));
                            }
                            // Validation allows nothing else (ADR 0105).
                            _ => {}
                        }
                    }
                }
            }
        }
        queued.gains.extend(later_gains);
        // Consumes (ADR 0116) take the caster's auras whose remaining
        // damage their casts dealt (by effect: not one first landing this
        // tick), after this tick's auras land.
        for &(actor, target, of, counted) in &queued.consumes {
            if self.fighters[target].health == 0 {
                continue;
            }
            let mut taken = Vec::new();
            self.fighters[target].auras.remove_where(|aura| {
                let take = aura.caster == actor
                    && aura.spell == of
                    && counted & (1u64 << (aura.effect % 64)) != 0;
                if take {
                    taken.push(*aura);
                }
                take
            });
            for aura in taken {
                events.push(ArenaEvent::AuraRemoved {
                    actor,
                    target,
                    spell: aura.spell,
                    effect: aura.effect,
                    reason: AuraRemoval::Consumed,
                });
            }
        }
        // Cooldown changes (ADR 0114), after this tick's auras.
        self.land_cooldowns(&queued.cooldowns, &applications);
        // Strains spread (ADR 0116) once this tick's auras are in place; a
        // client replaying its own movement leaves that to the server.
        if !self.replaying {
            self.spread_strains(&mut events);
        }
        // Moves (ADR 0106), in the order queued, after this tick's damage
        // and auras, for the living.
        for &queued_move in &queued.moves {
            self.apply_move(queued_move, pre_combat, &mut events);
        }
        // Summons (ADR 0110), after this tick's moves: those the casts
        // spent go, then the queued summons rise (none in a place that
        // fell this tick), then orders land. A summon gone this way did
        // not die.
        let mut gone = [false; MAX_ROSTER];
        for &unit in consumed.iter().chain(&queued.consumed) {
            self.despawn(unit, Despawn::Consumed, &mut events, &mut gone);
        }
        for summon in &queued.summons {
            for _ in 0..summon.count {
                self.raise(summon, pre_combat, &mut events, &mut gone);
            }
        }
        for command in &queued.commands {
            self.command(command);
        }
        // A hub world's training enemies never fall (the user's request of
        // 2026-12-15: a fall broke a rotation spammed on one): once every
        // blow of the tick has landed, before anyone is counted dead, they
        // keep their last health. They heal to full out of combat.
        if self.rules == Rules::Hub {
            self.spare_posts();
        }
        // Resources (ADR 0108), once everything else of the tick's combat
        // has landed: beats, gains earned by the tick's events and the
        // spells' own gains, then the holds of waiting decays.
        // Summons killed this tick (ADR 0110), for `OnPetDeath`.
        let pet_deaths: Vec<(usize, usize)> = pre_combat
            .iter()
            .enumerate()
            .filter(|&(actor, before)| {
                before.unit.is_some()
                    && before.health > 0
                    && self.fighters[actor].health == 0
                    && !gone[actor]
            })
            .filter_map(|(actor, before)| {
                killing_blow(&events, actor, before.health).map(|(killer, _)| (actor, killer))
            })
            .collect();
        self.spend_modifiers(pre_combat, &completed, &mut events);
        let completed_spells: Vec<(usize, SpellId)> = completed
            .iter()
            .map(|&(actor, spell, _)| (actor, spell))
            .collect();
        self.resource_step(
            pre_combat,
            &events,
            &queued.gains,
            (&paid, &completed_spells, &queued.blows, &pet_deaths),
            (&ambushes, &from_behind, &swapped),
        );
        // Kill refunds (ADR 0114) for those who die this tick.
        let died: Vec<usize> = (0..count)
            .filter(|&actor| {
                pre_combat[actor].health > 0 && self.fighters[actor].health == 0 && !gone[actor]
            })
            .collect();
        self.pay_refunds(&died);
        for (actor, before) in pre_combat.iter().enumerate() {
            if before.health > 0 && self.fighters[actor].health == 0 && !gone[actor] {
                let blow = killing_blow(&events, actor, before.health);
                events.push(ArenaEvent::Died {
                    actor,
                    killer: blow.map(|(killer, _)| killer),
                    source: blow.map(|(_, source)| source),
                });
                // The auras the death clears (ADR 0123), for the combat
                // log and the death recap, each marked with the enemies the
                // fallen was hidden from as the tick began or as it fell
                // (ADR 0112): they never saw its auras.
                let concealed_from = (0..count.min(64))
                    .filter(|&observer| {
                        hidden_from(&self.slots, pre_combat, observer, actor)
                            || hidden_from(&self.slots, &self.fighters, observer, actor)
                    })
                    .fold(0u64, |mask, observer| mask | 1 << observer);
                events.extend(self.fighters[actor].auras.iter().map(|aura| {
                    ArenaEvent::AuraCleared {
                        actor: aura.caster,
                        target: actor,
                        spell: aura.spell,
                        effect: aura.effect,
                        remaining_ticks: aura.remaining_ticks,
                        concealed_from,
                    }
                }));
            }
            let fighter = &mut self.fighters[actor];
            // A companion killed this tick regrows once its time is up
            // (ADR 0111).
            if before.health > 0
                && fighter.health == 0
                && !gone[actor]
                && let Some(unit) = &mut fighter.unit
                && let Some(companion) = unit.kind.unit().companion
            {
                unit.expires = self
                    .tick
                    .saturating_add(1)
                    .saturating_add(u64::from(companion.regrow_ticks))
                    .max(unit.born.saturating_add(1));
            }
            if fighter.health == 0 {
                fighter.buffered_cast = None;
                fighter.auras.clear();
                // The fallen remember nothing (ADR 0114).
                fighter.ledger = crate::procs::Ledger::default();
                fighter.diminishing.clear();
                fighter.engaged = None;
                fighter.motion = None;
                // The fallen are out of combat (ADR 0112).
                fighter.tempo.combat = 0;
            }
            if fighter.health == 0
                && let Some(active) = fighter.end_cast_early()
            {
                events.push(ArenaEvent::CastInterrupted {
                    actor,
                    spell: active.spell,
                    reason: InterruptReason::CasterDead,
                    by: None,
                });
            }
        }

        // Summons die with their owners (ADR 0110), and their companions
        // waiting to regrow never do (ADR 0111).
        for actor in 0..self.fighters.len() {
            if let Some(unit) = self.fighters[actor].unit
                && self.fighters[unit.owner].health == 0
            {
                if self.fighters[actor].health > 0 {
                    self.despawn(actor, Despawn::OwnerDied, &mut events, &mut gone);
                } else if let Some(unit) = &mut self.fighters[actor].unit
                    && unit.kind.unit().is_companion()
                {
                    unit.expires = unit.born;
                }
            }
        }

        // An auto attack ends with its enemy (ADR 0099): not on whoever the
        // player selects next, nor on this one standing up again.
        for actor in 0..self.fighters.len() {
            if self.fighters[actor].unit.is_none()
                && let Some(engaged) = self.fighters[actor].engaged
                && self.fighters[engaged.actor].health == 0
            {
                self.fighters[actor].engaged = None;
            }
        }

        if self.rules == Rules::Hub {
            // A hub world never ends; the fallen stand up again later.
            self.count_the_fallen();
        } else {
            self.finish_round_if_over(&mut events);
            if self.result.is_some() {
                self.tick = self.tick.saturating_add(1);
                return events;
            }
        }

        // 5. Vertical motion: landing on the floor or on a block whose top
        // the feet were above (ADR 0141).
        for fighter in &mut self.fighters {
            let mut motion = fighter.motion();
            motion.fall(&self.layout);
            fighter.set_motion(motion);
        }
        // Whatever moved a practice post this tick, it ends it on its post.
        self.pin_posts();
        // Whatever moved a unit this tick (a teleport, a charge, a leap), a
        // closed gate holds it in its start room (ADR 0119).
        self.hold_behind_gates(&gates, &mut events);

        // 6. End-of-tick timer decay and passive resource regeneration and
        // decay, each resource by its own rates (ADR 0094).
        let next_tick = self.tick.saturating_add(1);
        let due = |rate: Option<crate::spells::Regen>| {
            rate.filter(|rate| next_tick.is_multiple_of(rate.every_ticks))
                .map_or(0, |rate| rate.amount)
        };
        let health_regen = &crate::data::CombatData::embedded().rules().health_regen;
        let health_permille = self.health_permille;
        // Never in a client's replay: its health is what the server sent.
        let health_step = health_permille > 0
            && !self.replaying
            && next_tick.is_multiple_of(u64::from(crate::data::ticks(health_regen.every_ms)));
        // Threshold auras (ADR 0108) by the resources the tick's combat
        // left, before the auras count down.
        self.hold_thresholds(&mut events);
        // Summons whose time is up dissolve (ADR 0110); a companion has no
        // lifetime, and one waiting regrows once its time is up (ADR 0111).
        // A mirror fades once the unit it stands by is down or farther
        // than its leash from its owner, and a companion's harrying ends
        // there too. Guarding a fallen ally ends: a unit goes free, a
        // companion back to heel. A guard whose mark went this tick
        // (purged, run out or pushed out) ends too: `(owner, ally, kind)`.
        let unmarked: Vec<(usize, usize, crate::spells::SummonId)> = events
            .iter()
            .filter_map(|event| match *event {
                ArenaEvent::AuraRemoved {
                    actor,
                    target,
                    spell,
                    effect,
                    ..
                } => match spell.spell().leaves().get(usize::from(effect)) {
                    Some(SpellEffect::CommandSummons {
                        summon, mark: true, ..
                    }) => Some((actor, target, *summon)),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        let mut gone = [false; MAX_ROSTER];
        for actor in 0..self.fighters.len() {
            let Some(unit) = self.fighters[actor].unit else {
                continue;
            };
            let def = unit.kind.unit();
            let owner = &self.fighters[unit.owner];
            let beyond = |aim: usize| {
                self.fighters.get(aim).is_none_or(|aimed| {
                    aimed.health == 0
                        || owner
                            .position
                            .distance_squared(aimed.position)
                            .unsigned_abs()
                            > u64::from(def.leash_mm).pow(2)
                })
            };
            let lapsed = match unit.order {
                crate::summons::Order::Attack { target } => beyond(target),
                _ => false,
            };
            if let crate::summons::Order::Guard { ally } = unit.order
                && self.fighters[actor].health > 0
                && (self.fighters.get(ally).is_none_or(|ally| ally.health == 0)
                    || unmarked.contains(&(unit.owner, ally, unit.kind)))
            {
                let state = self.fighters[actor].unit.as_mut().expect("a unit");
                state.order = crate::summons::Order::Free;
                state.order_until = 0;
                state.swing_percent = 0;
            }
            if def.is_companion() {
                if unit.awaits_regrowth(self.fighters[actor].health) && next_tick >= unit.expires {
                    self.regrow(actor, next_tick, &mut events);
                } else if lapsed && self.fighters[actor].health > 0 {
                    let state = self.fighters[actor].unit.as_mut().expect("a unit");
                    state.order = crate::summons::Order::Free;
                    state.order_until = 0;
                    state.swing_percent = 0;
                }
            } else if next_tick >= unit.expires || (def.mirror.is_some() && lapsed) {
                self.despawn(actor, Despawn::Expired, &mut events, &mut gone);
            }
        }
        // Leashed links (ADR 0113) count the ticks their ends stand apart
        // and break at their break time, or when their caster is down.
        self.hold_leashes(&mut events);
        // Auras with a proc that ran out (ADR 0114: `OnExpire`).
        let mut expired: Vec<(usize, Aura)> = Vec::new();
        // A capped gain's window is a second of the match clock.
        let new_second = next_tick.is_multiple_of(crate::TICKS_PER_SECOND);
        for (target, fighter) in self.fighters.iter_mut().enumerate() {
            fighter.ledger.count_down();
            if new_second {
                fighter.ledger.window = [0; crate::spells::MAX_RESOURCES];
            }
            fighter.gcd_remaining = fighter.gcd_remaining.saturating_sub(1);
            fighter.lockouts.decay();
            fighter.swing_remaining = fighter.swing_remaining.saturating_sub(1);
            for cd in &mut fighter.cooldowns {
                *cd = cd.saturating_sub(1);
            }
            fighter.diminishing.decay();
            // Damage over time an immunity paused (ADR 0104) keeps its time,
            // by the bearer's auras as this tick began.
            let paused = pre_combat
                .get(target)
                .is_some_and(|bearer| bearer.auras.immunity().pause_periodic);
            let frozen = |aura: &Aura| {
                paused
                    && matches!(
                        aura.spec().map(|spec| spec.effect),
                        Some(AuraEffect::DamageOverTime { .. })
                    )
            };
            for aura in fighter.auras.decay_except(frozen).iter() {
                if matches!(aura.spec().map(|spec| spec.effect), Some(AuraEffect::Proc)) {
                    expired.push((target, *aura));
                }
                events.push(ArenaEvent::AuraRemoved {
                    actor: aura.caster,
                    target,
                    spell: aura.spell,
                    effect: aura.effect,
                    reason: AuraRemoval::Expired,
                });
            }
            // Health out of combat (ADR 0191): players' fighters only, never
            // in stealth, changed by healing taken like a heal. No event: it
            // is neither logged nor drawn as a heal.
            if fighter.health > 0
                && fighter.unit.is_none()
                && !fighter.tempo.in_combat()
                && !self
                    .slots
                    .get(target)
                    .is_some_and(|slot| slot.occupant.is_post())
                && health_step
                && !crate::stealth::is_stealthed(&fighter.auras)
            {
                let max = fighter.max_health();
                let step = crate::auras::rated(
                    health_regen.step(max, health_permille),
                    fighter.auras.healing_taken_percent(),
                );
                effects::apply_heal(&mut fighter.health, max, step);
            }
            // Regeneration, at the rate of being in or out of combat (ADR
            // 0191) and scaled by `ResourceRates` auras, then decay
            // unless it waits (its hold runs) or an aura pauses it
            // (ADR 0108); then the holds and the beat count down.
            if fighter.health > 0 {
                for (slot, kit) in fighter.class_kit().resources.iter().enumerate() {
                    let value = &mut fighter.resources.as_mut_slice()[slot];
                    let rate = if fighter.tempo.in_combat() {
                        kit.regen
                    } else {
                        kit.regen_out_of_combat
                    };
                    let regen =
                        crate::auras::rated(due(rate), fighter.auras.regen_percent(kit.resource));
                    effects::gain_resource(value, kit.max, regen);
                    let waits =
                        fighter.tempo.holds[slot] > 0 || fighter.auras.decay_paused(kit.resource);
                    if !waits {
                        *value = value.saturating_sub(due(kit.decay));
                    }
                }
            }
            fighter.tempo.count_down();
        }
        self.fire_expiries(&expired, pre_combat, &mut events);
        // An expiring proc's teleport (to the companion) is held too.
        self.hold_behind_gates(&gates, &mut events);
        // The gates open with the next tick (ADR 0119): the round starts.
        if preparing && next_tick == self.preparation_ticks {
            self.start_round(&mut events);
        }
        // After the combat timers counted down: a training enemy that has
        // just left combat is full as the tick ends.
        // Last, once nothing else this tick may change a healing dummy's
        // health: its wait runs exactly while it is full.
        if self.rules == Rules::Hub {
            self.heal_resting_training_enemies();
            self.time_healing_dummies();
            self.apply_cheats();
        }
        for (actor, spell) in toggled {
            if let Some(fighter) = self.fighters.get_mut(actor)
                && let Some(toggle) = spell.spell().toggle
                && own_stealth_age(fighter, actor, spell).is_none()
            {
                fighter.cooldowns[spell.index()] = toggle.cooldown_ticks;
            }
        }
        self.tick = next_tick;
        events
    }

    /// Holds every unit behind its closed gate (ADR 0119; `gates` by actor,
    /// `None` for a unit no gate holds) wherever the tick moved it, and
    /// makes the tick's `Displaced` events say where each was held, not
    /// where its move aimed.
    fn hold_behind_gates(&mut self, gates: &[Option<crate::map::Rect>], events: &mut [ArenaEvent]) {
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
    fn start_round(&mut self, events: &mut Vec<ArenaEvent>) {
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

    /// Lands `heal` (ADR 0103) and what links make of it (ADR 0113):
    /// healing past full on its target flows to the other end of the
    /// target's bond, and with `echoes` the healer's echoing link that the
    /// target bears copies it to the link's other units in reach, each
    /// after its receiver's own healing-taken modifiers (each receiver's
    /// apply once: an echo is of the amount after the healer's modifiers
    /// only). A heal of a spell
    /// with a health cost never reaches its own caster this way
    /// (Lifeprice). Links are read from the state before this tick's
    /// damage.
    fn land_heal(
        &mut self,
        pre_combat: &[Combatant],
        heal: QueuedHeal,
        events: &mut Vec<ArenaEvent>,
    ) {
        use crate::links::Transfer;
        let QueuedHeal {
            actor,
            target,
            amount: base,
            done,
            source,
            echoes,
            critical,
        } = heal;
        let taken = |unit: usize| pre_combat[unit].auras.healing_taken_percent();
        // Paid in health as its caster cast it: not one a modifier paid
        // in a resource (ADR 0114, Blood Tithe).
        // One that `heals_caster` is exempt (Crimson Font, 2026-12-21).
        let paid_in_health = source.spell().is_some_and(|spell| {
            let def = pre_combat[actor].spell(spell);
            def.health_cost > 0 && !def.heals_caster
        });
        // Lifeprice (ADR 0113 amended): such a heal never lands on its
        // caster, directly (Communion of Blood's own heal) as through a
        // link below.
        if paid_in_health && target == actor {
            return;
        }
        let amount = crate::auras::modified_amount(base, done, taken(target));
        let alive = self.fighters[target].health > 0;
        let restored = self.apply_heal((actor, target), amount, source, critical, events);
        if !alive {
            return;
        }
        let reaches = |unit: usize| !(paid_in_health && unit == actor);
        // (receiver, part sent, part landing, link, kind)
        let mut moved: Vec<(usize, u32, u32, SpellId, Transfer)> = Vec::new();
        let over = amount.saturating_sub(restored);
        if over > 0
            && let Some((partner, link)) = crate::links::overheal_partner(pre_combat, target)
            && reaches(partner)
        {
            let lands = crate::auras::modified_amount(over, 0, taken(partner));
            moved.push((partner, over, lands, link, Transfer::Overhealed));
        }
        if echoes
            && let Some((percent, link, members)) =
                crate::links::echo_group(pre_combat, actor, target)
        {
            // Of the heal after the healer's modifiers, not the target's.
            let echo = crate::links::percent_of(base, percent);
            for member in members.into_iter().filter(|&member| reaches(member)) {
                let sent = crate::auras::modified_amount(echo, done, 0);
                let lands = crate::auras::modified_amount(echo, done, taken(member));
                moved.push((member, sent, lands, link, Transfer::Echoed));
            }
        }
        for (to, sent, lands, link, kind) in moved {
            if sent == 0 || self.fighters[to].health == 0 {
                continue;
            }
            events.push(ArenaEvent::Transferred {
                actor,
                from: target,
                to,
                amount: sent,
                kind,
                link: Some(link),
            });
            self.apply_heal((actor, to), lands, source, critical, events);
        }
    }

    /// Restores up to `amount` of `target`'s health, sending `Healed` for
    /// what it restored; returns that.
    fn apply_heal(
        &mut self,
        (actor, target): (usize, usize),
        amount: u32,
        source: Source,
        critical: bool,
        events: &mut Vec<ArenaEvent>,
    ) -> u32 {
        let max = self.fighters[target].max_health();
        let restored = effects::apply_heal(&mut self.fighters[target].health, max, amount);
        if restored > 0 {
            events.push(ArenaEvent::Healed {
                actor,
                target,
                amount: restored,
                source,
                critical,
            });
        }
        restored
    }

    /// `actor`'s `spell` swaps health with `target` (ADR 0113, M53): their
    /// values or their shares of maximum health as `mode` says, each
    /// clamped to its own maximum and never below 1; shields stay. Nothing
    /// when either is down. What each loses joins `lost` (health lost for
    /// the gain rules, `(unit, spell, amount)`).
    fn swap_health(
        &mut self,
        (actor, target, spell): (usize, usize, SpellId),
        mode: crate::data::SwapMode,
        lost: &mut Vec<crate::resources::Paid>,
        events: &mut Vec<ArenaEvent>,
    ) {
        let (a, b) = (&self.fighters[actor], &self.fighters[target]);
        if a.health == 0 || b.health == 0 {
            return;
        }
        let (a_max, b_max) = (a.max_health(), b.max_health());
        let (a_new, b_new) = match mode {
            crate::data::SwapMode::Values => (b.health, a.health),
            crate::data::SwapMode::Percent => {
                let share = |health: u32, from: u32, to: u32| {
                    (u64::from(health) * u64::from(to) / u64::from(from.max(1))) as u32
                };
                (share(b.health, b_max, a_max), share(a.health, a_max, b_max))
            }
        };
        let (a_new, b_new) = (a_new.clamp(1, a_max), b_new.clamp(1, b_max));
        let (a_old, b_old) = (a.health, b.health);
        self.fighters[actor].health = a_new;
        self.fighters[target].health = b_new;
        for (unit, old, new, other) in
            [(actor, a_old, a_new, target), (target, b_old, b_new, actor)]
        {
            if new < old {
                lost.push((unit, spell, old - new));
            }
            if new > old {
                events.push(ArenaEvent::Transferred {
                    actor,
                    from: other,
                    to: unit,
                    amount: new - old,
                    kind: crate::links::Transfer::Swapped,
                    link: Some(spell),
                });
            }
        }
    }

    /// Modifiers spent by a cast (`consume`, the user's request of
    /// 2026-12-21): each cast completed this tick takes off its caster
    /// every such modifier of it the caster bore as the tick began (that
    /// cast was changed by it; one a proc gave this tick stays for the
    /// next), as `Consumed`.
    fn spend_modifiers(
        &mut self,
        pre_combat: &[Combatant],
        completed: &[(usize, SpellId, u32)],
        events: &mut Vec<ArenaEvent>,
    ) {
        for &(actor, spell, took) in completed {
            let Some(before) = pre_combat.get(actor) else {
                continue;
            };
            let held = |aura: &crate::auras::Aura| {
                // Held as the tick began and not refreshed since: a fresh
                // copy (an `OnBeat` landing this tick) waits for the next
                // cast.
                crate::procs::spent_by(aura, spell)
                    && before.auras.iter().any(|old| {
                        old.spell == aura.spell
                            && old.effect == aura.effect
                            && old.caster == aura.caster
                            && aura.remaining_ticks <= old.remaining_ticks
                    })
                    // Held before the cast began (not one landing mid-cast).
                    && crate::procs::held_through(aura, took)
            };
            let spent: Vec<_> = self.fighters[actor]
                .auras
                .iter()
                .filter(|aura| held(aura))
                .copied()
                .collect();
            if spent.is_empty() {
                continue;
            }
            self.fighters[actor].auras.remove_where(|aura| held(aura));
            events.extend(spent.into_iter().map(|aura| ArenaEvent::AuraRemoved {
                actor: aura.caster,
                target: actor,
                spell: aura.spell,
                effect: aura.effect,
                reason: AuraRemoval::Consumed,
            }));
        }
    }

    /// The tick's resource step (ADR 0108), after its damage, healing,
    /// auras, removals and moves: each spell completed moves its caster's
    /// beat (on the beat when it answers another school in time), an
    /// interrupt breaks the beat, the gain rules read the tick's events,
    /// those gains and the spells' own `GainResource` effects land on the
    /// living scaled by their `ResourceRates` auras, and each waiting decay
    /// whose event came starts its wait over.
    fn resource_step(
        &mut self,
        pre_combat: &[Combatant],
        events: &[ArenaEvent],
        spell_gains: &[(usize, Resource, u32)],
        (paid, completed, blows, pet_deaths): (
            &[crate::resources::Paid],
            &[crate::resources::Completion],
            &[crate::resources::Blow],
            &[crate::resources::PetDeath],
        ),
        (ambushes, from_behind, swapped): (
            &[crate::resources::Completion],
            &[crate::resources::Completion],
            &[crate::resources::Paid],
        ),
    ) {
        use crate::data::DecayWhen;
        let mut beats = Vec::new();
        for &(actor, spell) in completed {
            let fighter = &mut self.fighters[actor];
            let window = fighter.class_kit().beat_window;
            let (on_beat, beat) = crate::resources::step_beat(fighter.tempo.beat, spell, window);
            fighter.tempo.beat = beat;
            if on_beat {
                beats.push((actor, spell));
            }
        }
        for event in events {
            if let ArenaEvent::CastInterrupted {
                actor,
                reason: InterruptReason::Interrupted,
                ..
            } = *event
            {
                self.fighters[actor].tempo.beat = None;
            }
        }
        let slots = &self.slots;
        let friendly_to = |a: usize, b: usize| friendly(slots, a, b);
        let facts = crate::resources::TickFacts {
            before: pre_combat,
            friendly: &friendly_to,
            paid,
            completed,
            beats: &beats,
            blows,
            pet_deaths,
            ambushes,
            from_behind,
            swapped,
        };
        let earned = crate::resources::earned(events, &facts);
        let mut gained = [[false; MAX_RESOURCES]; MAX_ROSTER];
        let spell_gains = spell_gains.iter().filter_map(|&(unit, resource, amount)| {
            let slot = self.fighters.get(unit)?.class_kit().slot(resource)?;
            Some(crate::resources::Earned {
                unit,
                slot,
                amount,
                per_second: None,
            })
        });
        for gain in earned.into_iter().chain(spell_gains.collect::<Vec<_>>()) {
            let fighter = &mut self.fighters[gain.unit];
            if fighter.health == 0 {
                continue;
            }
            let Some(kit) = fighter.class_kit().resources.get(gain.slot) else {
                continue;
            };
            // A capped rule grants what is left of its second (ADR 0114).
            let base = match gain.per_second {
                Some(cap) => {
                    let window = &mut fighter.ledger.window[gain.slot];
                    let room = cap.saturating_sub(*window).min(gain.amount);
                    *window = window.saturating_add(room);
                    room
                }
                None => gain.amount,
            };
            let amount = crate::auras::rated(base, fighter.auras.gain_percent(kit.resource));
            if amount > 0 {
                effects::gain_resource(
                    &mut fighter.resources.as_mut_slice()[gain.slot],
                    kit.max,
                    amount,
                );
                gained[gain.unit][gain.slot] = true;
            }
        }
        // Who dealt damage to an enemy, and who took damage from one.
        let mut dealt = [false; MAX_ROSTER];
        let mut taken = [false; MAX_ROSTER];
        // Crowd control given or taken (ADR 0112); not resource decay's.
        let mut controlled = [false; MAX_ROSTER];
        for event in events {
            match *event {
                ArenaEvent::Hit { actor, target, .. }
                    if friendly(&self.slots, actor, target) == Some(false) =>
                {
                    dealt[actor] = true;
                    taken[target] = true;
                }
                ArenaEvent::ControlApplied { actor, target, .. }
                    if friendly(&self.slots, actor, target) == Some(false) =>
                {
                    controlled[actor] = true;
                    controlled[target] = true;
                }
                _ => {}
            }
        }
        // What a summon or companion does and suffers holds its owner in
        // combat too (ADR 0191); its owner's resource decay reads only its
        // own blows.
        let player = |unit: usize| self.fighters[unit].unit.map_or(unit, |unit| unit.owner);
        let mut fighting = [false; MAX_ROSTER];
        for unit in 0..self.fighters.len() {
            if dealt[unit] || taken[unit] || controlled[unit] {
                fighting[player(unit)] = true;
            }
        }
        // Healing or strengthening a friend in combat (ADR 0191): the
        // helper stays in combat as long as the friend does, so two healers
        // never hold each other there.
        let helped: Vec<(usize, usize)> = events
            .iter()
            .filter_map(|event| match *event {
                ArenaEvent::Healed { actor, target, .. }
                | ArenaEvent::AuraApplied { actor, target, .. }
                | ArenaEvent::AuraRefreshed { actor, target, .. }
                    if friendly(&self.slots, actor, target) == Some(true) =>
                {
                    Some((player(actor), player(target)))
                }
                _ => None,
            })
            .filter(|(helper, friend)| helper != friend)
            .collect();
        let combat_ticks = crate::resources::combat_ticks();
        for (unit, fighter) in self.fighters.iter_mut().enumerate() {
            // A player's fighter is in combat a while after a blow or
            // crowd control given or taken (ADR 0112).
            if fighting[unit] && fighter.unit.is_none() && fighter.health > 0 {
                fighter.tempo.combat = combat_ticks;
            }
            let class = fighter.class;
            for (slot, kit) in fighter.class_kit().resources.iter().enumerate() {
                let restart = match kit.decay_when {
                    DecayWhen::Always => false,
                    DecayWhen::NoGain => gained[unit][slot],
                    DecayWhen::NoDamageDealt => dealt[unit],
                    DecayWhen::OutOfCombat => dealt[unit] || taken[unit],
                    DecayWhen::NoSpellCompleted => {
                        completed.iter().any(|&(actor, _)| actor == unit)
                    }
                };
                if restart {
                    fighter.tempo.restart(class, slot);
                }
            }
        }
        for (helper, friend) in helped {
            let left = self.fighters[friend].tempo.combat;
            let helper = &mut self.fighters[helper];
            if helper.unit.is_none() && helper.health > 0 {
                helper.tempo.combat = helper.tempo.combat.max(left);
            }
        }
    }

    /// Puts on and takes off each living fighter's threshold auras
    /// (ADR 0108): while its resource is at the threshold or above, the
    /// passive ability's auras stay on (one about to run out starts over
    /// without an event); below it they come off (`AuraRemoved`,
    /// `Expired`). Runs before the tick's aura countdown.
    /// Each leashed link (ADR 0113, M49) on a standing unit: its `amount`
    /// counts the ticks its bearer has stood farther than the leash from
    /// its caster (where the tick's moves left them), back to 0 within it;
    /// at the break time, or with its caster down, it breaks
    /// (`AuraRemoved`, `Broken`).
    fn hold_leashes(&mut self, events: &mut Vec<ArenaEvent>) {
        let places: Vec<Option<Position>> = self
            .fighters
            .iter()
            .map(|fighter| (fighter.health > 0).then_some(fighter.position))
            .collect();
        for (bearer, fighter) in self.fighters.iter_mut().enumerate() {
            if fighter.health == 0 {
                continue;
            }
            let at = fighter.position;
            for slot in 0..fighter.auras.len() {
                let Some(aura) = fighter.auras.get_mut(slot) else {
                    continue;
                };
                let Some(crate::links::Link {
                    leash: Some((range, break_ticks)),
                    ..
                }) = crate::links::link_of(aura)
                else {
                    continue;
                };
                aura.amount = match places.get(aura.caster).copied().flatten() {
                    None => break_ticks,
                    Some(caster) if caster.distance_squared(at) > i64::from(range).pow(2) => {
                        aura.amount.saturating_add(1)
                    }
                    Some(_) => 0,
                };
            }
            let mut broken = Vec::new();
            fighter.auras.remove_where(|aura| {
                let breaks = crate::links::link_of(aura)
                    .and_then(|link| link.leash)
                    .is_some_and(|(_, break_ticks)| aura.amount >= break_ticks);
                if breaks {
                    broken.push(*aura);
                }
                breaks
            });
            for aura in broken {
                events.push(ArenaEvent::AuraRemoved {
                    actor: aura.caster,
                    target: bearer,
                    spell: aura.spell,
                    effect: aura.effect,
                    reason: AuraRemoval::Broken,
                });
            }
        }
    }

    fn hold_thresholds(&mut self, events: &mut Vec<ArenaEvent>) {
        for (unit, fighter) in self.fighters.iter_mut().enumerate() {
            if fighter.health == 0 {
                continue;
            }
            for threshold in &fighter.class_kit().thresholds {
                let held = fighter
                    .resources
                    .as_slice()
                    .get(threshold.slot)
                    .is_some_and(|&value| value >= threshold.at_least);
                let spell = threshold.spell;
                let mine = |aura: &Aura| aura.spell == spell && aura.caster == unit;
                if !held {
                    cancel_like_expiry(fighter, unit, mine, events);
                    continue;
                }
                for (index, effect) in spell.spell().leaves().into_iter().enumerate() {
                    let Some(spec) = crate::auras::spec_of(effect) else {
                        continue;
                    };
                    let index = index as u8;
                    // Auras are packed, so a position is a slot.
                    let slot = fighter.auras.iter().position(|aura| {
                        aura.spell == spell && aura.caster == unit && aura.effect == index
                    });
                    match slot.and_then(|slot| fighter.auras.get_mut(slot)) {
                        // One aura count-down from its end goes round
                        // again: it reads its full duration after this
                        // tick's countdown.
                        Some(aura) => {
                            if aura.remaining_ticks <= 1 {
                                aura.remaining_ticks = spec.duration_ticks + 1;
                            }
                        }
                        None => {
                            let aura = Aura {
                                spell,
                                effect: index,
                                caster: unit,
                                remaining_ticks: spec.duration_ticks + 1,
                                amount: 0,
                            };
                            let landed = fighter.auras.apply(aura);
                            push_landed(
                                events,
                                unit,
                                Aura {
                                    remaining_ticks: spec.duration_ticks,
                                    ..aura
                                },
                                landed,
                            );
                        }
                    }
                }
            }
        }
    }

    /// Applies one queued move (ADR 0106). An enemy's knockback, pull,
    /// teleport or swap is refused by displacement immunity (and immunity
    /// to crowd control or harmful effects), as the tick began, and counts
    /// toward the unit's Displacement diminishing returns: a diminished one
    /// moves its share of the way, an immune step not at all (a swap moves
    /// fully or not at all). A friend's move and the caster's own count
    /// neither. A knockback or a pull, anyone's, is refused by a root the
    /// unit held as the tick began (the user's decision, 2026-12-12), after
    /// immunity and before diminishing returns, so it counts no DR; a root
    /// landing this tick (the same cast's `after_move` root) or during the
    /// move does not stop it, and teleports and swaps ignore roots. A
    /// timed move replaces any move in progress; a teleport ends it. Each
    /// move that lands sends `Displaced`, each refusal
    /// `DisplacementResisted`.
    fn apply_move(
        &mut self,
        QueuedMove {
            actor,
            spell,
            unit,
            what,
        }: QueuedMove,
        pre_combat: &[Combatant],
        events: &mut Vec<ArenaEvent>,
    ) {
        use crate::diminishing::DrKind;
        use crate::forced::{distance, toward, travel};
        let rules = crate::data::CombatData::embedded().rules();
        let moved = match what {
            Moving::Swap { with } => with,
            _ => unit,
        };
        if self.fighters[unit].health == 0 || self.fighters[moved].health == 0 {
            return;
        }
        // A hub's training enemies stand on their posts (ADR 0075): nothing
        // moves them, a swap included, and nothing says it did.
        if self.is_post(moved) || self.is_post(unit) {
            return;
        }
        let from = self.fighters[moved].position;
        // Whether a root holds this move's unit (knockbacks and pulls).
        let held = match what {
            Moving::Timed { kind, .. } => {
                matches!(kind, Displacement::Knockback | Displacement::Pull)
                    && moved != actor
                    && pre_combat[moved].auras.controls().has(Control::Root)
            }
            _ => false,
        };
        // How far a move of `full` mm may go: `None` refused.
        let allowed = |full: u32, fighters: &mut [Combatant], events: &mut Vec<ArenaEvent>| {
            let enemy = moved != actor && friendly(&self.slots, actor, moved) == Some(false);
            if !enemy && !held {
                return Some(full);
            }
            let reason = if enemy && pre_combat[moved].auras.immunity().refuses_displacement() {
                Resisted::Immune
            } else if held {
                Resisted::Rooted
            } else if let Some(share) =
                fighters[moved]
                    .diminishing
                    .apply(DrKind::Displacement, full.max(1), rules)
            {
                return Some(share.min(full));
            } else {
                Resisted::Diminished
            };
            events.push(ArenaEvent::DisplacementResisted {
                actor,
                target: moved,
                spell,
                reason,
            });
            None
        };
        match what {
            Moving::Timed {
                kind,
                goal,
                length,
                pace,
                untargetable,
            } => {
                let Some(share) = allowed(length, &mut self.fighters, events) else {
                    return;
                };
                let (goal, to) = match goal {
                    MotionGoal::Point(point) => {
                        let end = toward(from, point, share);
                        (MotionGoal::Point(end), end)
                    }
                    MotionGoal::Unit { actor: target, .. } => {
                        (goal, self.fighters[target].position)
                    }
                };
                let (step_mm, mut remaining_ticks) = pace.plan(share);
                // A charge at a speed follows its target until it arrives,
                // however it runs, for at most the longest move.
                if matches!(goal, MotionGoal::Unit { .. }) && matches!(pace, Pace::Step(_)) {
                    remaining_ticks = crate::forced::MAX_MOTION_TICKS;
                }
                let fighter = &mut self.fighters[moved];
                fighter.motion = Some(ForcedMotion {
                    kind,
                    spell,
                    goal,
                    step_mm,
                    remaining_ticks,
                    untargetable,
                });
                fighter.momentum = Position { x: 0, z: 0 };
                // Crowd control this cast put on the unit it moves, timed
                // from the landing (`after_move`): it waits out the move.
                if moved != actor {
                    hold_through_move(&mut fighter.auras, spell, actor, remaining_ticks);
                }
                events.push(ArenaEvent::Displaced {
                    actor,
                    target: moved,
                    spell,
                    kind,
                    from,
                    to,
                });
            }
            Moving::Teleport { to, face, used } => {
                let full = distance(from, to);
                let Some(share) = allowed(full, &mut self.fighters, events) else {
                    return;
                };
                // A diminished teleport lands its share of the way, or as
                // near it as the walls let it: walked to that point from
                // the full landing and from the start, whichever gets
                // nearer (the start on a tie). Never past a wall into a
                // building, even onto open floor there.
                let to = if share >= full {
                    to
                } else {
                    let part = toward(from, to, share);
                    let back = travel(&self.layout, to, part);
                    let out = travel(&self.layout, from, part);
                    if distance(back, part) < distance(out, part) {
                        back
                    } else {
                        out
                    }
                };
                let fighter = &mut self.fighters[moved];
                put_down(fighter, to, &self.layout);
                if let Some(face) = face {
                    fighter.facing = face;
                }
                events.push(ArenaEvent::Displaced {
                    actor,
                    target: moved,
                    spell,
                    kind: Displacement::Teleport,
                    from,
                    to,
                });
                // The anchor it landed on closes (ADR 0117), only once
                // the unit has moved.
                if let Some((owner, anchor)) = used {
                    anchor_step::consume_moved(&mut self.fighters, owner, spell, anchor, events);
                }
            }
            Moving::Swap { with } => {
                let mine = self.fighters[unit].position;
                if allowed(distance(mine, from), &mut self.fighters, events).is_none() {
                    return;
                }
                for (who, from, to) in [(unit, mine, from), (with, from, mine)] {
                    let fighter = &mut self.fighters[who];
                    put_down(fighter, to, &self.layout);
                    events.push(ArenaEvent::Displaced {
                        actor,
                        target: who,
                        spell,
                        kind: Displacement::Teleport,
                        from,
                        to,
                    });
                }
            }
        }
    }

    /// One tick of `actor` walking along `axes` at `speed` percent
    /// (ADR 0064), kept within `gate` while its start room's gate is closed
    /// (ADR 0119). `true` when they walked or were asked to.
    fn walk(
        &mut self,
        actor: usize,
        axes: Axes,
        speed: i32,
        gate: Option<crate::map::Rect>,
    ) -> bool {
        let layout = &self.layout;
        let fighter = &mut self.fighters[actor];
        let mut motion = fighter.motion();
        let slides = slides_round(fighter);
        let walked = motion.walk_at(
            axes,
            speed,
            &Gated {
                layout,
                gate,
                slides,
            },
        );
        fighter.set_motion(motion);
        walked
    }

    /// `actor`'s move this tick in the air after leaving the ground standing
    /// still ([`crate::motion::Motion::nudge`]), kept within `gate`.
    fn nudge(
        &mut self,
        actor: usize,
        axes: Axes,
        speed: i32,
        gate: Option<crate::map::Rect>,
    ) -> bool {
        let layout = &self.layout;
        let fighter = &mut self.fighters[actor];
        let mut motion = fighter.motion();
        let slides = slides_round(fighter);
        let moved = motion.nudge(
            axes,
            speed,
            &Gated {
                layout,
                gate,
                slides,
            },
        );
        fighter.set_motion(motion);
        moved
    }

    /// A match's round ends when a team is down or the clock runs out.
    fn finish_round_if_over(&mut self, events: &mut Vec<ArenaEvent>) {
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

    /// Deterministic 64-bit FNV-1a digest of the tick, result and every
    /// fighter, for comparing a server's state with a replay or a client's
    /// prediction. The layout is fixed per match and versioned separately.
    ///
    /// A hub world's digest also covers its slots and next fighter id; a
    /// match's is exactly [`Self::hash_state`].
    pub fn state_hash(&self) -> u64 {
        let hub = (self.rules != Rules::Match).then_some((self.slots.as_slice(), self.next_id));
        Self::hash_world(self.tick, &self.fighters, self.result, hub)
    }

    /// [`Self::state_hash`] from components: a match's (`hub` `None`) is
    /// [`Self::hash_state`]; a hub world's also covers its slots and next
    /// fighter id. A server hashing what it shows of fighters (ADR 0109)
    /// passes them as shown.
    pub fn hash_world(
        tick: u64,
        fighters: &[Combatant],
        result: Option<RoundResult>,
        hub: Option<(&[Slot], u32)>,
    ) -> u64 {
        let digest = Self::hash_state(tick, fighters, result);
        let Some((slots, next_id)) = hub else {
            return digest;
        };
        let mut hash = Fnv(digest);
        hash.write(&[0x48]);
        for slot in slots {
            hash.write(&[slot.occupant as u8]);
            hash.write(&slot.id.to_le_bytes());
            hash.write(&slot.home.x.to_le_bytes());
            hash.write(&slot.home.z.to_le_bytes());
            hash.write(&slot.home_facing.to_le_bytes());
            match slot.respawn_at {
                None => hash.write(&[0]),
                Some(at) => {
                    hash.write(&[1]);
                    hash.write(&at.to_le_bytes());
                }
            }
        }
        hash.write(&next_id.to_le_bytes());
        hash.0
    }

    /// Computes [`Self::state_hash`] directly from components without needing
    /// an [`Arena`] or cloning its layout.
    pub fn hash_state(tick: u64, fighters: &[Combatant], result: Option<RoundResult>) -> u64 {
        let mut hash = Fnv::default();
        hash.write(&tick.to_le_bytes());
        hash.write(&match result {
            None => [0, 0],
            Some(RoundResult::Won { team }) => [1, team as u8],
            Some(RoundResult::Draw) => [2, 0],
            Some(RoundResult::TimeLimitDraw) => [2, 1],
        });
        for fighter in fighters {
            // The class decides the kit and the resources (ADR 0095).
            hash.write(&[fighter.class.index()]);
            for value in [
                fighter.position.x,
                fighter.position.z,
                fighter.height,
                fighter.vertical_velocity,
                fighter.momentum.x,
                fighter.momentum.z,
            ] {
                hash.write(&value.to_le_bytes());
            }
            hash.write(&fighter.health.to_le_bytes());
            let resources = fighter.resources.as_slice();
            hash.write(&[resources.len() as u8]);
            for value in resources {
                hash.write(&value.to_le_bytes());
            }
            hash.write(&fighter.gcd_remaining.to_le_bytes());
            for ticks in fighter.lockouts.as_array() {
                hash.write(&ticks.to_le_bytes());
            }
            for cd in &fighter.cooldowns {
                hash.write(&cd.to_le_bytes());
            }
            match fighter.active_cast {
                None => hash.write(&[0]),
                Some(cast) => {
                    hash.write(&[1]);
                    hash.write_spell(cast.spell);
                    match cast.target {
                        None => hash.write(&[0]),
                        Some(target) => hash.write(&[1, target as u8]),
                    }
                    hash_point(&mut hash, cast.point);
                    hash.write(&cast.remaining_ticks.to_le_bytes());
                    hash.write(&cast.total_ticks.to_le_bytes());
                }
            }
            hash.write(&fighter.facing.to_le_bytes());
            match fighter.buffered_cast {
                None => hash.write(&[0]),
                Some(buffered) => {
                    hash.write(&[1]);
                    hash.write_spell(buffered.spell);
                    match buffered.target {
                        None => hash.write(&[0]),
                        Some(target) => hash.write(&[1, target as u8]),
                    }
                    hash_point(&mut hash, buffered.point);
                }
            }
            hash.write(&[fighter.auras.len() as u8]);
            for aura in fighter.auras.iter() {
                hash.write_spell(aura.spell);
                hash.write(&[aura.effect, aura.caster as u8]);
                hash.write(&aura.remaining_ticks.to_le_bytes());
                // What a shield still holds (ADR 0103).
                hash.write(&aura.amount.to_le_bytes());
            }
            // Diminishing returns (ADR 0098): every kind with a window.
            hash.write(&[fighter.diminishing.active().count() as u8]);
            for (kind, entry) in fighter.diminishing.active() {
                hash.write(&[kind.index(), entry.applications]);
                hash.write(&entry.ticks_left.to_le_bytes());
            }
            // The swing timer and the engaged enemy (ADR 0099).
            hash.write(&fighter.swing_remaining.to_le_bytes());
            match fighter.engaged {
                None => hash.write(&[0]),
                Some(engaged) => {
                    hash.write(&[1, u8::from(engaged.chosen)]);
                    hash.write(&(engaged.actor as u32).to_le_bytes());
                }
            }
            // Ground anchors (ADR 0117), only when there are some, so a
            // world without them hashes as before.
            if !fighter.anchors.is_empty() {
                hash.write(&[0xA7, fighter.anchors.len() as u8]);
                for anchor in &fighter.anchors {
                    hash.write(&[anchor.kind.0]);
                    hash.write(&anchor.centre.x.to_le_bytes());
                    hash.write(&anchor.centre.z.to_le_bytes());
                    hash.write(&anchor.remaining_ticks.to_le_bytes());
                    match anchor.flare {
                        None => hash.write(&[0]),
                        Some(flare) => {
                            hash.write(&[1]);
                            hash.write_spell(flare.spell);
                            hash.write(&flare.remaining_ticks.to_le_bytes());
                        }
                    }
                }
            }
            // Stat points (ADR 0168), only when there are some, likewise.
            if fighter.stats != crate::stats::StatPoints::NONE {
                let stats = fighter.stats;
                hash.write(&[
                    0x57,
                    stats.cast_speed,
                    stats.crit,
                    stats.defense,
                    stats.ruin,
                ]);
            }
            // Telegraphs and zones (ADR 0102).
            hash.write(&[fighter.areas.len() as u8]);
            for area in &fighter.areas {
                hash.write_spell(area.spell);
                hash.write(&area.centre.x.to_le_bytes());
                hash.write(&area.centre.z.to_le_bytes());
                hash.write(&area.aim.to_le_bytes());
                hash.write(&[area.stage as u8]);
                hash.write(&area.remaining_ticks.to_le_bytes());
                hash.write(&area.holders.to_le_bytes());
                hash.write(&area.entered.to_le_bytes());
                // The unit it follows (ADR 0111).
                hash.write(
                    &area
                        .anchor
                        .map_or(u32::MAX, |anchor| anchor as u32)
                        .to_le_bytes(),
                );
            }
            // A timed move (ADR 0106).
            match fighter.motion {
                None => hash.write(&[0]),
                Some(motion) => {
                    hash.write(&[1, motion.kind.index(), u8::from(motion.untargetable)]);
                    hash.write_spell(motion.spell);
                    match motion.goal {
                        MotionGoal::Point(point) => {
                            hash.write(&[0]);
                            hash.write(&point.x.to_le_bytes());
                            hash.write(&point.z.to_le_bytes());
                        }
                        MotionGoal::Unit { actor, stop_mm } => {
                            hash.write(&[1]);
                            hash.write(&(actor as u32).to_le_bytes());
                            hash.write(&stop_mm.to_le_bytes());
                        }
                    }
                    hash.write(&motion.step_mm.to_le_bytes());
                    hash.write(&motion.remaining_ticks.to_le_bytes());
                }
            }
            // Resource timing (ADR 0108): holds, then the beat.
            for hold in &fighter.tempo.holds {
                hash.write(&hold.to_le_bytes());
            }
            match fighter.tempo.beat {
                None => hash.write(&[0]),
                Some(beat) => {
                    hash.write(&[1, beat.school.index() as u8]);
                    hash.write(&beat.ticks_left.to_le_bytes());
                }
            }
            // Its time left in combat (ADR 0112).
            hash.write(&fighter.tempo.combat.to_le_bytes());
            // What the rules remember (ADR 0114): nothing when empty.
            fighter.ledger.write_hash(&mut |bytes| hash.write(bytes));
            // A summon's own state (ADR 0110).
            match fighter.unit {
                None => hash.write(&[0]),
                Some(unit) => {
                    use crate::summons::Order;
                    hash.write(&[1]);
                    hash.write(&unit.kind.0.to_le_bytes());
                    hash.write(&(unit.owner as u32).to_le_bytes());
                    hash.write(&unit.born.to_le_bytes());
                    hash.write(&unit.expires.to_le_bytes());
                    let (order, aim) = match unit.order {
                        Order::Free => (0u8, 0u32),
                        Order::Attack { target } => (1, target as u32),
                        Order::Guard { ally } => (2, ally as u32),
                        Order::Hold { target } => (3, target as u32),
                    };
                    hash.write(&[order]);
                    hash.write(&aim.to_le_bytes());
                    hash.write(&unit.order_until.to_le_bytes());
                    hash.write(&unit.swing_percent.to_le_bytes());
                    match unit.focus {
                        None => hash.write(&[0]),
                        Some(focus) => {
                            hash.write(&[1]);
                            hash.write(&(focus as u32).to_le_bytes());
                        }
                    }
                }
            }
        }
        hash.0
    }
}

/// A cast's ground point in the state hash (ADR 0101).
fn hash_point(hash: &mut Fnv, point: Option<Position>) {
    match point {
        None => hash.write(&[0]),
        Some(point) => {
            hash.write(&[1]);
            hash.write(&point.x.to_le_bytes());
            hash.write(&point.z.to_le_bytes());
        }
    }
}

fn valid_fighters(fighters: &[Combatant]) -> bool {
    valid_match_roster(fighters)
        && fighters
            .iter()
            .all(|fighter| fighter.is_valid(fighters.len()))
        && valid_engagements(fighters)
        && valid_zone_sides(&[], fighters)
}

/// Whether every zone capped a side (`per_side`, Bent Haven) holds at
/// most its cap of each side (ADR 0102 amended): its owner's allies by
/// `slots` (actor parity in a match, none given).
fn valid_zone_sides(slots: &[Slot], fighters: &[Combatant]) -> bool {
    fighters.iter().enumerate().all(|(owner, fighter)| {
        fighter
            .areas
            .iter()
            .all(|area| area.sides_within_cap(|unit| friendly(slots, owner, unit) == Some(true)))
    })
}

/// Whether a match's roster has the shape the rules give it (ADR 0110):
/// 2–6 players in teams of equal size, then summon places, at most
/// [`MAX_MATCH_ROSTER`] in all; each summon owned by a player of its own team
/// (its place's parity) and each team within `summons.max_per_team`
/// living summons. Shared with the wire decoder.
pub fn valid_match_roster(fighters: &[Combatant]) -> bool {
    let seats = seats_of(fighters);
    if !(2..=MAX_TEAM * 2).contains(&seats)
        || !seats.is_multiple_of(2)
        || fighters.len() > MAX_MATCH_ROSTER
    {
        return false;
    }
    let limit = crate::data::CombatData::embedded()
        .rules()
        .summons
        .max_per_team as usize;
    let mut living = [0usize; 2];
    for (actor, fighter) in fighters.iter().enumerate().skip(seats) {
        let Some(unit) = fighter.unit else {
            return false;
        };
        if unit.owner >= seats || unit.owner % 2 != actor % 2 {
            return false;
        }
        // A companion waiting to regrow keeps its place (ADR 0111).
        if holds_place(fighter) {
            living[actor % 2] += 1;
        }
    }
    living.iter().all(|&count| count <= limit)
}

/// Whether every fighter of a match is engaged with an enemy, if anyone
/// (ADR 0099): match teams are actor parity. With [`Combatant::is_valid`]
/// for each fighter, what [`Arena::restore`] and the wire accept.
pub fn valid_engagements(fighters: &[Combatant]) -> bool {
    fighters.iter().enumerate().all(|(actor, fighter)| {
        fighter
            .engaged
            .is_none_or(|engaged| engaged.actor % 2 != actor % 2)
    })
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
fn free_cast(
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
/// cooldown at `fresh` ticks (a free cast's stays as it was, and the
/// aura it used is marked), its shared cooldowns, and a refund waiting on
/// the death of `enemy`, the enemy it was cast at.
fn after_cast(
    fighter: &mut Combatant,
    def: &Spell,
    fresh: u32,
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
            if !marked {
                fighter.store_cooldown(spell, fresh);
            }
        }
        None => fighter.store_cooldown(spell, fresh),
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

fn hydrate_casting(fighter: &Combatant, actor: usize) -> (CombatState, CastingState) {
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

/// Whether `fighter` faces `point`, within the rules' melee arc (ADR
/// 0167): what a melee blow needs. For bots too.
pub fn faces(fighter: &Combatant, point: Position) -> bool {
    let arc = crate::data::CombatData::embedded()
        .rules()
        .melee_arc_degrees;
    crate::area::in_arc(
        fighter.position,
        fighter.facing,
        point,
        crate::area::half_angle_from_degrees(arc),
    )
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

/// What `actor` sees of `target`. `slots` are a hub world's (empty for a
/// match, whose teams are actor parity); a vacant slot cannot be targeted.
fn target_context<'a>(
    fighters: &'a [Combatant],
    slots: &[Slot],
    layout: &Layout,
    actor: usize,
    target: usize,
) -> Option<TargetContext<'a>> {
    let attacker = fighters.get(actor)?;
    let defender = fighters.get(target)?;
    let is_friendly = friendly(slots, actor, target)?;
    Some(TargetContext {
        id: target,
        is_friendly,
        health: defender.health,
        max_health: defender.max_health(),
        distance_squared: attacker.position.distance_squared(defender.position) as u64,
        has_line_of_sight: actor == target
            || layout.line_of_sight(attacker.position, defender.position),
        faced: actor == target || faces(attacker, defender.position),
        is_stunned: defender.auras.controls().has(Control::Stun),
        // An enemy's untargetable immunity refuses the cast (ADR 0104);
        // an untargetable unit refuses its allies' too (ADR 0111); a
        // stealthed enemy beyond its detection radius is unseen (ADR 0112).
        untargetable: (!is_friendly
            && (defender.untargetable() || crate::stealth::hidden_from(attacker, defender)))
            || defender.untargetable_by_all(),
        auras: &defender.auras,
    })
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

/// What `actor` sees of `target` for `spell` (ADR 0111): through its
/// companion when the spell is relayed there (distance and sight from the
/// companion), else [`target_context`].
fn relayed_context<'a>(
    fighters: &'a [Combatant],
    (slots, layout): (&[Slot], &Layout),
    actor: usize,
    target: usize,
    spell: SpellId,
) -> Option<TargetContext<'a>> {
    let present = target_context(fighters, slots, layout, actor, target)?;
    let Some(via) = relay_via(fighters, layout, actor, target, spell) else {
        return Some(present);
    };
    let from = fighters[via].position;
    let to = fighters[target].position;
    Some(TargetContext {
        distance_squared: from.distance_squared(to).unsigned_abs(),
        has_line_of_sight: via == target || from == to || layout.line_of_sight(from, to),
        ..present
    })
}

/// Whether `actor`'s `spell` at `target` passes the line of sight the
/// cast is checked by (ADR 0111): an area around one of its summons is the
/// summon's to reach ([`summon_area_context`]: always), a relayed spell is
/// seen from the companion it goes through ([`relay_via`]), any other from
/// the caster ([`target_context`]). For bots, which never aim what the
/// server would refuse for sight.
pub fn sees_for(
    fighters: &[Combatant],
    layout: &Layout,
    actor: usize,
    target: usize,
    spell: SpellId,
) -> bool {
    if around_summon(spell).is_some() || actor == target || target >= fighters.len() {
        return true;
    }
    let to = fighters[target].position;
    let via = relay_via(fighters, layout, actor, target, spell).unwrap_or(actor);
    let from = fighters[via].position;
    via == target || from == to || layout.line_of_sight(from, to)
}

/// What `actor` sees of `target` for an area around one of its summons
/// (ADR 0111: Carrion Bloom): the ability's range and sight are the
/// summon's to reach ([`area_anchor`], within range of the caster), so the
/// target counts as in range and sight; the rest (side, targetable) as
/// [`target_context`].
fn summon_area_context<'a>(
    fighters: &'a [Combatant],
    (slots, layout): (&[Slot], &Layout),
    actor: usize,
    target: usize,
) -> Option<TargetContext<'a>> {
    let present = target_context(fighters, slots, layout, actor, target)?;
    Some(TargetContext {
        distance_squared: 0,
        has_line_of_sight: true,
        faced: true,
        ..present
    })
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

/// The unit `actor`'s `spell` (at `target`) centres its area on (ADR 0111):
/// for an area around a summon, the caster's living one of its kind
/// nearest the target within the ability's range of the caster; for a
/// relayed area around the caster, its companion in control. `None`
/// otherwise (an area around a summon with none is refused,
/// `NoSummons`).
fn area_anchor(
    fighters: &[Combatant],
    actor: usize,
    spell: SpellId,
    target: Option<usize>,
) -> Option<usize> {
    use crate::area::{Centre, Shape};
    let def = spell.spell();
    match def.area.as_ref()?.shape {
        Shape::Circle {
            centre: Centre::Summon { kind, .. },
            ..
        } => {
            let at = fighters.get(target?)?.position;
            let me = fighters[actor].position;
            let range = u64::from(def.range).pow(2);
            fighters
                .iter()
                .enumerate()
                .filter(|(_, fighter)| {
                    fighter.health > 0
                        && fighter
                            .unit
                            .is_some_and(|unit| unit.owner == actor && unit.kind == kind)
                        && me.distance_squared(fighter.position).unsigned_abs() <= range
                })
                .min_by_key(|&(unit, fighter)| (at.distance_squared(fighter.position), unit))
                .map(|(unit, _)| unit)
        }
        Shape::Circle {
            centre: Centre::Caster,
            ..
        } => relay_companion(fighters, actor, def.relay?),
        _ => None,
    }
}

/// Whether `spell`'s area is centred on a summon (ADR 0111).
/// The places among `actor`'s anchors that `spell`'s `anchor` rule finds
/// (ADR 0117) as `fighters` stand: measured from the caster or from
/// `target`; none without a rule, or measured from a target it lacks.
fn found_anchors(
    fighters: &[Combatant],
    actor: usize,
    spell: SpellId,
    target: Option<usize>,
    taken: &[(usize, crate::anchors::Anchor)],
) -> Vec<usize> {
    use crate::anchors::AnchorFrom;
    let Some(rule) = spell.spell().anchor else {
        return Vec::new();
    };
    let from = match rule.from {
        AnchorFrom::Caster => fighters[actor].position,
        AnchorFrom::Target => match target.and_then(|target| fighters.get(target)) {
            Some(unit) => unit.position,
            None => return Vec::new(),
        },
    };
    let mine: Vec<crate::anchors::Anchor> = taken
        .iter()
        .filter(|(owner, _)| *owner == actor)
        .map(|(_, anchor)| *anchor)
        .collect();
    crate::anchors::find(&fighters[actor].anchors, &rule, from, &mine)
}

/// `NoAnchor` when `spell` needs one of `actor`'s anchors (a `required`
/// rule, ADR 0117) and finds none not `taken` by an earlier cast this
/// tick. A rule measured from a target the cast lacks is left to the
/// target checks.
fn anchor_refusal(
    fighters: &[Combatant],
    actor: usize,
    spell: SpellId,
    target: Option<usize>,
    taken: &[(usize, crate::anchors::Anchor)],
) -> Option<Rejection> {
    let rule = spell.spell().anchor?;
    if rule.from == crate::anchors::AnchorFrom::Target
        && target.is_none_or(|target| target >= fighters.len())
    {
        return None;
    }
    (rule.required && found_anchors(fighters, actor, spell, target, taken).is_empty())
        .then_some(Rejection::NoAnchor)
}

/// The newest of the anchors `spell` finds for `actor` (ADR 0117) not
/// `taken` by an earlier cast this tick, as `(owner, anchor)`.
fn newest_anchor(
    fighters: &[Combatant],
    actor: usize,
    spell: SpellId,
    target: Option<usize>,
    taken: &[(usize, crate::anchors::Anchor)],
) -> Option<(usize, crate::anchors::Anchor)> {
    found_anchors(fighters, actor, spell, target, taken)
        .last()
        .map(|&index| (actor, fighters[actor].anchors[index]))
}

fn around_summon(spell: SpellId) -> Option<bool> {
    use crate::area::{Centre, Shape};
    match spell.spell().area.as_ref()?.shape {
        Shape::Circle {
            centre: Centre::Summon { consume, .. },
            ..
        } => Some(consume),
        _ => None,
    }
}

/// What a caster standing at `from` sees of the ground `point` (ADR 0101):
/// its distance, whether the map's line of sight reaches it, and whether
/// it is open floor (where a body could stand: inside the floor, a room or
/// an area, clear of pillars and blocks, `Layout::walkable`).
fn ground_context(layout: &Layout, from: Position, point: Position) -> GroundContext {
    GroundContext {
        point,
        distance_squared: from.distance_squared(point).unsigned_abs(),
        has_line_of_sight: from == point || layout.line_of_sight(from, point),
        on_floor: layout.walkable(point),
    }
}

/// Whether `a` and `b` are enemies: teams by actor parity in a match (no
/// `slots`), by the slots' teams in a hub world (ADR 0112's per-viewer
/// hiding reads it).
pub fn enemies(slots: &[Slot], a: usize, b: usize) -> bool {
    friendly(slots, a, b) == Some(false)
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
fn behind(gate: Option<crate::map::Rect>, at: Position) -> Position {
    gate.map_or(at, |region| region.nearest(at))
}

/// The layout as a body moves through it, kept [`behind`] a closed gate.
struct Gated<'a> {
    layout: &'a Layout,
    gate: Option<crate::map::Rect>,
    /// Slides round whatever it runs into ([`slides_round`]).
    slides: bool,
}

/// Whether nobody steers `fighter`: a summon, which walks straight at what
/// it is after, and one driven by fear. They slide round what is in their
/// way; a player's own step stops at it (ADR 0190).
fn slides_round(fighter: &Combatant) -> bool {
    fighter.unit.is_some() || fighter.auras.flight().is_some()
}

impl crate::motion::Terrain for Gated<'_> {
    fn slide(&self, at: Position, by: Position, feet: i32) -> Position {
        if self.slides {
            return behind(self.gate, self.layout.slide_at(at, by, feet));
        }
        let to = self.layout.step_at(at, by, feet);
        let kept = behind(self.gate, to);
        // Straight into the closed gate: it stops there too.
        if kept != to && crate::map::head_on(at, by, kept) {
            return crate::map::along(at, by, |p| behind(self.gate, p) == p);
        }
        kept
    }

    fn ground(&self, at: Position, feet: i32) -> i32 {
        self.layout.ground(at, feet)
    }
}

/// Whether `target` is on `actor`'s team: actor parity in a match (no
/// `slots`), the slots' teams in a hub world, where a vacant slot is on no
/// team (`None`).
fn friendly(slots: &[Slot], actor: usize, target: usize) -> Option<bool> {
    if slots.is_empty() {
        Some(actor % 2 == target % 2)
    } else {
        let team = slots.get(target)?.team()?;
        Some(slots.get(actor)?.team() == Some(team))
    }
}

/// Whether an area's `filter` holds for `unit`, `IsCastTarget` meaning
/// `cast_target` (ADR 0115) in any part of an `Any` or `All`.
fn filter_holds(
    filter: &crate::spells::SpellCondition,
    caster: UnitView<'_>,
    unit: UnitView<'_>,
    roster: &[Combatant],
    cast_target: Option<usize>,
) -> bool {
    use crate::spells::SpellCondition;
    match filter {
        SpellCondition::IsCastTarget => cast_target == Some(unit.id),
        SpellCondition::Any(inner) => inner
            .iter()
            .any(|filter| filter_holds(filter, caster, unit, roster, cast_target)),
        SpellCondition::All(inner) => inner
            .iter()
            .all(|filter| filter_holds(filter, caster, unit, roster, cast_target)),
        other => conditions::holds_in(other, caster, Some(unit), Some(roster)),
    }
}

/// Whether an area's filters name the cast's target (ADR 0115).
fn names_cast_target(area: &crate::area::Area) -> bool {
    use crate::spells::SpellCondition;
    fn names(filter: &SpellCondition) -> bool {
        match filter {
            SpellCondition::IsCastTarget => true,
            SpellCondition::Any(inner) | SpellCondition::All(inner) => inner.iter().any(names),
            _ => false,
        }
    }
    area.filters.iter().any(names)
}

/// The units of `area` (cast by `actor`) that may be picked: living, on
/// its side, not an untargetable enemy unless `untargetable` (ADR 0104: it
/// takes no cap place; an immune unit does, and takes nothing; a zone keeps
/// an untargetable unit's presence and slot), and passing its filters,
/// against the pre-damage state, `cast_target` being the unit its
/// `IsCastTarget` filters name (ADR 0115).
fn area_candidates(
    actor: usize,
    area: &crate::area::Area,
    pre_combat: &[Combatant],
    slots: &[Slot],
    (untargetable, cast_target): (bool, Option<usize>),
) -> Vec<crate::area::Candidate> {
    use crate::area::Candidate;
    let view = |unit: usize| UnitView {
        id: unit,
        health: pre_combat[unit].health,
        max_health: pre_combat[unit].max_health(),
        auras: &pre_combat[unit].auras,
    };
    (0..pre_combat.len())
        .filter(|&unit| {
            on_side(slots, actor, unit, area.affects)
                && pre_combat[unit].health > 0
                && (untargetable || !untargetable_enemy(slots, pre_combat, actor, unit))
                && !pre_combat[unit].untargetable_by_all()
                && area.filters.iter().all(|filter| {
                    filter_holds(filter, view(actor), view(unit), pre_combat, cast_target)
                })
        })
        .map(|unit| Candidate {
            actor: unit,
            position: pre_combat[unit].position,
            health: pre_combat[unit].health,
            max_health: pre_combat[unit].max_health(),
        })
        .collect()
}

/// Whether `unit` is an enemy of `actor` that no enemy may target (ADR
/// 0104), against the pre-damage state.
pub(crate) fn untargetable_enemy(
    slots: &[Slot],
    pre_combat: &[Combatant],
    actor: usize,
    unit: usize,
) -> bool {
    friendly(slots, actor, unit) == Some(false) && pre_combat[unit].untargetable()
}

/// Whether `unit` is on `side` as `actor` sees it (a vacant hub slot is on
/// no side).
fn on_side(slots: &[Slot], actor: usize, unit: usize, side: crate::area::Side) -> bool {
    use crate::area::Side;
    friendly(slots, actor, unit).is_some_and(|ally| match side {
        Side::Enemies => !ally,
        Side::Allies => ally,
        Side::Both => true,
    })
}

/// The units `actor`'s `area` placed `at` picks, at most `max`, in the
/// order its effects apply (ADR 0100), in sight by the map. Untargetable
/// enemies are passed by.
fn area_units(
    actor: usize,
    area: &crate::area::Area,
    at: &crate::area::Placement,
    max: usize,
    pre_combat: &[Combatant],
    world: (&[Slot], &Layout),
) -> Vec<usize> {
    area_presence(actor, area, at, max, pre_combat, world, false)
}

/// As [`area_units`], counting untargetable enemies too when
/// `untargetable`: a zone's presence (ADR 0104), where such a unit keeps
/// its slot and only its effects are skipped.
fn area_presence(
    actor: usize,
    area: &crate::area::Area,
    at: &crate::area::Placement,
    max: usize,
    pre_combat: &[Combatant],
    (slots, layout): (&[Slot], &Layout),
    untargetable: bool,
) -> Vec<usize> {
    // The unit placed first is the cast's target where its filters name it
    // (ADR 0115, `cast_placement`).
    let candidates = area_candidates(actor, area, pre_combat, slots, (untargetable, at.first));
    crate::area::select_up_to(
        area,
        at,
        &candidates,
        |from, to| from == to || layout.line_of_sight(from, to),
        max,
    )
}

/// Where `prepared`'s area lies as it resolves (ADR 0100): placed at the
/// caster, the target or the ground point and aimed by the caster's facing
/// or toward the target.
fn cast_placement(
    actor: usize,
    prepared: &PreparedCast,
    pre_combat: &[Combatant],
    anchor: Option<usize>,
) -> Option<crate::area::Placement> {
    use crate::area::{self, Aim, Centre, Placement, Shape};
    let area = prepared.spell.area.as_ref()?;
    let caster = &pre_combat[actor];
    let target = prepared.target_id.map(|target| pre_combat[target].position);
    let facing = area::facing_direction(caster.facing);
    let (centre, first) = match area.shape {
        Shape::Circle {
            centre: Centre::Target,
            ..
        }
        | Shape::Chain { .. } => (target.unwrap_or(caster.position), prepared.target_id),
        // A ground circle at the cast's point (ADR 0101); no unit first.
        Shape::Circle {
            centre: Centre::Point,
            ..
        } => (prepared.point.unwrap_or(caster.position), None),
        // Around a summon, or a relayed circle around its companion (ADR
        // 0111).
        Shape::Circle {
            centre: Centre::Summon { .. } | Centre::Caster,
            ..
        } => (
            anchor.map_or(caster.position, |unit| pre_combat[unit].position),
            None,
        ),
        _ => (caster.position, None),
    };
    // An area whose filters name the cast's target puts it first, so the
    // cap never leaves it out for nearer units (ADR 0115: Millwheel).
    let first = first.or(prepared.target_id.filter(|_| names_cast_target(area)));
    let direction = match area.shape {
        Shape::Cone {
            aim: Aim::Target, ..
        }
        | Shape::Line {
            aim: Aim::Target, ..
        } => target
            .and_then(|target| area::direction_to(caster.position, target))
            .unwrap_or(facing),
        _ => facing,
    };
    Some(Placement {
        origin: caster.position,
        centre,
        direction,
        first,
        // An area around a unit never picks that unit (ADR 0111).
        excluded: anchor,
    })
}

/// Who `prepared`'s effects reach, in the order they apply: its target,
/// or with an area (ADR 0100) every unit the area picks from the living
/// units of the side it affects that pass its filters, placed at the
/// caster or the target and aimed by the caster's facing or toward the
/// target, against the same pre-damage state as every effect of the tick.
fn spell_targets(
    actor: usize,
    prepared: &PreparedCast,
    pre_combat: &[Combatant],
    world: (&[Slot], &Layout),
    anchor: Option<usize>,
) -> Vec<usize> {
    let (Some(area), Some(at)) = (
        prepared.spell.area.as_ref(),
        cast_placement(actor, prepared, pre_combat, anchor),
    ) else {
        return prepared.target_id.into_iter().collect();
    };
    area_units(
        actor,
        area,
        &at,
        usize::from(area.max_targets),
        pre_combat,
        world,
    )
}

/// The telegraph or zone `prepared`'s area leaves when it lands (ADR
/// 0102), its place fixed now: a circle's centre (the caster, the target
/// or the ground point), a cone's or line's apex at the caster and its aim
/// as a binary angle. `None` for an area that acts once and is gone.
fn landed_area(
    actor: usize,
    prepared: &PreparedCast,
    pre_combat: &[Combatant],
    anchor: Option<usize>,
) -> Option<GroundArea> {
    use crate::area::{Aim, Shape};
    use crate::zones::Stage;
    let area = prepared.spell.area.as_ref().filter(|area| area.lingers())?;
    let at = cast_placement(actor, prepared, pre_combat, anchor)?;
    let caster = &pre_combat[actor];
    let aim = match area.shape {
        Shape::Cone { aim, .. } | Shape::Line { aim, .. } => match aim {
            Aim::Facing => caster.facing,
            Aim::Target => prepared
                .target_id
                .map(|target| pre_combat[target].position)
                .filter(|&target| target != caster.position)
                .map_or(caster.facing, |target| {
                    // Facing θ looks along (−sin θ, −cos θ).
                    binary_atan2(
                        i64::from(caster.position.x) - i64::from(target.x),
                        i64::from(caster.position.z) - i64::from(target.z),
                    )
                }),
        },
        _ => 0,
    };
    let centre = match area.shape {
        Shape::Circle { .. } => at.centre,
        _ => at.origin,
    };
    let (stage, remaining_ticks) = match (area.delay_ticks, &area.zone) {
        (0, Some(zone)) => (Stage::Zone, zone.duration_ticks),
        (delay, _) => (Stage::Telegraph, delay),
    };
    Some(GroundArea {
        spell: prepared.spell.id,
        centre,
        aim,
        stage,
        remaining_ticks,
        holders: 0,
        entered: 0,
        // It follows the unit it is centred on (ADR 0111).
        anchor,
    })
}

/// Validates target geometry for cast starts, checking present-tick `pre_combat`
/// first and falling back to at most two bounded server-recorded target
/// positions (`clamped` and `clamped - 1` ticks ago, matching a client's
/// `[floor(view_tick), ceil(view_tick)]` interpolation bracket).
///
/// Both range and line of sight must hold simultaneously at the same historical
/// tick from the caster's present authoritative position; target health/liveness
/// and team identity always stay strictly present-tick.
#[allow(clippy::too_many_arguments)]
fn target_context_with_lag_comp<'a>(
    fighters: &'a [Combatant],
    slots: &[Slot],
    history: &PositionHistory,
    layout: &Layout,
    actor: usize,
    target: usize,
    (spell_range, must_face): (u16, bool),
    rewind_ticks: u8,
) -> Option<TargetContext<'a>> {
    let present = target_context(fighters, slots, layout, actor, target)?;
    if rewind_ticks == 0 || actor == target || present.health == 0 {
        return Some(present);
    }
    let range_sq = u64::from(spell_range).pow(2);
    if present.distance_squared <= range_sq
        && present.has_line_of_sight
        && (present.faced || !must_face)
    {
        return Some(present);
    }
    let attacker = fighters[actor].position;
    let clamped = rewind_ticks.min(MAX_LAG_COMP_TICKS);
    let candidates = if clamped > 1 {
        [Some(clamped), Some(clamped - 1)]
    } else {
        [Some(clamped), None]
    };
    for ticks_ago in candidates.into_iter().flatten() {
        let Some(hist_pos) = history.position(ticks_ago, target) else {
            continue;
        };
        let dist_sq = attacker.distance_squared(hist_pos) as u64;
        let faced = faces(&fighters[actor], hist_pos);
        if dist_sq <= range_sq && layout.line_of_sight(attacker, hist_pos) && (faced || !must_face)
        {
            return Some(TargetContext {
                distance_squared: dist_sq,
                has_line_of_sight: true,
                faced,
                ..present
            });
        }
    }
    Some(present)
}

/// The salt of a removal's draws: crits and resilience use 0 to 2.
const DRAW_SALT: u8 = 3;
/// The salt and key of a weapon swing's critical strike (ADR 0168): no
/// spell's roll uses the salt.
const SWING_SALT: u8 = 4;
const SWING_KEY: &[u8] = b"auto_attack";

/// What critical strikes and resilience roll from (ADR 0098): the match
/// seed and the tick. Removals that pick at random draw from it too.
#[derive(Clone, Copy, Debug)]
struct Rolls {
    seed: u64,
    tick: u64,
}
impl Rolls {
    /// A roll from 0 to 99 for one hit: the same seed, tick, hit and `salt`
    /// always roll the same, independent of command order.
    fn percent(self, actor: usize, target: usize, spell: SpellId, effect: usize, salt: u8) -> u8 {
        (self.hash(actor, target, spell, effect, salt) % 100) as u8
    }

    /// The `index`th random draw of a removal that cannot take every aura
    /// it matches (ADR 0105, changed by the user 2026-12-12): like
    /// [`Self::percent`], salted apart from crits and resilience.
    fn draw(self, actor: usize, target: usize, spell: SpellId, effect: usize, index: u8) -> u64 {
        let mut hash = Fnv(self.hash(actor, target, spell, effect, DRAW_SALT));
        hash.write(&[index]);
        hash.0
    }

    /// Keyed on the spell's stable data id, not its index (rules 35), so
    /// abilities added to the data before it never change its rolls.
    fn hash(self, actor: usize, target: usize, spell: SpellId, effect: usize, salt: u8) -> u64 {
        self.hash_key(actor, target, spell.key().as_bytes(), effect, salt)
    }

    fn hash_key(self, actor: usize, target: usize, key: &[u8], effect: usize, salt: u8) -> u64 {
        let mut hash = Fnv(self.seed ^ 0x9e37_79b9_7f4a_7c15);
        hash.write(&self.tick.to_le_bytes());
        hash.write(&[actor as u8, target as u8, effect as u8, salt]);
        hash.write(key);
        hash.0
    }

    /// `damage` after a critical strike rolled from `hash`: by the global
    /// chance, when the data enables it (ADR 0098), and the dealer's build
    /// (`build`, in permille, ADR 0168). The roll's last two digits decide
    /// whole percents, as [`Self::percent`] does, and the next one the
    /// tenths, so a build only ever adds critical strikes.
    /// Returns the amount and whether it struck critically.
    fn crit(
        rules: &CombatRules,
        damage: u32,
        build: u32,
        hash: impl FnOnce() -> u64,
    ) -> (u32, bool) {
        let global = if rules.crit.enabled {
            rules.crit.chance_percent * 10
        } else {
            0
        };
        let chance = global + build;
        if chance == 0 {
            return (damage, false);
        }
        let hash = hash();
        let roll = (hash % 100 * 10 + hash / 100 % 10) as u32;
        if roll < chance {
            (crate::formulas::critical_damage(rules, damage), true)
        } else {
            (damage, false)
        }
    }

    /// A weapon swing's `damage` after its critical strike (ADR 0168); a
    /// swing has no resilience roll (ADR 0098).
    fn swing_damage(
        self,
        rules: &CombatRules,
        damage: u32,
        actor: usize,
        target: usize,
        build: u32,
    ) -> (u32, bool) {
        Self::crit(rules, damage, build, || {
            self.hash_key(actor, target, SWING_KEY, 0, SWING_SALT)
        })
    }

    /// A direct heal's `amount` after its critical strike (ADR 0168): the
    /// roll of a direct blow, with no resilience.
    fn heal(
        self,
        rules: &CombatRules,
        amount: u32,
        (actor, target): (usize, usize),
        spell: SpellId,
        effect: usize,
        build: u32,
    ) -> (u32, bool) {
        Self::crit(rules, amount, build, || {
            self.hash(actor, target, spell, effect, 0)
        })
    }

    /// `damage` after a critical strike ([`Self::crit`]) and resilience,
    /// which rolls only when the data enables it (off by default, ADR
    /// 0098).
    fn damage(
        self,
        rules: &CombatRules,
        damage: u32,
        (actor, target): (usize, usize),
        spell: SpellId,
        effect: usize,
        build: u32,
    ) -> (u32, bool) {
        let (mut damage, critical) = Self::crit(rules, damage, build, || {
            self.hash(actor, target, spell, effect, 0)
        });
        if rules.resilience.enabled && rules.resilience.reduction_percent > 0 {
            let chance = self.percent(actor, target, spell, effect, 1);
            let reduction = 1 + self.percent(actor, target, spell, effect, 2)
                % rules.resilience.reduction_percent;
            damage = crate::formulas::resilient_damage(rules, damage, chance, reduction);
        }
        (damage, critical)
    }
}

/// What one tick's combat reads: the state before any damage, the world,
/// the rolls, and who is still casting after 4a.
#[derive(Clone, Copy)]
struct Before<'a> {
    pre_combat: &'a [Combatant],
    slots: &'a [Slot],
    layout: &'a Layout,
    rolls: Rolls,
    still_casting: &'a [bool; MAX_ROSTER],
    /// The centre of the area the effects come from (ADR 0106: what a
    /// knockback or pull `Centre` means), if any.
    anchor: Option<Position>,
    /// What the finisher being resolved spent (ADR 0108); 0 otherwise.
    spent: u32,
    /// How many summons the cast being resolved consumed (ADR 0110); 0
    /// otherwise.
    consumed: u32,
    /// Whether the cast being resolved is an ambush (ADR 0112): its damage
    /// gains its caster's `AmbushDamage`.
    ambush: bool,
    /// A splash's share (ADR 0114): only its damage effects act, at this
    /// percent of their amounts; 0 for no splash.
    percent: u32,
    /// The amount of the event that fired the proc being resolved (ADR
    /// 0114: what a `Trigger` shield takes its share of); 0 otherwise.
    trigger: u32,
    /// Whether a proc fired the effects being resolved (ADR 0114): its
    /// spell's modifiers do not change them.
    fired: bool,
    /// The unit the cast being resolved names (ADR 0115 as amended: what a
    /// `Conditional`'s `IsCastTarget` tests); `None` for effects no cast
    /// at a unit resolves (zones, telegraphs, channels, procs).
    cast_target: Option<usize>,
    /// How long the timed cast being resolved took, ticks (0 for an
    /// instant one): a `consume` modifier younger than it landed mid-cast,
    /// so it neither empowers the cast nor is spent by it (the user's
    /// report of 2026-12-21: Arterial Surge and a Vein Hook under way).
    cast_ticks: u32,
}

/// What one tick's combat queues to apply together in 4c, and its events.
/// Hits are only events until 4c drains shields and sums what reaches
/// health (ADR 0103).
struct Outcome<'a> {
    queued: &'a mut Queued,
    heals: &'a mut Vec<QueuedHeal>,
    interrupts: &'a mut [Option<Interrupter>; MAX_ROSTER],
    applications: &'a mut Vec<(usize, Aura)>,
    events: &'a mut Vec<ArenaEvent>,
}

/// A heal one tick's effects queued for 4c (ADR 0103): `actor`'s `amount`
/// on `target`, its healer's healing-done percent `done` (its receivers'
/// healing-taken apply as it lands). Healing past full on the target
/// flows across its bond, and with `echoes` the healer's echoing links copy
/// it (ADR 0113); a leech's heal does not echo.
#[derive(Clone, Copy, Debug)]
struct QueuedHeal {
    actor: usize,
    target: usize,
    amount: u32,
    done: i32,
    source: Source,
    echoes: bool,
    /// It struck critically (ADR 0168): `amount` already holds that.
    critical: bool,
}

/// The rest of what one tick's effects queue for 4c (ADR 0103), each in the
/// order queued.
#[derive(Default)]
struct Queued {
    /// `(actor, spell, leaf, target)`: a `Purge` or a `BreakShields`
    /// (`spell`'s leaf number `leaf`) to land on the target (ADR 0105), in
    /// the order queued: a break before a purge of the same spell leaves
    /// the purge no shield to take.
    purges: Vec<(usize, SpellId, usize, usize)>,
    /// `(target, caster, spell)`: the caster's auras of `spell` on the
    /// target to start over.
    refreshes: Vec<(usize, usize, SpellId)>,
    /// `(unit, resource, amount)`: a resource to gain.
    gains: Vec<(usize, crate::classes::Resource, u32)>,
    /// `(actor, target, spell)`: a weapon effect that struck (ADR 0108).
    blows: Vec<crate::resources::Blow>,
    /// `(actor, spell, target, what)`: crowd control, slows or damage over
    /// time to take off the target (ADR 0104), or a cleanse's harmful
    /// auras (ADR 0105).
    cleanses: Vec<(usize, SpellId, usize, Removal)>,
    /// Knockbacks, pulls, the caster's own moves, teleports and swaps
    /// (ADR 0106), applied in this order after this tick's auras.
    moves: Vec<QueuedMove>,
    /// Summons to raise (ADR 0110), after this tick's moves.
    summons: Vec<QueuedSummon>,
    /// Orders to give summons (ADR 0110), after they rise.
    commands: Vec<QueuedCommand>,
    /// Summons an area spends as it acts (ADR 0111: the unit a telegraph
    /// around a summon was centred on), with those the casts spent.
    consumed: Vec<usize>,
    /// `(actor, target, spell, mode)`: health swaps (ADR 0113), after this
    /// tick's damage and healing.
    swaps: Vec<(usize, usize, SpellId, crate::data::SwapMode)>,
    /// `(unit, spell, leaf)`: a `ReduceCooldown` (`spell`'s leaf number
    /// `leaf`) on the unit's cooldowns (ADR 0114), after this tick's
    /// auras.
    cooldowns: Vec<(usize, SpellId, usize)>,
    /// The damage categories (as bits) of each `Hit` this tick sent, in
    /// event order (ADR 0114: a proc's category filter reads the blow's
    /// own leaf).
    hit_categories: Vec<u16>,
    /// `(actor, target, spell, effects)`: the actor's auras of `spell` a
    /// consume takes off the target (ADR 0116), after this tick's auras;
    /// `effects` the bits of the effects it counted.
    consumes: Vec<(usize, usize, SpellId, u64)>,
    /// Anchors this tick's casts open, flare or use up (ADR 0117), landed
    /// in 4z after the anchor step.
    anchors: Vec<anchor_step::Queued>,
    /// `(owner, anchor as the tick began)` for each anchor a cast this tick
    /// found and used (ADR 0117): it serves no later cast this tick.
    taken_anchors: Vec<(usize, crate::anchors::Anchor)>,
}

/// A `Summon` one tick's effects queued (ADR 0110): `count` of `kind`
/// for `owner`'s `spell`, rising beside `place` (facing `facing`).
#[derive(Clone, Copy, Debug)]
struct QueuedSummon {
    owner: usize,
    spell: SpellId,
    kind: crate::spells::SummonId,
    count: u32,
    place: Position,
    facing: u16,
    /// What each costs its owner as it rises.
    cost: Option<crate::spells::ResourceAmount>,
    /// The fewest the cast raises in all when its area picks anyone.
    min_total: u32,
    /// The unit it rose beside (`at = "Target"`): a mirror's (ADR 0111).
    bound: Option<usize>,
}

/// A `CommandSummons` one tick's effects queued (ADR 0110).
#[derive(Clone, Copy, Debug)]
struct QueuedCommand {
    owner: usize,
    kind: crate::spells::SummonId,
    order: crate::summons::Order,
    /// Where the ordered summons are counted from (nearest first).
    at: Position,
    /// 0: until replaced (a companion's order, ADR 0111).
    ticks: u32,
    swing_percent: u32,
    max: Option<u32>,
    /// Only units within this of `at` take it (ADR 0111).
    within: Option<u32>,
}

/// A move one tick's effects queued (ADR 0106): `actor`'s `spell` moves
/// `unit` (the caster itself for its own moves and swaps).
#[derive(Clone, Copy, Debug)]
struct QueuedMove {
    actor: usize,
    spell: SpellId,
    unit: usize,
    what: Moving,
}

/// Puts `fighter` at `to` at once (a teleport or a swap, ADR 0106): on the
/// highest surface there (the floor, or the block a swapped unit stood on,
/// ADR 0141), out of any jump and any timed move, so it may jump again
/// on the next tick (the user's requests, 2026-12-15 for Shadeslip and
/// 2026-12-18 for every other). One still on the ground keeps a jump
/// pressed this tick: its rise starts in this tick's fall step.
fn put_down(fighter: &mut Combatant, to: Position, layout: &Layout) {
    if fighter.height > layout.ground(fighter.position, fighter.height) {
        fighter.vertical_velocity = 0;
    }
    fighter.position = to;
    fighter.height = layout.top_at(to);
    fighter.momentum = Position { x: 0, z: 0 };
    fighter.motion = None;
}

/// What a [`QueuedMove`] does.
#[derive(Clone, Copy, Debug)]
enum Moving {
    /// A timed move toward `goal`, `length` mm long at full strength.
    Timed {
        kind: Displacement,
        goal: MotionGoal,
        length: u32,
        pace: crate::forced::Pace,
        untargetable: bool,
    },
    /// An instant move to `to` (reached from where it starts or from its
    /// anchor, so never inside a wall), turning to `face`. Onto `used`,
    /// `(owner, anchor as the tick began)`, a ground anchor its spell may
    /// consume once the unit has moved (ADR 0117).
    Teleport {
        to: Position,
        face: Option<u16>,
        used: Option<(usize, crate::anchors::Anchor)>,
    },
    /// The unit and `with` trade places.
    Swap { with: usize },
}

/// What a removal effect takes off its target (ADR 0104, ADR 0105).
#[derive(Clone, Copy, Debug)]
enum Removal {
    /// Crowd control of the kinds in `controls` (a [`crate::auras::Controls`]
    /// set), and slows with `slows`.
    Controls {
        controls: crate::auras::Controls,
        slows: bool,
    },
    /// Damage over time, all or one category's.
    Periodic(Option<crate::spells::DamageCategory>),
    /// A `Cleanse` effect (ADR 0105): its rule, and its leaf number among
    /// its spell's leaves (its `on_each` effects follow it).
    Dispel {
        rule: crate::dispel::CleanseRule,
        leaf: usize,
    },
}
impl Removal {
    /// Whether it takes `aura` off (a `Dispel` picks with its own rule).
    fn takes(self, aura: &Aura) -> bool {
        let Some(spec) = aura.spec() else {
            return false;
        };
        match (self, spec.effect) {
            (Self::Controls { controls, .. }, AuraEffect::Control(control)) => {
                controls.has(control)
            }
            (Self::Controls { slows, .. }, AuraEffect::MovementSpeed(change)) => {
                slows && change < 0
            }
            (Self::Dispel { rule, .. }, _) => rule.takes(aura),
            (Self::Periodic(category), AuraEffect::DamageOverTime { .. }) => {
                category.is_none_or(|category| {
                    aura.spell
                        .spell()
                        .leaves()
                        .get(usize::from(aura.effect))
                        .is_some_and(|effect| {
                            matches!(effect, SpellEffect::DamageOverTime { categories, .. }
                                if categories.contains(&category))
                        })
                })
            }
            _ => false,
        }
    }
}

/// Whether `unit` refuses `caster`'s aura `spec` (ADR 0104): an enemy's
/// harmful aura its immunity refuses, by the state before this tick's
/// damage.
fn refuses_aura(before: Before, caster: usize, unit: usize, spec: crate::auras::AuraSpec) -> bool {
    friendly(before.slots, caster, unit) == Some(false)
        && before.pre_combat[unit].auras.immunity().refuses(spec)
}

/// Whether `unit` refuses every harmful effect from `actor` (ADR 0104):
/// `actor` is an enemy and `unit` is immune to harmful effects.
fn refuses_harm(before: Before, actor: usize, unit: usize) -> bool {
    friendly(before.slots, actor, unit) == Some(false)
        && before.pre_combat[unit].auras.immunity().harmful
}

/// What a blow from `dealer` to `taker` does before modifiers (ADR 0104),
/// by the state before this tick's damage: nothing to a taker immune to
/// its `categories`, nothing to an enemy whose parry stance faces a
/// `weapon` blow (a weapon ability or a swing), else it lands.
fn blow_outcome(
    before: Before,
    (dealer, taker): (usize, usize),
    categories: &[crate::spells::DamageCategory],
    weapon: bool,
) -> Blocked {
    let bearer = &before.pre_combat[taker];
    if bearer.auras.immunity().refuses_damage(categories) {
        return Blocked::Immune;
    }
    if weapon
        && friendly(before.slots, dealer, taker) == Some(false)
        && let Some(half_angle) = bearer.auras.parry_half_angle()
        && crate::area::in_arc(
            bearer.position,
            bearer.facing,
            before.pre_combat[dealer].position,
            half_angle,
        )
    {
        return Blocked::Parried;
    }
    Blocked::Lands
}

/// What became of a blow ([`blow_outcome`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Blocked {
    Lands,
    Immune,
    Parried,
}
impl Blocked {
    /// The event for a blow that did not land, if it did not.
    fn event(self, actor: usize, target: usize, source: Source) -> Option<ArenaEvent> {
        match self {
            Self::Lands => None,
            Self::Immune => Some(ArenaEvent::Immune {
                actor,
                target,
                source,
            }),
            Self::Parried => Some(ArenaEvent::Parried {
                actor,
                target,
                source,
            }),
        }
    }
}

/// Queues what `actor`'s resolved cast does (ADR 0064, ADR 0098) to each
/// unit it reaches ([`spell_targets`]: its target, or each unit its area
/// picks, ADR 0100). A telegraphed or zone area (ADR 0102) is also put
/// down in `placed`; a telegraphed one does nothing more until its delay
/// ends.
fn queue_spell_effects(
    actor: usize,
    prepared: &PreparedCast,
    before: Before,
    out: &mut Outcome,
    placed: &mut Vec<(usize, GroundArea)>,
) {
    // The caster's own move (ADR 0106) acts once, whoever the area picks,
    // and before a telegraph waits: a leap lands under its marker.
    if let Some(effect) = prepared.spell.caster_move() {
        queue_caster_move(actor, prepared, effect, before, out);
    }
    // An anchor it opens (ADR 0117), once per cast, whoever its area
    // picks.
    if let Some(&SpellEffect::OpenAnchor { kind, at }) = prepared
        .spell
        .effects
        .iter()
        .find(|effect| matches!(effect, SpellEffect::OpenAnchor { .. }))
    {
        use crate::anchors::AnchorAt;
        let place = match at {
            AnchorAt::Point => prepared.point,
            AnchorAt::Caster => Some(before.pre_combat[actor].position),
            AnchorAt::Target => prepared
                .target_id
                .map(|target| before.pre_combat[target].position),
        };
        if let Some(at) = place {
            out.queued.anchors.push(anchor_step::Queued::Open {
                owner: actor,
                spell: prepared.spell.id,
                kind,
                at,
            });
        }
    }
    // An area around the caster's anchors (ADR 0117) acts around each it
    // finds, or with a delay makes them flare; nothing else of it acts.
    if let Some(area) = prepared.spell.area.as_ref()
        && area.around_anchors()
    {
        let spell = prepared.spell.id;
        let mine = &before.pre_combat[actor].anchors;
        let found: Vec<crate::anchors::Anchor> = found_anchors(
            before.pre_combat,
            actor,
            spell,
            prepared.target_id,
            &out.queued.taken_anchors,
        )
        .into_iter()
        .map(|index| mine[index])
        .collect();
        // Each serves one cast this tick.
        out.queued
            .taken_anchors
            .extend(found.iter().map(|&anchor| (actor, anchor)));
        let consume = prepared.spell.anchor.is_some_and(|rule| rule.consume);
        if area.delay_ticks > 0 {
            for &anchor in &found {
                out.queued.anchors.push(anchor_step::Queued::Flare {
                    owner: actor,
                    spell,
                    anchor,
                });
            }
            return;
        }
        let centres: Vec<Position> = found.iter().map(|anchor| anchor.centre).collect();
        anchor_step::act_around(
            actor,
            spell,
            &prepared.spell.effects,
            &centres,
            Before {
                spent: prepared.spent,
                consumed: prepared.consumed,
                ..before
            },
            out,
        );
        if consume {
            for anchor in found {
                out.queued.anchors.push(anchor_step::Queued::Consume {
                    owner: actor,
                    spell,
                    anchor,
                });
            }
        }
        return;
    }
    // The unit its area is centred on, if any (ADR 0111).
    let unit = area_anchor(
        before.pre_combat,
        actor,
        prepared.spell.id,
        prepared.target_id,
    );
    // A knockback or pull `Centre` is the area's.
    let before = Before {
        anchor: cast_placement(actor, prepared, before.pre_combat, unit).map(|at| at.centre),
        spent: prepared.spent,
        consumed: prepared.consumed,
        cast_target: prepared.target_id,
        ..before
    };
    if let Some(area) = landed_area(actor, prepared, before.pre_combat, unit) {
        placed.push((actor, area));
        if area.stage == crate::zones::Stage::Telegraph {
            return;
        }
    }
    let spell = prepared.spell.id;
    let first_summon = out.queued.summons.len();
    let mut reached = spell_targets(
        actor,
        prepared,
        before.pre_combat,
        (before.slots, before.layout),
        unit,
    );
    // A spell that shares (ADR 0110) does to the caster's living summons
    // what it does to the caster.
    if let Some(uses) = prepared.spell.summons
        && uses.share
        && reached.contains(&actor)
    {
        reached.extend((0..before.pre_combat.len()).filter(|&unit| {
            let fighter = &before.pre_combat[unit];
            fighter.health > 0
                && fighter
                    .unit
                    .is_some_and(|state| state.owner == actor && state.kind == uses.summon)
        }));
    }
    for target in reached {
        queue_effects_on(
            actor,
            spell,
            (&prepared.spell.effects, 0),
            target,
            Source::Spell(spell),
            before,
            out,
        );
    }
    // A splash of a single-target cast at an enemy (ADR 0114).
    if prepared.spell.area.is_none()
        && let Some(target) = prepared.target_id
    {
        proc_step::queue_splash(actor, spell, &prepared.spell.effects, target, before, out);
    }
    // An area summon's minimum (ADR 0110: Reaper's Crescent's two), the
    // extras beside the first unit picked.
    let raised = &mut out.queued.summons[first_summon..];
    if let Some(first) = raised.first() {
        let total: u32 = raised
            .iter()
            .filter(|queued| queued.kind == first.kind)
            .map(|queued| queued.count)
            .sum();
        let missing = first.min_total.saturating_sub(total);
        raised[0].count += missing;
    }
}

/// Queues one tick of `actor`'s channel (ADR 0115): its effects for a
/// pulse, then when `complete` its `on_complete` effects, on the units its
/// area picks now (placed around the caster where it stands, or where it
/// stood as the channel began, the cast's point, when its pulses do not
/// follow) or on its target alone without an area, against the same
/// pre-damage state as every effect of the tick.
fn queue_channel_effects(
    actor: usize,
    prepared: &PreparedCast,
    (pulse, complete): (bool, bool),
    before: Before,
    out: &mut Outcome,
) {
    use crate::area::{Centre, Shape};
    let Some(channel) = prepared.spell.id.spell().channel.as_ref() else {
        return;
    };
    let mut placed = prepared.clone();
    if !channel.follow
        && let Some(area) = placed.spell.area.as_mut()
        && let Shape::Circle { centre, .. } = &mut area.shape
    {
        *centre = Centre::Point;
    }
    let before = Before {
        anchor: cast_placement(actor, &placed, before.pre_combat, None).map(|at| at.centre),
        ..before
    };
    let spell = placed.spell.id;
    let reached = spell_targets(
        actor,
        &placed,
        before.pre_combat,
        (before.slots, before.layout),
        None,
    );
    if pulse {
        for &target in &reached {
            queue_effects_on(
                actor,
                spell,
                (&placed.spell.effects, 0),
                target,
                Source::Spell(spell),
                before,
                out,
            );
        }
    }
    if complete {
        let first = placed.spell.completion_leaf();
        for &target in &reached {
            queue_effects_on(
                actor,
                spell,
                (&channel.on_complete, first),
                target,
                Source::Spell(spell),
                before,
                out,
            );
        }
    }
}

/// Queues `effects` of `actor`'s `spell` (numbered from `first_leaf` among
/// its leaves) on `target`: every effect in order, each `Conditional`
/// deciding its branch for that unit against the pre-damage state, auras
/// queued to land in 4c, and damage after count scaling, the caster's
/// passives, auras, and critical strikes and resilience when the data
/// enables them. Hits and heals carry `source`.
fn queue_effects_on(
    actor: usize,
    spell: SpellId,
    (effects, first_leaf): (&[SpellEffect], usize),
    target: usize,
    source: Source,
    before: Before,
    out: &mut Outcome,
) {
    let pre_combat = before.pre_combat;
    let caster = &pre_combat[actor];
    let view = |unit: usize| UnitView {
        id: unit,
        health: pre_combat[unit].health,
        max_health: pre_combat[unit].max_health(),
        auras: &pre_combat[unit].auras,
    };
    let bearer = &pre_combat[target];
    // Resolve the leaves to apply, each with its aura index.
    let mut resolved: Vec<(usize, &SpellEffect)> = Vec::new();
    let mut leaf = first_leaf;
    for effect in effects {
        match effect {
            SpellEffect::Conditional {
                condition,
                effects,
                otherwise,
            } => {
                // `Empowered` reads the spell being resolved (ADR 0114),
                // `IsCastTarget` the unit its cast names (ADR 0115, amended).
                let holds = if matches!(condition, crate::spells::SpellCondition::Empowered) {
                    crate::procs::empowered_through(&caster.auras, spell, before.cast_ticks)
                } else if matches!(condition, crate::spells::SpellCondition::IsCastTarget) {
                    before.cast_target == Some(target)
                } else {
                    conditions::holds_in(
                        condition,
                        view(actor),
                        Some(view(target)),
                        Some(pre_combat),
                    )
                };
                let first = leaf;
                let second = leaf + effects.len();
                let (start, taken) = if holds {
                    (first, effects)
                } else {
                    (second, otherwise)
                };
                resolved.extend(taken.iter().enumerate().map(|(i, e)| (start + i, e)));
                leaf = second + otherwise.len();
            }
            other => {
                resolved.push((leaf, other));
                // A shield's trigger effects follow it (ADR 0103).
                leaf += other.with_triggers().len();
            }
        }
    }
    let scaled = |amount: u32, scale: &Option<crate::spells::AmountScale>| {
        scale.as_ref().map_or(amount, |scale| {
            scale.amount(
                amount,
                conditions::count_own_auras(&bearer.auras, &scale.auras, actor),
            )
        })
    };
    let def = spell.spell();
    // The caster's modifiers of this spell change its direct amounts (ADR
    // 0114), and a splash deals its share; neither reaches what a proc
    // fires (its source is no cast of the spell).
    let modified = if !before.fired && matches!(source, Source::Spell(of) if of == spell) {
        crate::procs::amount_percent(&caster.auras, spell)
    } else {
        0
    };
    for (index, effect) in resolved {
        let leaf = def.leaf(index);
        // What a finisher adds for what it spent (ADR 0108).
        let bonus = leaf.per_spent.saturating_mul(before.spent);
        // A splash copy deals only damage (ADR 0114).
        if before.percent > 0 && !matches!(effect, SpellEffect::Damage { .. }) {
            continue;
        }
        if let Some(duration) = effect.aura_duration() {
            // A shield holds its amount, scaled against the state before
            // this tick's damage (ADR 0103); its cap applies as it lands.
            // A finisher's damage over time holds its pulse, and its
            // crowd control lasts longer (ADR 0108).
            let mut duration = duration;
            let amount = match effect {
                SpellEffect::Shield { amount, scale, .. } => {
                    let bonus = scale.map_or(0, |scale| {
                        // `PerSummon` counts the summons the cast consumed
                        // (ADR 0110).
                        scale.bonus(
                            (caster.health, caster.max_health()),
                            bearer.max_health(),
                            before.consumed,
                            before.trigger,
                        )
                    });
                    crate::procs::scaled(amount.saturating_add(bonus), modified)
                        .min(crate::data::MAX_AMOUNT)
                }
                // An ambush's damage over time holds its pulse raised by
                // the caster's ambush bonus (ADR 0112, the user's decision
                // 1 for the Nightblade: every Veil-breaking ability deals
                // more, Hollow Rend's wound too).
                SpellEffect::DamageOverTime { .. } if leaf.per_spent > 0 || before.ambush => {
                    let base = crate::auras::aura_spec(spell, index as u8).map_or(0, |spec| {
                        match spec.effect {
                            AuraEffect::DamageOverTime { per_pulse, .. } => per_pulse,
                            _ => 0,
                        }
                    });
                    let pulse = base.saturating_add(bonus);
                    let pulse = if before.ambush {
                        crate::auras::rated(pulse, caster.class_kit().ambush_percent as i32)
                    } else {
                        pulse
                    };
                    pulse.min(crate::data::MAX_AMOUNT)
                }
                SpellEffect::CrowdControl { .. } if leaf.has_steps() => {
                    duration = duration.saturating_add(leaf.step_ticks(before.spent)).min(
                        crate::auras::aura_spec(spell, index as u8)
                            .map_or(duration, |spec| spec.longest_ticks),
                    );
                    0
                }
                // Stealth drawn in combat lasts its combat time (ADR
                // 0112), and holds the time it was put on with.
                SpellEffect::Stealth { combat_ticks, .. } => {
                    if caster.tempo.in_combat() {
                        duration = (*combat_ticks).min(duration);
                    }
                    duration
                }
                _ => 0,
            };
            // Lands in 4c, after this tick's damage (ADR 0064).
            out.applications.push((
                target,
                Aura {
                    spell,
                    effect: index as u8,
                    caster: actor,
                    remaining_ticks: duration,
                    amount,
                },
            ));
            // A guard's mark lands with its order (below).
            if !matches!(effect, SpellEffect::CommandSummons { .. }) {
                continue;
            }
        }
        match effect {
            SpellEffect::Damage {
                amount,
                categories,
                scale,
            } => {
                // An immune target or a parry facing a weapon blow takes
                // nothing (ADR 0104); an effect in a school of its own
                // that is not physical is no weapon blow (ADR 0107); an
                // ambush of a class whose ambushes go unparried is parried
                // by none (`AmbushUnparried`).
                let parriable = leaf.weapon
                    && !(before.ambush && before.pre_combat[actor].class_kit().ambush_unparried);
                if let Some(event) = blow_outcome(before, (actor, target), categories, parriable)
                    .event(actor, target, source)
                {
                    out.events.push(event);
                    continue;
                }
                // Passives join the damage-done auras that count this blow,
                // the total clamped to `modifier_limits` (ADR 0098, ADR
                // 0103); then crits and resilience. 4c drains shields and
                // caps what reaches health.
                // An ambush deals its caster's ambush bonus more (ADR 0112).
                let ambush = if before.ambush {
                    caster.class_kit().ambush_percent as i32
                } else {
                    0
                };
                // Links and guards move part of it (ADR 0113).
                let (dealt, damage) = land_blow(
                    pre_combat,
                    before.rolls.tick,
                    Landing {
                        dealer: actor,
                        taker: target,
                        spell: Some(spell),
                        extra: ambush,
                        categories,
                        amount: {
                            let amount = crate::procs::scaled(
                                scaled(*amount, scale).saturating_add(bonus),
                                modified,
                            );
                            match before.percent {
                                0 => amount,
                                share => crate::links::percent_of(amount, share),
                            }
                        },
                        source,
                        roll: Some(Roll::Spell(before.rolls, spell, index)),
                        spare: None,
                        modified: false,
                        zero_hits: true,
                    },
                    out.events,
                    &mut out.queued.hit_categories,
                );
                // Leech (ADR 0113, M54): the caster heals for a share of
                // what the blow dealt after reductions.
                if leaf.leech_percent > 0 {
                    let leech = crate::links::percent_of(dealt, leaf.leech_percent);
                    if leech > 0 {
                        out.heals.push(QueuedHeal {
                            actor,
                            target: actor,
                            amount: leech,
                            done: healing_done(pre_combat, actor),
                            source,
                            echoes: false,
                            critical: false,
                        });
                    }
                }
                // The caster's mirrors standing by the target repeat a
                // mirrored ability's blow at their share, as their own
                // damage categories (ADR 0111, M42, amended: Umbral
                // Double's Shadow copies), which an immunity may refuse.
                // An area's copy is on the unit its cast names only
                // (Twilight Reel's main target, the user's decision 4).
                let named = before.cast_target.is_none_or(|named| named == target);
                for (mirror, share, copied) in
                    mirrors_of(pre_combat, actor, target, spell).filter(|_| named)
                {
                    let copy = (u64::from(damage) * u64::from(share) / 100) as u32;
                    if copy > 0 && bearer.auras.immunity().refuses_damage(copied) {
                        out.events.push(ArenaEvent::Immune {
                            actor: mirror,
                            target,
                            source,
                        });
                    } else if copy > 0 {
                        land_blow(
                            pre_combat,
                            before.rolls.tick,
                            Landing {
                                dealer: mirror,
                                taker: target,
                                spell: Some(spell),
                                extra: 0,
                                categories: copied,
                                amount: copy,
                                source,
                                roll: None,
                                spare: None,
                                modified: true,
                                zero_hits: false,
                            },
                            out.events,
                            &mut out.queued.hit_categories,
                        );
                    }
                }
                // A weapon effect that landed is a weapon blow (ADR 0108).
                if leaf.weapon {
                    out.queued.blows.push((actor, target, spell));
                }
            }
            SpellEffect::Heal { amount, scale } => {
                // A direct heal strikes critically by its healer's build
                // (ADR 0168), itself healed or another.
                let rules = crate::data::CombatData::embedded().rules();
                let (amount, critical) = before.rolls.heal(
                    rules,
                    crate::procs::scaled(scaled(*amount, scale).saturating_add(bonus), modified),
                    (actor, target),
                    spell,
                    index,
                    caster.stats.crit_permille(rules),
                );
                out.heals.push(QueuedHeal {
                    actor,
                    target,
                    amount,
                    done: healing_done(pre_combat, actor),
                    source,
                    echoes: true,
                    critical,
                });
            }
            // An enemy immune to harmful effects refuses an interrupt of its
            // cast or a strip, and an enemy's refresh does nothing to it
            // (ADR 0104).
            SpellEffect::Interrupt { .. }
                if before.still_casting[target] && refuses_harm(before, actor, target) =>
            {
                out.events.push(ArenaEvent::Immune {
                    actor,
                    target,
                    source,
                });
            }
            SpellEffect::Purge { .. } | SpellEffect::BreakShields
                if refuses_harm(before, actor, target) =>
            {
                out.events.push(ArenaEvent::Immune {
                    actor,
                    target,
                    source,
                });
            }
            SpellEffect::RefreshAura { .. } if refuses_harm(before, actor, target) => {}
            SpellEffect::Interrupt { lockout_ticks } if before.still_casting[target] => {
                let lockout_ticks = *lockout_ticks;
                // The first interrupter is credited; the longest lockout
                // holds.
                match &mut out.interrupts[target] {
                    Some(existing) => {
                        existing.lockout_ticks = existing.lockout_ticks.max(lockout_ticks);
                    }
                    slot @ None => {
                        *slot = Some(Interrupter {
                            actor,
                            spell,
                            lockout_ticks,
                        });
                    }
                }
            }
            SpellEffect::Purge { .. } | SpellEffect::BreakShields => {
                out.queued.purges.push((actor, spell, index, target));
            }
            SpellEffect::Cleanse { rule, .. } => {
                out.queued.cleanses.push((
                    actor,
                    spell,
                    target,
                    Removal::Dispel {
                        rule: *rule,
                        leaf: index,
                    },
                ));
            }
            SpellEffect::RefreshAura { spell: of } => {
                out.queued.refreshes.push((target, actor, *of));
            }
            // Another spell's aura, as that spell lands it (ADR 0118).
            SpellEffect::ApplyAura { spell: of, effect } => {
                if let Some(spec) = crate::auras::aura_spec(*of, *effect) {
                    out.applications.push((
                        target,
                        Aura {
                            spell: *of,
                            effect: *effect,
                            caster: actor,
                            remaining_ticks: spec.duration_ticks,
                            amount: 0,
                        },
                    ));
                }
            }
            // Health swaps land in 4c (ADR 0113).
            SpellEffect::SwapHealth { mode } if target != actor => {
                out.queued.swaps.push((actor, target, spell, *mode));
            }
            // Summons rise and orders land in 4c (ADR 0110).
            SpellEffect::Summon {
                summon,
                count,
                at,
                cost,
                min_total,
            } => {
                let (place, facing) = match at {
                    crate::data::SummonAt::Caster => (caster.position, caster.facing),
                    crate::data::SummonAt::Target => (bearer.position, bearer.facing),
                    crate::data::SummonAt::Point => {
                        (before.anchor.unwrap_or(caster.position), caster.facing)
                    }
                };
                let bound = (*at == crate::data::SummonAt::Target).then_some(target);
                out.queued.summons.push(QueuedSummon {
                    owner: actor,
                    spell,
                    kind: *summon,
                    count: *count,
                    place,
                    facing,
                    cost: *cost,
                    min_total: *min_total,
                    bound,
                });
            }
            SpellEffect::CommandSummons {
                summon,
                order,
                duration_ticks,
                swing_percent,
                max,
                within_mm,
                ..
            } => {
                use crate::data::OrderKind;
                use crate::summons::Order;
                let enemy = friendly(before.slots, actor, target) == Some(false);
                out.queued.commands.push(QueuedCommand {
                    owner: actor,
                    kind: *summon,
                    order: match order {
                        OrderKind::Attack => Order::Attack { target },
                        OrderKind::Guard => Order::Guard { ally: target },
                        OrderKind::Hold => Order::Hold { target },
                        // Harry an enemy, guard an ally, heel on the caster
                        // (ADR 0111).
                        OrderKind::ByTarget if target == actor => Order::Free,
                        OrderKind::ByTarget if enemy => Order::Attack { target },
                        OrderKind::ByTarget => Order::Guard { ally: target },
                    },
                    at: bearer.position,
                    ticks: *duration_ticks,
                    swing_percent: *swing_percent,
                    max: *max,
                    within: *within_mm,
                });
            }
            // An ability's gain is its caster's (ADR 0108), once per unit it
            // reaches; a trigger's goes to its recipient, which validation
            // makes the caster too.
            SpellEffect::GainResource { resource, amount } => {
                out.queued.gains.push((actor, *resource, *amount));
            }
            SpellEffect::RemoveControls { controls, slows } => {
                let controls = controls
                    .iter()
                    .fold(crate::auras::Controls::NONE, |set, &control| {
                        set.with_control(control)
                    });
                out.queued.cleanses.push((
                    actor,
                    spell,
                    target,
                    Removal::Controls {
                        controls,
                        slows: *slows,
                    },
                ));
            }
            SpellEffect::RemovePeriodicDamage { category } => {
                out.queued
                    .cleanses
                    .push((actor, spell, target, Removal::Periodic(*category)));
            }
            // A consume (ADR 0116, M61): the caster's auras of `of` on the
            // target go in 4c, and what their pulses had left lands now as
            // one blow of this spell, at `percent`, its categories the
            // first damage over time's of `of`; the blow takes the
            // caster's and the target's modifiers as it lands, as a pulse
            // would. Nothing without them; an immune target keeps them.
            SpellEffect::ConsumeAura { spell: of, percent } => {
                let mut counted = 0u64;
                let mut left = 0u64;
                for aura in bearer
                    .auras
                    .iter()
                    .filter(|aura| aura.caster == actor && aura.spell == *of)
                {
                    counted |= 1u64 << (aura.effect % 64);
                    left += u64::from(aura.remaining_damage());
                }
                if counted == 0 {
                    continue;
                }
                let categories = of
                    .spell()
                    .leaves()
                    .into_iter()
                    .find_map(|leaf| match leaf {
                        SpellEffect::DamageOverTime { categories, .. } => Some(&categories[..]),
                        _ => None,
                    })
                    .unwrap_or(&[]);
                let amount = crate::procs::scaled(
                    (left * u64::from(*percent) / 100).min(u64::from(crate::data::MAX_AMOUNT))
                        as u32,
                    modified,
                );
                if amount > 0
                    && let Some(event) = blow_outcome(before, (actor, target), categories, false)
                        .event(actor, target, source)
                {
                    out.events.push(event);
                    continue;
                }
                out.queued.consumes.push((actor, target, *of, counted));
                if amount == 0 {
                    continue;
                }
                land_blow(
                    pre_combat,
                    before.rolls.tick,
                    Landing {
                        dealer: actor,
                        taker: target,
                        spell: Some(spell),
                        extra: 0,
                        categories,
                        amount,
                        source,
                        roll: Some(Roll::Spell(before.rolls, spell, index)),
                        spare: None,
                        modified: false,
                        zero_hits: true,
                    },
                    out.events,
                    &mut out.queued.hit_categories,
                );
            }
            // Cooldown changes land in 4c (ADR 0114).
            SpellEffect::ReduceCooldown { .. } => {
                out.queued.cooldowns.push((target, spell, index));
            }
            // Moves of another unit (ADR 0106); the caster's own are
            // `queue_caster_move`'s.
            SpellEffect::Knockback { .. }
            | SpellEffect::Pull { .. }
            | SpellEffect::TeleportTarget { .. }
                if target != actor =>
            {
                if let Some(what) = forced_move(
                    actor,
                    spell,
                    effect,
                    target,
                    before,
                    &out.queued.taken_anchors,
                ) {
                    // The anchor it lands on serves one cast this tick
                    // (ADR 0117).
                    if let Moving::Teleport {
                        used: Some(used), ..
                    } = what
                    {
                        out.queued.taken_anchors.push(used);
                    }
                    out.queued.moves.push(QueuedMove {
                        actor,
                        spell,
                        unit: target,
                        what,
                    });
                }
            }
            _ => {}
        }
    }
}

/// Where `actor`'s knockback, pull or target teleport `effect` sends
/// `target` (ADR 0106), by the positions after this tick's movement: a
/// knockback `distance_mm` straight away from the caster, the area's
/// centre or along the caster's facing; a pull toward the caster, the
/// point in front of it or the area's centre, at most `distance_mm` and
/// `stop_mm` short; a teleport to the point in front of the caster that
/// the walls let it reach. `None` when it would not move.
fn forced_move(
    actor: usize,
    spell: SpellId,
    effect: &SpellEffect,
    target: usize,
    before: Before,
    taken: &[(usize, crate::anchors::Anchor)],
) -> Option<Moving> {
    use crate::forced::{KnockFrom, MotionGoal, PullTo, along, distance, short_of, toward};
    let caster = &before.pre_combat[actor];
    let at = before.pre_combat[target].position;
    let facing = crate::area::facing_direction(caster.facing);
    let centre = before.anchor.unwrap_or(caster.position);
    let timed = |kind, goal: Position, pace| {
        let length = distance(at, goal);
        (length > 0).then_some(Moving::Timed {
            kind,
            goal: MotionGoal::Point(goal),
            length,
            pace,
            untargetable: false,
        })
    };
    match *effect {
        SpellEffect::Knockback {
            distance_mm,
            from,
            pace,
        } => {
            let direction = match from {
                KnockFrom::Facing => facing,
                KnockFrom::Caster => {
                    crate::area::direction_to(caster.position, at).unwrap_or(facing)
                }
                KnockFrom::Centre => crate::area::direction_to(centre, at).unwrap_or(facing),
            };
            timed(
                Displacement::Knockback,
                along(at, direction, i64::from(distance_mm)),
                pace,
            )
        }
        SpellEffect::Pull {
            to,
            distance_mm,
            stop_mm,
            pace,
        } => {
            let end = match to {
                PullTo::Caster => short_of(at, caster.position, stop_mm),
                PullTo::CasterFront => along(caster.position, facing, i64::from(stop_mm)),
                PullTo::Centre => short_of(at, centre, stop_mm),
            };
            timed(Displacement::Pull, toward(at, end, distance_mm), pace)
        }
        SpellEffect::TeleportTarget {
            to: crate::forced::TargetTo::Anchor,
            ..
        } => {
            // Onto the newest anchor the spell finds (ADR 0117: Misplace).
            let used = newest_anchor(before.pre_combat, actor, spell, Some(target), taken)?;
            (used.1.centre != at).then_some(Moving::Teleport {
                to: used.1.centre,
                face: None,
                used: Some(used),
            })
        }
        SpellEffect::TeleportTarget { offset_mm, .. } => {
            let wanted = along(caster.position, facing, i64::from(offset_mm));
            let to = crate::forced::travel(before.layout, caster.position, wanted);
            (to != at).then_some(Moving::Teleport {
                to,
                face: None,
                used: None,
            })
        }
        _ => None,
    }
}

/// Queues `actor`'s own move from `prepared` (ADR 0106): a charge at its
/// target, a leap or dash (to the cast's point, or in the direction it
/// walked this tick, else by its facing), a teleport (to the point,
/// forward, behind or beside its target, as far as walls let it), or a
/// swap with its target.
fn queue_caster_move(
    actor: usize,
    prepared: &PreparedCast,
    effect: &SpellEffect,
    before: Before,
    out: &mut Outcome,
) {
    use crate::forced::{
        SelfGoal, Standing, TeleportTo, along, backward, distance, heading, travel,
    };
    // The caster's companion (ADR 0111): it leaps for a companion's move,
    // and is the place of a teleport to it or a swap with it.
    let companion = prepared
        .spell
        .relay
        .and_then(|relay| relay_companion(before.pre_combat, actor, relay));
    let mover = match *effect {
        SpellEffect::SelfMove {
            companion: true, ..
        } => match companion {
            Some(companion) => companion,
            None => return,
        },
        _ => actor,
    };
    let caster = &before.pre_combat[mover];
    let at = caster.position;
    let facing = crate::area::facing_direction(caster.facing);
    // Nothing moves to itself; a companion's move may go to its owner
    // (Stand Over on the keeper, decided 2026-12-14, proposed).
    let target = prepared.target_id.filter(|&target| target != mover);
    let what = match *effect {
        SpellEffect::SelfMove {
            kind,
            goal,
            pace,
            untargetable,
            ..
        } => {
            let (goal, length) = match goal {
                SelfGoal::Target { stop_mm } => {
                    let Some(target) = target else {
                        return;
                    };
                    let length =
                        distance(at, before.pre_combat[target].position).saturating_sub(stop_mm);
                    (
                        MotionGoal::Unit {
                            actor: target,
                            stop_mm,
                        },
                        length,
                    )
                }
                SelfGoal::Point => {
                    let Some(point) = prepared.point else {
                        return;
                    };
                    (MotionGoal::Point(point), distance(at, point))
                }
                SelfGoal::Movement {
                    distance_mm,
                    standing,
                } => {
                    let direction = heading(caster.momentum).unwrap_or(match standing {
                        Standing::Facing => facing,
                        Standing::Backward => backward(caster.facing),
                    });
                    (
                        MotionGoal::Point(along(at, direction, i64::from(distance_mm))),
                        distance_mm,
                    )
                }
            };
            if length == 0 {
                return;
            }
            Moving::Timed {
                kind,
                goal,
                length,
                pace,
                untargetable,
            }
        }
        SpellEffect::Teleport {
            to,
            distance_mm,
            offset_mm,
            ..
        } => match to {
            TeleportTo::Point => {
                let Some(point) = prepared.point else {
                    return;
                };
                Moving::Teleport {
                    to: point,
                    face: None,
                    used: None,
                }
            }
            TeleportTo::Forward => Moving::Teleport {
                to: travel(before.layout, at, along(at, facing, i64::from(distance_mm))),
                face: None,
                used: None,
            },
            // To the newest anchor found (ADR 0117: Stepthrough), else
            // forward as far as walls let it, if the data says how far.
            TeleportTo::Anchor => {
                match newest_anchor(
                    before.pre_combat,
                    actor,
                    prepared.spell.id,
                    prepared.target_id,
                    &out.queued.taken_anchors,
                ) {
                    Some(used) => {
                        // It serves one cast this tick.
                        out.queued.taken_anchors.push(used);
                        Moving::Teleport {
                            to: used.1.centre,
                            face: None,
                            used: Some(used),
                        }
                    }
                    None if distance_mm > 0 => Moving::Teleport {
                        to: travel(before.layout, at, along(at, facing, i64::from(distance_mm))),
                        face: None,
                        used: None,
                    },
                    None => return,
                }
            }
            TeleportTo::BehindTarget | TeleportTo::BesideTarget => {
                let Some(target) = target else {
                    return;
                };
                let unit = &before.pre_combat[target];
                let Some(landing) = beside_unit(before.layout, unit, at, to, offset_mm) else {
                    return;
                };
                // Behind it, it turns to face the target, wherever a wall
                // made it land.
                let face = to.faces_target().then(|| {
                    binary_atan2(
                        i64::from(landing.x) - i64::from(unit.position.x),
                        i64::from(landing.z) - i64::from(unit.position.z),
                    )
                });
                Moving::Teleport {
                    to: landing,
                    face,
                    used: None,
                }
            }
            // Beside the caster's companion (ADR 0111), as beside an ally.
            TeleportTo::Companion => {
                let Some(companion) = companion else {
                    return;
                };
                let unit = &before.pre_combat[companion];
                let Some(landing) =
                    beside_unit(before.layout, unit, at, TeleportTo::BesideTarget, offset_mm)
                else {
                    return;
                };
                Moving::Teleport {
                    to: landing,
                    face: None,
                    used: None,
                }
            }
        },
        // With its companion (ADR 0111) or its target.
        SpellEffect::Swap {
            companion: true, ..
        } => {
            let Some(with) = companion else {
                return;
            };
            Moving::Swap { with }
        }
        SpellEffect::Swap { .. } => {
            let Some(with) = target else {
                return;
            };
            Moving::Swap { with }
        }
        _ => return,
    };
    out.queued.moves.push(QueuedMove {
        actor,
        spell: prepared.spell.id,
        unit: mover,
        what,
    });
}

/// Where a teleport `offset_mm` behind (or beside) `unit` lands (ADR 0106):
/// behind it (beside it on the caster's side, standing at `caster`), else
/// on its flanks, else on the caster's side, the first that walls leave
/// room for without the two bodies overlapping; with none, the roomiest.
/// `None` when no way out from the unit is open at all.
fn beside_unit(
    layout: &Layout,
    unit: &Combatant,
    caster: Position,
    to: crate::forced::TeleportTo,
    offset_mm: u32,
) -> Option<Position> {
    use crate::area::{QUARTER_TURN, direction_to, facing_direction};
    use crate::forced::{TeleportTo, along, backward, distance, travel};
    let caster_side = direction_to(unit.position, caster);
    let first = match to {
        TeleportTo::BehindTarget => Some(backward(unit.facing)),
        _ => caster_side.or_else(|| Some(backward(unit.facing))),
    };
    let flank = |turn: u16| Some(facing_direction(unit.facing.wrapping_add(turn)));
    let room = (2 * BODY_RADIUS as u32).min(offset_mm);
    let mut roomiest: Option<(u32, Position)> = None;
    for direction in [
        first,
        flank(QUARTER_TURN),
        flank(QUARTER_TURN.wrapping_neg()),
        caster_side,
    ]
    .into_iter()
    .flatten()
    {
        let landing = travel(
            layout,
            unit.position,
            along(unit.position, direction, i64::from(offset_mm)),
        );
        let gap = distance(unit.position, landing);
        if gap >= room {
            return Some(landing);
        }
        if roomiest.is_none_or(|(best, _)| gap > best) {
            roomiest = Some((gap, landing));
        }
    }
    roomiest
        .filter(|&(gap, _)| gap > 0)
        .map(|(_, landing)| landing)
}

/// `owner`'s standing mirrors (ADR 0111, M42) bound to `target` that
/// repeat `spell`, with their share in percent and their copies' damage
/// categories, in actor order.
fn mirrors_of(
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

/// The damage-done percent of a blow from `dealer` to `taker` (of
/// `spell`, if a spell's, and `categories`): the dealer's damage-done
/// auras that count it, its passives (a spell's blow: with its
/// `TargetAurasDamage` ones, Virulent Load, read against the taker's
/// auras) and `extra` (an ambush's, ADR 0112), against the state before
/// this tick's damage (ADR 0103). A unit's damage to itself is never
/// changed so (Brimming's burn in Seamrend; ADR 0103 amended, proposed).
fn done_percent(
    pre_combat: &[Combatant],
    (dealer, taker): (usize, usize),
    (spell, extra): (Option<SpellId>, i32),
    categories: &[crate::spells::DamageCategory],
) -> i32 {
    if dealer == taker {
        return 0;
    }
    let blow = crate::auras::Blow {
        categories,
        dealer,
        taker,
        spell,
    };
    let from = &pre_combat[dealer];
    let passives = spell
        .map_or(0, |spell| {
            let kit = from.class_kit();
            let on_auras = kit
                .aura_damage
                .iter()
                .map(|bonus| bonus.percent_for(categories, dealer, &pre_combat[taker].auras))
                .fold(0, i32::saturating_add);
            kit.passives
                .damage_bonus_percent(spell, categories)
                .saturating_add(on_auras)
        })
        .saturating_add(extra);
    from.auras.damage_done_percent_for(blow, passives)
}

/// The damage-taken percent of `unit` against a blow from `dealer` (of
/// `spell` and `categories`): its damage-taken auras that count it, plus a
/// summon's own (ADR 0110; a companion's against an area's blows, ADR
/// 0111), against the state before this tick's damage (ADR 0103).
fn taken_percent(
    pre_combat: &[Combatant],
    (dealer, unit): (usize, usize),
    spell: Option<SpellId>,
    categories: &[crate::spells::DamageCategory],
) -> i32 {
    let blow = crate::auras::Blow {
        categories,
        dealer,
        taker: unit,
        spell,
    };
    let taker = &pre_combat[unit];
    let from_area = spell.is_some_and(|spell| spell.spell().area.is_some());
    let own = taker.unit.map_or(0, |unit| {
        let def = unit.kind.unit();
        match def.companion {
            Some(companion) if from_area => companion.area_taken_percent,
            _ => def.damage_taken_percent,
        }
    });
    taker.auras.damage_taken_percent_for_plus(blow, own)
}

/// What a direct blow's critical strike and resilience roll from (ADR
/// 0098, ADR 0168).
#[derive(Clone, Copy, Debug)]
enum Roll {
    /// A spell's direct blow, by its effect's index.
    Spell(Rolls, SpellId, usize),
    /// A weapon swing: a critical strike only.
    Swing(Rolls),
}

/// `damage` to `unit` after its build's defense (ADR 0168): the last cut
/// before shields. What a unit does to itself is not lessened.
fn defended(pre_combat: &[Combatant], dealer: usize, unit: usize, damage: u32) -> u32 {
    if dealer == unit {
        return damage;
    }
    let rules = crate::data::CombatData::embedded().rules();
    crate::formulas::defended_damage(damage, pre_combat[unit].stats.defense_permille(rules))
}

/// One blow for [`land_blow`] to send (ADR 0103, ADR 0113).
struct Landing<'a> {
    dealer: usize,
    taker: usize,
    /// The spell whose blow it is (its dealer's passives join) and an
    /// extra damage-done percent (an ambush's).
    spell: Option<SpellId>,
    extra: i32,
    categories: &'a [crate::spells::DamageCategory],
    /// Before modifiers; with `modified`, after them.
    amount: u32,
    source: Source,
    /// A direct blow's crit and resilience; none for a pulse or a copy.
    roll: Option<Roll>,
    /// The most it takes from the struck unit (a non-lethal pulse).
    spare: Option<u32>,
    /// `amount` already holds its modifiers (a mirror's copy).
    modified: bool,
    /// A `Hit` of 0 on the struck unit is still sent (a spell's blow or a
    /// swing; a pulse of nothing is not).
    zero_hits: bool,
}

/// Sends one blow's events (ADR 0113): the struck unit's `Hit` and, where
/// its links and guards move part of it, a `Transferred` and the
/// receiver's own `Hit` (or `Immune`) for each part, all credited to the
/// dealer. In order: redirects taken before reductions come off the
/// amount before modifiers (the receiver's own modifiers then apply to
/// its part); then the struck unit's modifiers, the dealer's Ruin (ADR
/// 0165), crits and resilience;
/// then redirects taken after reductions and an even share with its
/// linked group come off what is left (each receiver's own damage-taken
/// modifiers apply again). Each unit's own defense (ADR 0168) then lessens
/// what lands on it alone, never a part on its way to another. Moved parts
/// never move again (one hop); 4c drains each unit's shields. Returns what
/// the blow deals in all after reductions (before shields), and what it
/// would have dealt the struck unit without links and before its defense
/// (a mirror copies that, and the defense lessens the copy as it lands).
fn land_blow(
    pre_combat: &[Combatant],
    tick: u64,
    blow: Landing,
    events: &mut Vec<ArenaEvent>,
    hits: &mut Vec<u16>,
) -> (u32, u32) {
    // The blow's own categories, one set per `Hit` it sends, for the proc
    // step's category filters (ADR 0114: a spell's hit is its leaf's).
    let mask = blow
        .categories
        .iter()
        .fold(0u16, |mask, category| mask | category.bit());
    let start = events.len();
    let landed = send_blow(pre_combat, tick, blow, events);
    let sent = events[start..]
        .iter()
        .filter(|event| matches!(event, ArenaEvent::Hit { .. }))
        .count();
    hits.extend(std::iter::repeat_n(mask, sent));
    landed
}

/// [`land_blow`]'s events.
fn send_blow(
    pre_combat: &[Combatant],
    tick: u64,
    blow: Landing,
    events: &mut Vec<ArenaEvent>,
) -> (u32, u32) {
    use crate::data::RedirectStage;
    use crate::links::{Transfer, percent_of, split};
    let rules = crate::data::CombatData::embedded().rules();
    let (dealer, taker, categories) = (blow.dealer, blow.taker, blow.categories);
    let roll = |damage: u32| {
        // A build changes nothing a unit does to itself (ADR 0168).
        let (build, ruin) = if dealer == taker {
            (0, 0)
        } else {
            let stats = pre_combat[dealer].stats;
            (stats.crit_permille(rules), stats.ruin_permille(rules))
        };
        // Its dealer's Ruin (ADR 0165), once: a copy already holds it.
        let damage = if blow.modified {
            damage
        } else {
            crate::formulas::ruinous_damage(damage, ruin)
        };
        match blow.roll {
            Some(Roll::Spell(rolls, spell, effect)) => {
                rolls.damage(rules, damage, (dealer, taker), spell, effect, build)
            }
            Some(Roll::Swing(rolls)) => rolls.swing_damage(rules, damage, dealer, taker, build),
            None => (damage, false),
        }
    };
    let (done, taken) = if blow.modified {
        (0, 0)
    } else {
        (
            done_percent(
                pre_combat,
                (dealer, taker),
                (blow.spell, blow.extra),
                categories,
            ),
            taken_percent(pre_combat, (dealer, taker), blow.spell, categories),
        )
    };
    // Every part of the blow shares its one roll.
    let (full, critical) = roll(modified_damage(blow.amount, done, taken));
    let spare = |damage: u32| blow.spare.map_or(damage, |most| damage.min(most));
    // A unit's own blow on itself (Brimming's pulse) stays its own.
    let selfward = dealer == taker;
    let moves = if selfward {
        Vec::new()
    } else {
        crate::links::redirects(pre_combat, taker, tick, rules.links.max_redirect_percent)
    };
    let share = if selfward {
        None
    } else {
        crate::links::share_group(pre_combat, taker)
    };
    let hit = |target: usize, damage: u32| ArenaEvent::Hit {
        actor: dealer,
        target,
        damage,
        source: blow.source,
        critical,
    };
    if moves.is_empty() && share.is_none() {
        let damage = spare(defended(pre_combat, dealer, taker, full));
        if damage > 0 || blow.zero_hits {
            events.push(hit(taker, damage));
        }
        return (damage, full);
    }
    // (receiver, part, link, kind, before reductions)
    let mut parts: Vec<(usize, u32, Option<SpellId>, Transfer, bool)> = Vec::new();
    let mut base = blow.amount;
    // A copy already holds its modifiers: its redirects come off after.
    let before = |stage: RedirectStage| stage == RedirectStage::BeforeReductions && !blow.modified;
    for moving in moves.iter().filter(|moving| before(moving.stage)) {
        let (each, _) = split(
            percent_of(blow.amount, moving.percent),
            moving.receivers.len() as u32,
        );
        for &receiver in &moving.receivers {
            parts.push((receiver, each, moving.link, Transfer::Redirected, true));
            base = base.saturating_sub(each);
        }
    }
    let (mut struck, _) = roll(modified_damage(base, done, taken));
    let reference = struck;
    for moving in moves.iter().filter(|moving| !before(moving.stage)) {
        let (each, _) = split(
            percent_of(reference, moving.percent),
            moving.receivers.len() as u32,
        );
        for &receiver in &moving.receivers {
            parts.push((receiver, each, moving.link, Transfer::Redirected, false));
            struck = struck.saturating_sub(each);
        }
    }
    if let Some((link, members)) = share {
        // The remainder stays with the struck unit.
        let (each, _) = split(struck, members.len() as u32 + 1);
        for receiver in members {
            parts.push((receiver, each, Some(link), Transfer::Shared, false));
            struck = struck.saturating_sub(each);
        }
    }
    let struck = spare(defended(pre_combat, dealer, taker, struck));
    let mut total = struck;
    if struck > 0 || blow.zero_hits {
        events.push(hit(taker, struck));
    }
    // A blow that may not fell its target (a non-lethal pulse) fells no
    // receiver of its parts either: each keeps at least 1 health.
    let mut spared: Vec<(usize, u32)> = Vec::new();
    for (receiver, part, link, kind, before_reductions) in parts {
        if part == 0 {
            continue;
        }
        events.push(ArenaEvent::Transferred {
            actor: dealer,
            from: taker,
            to: receiver,
            amount: part,
            kind,
            link,
        });
        // The receiver's immunity takes its part whole (ADR 0104).
        if pre_combat[receiver]
            .auras
            .immunity()
            .refuses_damage(categories)
        {
            events.push(ArenaEvent::Immune {
                actor: dealer,
                target: receiver,
                source: blow.source,
            });
            continue;
        }
        let own = taken_percent(pre_combat, (dealer, receiver), blow.spell, categories);
        let mut damage = if before_reductions {
            roll(modified_damage(part, done, own)).0
        } else {
            modified_damage(part, 0, own)
        };
        damage = defended(pre_combat, dealer, receiver, damage);
        if blow.spare.is_some() {
            let at = match spared.iter().position(|&(unit, _)| unit == receiver) {
                Some(at) => at,
                None => {
                    spared.push((receiver, 0));
                    spared.len() - 1
                }
            };
            let room = pre_combat[receiver]
                .health
                .saturating_sub(1)
                .saturating_sub(spared[at].1);
            damage = damage.min(room);
            spared[at].1 += damage;
        }
        total = total.saturating_add(damage);
        events.push(hit(receiver, damage));
    }
    (total, full)
}

/// `amount` of healing from `healer` to `target` after the healer's
/// healing-done auras and passives (with their missing-health bonuses) and
/// the target's healing-taken auras (ADR 0103), against the state before
/// this tick's damage.
fn healing(pre_combat: &[Combatant], healer: usize, target: usize, amount: u32) -> u32 {
    crate::auras::modified_amount(
        amount,
        healing_done(pre_combat, healer),
        pre_combat[target].auras.healing_taken_percent(),
    )
}

/// `healer`'s healing-done percent: its auras and passives with their
/// missing-health bonuses (ADR 0103), before this tick's damage.
fn healing_done(pre_combat: &[Combatant], healer: usize) -> i32 {
    let from = &pre_combat[healer];
    let (health, max) = (from.health, from.max_health());
    let passives = from.class_kit().passives.healing_bonus_percent(
        health,
        max,
        companion_down(pre_combat, healer),
    );
    from.auras.healing_done_percent(health, max, passives)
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

/// How `shield`'s spell stacks it and the most it holds, in percent of
/// the bearer's maximum health (ADR 0103).
fn shield_stacking(shield: Aura) -> (crate::data::ShieldStack, Option<u32>) {
    match shield
        .spell
        .spell()
        .leaves()
        .get(usize::from(shield.effect))
    {
        Some(SpellEffect::Shield {
            stack, max_percent, ..
        }) => (*stack, *max_percent),
        _ => (crate::data::ShieldStack::Replace, None),
    }
}

/// `percent` of `max_health`, rounded down.
fn percent_of_health(max_health: u32, percent: u32) -> u32 {
    (u64::from(max_health) * u64::from(percent) / 100).min(u64::from(u32::MAX)) as u32
}

/// Why a shield left early (ADR 0103): each fires its own trigger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fired {
    /// Damage drained it to nothing (`on_depleted`).
    Depleted,
    /// An effect stripped it (`on_removed`).
    Removed,
}

/// The trigger `shield` fires for `why`, if its spell gives one, and the
/// leaf number of its first effect: a shield's trigger effects follow it
/// among its spell's leaves, `on_depleted` before `on_removed`.
fn shield_trigger(
    shield: Aura,
    why: Fired,
) -> Option<(&'static crate::spells::ShieldTrigger, usize)> {
    let leaves = shield.spell.spell().leaves();
    let SpellEffect::Shield {
        on_depleted,
        on_removed,
        ..
    } = leaves.get(usize::from(shield.effect))?
    else {
        return None;
    };
    let first = usize::from(shield.effect) + 1;
    match why {
        Fired::Depleted => on_depleted.as_ref().map(|trigger| (trigger, first)),
        Fired::Removed => on_removed.as_ref().map(|trigger| {
            (
                trigger,
                first
                    + on_depleted
                        .as_ref()
                        .map_or(0, |depleted| depleted.effects.len()),
            )
        }),
    }
}

/// A dispel's `on_each` triggers (ADR 0105) for its effect at `leaf` of
/// `spell`, each with the leaf number of its first effect: they follow the
/// dispel among its spell's leaves, in order.
fn dispel_triggers(
    spell: SpellId,
    leaf: usize,
) -> Vec<(&'static crate::spells::ShieldTrigger, usize)> {
    let leaves = spell.spell().leaves();
    let (Some(SpellEffect::Cleanse { on_each, .. }) | Some(SpellEffect::Purge { on_each, .. })) =
        leaves.get(leaf).copied()
    else {
        return Vec::new();
    };
    let mut first = leaf + 1;
    on_each
        .iter()
        .map(|trigger| {
            let at = first;
            first += trigger.effects.len();
            (trigger, at)
        })
        .collect()
}

/// The killing blow on `target`, who had `health` before this tick's
/// combat: the hit, in event order, that took the last of it.
///
/// Only hits take health today (health costs are never lethal). The slice
/// that adds spending health (Bloodbinder, 1.9) must keep a cost from
/// taking the last of it, or report it as a hit, so `Died` keeps its killer
/// (ADR 0096).
fn killing_blow(events: &[ArenaEvent], target: usize, health: u32) -> Option<(usize, Source)> {
    let mut remaining = health;
    events.iter().find_map(|event| match *event {
        ArenaEvent::Hit {
            actor,
            target: hit,
            damage,
            source,
            ..
        } if hit == target && damage > 0 && remaining > 0 => {
            remaining = remaining.saturating_sub(damage);
            (remaining == 0).then_some((actor, source))
        }
        _ => None,
    })
}

/// The events for `aura` landing on `target` as `landed` says: a replaced
/// aura's removal, the aura's own, and crowd control's.
fn push_landed(events: &mut Vec<ArenaEvent>, target: usize, aura: Aura, landed: Landed) {
    let duration_ticks = aura.remaining_ticks;
    if let Landed::Replaced(old) = landed {
        events.push(ArenaEvent::AuraRemoved {
            actor: old.caster,
            target,
            spell: old.spell,
            effect: old.effect,
            reason: AuraRemoval::Replaced,
        });
    }
    let (actor, spell, effect) = (aura.caster, aura.spell, aura.effect);
    events.push(if landed == Landed::Refreshed {
        ArenaEvent::AuraRefreshed {
            actor,
            target,
            spell,
            effect,
            duration_ticks,
        }
    } else {
        ArenaEvent::AuraApplied {
            actor,
            target,
            spell,
            effect,
            duration_ticks,
        }
    });
    if let Some(AuraEffect::Control(control)) = aura.spec().map(|spec| spec.effect) {
        events.push(ArenaEvent::ControlApplied {
            actor,
            target,
            spell,
            control,
            duration_ticks,
        });
    }
}

/// Takes `bearer`'s auras that `pick` chooses off as if their time ran out
/// (`AuraRemoved`, `Expired`): a threshold no longer met (ADR 0108).
fn cancel_like_expiry(
    fighter: &mut Combatant,
    bearer: usize,
    pick: impl Fn(&Aura) -> bool,
    events: &mut Vec<ArenaEvent>,
) {
    let mut gone = Vec::new();
    fighter.auras.remove_where(|aura| {
        let take = pick(aura);
        if take {
            gone.push(*aura);
        }
        take
    });
    for aura in gone {
        events.push(ArenaEvent::AuraRemoved {
            actor: aura.caster,
            target: bearer,
            spell: aura.spell,
            effect: aura.effect,
            reason: AuraRemoval::Expired,
        });
    }
}

/// Ends `bearer`'s auras that `pick` chooses early (ADR 0104), each with
/// an `AuraRemoved` (`Cancelled`).
fn cancel_auras(
    fighter: &mut Combatant,
    bearer: usize,
    pick: impl Fn(&Aura) -> bool,
    events: &mut Vec<ArenaEvent>,
) {
    let mut ended = Vec::new();
    fighter.auras.remove_where(|aura| {
        let ends = pick(aura);
        if ends {
            ended.push(*aura);
        }
        ends
    });
    for aura in ended {
        events.push(ArenaEvent::AuraRemoved {
            actor: aura.caster,
            target: bearer,
            spell: aura.spell,
            effect: aura.effect,
            reason: AuraRemoval::Cancelled,
        });
    }
}

/// How long `fighter` (actor `actor`) has borne its own stealth of `spell`
/// (ADR 0146), in ticks; `None` without one.
fn own_stealth_age(fighter: &Combatant, actor: usize, spell: SpellId) -> Option<u32> {
    fighter.auras.iter().find_map(|aura| {
        (aura.spell == spell
            && aura.caster == actor
            && matches!(
                aura.spec().map(|spec| spec.effect),
                Some(AuraEffect::Stealth(_))
            ))
        .then(|| aura.amount.saturating_sub(aura.remaining_ticks))
    })
}

impl Combatant {
    /// Whether a press of `spell` now would end this fighter's own stealth
    /// of it (ADR 0146: a toggle in its stealth) rather than cast it; bots
    /// leave such a press alone. `actor` is this fighter's index.
    pub fn toggles_off(&self, actor: usize, spell: SpellId) -> bool {
        spell.spell().toggle.is_some() && own_stealth_age(self, actor, spell).is_some()
    }
}

/// `bearer` acted with hostility (ADR 0104): each immunity of its that ends
/// on a hostile action ends, with every other aura its caster's spell left
/// on the bearer (a quickening that came with it).
fn end_on_hostile(fighter: &mut Combatant, bearer: usize, events: &mut Vec<ArenaEvent>) {
    let ending: Vec<(SpellId, usize)> = fighter
        .auras
        .iter()
        .filter(|aura| {
            matches!(
                aura.spec().map(|spec| spec.effect),
                Some(AuraEffect::Immunity(immunity)) if immunity.ends_on_hostile
            )
        })
        .map(|aura| (aura.spell, aura.caster))
        .collect();
    if !ending.is_empty() {
        cancel_auras(
            fighter,
            bearer,
            |aura| ending.contains(&(aura.spell, aura.caster)),
            events,
        );
    }
}

/// Ends `bearer`'s stealth (ADR 0112), each stealth aura with an
/// `AuraRemoved` (`Broken`). Says whether it was stealthed.
fn break_stealth(fighter: &mut Combatant, bearer: usize, events: &mut Vec<ArenaEvent>) -> bool {
    let mut broken = Vec::new();
    fighter.auras.remove_where(|aura| {
        let stealth = matches!(
            aura.spec().map(|spec| spec.effect),
            Some(AuraEffect::Stealth(_))
        );
        if stealth {
            broken.push(*aura);
        }
        stealth
    });
    for aura in &broken {
        events.push(ArenaEvent::AuraRemoved {
            actor: aura.caster,
            target: bearer,
            spell: aura.spell,
            effect: aura.effect,
            reason: AuraRemoval::Broken,
        });
    }
    !broken.is_empty()
}

/// Whether `actor` stands behind `target` (ADR 0112): in its rear half by
/// where both stood and where it faced as the tick began. Never itself.
fn behind_target(pre_combat: &[Combatant], actor: usize, target: usize) -> bool {
    actor != target
        && match (pre_combat.get(actor), pre_combat.get(target)) {
            (Some(me), Some(them)) => crate::area::behind(them.position, them.facing, me.position),
            _ => false,
        }
}

/// Whether `unit` is hidden from `observer` (ADR 0112): an enemy of it,
/// stealthed and farther than its detection radius.
fn hidden_from(slots: &[Slot], fighters: &[Combatant], observer: usize, unit: usize) -> bool {
    friendly(slots, observer, unit) == Some(false)
        && match (fighters.get(observer), fighters.get(unit)) {
            (Some(observer), Some(unit)) => crate::stealth::hidden_from(observer, unit),
            _ => false,
        }
}

/// Drops every enemy's aim at `unit` as it enters stealth (ADR 0112),
/// near or far: their engagements with it, and their summons' focus on it
/// and orders to attack or hold it. Their casts at it fail as they would
/// complete (`stealth::veiled_since`).
fn drop_enemy_aims(fighters: &mut [Combatant], slots: &[Slot], unit: usize) {
    for (other, fighter) in fighters.iter_mut().enumerate() {
        if friendly(slots, other, unit) != Some(false) {
            continue;
        }
        if fighter.engaged.is_some_and(|engaged| engaged.actor == unit) {
            fighter.engaged = None;
        }
        if let Some(state) = &mut fighter.unit {
            if state.focus == Some(unit) {
                state.focus = None;
            }
            // A mirror keeps the unit it repeats blows on (ADR 0111).
            if state.kind.unit().mirror.is_none()
                && matches!(
                    state.order,
                    crate::summons::Order::Attack { target } | crate::summons::Order::Hold { target }
                        if target == unit
                )
            {
                state.order = crate::summons::Order::Free;
                state.order_until = 0;
                state.swing_percent = 0;
            }
        }
    }
}

fn rejection_from(error: CastError) -> Rejection {
    match error {
        CastError::CasterDead | CastError::InvalidHealth => Rejection::InvalidActor,
        CastError::NotInKit => Rejection::NotInKit,
        CastError::InvalidTarget | CastError::TargetDead => Rejection::InvalidTarget,
        CastError::Untargetable => Rejection::Untargetable,
        CastError::CannotAct => Rejection::CannotAct,
        CastError::Timing(CastStateError::AlreadyCasting) => Rejection::AlreadyCasting,
        CastError::Timing(CastStateError::SpellCooldown { .. }) => Rejection::Cooldown,
        CastError::Timing(CastStateError::GlobalCooldown { .. }) => Rejection::GlobalCooldown,
        CastError::Timing(CastStateError::PassiveSpell) => Rejection::InvalidTarget,
        CastError::Silenced => Rejection::Silenced,
        CastError::Stunned => Rejection::Stunned,
        CastError::Disarmed => Rejection::Disarmed,
        CastError::Moving => Rejection::Moving,
        CastError::OutOfRange => Rejection::OutOfRange,
        CastError::TooClose => Rejection::TooClose,
        CastError::NoLineOfSight => Rejection::LineOfSight,
        CastError::NotFacing => Rejection::NotFacing,
        CastError::InvalidPoint => Rejection::InvalidPoint,
        CastError::NotEnoughResource(_)
        | CastError::InvalidResourceCost
        | CastError::NotEnoughHealth => Rejection::NotEnoughResource,
        CastError::ConditionNotMet | CastError::StateMismatch => Rejection::InvalidTarget,
    }
}

fn interrupt_reason_from(error: CastError) -> InterruptReason {
    match error {
        CastError::Moving => InterruptReason::Moved,
        CastError::Silenced => InterruptReason::Silenced,
        CastError::Stunned => InterruptReason::Stunned,
        CastError::Disarmed => InterruptReason::Disarmed,
        CastError::OutOfRange => InterruptReason::OutOfRange,
        CastError::NoLineOfSight => InterruptReason::LineOfSight,
        CastError::NotFacing => InterruptReason::NotFacing,
        CastError::TargetDead | CastError::InvalidTarget => InterruptReason::TargetDead,
        CastError::Untargetable => InterruptReason::Untargetable,
        CastError::CasterDead | CastError::InvalidHealth => InterruptReason::CasterDead,
        _ => InterruptReason::Cancelled,
    }
}

/// Lengthens the crowd control `caster`'s `spell` left on a unit by the
/// `ticks` of the move it starts on that unit, for each effect marked
/// `after_move` (ADR 0106): a root that lasts its full time after the pull
/// lands, not from the cast. An aura's time stays within
/// [`crate::auras::AuraSpec::longest_ticks`].
fn hold_through_move(auras: &mut crate::auras::Auras, spell: SpellId, caster: usize, ticks: u32) {
    let leaves = spell.spell().leaves();
    for slot in 0..auras.len() {
        let Some(aura) = auras.get_mut(slot) else {
            continue;
        };
        let after_move = leaves.get(usize::from(aura.effect)).is_some_and(|effect| {
            matches!(
                effect,
                SpellEffect::CrowdControl {
                    after_move: true,
                    ..
                }
            )
        });
        if aura.spell == spell && aura.caster == caster && after_move {
            aura.remaining_ticks = aura.remaining_ticks.saturating_add(ticks);
        }
    }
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
fn silence_blocks(fighter: &Combatant, spell: SpellId) -> bool {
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
fn disarm_blocks(fighter: &Combatant, spell: SpellId) -> bool {
    fighter.auras.controls().has(Control::Disarm) && spell.is_weapon_blow()
}

/// Whom a fleeing unit under `flight` runs from (ADR 0118): its caster, or
/// for `Companion` the companion its ability is relayed through while
/// that one stands (the caster while it is down).
fn flees_from(fighters: &[Combatant], flight: &Aura) -> usize {
    let rules = flight.spec().and_then(|spec| spec.hold);
    match rules.map(|rules| rules.flee_from) {
        Some(crate::spells::FleeFrom::Companion) => flight
            .spell
            .spell()
            .relay
            .and_then(|relay| companion_of(fighters, flight.caster, relay.summon))
            .unwrap_or(flight.caster),
        _ => flight.caster,
    }
}

/// A feared fighter at `at` runs straight away from `from` at full stick,
/// facing where it runs (ADR 0064). `None` when they stand on one spot.
fn flee(from: Position, at: Position) -> Option<(Axes, u16)> {
    let dx = i64::from(at.x) - i64::from(from.x);
    let dz = i64::from(at.z) - i64::from(from.z);
    // Squares of i32 differences fit in i128 (and their root in i64).
    let length = ((dx as i128 * dx as i128 + dz as i128 * dz as i128) as u128).isqrt() as i64;
    if length == 0 {
        return None;
    }
    let limit = i64::from(AXIS_LIMIT);
    let axes = Axes {
        x: (dx * limit / length) as i16,
        z: (dz * limit / length) as i16,
    };
    // Facing angle θ looks along (−sin θ, −cos θ).
    Some((axes, binary_atan2(-dx, -dz)))
}

/// `atan2(y, x)` as a binary angle (65536 units per turn), in integers only:
/// an octant fold and `atan t ≈ πt/4 + 0.273 t(1 − t)` (within about 0.25°).
pub(crate) fn binary_atan2(y: i64, x: i64) -> u16 {
    const ONE: i64 = 1 << 15;
    let (ax, ay) = (x.abs(), y.abs());
    if ax == 0 && ay == 0 {
        return 0;
    }
    let t = ax.min(ay) * ONE / ax.max(ay);
    let mut angle = (8_192 * t) / ONE + (2_847 * t * (ONE - t)) / (ONE * ONE);
    if ay > ax {
        angle = 16_384 - angle;
    }
    if x < 0 {
        angle = 32_768 - angle;
    }
    if y < 0 {
        angle = 65_536 - angle;
    }
    (angle & 0xFFFF) as u16
}

struct Fnv(u64);
impl Default for Fnv {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}
impl Fnv {
    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 ^= u64::from(byte);
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    /// A spell's index as a LEB128 varint: one byte below 128 (as the old
    /// `u8` spell ids hashed), so the hash of today's spells is unchanged,
    /// and no limit on how many there are (ADR 0093).
    fn write_spell(&mut self, spell: SpellId) {
        let mut index = spell.index();
        loop {
            let byte = (index & 0x7f) as u8;
            index >>= 7;
            if index == 0 {
                self.write(&[byte]);
                break;
            }
            self.write(&[byte | 0x80]);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::map::{Pillar, fixture};
    use crate::spells::max_resource;
    /// Floor half-extents of the synthetic fixture layout.
    const ARENA_X: i32 = 54_000;
    const ARENA_Z: i32 = 42_000;
    fn default_arena() -> Arena {
        Arena::practice(fixture(), 1).unwrap()
    }
    fn pillars() -> Vec<Pillar> {
        fixture().pillars
    }
    fn line_of_sight(a: Position, b: Position) -> bool {
        fixture().line_of_sight(a, b)
    }
    fn rejected(actor: usize, reason: Rejection) -> ArenaEvent {
        ArenaEvent::Rejected { actor, reason }
    }
    /// What the attack input's instant cast says as it goes off.
    fn attacked(actor: usize, target: usize) -> ArenaEvent {
        ArenaEvent::CastCompleted {
            actor,
            spell: SpellId::attack(),
            target: Some(target),
        }
    }
    /// Where the arena resource sits in a fighter's resources.
    fn mana_slot() -> usize {
        crate::spells::class_kit(Class::DEFAULT)
            .slot(Resource::Mana)
            .unwrap()
    }
    #[test]
    fn relayout_keeps_the_round_only_while_every_fighter_stays_walkable() {
        let mut arena = default_arena();
        arena.fighters[0].position = Position { x: 0, z: 0 };
        arena.fighters[0].health = 40;
        let mut moved = fixture();
        moved.pillars[0].center.x += 2_000;
        assert!(arena.relayout(moved.clone()));
        assert_eq!(arena.layout(), &moved);
        assert_eq!(arena.fighters()[0].health, 40);
        let mut covering = moved.clone();
        covering.pillars[0].center = Position { x: 0, z: 0 };
        assert!(!arena.relayout(covering));
        assert_eq!(arena.layout(), &moved, "a rejected layout changes nothing");
    }
    #[test]
    fn practice_sizes_reject_friendly_fire_and_finish_only_after_team_elimination() {
        assert!(Arena::practice(fixture(), 0).is_none());
        assert!(Arena::practice(fixture(), 4).is_none());
        for size in 1..=3 {
            let mut arena = Arena::practice(fixture(), size).unwrap();
            assert_eq!(arena.fighters().len(), size * 2);
            for fighter in &mut arena.fighters {
                fighter.position = Position { x: 0, z: 0 };
            }
            let mut replay = arena.clone();
            let mut commands = Vec::new();
            if size > 1 {
                let before = arena.clone();
                assert_eq!(arena.can_attack(0, 2), Err(Rejection::InvalidTarget));
                assert_eq!(
                    arena.step(&[ArenaCommand::Attack {
                        actor: 0,
                        target: 2
                    }]),
                    vec![rejected(0, Rejection::InvalidTarget)]
                );
                assert_eq!(arena.fighters, before.fighters);
                replay = arena.clone();
            }
            for target in (1..size * 2).step_by(2) {
                for _ in 0..pulses_to_kill() {
                    while arena.fighters[0].cooldown_remaining(SpellId::named("pulse")) > 0 {
                        commands.push(Vec::new());
                        arena.step(&[]);
                    }
                    let command = vec![ArenaCommand::Attack { actor: 0, target }];
                    arena.step(&command);
                    commands.push(command);
                }
                assert_eq!(
                    arena.result(),
                    (target == size * 2 - 1).then_some(RoundResult::Won { team: 0 })
                );
                if arena.result().is_none() {
                    assert_eq!(arena.can_attack(0, target), Err(Rejection::InvalidTarget));
                    assert_eq!(arena.can_attack(target, 0), Err(Rejection::InvalidActor));
                    let frozen = arena.fighters[target].clone();
                    arena.step(&[
                        ArenaCommand::Move {
                            actor: target,
                            x: 1000,
                            z: 0,
                        },
                        ArenaCommand::Jump { actor: target },
                    ]);
                    commands.push(vec![
                        ArenaCommand::Move {
                            actor: target,
                            x: 1000,
                            z: 0,
                        },
                        ArenaCommand::Jump { actor: target },
                    ]);
                    assert_eq!(arena.fighters[target], frozen);
                }
            }
            for command in commands {
                replay.step(&command);
            }
            assert_eq!(arena, replay);
        }
    }
    use super::*;
    fn forward() -> ArenaCommand {
        ArenaCommand::Move {
            actor: 0,
            x: 0,
            z: -1000,
        }
    }
    const ATTACK: ArenaCommand = ArenaCommand::Attack {
        actor: 0,
        target: 1,
    };
    const JUMP: ArenaCommand = ArenaCommand::Jump { actor: 0 };

    #[test]
    fn jump_preserves_takeoff_momentum_until_exact_landing() {
        let mut arena = default_arena();
        arena.step(&[forward(), JUMP]);
        let takeoff = arena.fighters[0].position;
        assert_eq!(arena.fighters[0].height, JUMP_SPEED);
        let mut apex = JUMP_SPEED;
        let mut ticks = 1;
        while arena.fighters[0].height > 0 {
            // Opposite movement and repeated jump cannot steer, brake or boost.
            assert!(
                arena
                    .step(&[
                        ArenaCommand::Move {
                            actor: 0,
                            x: 0,
                            z: 1000
                        },
                        JUMP
                    ])
                    .contains(&rejected(0, Rejection::Airborne))
            );
            ticks += 1;
            apex = apex.max(arena.fighters[0].height);
            assert!(ticks < 30);
        }
        assert_eq!(ticks, 25);
        assert_eq!(apex, 1560);
        assert_eq!(arena.fighters[0].position.z, takeoff.z - 24 * MOVE_PER_TICK);
        assert_eq!(arena.fighters[0].vertical_velocity, 0);
        let landed = arena.fighters[0].position;
        arena.step(&[]);
        assert_eq!(arena.fighters[0].position, landed);
        assert_eq!(arena.step(&[JUMP]), vec![ArenaEvent::Jumped { actor: 0 }]);
    }

    #[test]
    fn stationary_jump_has_no_stale_momentum_and_cannot_double_jump() {
        let mut arena = default_arena();
        arena.step(&[forward()]);
        let before = arena.fighters[0].position;
        assert_eq!(
            arena.step(&[JUMP, JUMP]),
            vec![
                rejected(0, Rejection::Duplicate),
                ArenaEvent::Jumped { actor: 0 }
            ]
        );
        for _ in 0..30 {
            arena.step(&[]);
        }
        assert_eq!(arena.fighters[0].position, before);
        assert_eq!(arena.fighters[0].height, 0);
        assert_eq!(
            arena.step(&[ArenaCommand::Jump { actor: usize::MAX }]),
            vec![rejected(usize::MAX, Rejection::InvalidActor)]
        );
        arena.result = Some(RoundResult::Won { team: 1 });
        assert_eq!(arena.step(&[JUMP]), vec![rejected(0, Rejection::MatchOver)]);
    }

    #[test]
    fn jumping_keeps_planar_combat_and_airborne_command_budgets() {
        let mut arena = default_arena();
        arena.fighters[0].position = Position { x: 0, z: 0 };
        arena.fighters[1].position = Position { x: 0, z: -3_000 };
        arena.step(&[forward(), JUMP]);
        assert_eq!(arena.can_attack(0, 1), Ok(()));
        let before = arena.fighters[0].position;
        let events = arena.step(&[
            ArenaCommand::Move {
                actor: 0,
                x: i16::MAX,
                z: 0,
            },
            forward(),
            forward(),
            ArenaCommand::Attack {
                actor: 1,
                target: 0,
            },
        ]);
        // One movement per slot: the first (malformed) one is kept and
        // rejected, so the extra ones cannot replace it.
        assert_eq!(
            events,
            vec![
                rejected(0, Rejection::Duplicate),
                rejected(0, Rejection::Duplicate),
                rejected(0, Rejection::InvalidMovement),
                attacked(1, 0),
                ArenaEvent::Hit {
                    actor: 1,
                    target: 0,
                    damage: attack_damage(),
                    source: Source::Spell(SpellId::attack()),
                    critical: false,
                },
            ]
        );
        assert_eq!(
            arena.fighters[0].health,
            max_health(crate::classes::Class::DEFAULT) - attack_damage()
        );
        assert_eq!(arena.fighters[0].position.z, before.z - MOVE_PER_TICK);
        assert!(arena.fighters[0].height > 0);
        arena.result = Some(RoundResult::Won { team: 1 });
        let frozen = arena.fighters.clone();
        arena.step(&[forward(), JUMP]);
        assert_eq!(arena.fighters, frozen);
        arena = default_arena();
        assert!(arena.fighters.iter().all(|f| f.height == 0
            && f.vertical_velocity == 0
            && f.momentum == Position { x: 0, z: 0 }));
    }

    #[test]
    fn airborne_collision_speed_and_replay_are_bounded() {
        for start in [
            Position {
                x: ARENA_X - BODY_RADIUS - 200,
                z: 0,
            },
            // Running diagonally into the far corner pillar.
            Position {
                x: pillars()[3].center.x - pillars()[3].half_x - BODY_RADIUS - 500,
                z: pillars()[3].center.z,
            },
        ] {
            let mut a = default_arena();
            a.fighters[0].position = start;
            let mut b = a.clone();
            let mut previous = start;
            for tick in 0..35 {
                let mut commands = vec![ArenaCommand::Move {
                    actor: 0,
                    x: 1000,
                    z: 1000,
                }];
                if tick == 0 {
                    commands.push(JUMP);
                }
                assert_eq!(a.step(&commands), b.step(&commands));
                assert_eq!(a, b);
                let fighter = a.fighters[0].clone();
                assert!(
                    fighter.position.distance_squared(previous) <= i64::from(MOVE_PER_TICK).pow(2)
                );
                assert!(fighter.position.x <= ARENA_X - BODY_RADIUS);
                assert!(fighter.position.z <= ARENA_Z - BODY_RADIUS);
                assert!(
                    !pillars()
                        .iter()
                        .any(|p| p.contains(fighter.position, BODY_RADIUS))
                );
                previous = fighter.position;
            }
        }
    }
    /// How many Pulses fell a fighter of the default class, from the data.
    fn pulses_to_kill() -> u32 {
        max_health(crate::classes::Class::DEFAULT).div_ceil(attack_damage())
    }

    #[test]
    fn attack_checks_range_cooldown_and_match_end() {
        let mut arena = default_arena();
        assert_eq!(
            arena.step(&[ATTACK]),
            vec![rejected(0, Rejection::OutOfRange)]
        );
        let gap = arena.fighters()[0].position.z - arena.fighters()[1].position.z;
        for _ in 0..(gap - attack_range()) / MOVE_PER_TICK + 1 {
            arena.step(&[forward()]);
        }
        arena.step(&[ATTACK]);
        assert_eq!(
            arena.fighters()[1].health,
            max_health(crate::classes::Class::DEFAULT) - attack_damage()
        );
        assert_eq!(
            arena.fighters()[0].cooldown_remaining(SpellId::named("pulse")),
            SpellId::named("pulse").spell().cooldown_ticks - 1
        );
        while arena.fighters()[0].cooldown_remaining(SpellId::named("pulse")) > 0 {
            assert_eq!(
                arena.step(&[ATTACK]),
                vec![rejected(0, Rejection::Cooldown)]
            );
        }
        // The rest of the Pulses it takes to fell the opponent.
        for _ in 1..pulses_to_kill() {
            while arena.fighters()[0].cooldown_remaining(SpellId::named("pulse")) > 0 {
                arena.step(&[]);
            }
            arena.step(&[ATTACK]);
        }
        assert_eq!(arena.result(), Some(RoundResult::Won { team: 0 }));
        assert_eq!(
            arena.step(&[forward(), ATTACK]),
            vec![rejected(0, Rejection::MatchOver); 2]
        );
        assert_eq!(arena.fighters()[1].health, 0);
    }
    #[test]
    fn invalid_inputs_and_diagonal_speed_are_bounded() {
        let mut arena = default_arena();
        assert_eq!(
            arena.step(&[
                ArenaCommand::Move {
                    actor: usize::MAX,
                    x: 0,
                    z: 0
                },
                ArenaCommand::Move {
                    actor: 0,
                    x: i16::MAX,
                    z: 0
                },
                ArenaCommand::Attack {
                    actor: 0,
                    target: 0
                }
            ]),
            vec![
                rejected(usize::MAX, Rejection::InvalidActor),
                rejected(0, Rejection::InvalidMovement),
                rejected(0, Rejection::InvalidTarget)
            ]
        );
        let before = arena.fighters()[0].position;
        arena.step(
            &[ArenaCommand::Move {
                actor: 0,
                x: 1000,
                z: 1000,
            }; 5],
        );
        assert!(
            arena.fighters()[0].position.distance_squared(before)
                <= i64::from(MOVE_PER_TICK).pow(2)
        );
    }
    #[test]
    fn pillars_block_movement_and_attacks() {
        for pillar in pillars() {
            for (x, z) in [(0, 1), (0, -1), (1, 0), (-1, 0)] {
                let mut arena = default_arena();
                let offset = pillar.half_x + 1_000;
                arena.fighters[0].position = Position {
                    x: pillar.center.x + x * offset,
                    z: pillar.center.z + z * offset,
                };
                arena.fighters[1].position = Position {
                    x: pillar.center.x - x * offset,
                    z: pillar.center.z - z * offset,
                };
                assert!(!line_of_sight(
                    arena.fighters()[0].position,
                    arena.fighters()[1].position
                ));
                for _ in 0..100 {
                    arena.step(&[ArenaCommand::Move {
                        actor: 0,
                        x: -1000 * x as i16,
                        z: -1000 * z as i16,
                    }]);
                    assert!(!pillar.contains(arena.fighters()[0].position, BODY_RADIUS));
                }
                let stopped = arena.fighters()[0].position;
                let clearance =
                    (stopped.x - pillar.center.x).abs() + (stopped.z - pillar.center.z).abs();
                assert!(clearance > pillar.half_x + BODY_RADIUS);
                assert!(clearance <= pillar.half_x + BODY_RADIUS + MOVE_PER_TICK);
            }
            // Within range, a sight line clipping a hexagon corner is still
            // rejected, while one passing beside it, where a square pillar's
            // corner used to be, is clear.
            let mut arena = default_arena();
            let (cx, cz, h) = (pillar.center.x, pillar.center.z, pillar.half_x);
            arena.fighters[0].position = Position {
                x: cx + h - 300,
                z: cz - 2_000,
            };
            arena.fighters[1].position = Position {
                x: cx + h - 300,
                z: cz + 2_000,
            };
            assert_eq!(arena.can_attack(0, 1), Err(Rejection::LineOfSight));
            arena.fighters[0].position = Position {
                x: cx + h - 300,
                z: cz + pillar.half_z - 500,
            };
            arena.fighters[1].position = Position {
                x: cx + h - 2_300,
                z: cz + pillar.half_z + 1_500,
            };
            assert_eq!(arena.can_attack(0, 1), Ok(()));
            // A segment touching the edge is blocked too.
            assert!(!line_of_sight(
                Position {
                    x: pillar.center.x + pillar.half_x,
                    z: pillar.center.z + pillar.half_x + 1_000
                },
                Position {
                    x: pillar.center.x + pillar.half_x,
                    z: pillar.center.z - pillar.half_x - 1_000
                }
            ));
        }
        assert!(line_of_sight(
            Position { x: 0, z: ARENA_Z },
            Position { x: 0, z: -ARENA_Z }
        ));
        // Sight lines that touch the pit wall are blocked, like pillar edges.
        assert!(line_of_sight(
            Position {
                x: -ARENA_X + 1,
                z: 0
            },
            Position {
                x: ARENA_X - 1,
                z: 0
            }
        ));
        assert!(!line_of_sight(
            Position { x: -ARENA_X, z: 0 },
            Position { x: ARENA_X, z: 0 }
        ));
    }
    /// The heading that looks along (`x`, `z`).
    fn looking(x: i16, z: i16) -> u16 {
        binary_atan2(-i64::from(x), -i64::from(z))
    }

    #[test]
    fn hexagonal_pillars_stop_a_straight_run_and_let_a_glancing_one_by() {
        let pillar = pillars()[0];
        let Position { x: cx, z: cz } = pillar.center;
        let run = |start: Position, x: i16, z: i16, ticks: usize| {
            let mut arena = default_arena();
            arena.fighters[0].position = start;
            arena.fighters[0].facing = looking(x, z);
            let mut previous = start;
            for _ in 0..ticks {
                arena.step(&[ArenaCommand::Move { actor: 0, x, z }]);
                let now = arena.fighters()[0].position;
                assert!(!pillar.contains(now, BODY_RADIUS), "{now:?}");
                assert!(now.distance_squared(previous) <= i64::from(MOVE_PER_TICK).pow(2));
                previous = now;
            }
            previous
        };
        // Clipping the corner on the pillar's +X side while running north
        // to south: the body rounds it and carries on past the pillar.
        let past = run(
            Position {
                x: cx + pillar.half_x + BODY_RADIUS - 300,
                z: cz - 4_000,
            },
            0,
            1000,
            40,
        );
        assert!(past.z > cz + 4_000, "{past:?}");
        // Running into a slanted face stops at it (ADR 0190); grazing it
        // keeps most of the speed along the face.
        let start = Position {
            x: cx + 3_400 + BODY_RADIUS + 400,
            z: cz + 2_200 + BODY_RADIUS + 400,
        };
        let end = run(start, -1000, 300, 20);
        let on_line = i64::from(end.z - start.z) * 1000 + i64::from(end.x - start.x) * 300;
        assert!(on_line.abs() < 5_000, "pushed aside to {end:?}");
        assert_eq!(run(end, -1000, 300, 20), end);
        let travelled = run(start, -1000, 1000, 20).distance_squared(start).isqrt();
        assert!(travelled > 20 * i64::from(MOVE_PER_TICK) / 3, "{travelled}");
    }
    #[test]
    fn replay_and_world_bounds_are_repeatable() {
        // Use the open middle lane so this tests the wall, not a pillar.
        let mut a = default_arena();
        a.fighters[0].position = Position { x: 0, z: 0 };
        let mut b = default_arena();
        b.fighters[0].position = Position { x: 0, z: 0 };
        for _ in 0..ARENA_X / MOVE_PER_TICK + 10 {
            let commands = [
                ArenaCommand::Move {
                    actor: 0,
                    x: 1000,
                    z: 0,
                },
                ATTACK,
            ];
            assert_eq!(a.step(&commands), b.step(&commands));
            assert_eq!(a, b);
        }
        assert_eq!(a.fighters()[0].position.x, ARENA_X - BODY_RADIUS);
    }

    #[test]
    fn all_walls_bound_movement_and_spawns_are_clear() {
        for size in 1..=3 {
            for (index, fighter) in Arena::practice(fixture(), size)
                .unwrap()
                .fighters()
                .iter()
                .enumerate()
            {
                assert!(fixture().walkable(fighter.position));
                // Every team starts in its own room, behind the pit wall.
                let sign = if index % 2 == 0 { 1 } else { -1 };
                assert!(fighter.position.z * sign > ARENA_Z);
            }
        }
        // Beside the gateways the pit wall is solid.
        let beside_gate = 10_000;
        for (x, z) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let mut arena = default_arena();
            arena.fighters[0].position = Position {
                x: if x == 0 { beside_gate } else { 0 },
                z: 0,
            };
            arena.fighters[0].facing = looking(x, z);
            for _ in 0..ARENA_X / MOVE_PER_TICK + 10 {
                arena.step(&[ArenaCommand::Move {
                    actor: 0,
                    x: x * 1000,
                    z: z * 1000,
                }]);
            }
            assert_eq!(
                arena.fighters()[0].position,
                Position {
                    x: if x == 0 {
                        beside_gate
                    } else {
                        i32::from(x) * (ARENA_X - BODY_RADIUS)
                    },
                    z: i32::from(z) * (ARENA_Z - BODY_RADIUS),
                }
            );
        }
    }

    #[test]
    fn starting_rooms_open_onto_the_floor_only_through_their_width() {
        let run = |start: Position, x: i16, z: i16, ticks: i32| {
            let mut arena = default_arena();
            arena.fighters[0].position = start;
            arena.fighters[0].facing = looking(x, z);
            for _ in 0..ticks {
                arena.step(&[ArenaCommand::Move { actor: 0, x, z }]);
            }
            arena.fighters()[0].position
        };
        let room = &fixture().rooms[0];
        let (half, depth) = (room.width / 2, room.depth);
        let room_back = ARENA_Z + depth - BODY_RADIUS;
        // Out of the friendly room and across the floor into the other room.
        let spawn = default_arena().fighters()[0].position;
        let crossed = run(spawn, 0, -1000, 2 * (ARENA_Z + depth) / MOVE_PER_TICK);
        assert_eq!(
            crossed,
            Position {
                x: 0,
                z: -room_back
            }
        );
        // From the floor straight into the friendly room's back wall.
        assert_eq!(
            run(Position { x: 0, z: 0 }, 0, 1000, 400),
            Position { x: 0, z: room_back }
        );
        // The room is a straight corridor: its sides continue the opening's
        // edges all the way back, with no wider pockets.
        for z in [ARENA_Z + 700, room_back] {
            assert_eq!(
                run(Position { x: 0, z }, 1000, 0, 100),
                Position {
                    x: half - BODY_RADIUS,
                    z
                }
            );
        }
        // Sight passes straight through the opening but not the pit wall.
        let inside = Position {
            x: 0,
            z: ARENA_Z + 5_000,
        };
        assert!(line_of_sight(
            inside,
            Position {
                x: 0,
                z: ARENA_Z - 3_000
            }
        ));
        assert!(!line_of_sight(
            Position {
                x: 2_000,
                z: ARENA_Z + 5_000
            },
            Position {
                x: 8_000,
                z: ARENA_Z - 3_000
            }
        ));
        // Both rooms see each other straight down their openings.
        assert!(line_of_sight(inside, Position { x: 0, z: -inside.z }));
    }

    /// Places every fighter on the open floor, `spacing` mm apart along X,
    /// all within range and sight of each other.
    fn close_quarters(team_size: usize, spacing: i32) -> Arena {
        let mut arena = Arena::practice(fixture(), team_size).unwrap();
        // Exact health below (ADR 0191).
        arena.health_permille = 0;
        for (index, fighter) in arena.fighters.iter_mut().enumerate() {
            fighter.position = Position {
                x: index as i32 * spacing,
                z: 0,
            };
        }
        arena
    }

    #[test]
    fn restored_mid_cast_fighter_pays_exactly_once_on_completion() {
        use crate::spells::SpellId;

        // A reconnect or replay restores a fighter mid-cast with a part-spent
        // pool on a tick that never regenerates before completion.
        let mut original = close_quarters(1, 10_000);
        original.fighters[0].set_resource(crate::classes::Resource::Mana, 50);
        original.fighters[0].active_cast = Some(ActiveCastState {
            spell: SpellId::named("rift_bolt"),
            target: Some(1),
            point: None,
            remaining_ticks: 2,
            total_ticks: SpellId::named("rift_bolt").spell().cast_ticks,
        });
        original.fighters[0].gcd_remaining = 0;
        let mut restored = Arena::restore(
            original.layout().clone(),
            1,
            original.fighters().to_vec(),
            None,
        )
        .unwrap();
        assert_eq!(restored.step(&[]), vec![]);
        assert_eq!(
            restored.fighters()[0].resource(crate::classes::Resource::Mana),
            50
        );
        let events = restored.step(&[]);
        assert!(events.contains(&ArenaEvent::CastCompleted {
            actor: 0,
            spell: SpellId::named("rift_bolt"),
            target: Some(1),
        }));
        // Tick 2 completes (tick 3 regenerates +1 at its end).
        assert_eq!(
            restored.fighters()[0].resource(crate::classes::Resource::Mana),
            50 - SpellId::named("rift_bolt")
                .spell()
                .cost(crate::classes::Resource::Mana)
                + 1
        );
        for _ in 0..10 {
            restored.step(&[]);
        }
        assert!(
            restored.fighters()[0].resource(crate::classes::Resource::Mana)
                > 50 - SpellId::named("rift_bolt")
                    .spell()
                    .cost(crate::classes::Resource::Mana),
            "never charged twice"
        );
    }

    #[test]
    fn simultaneous_lethal_hits_both_land_and_draw() {
        let mut arena = close_quarters(1, 3_000);
        arena.fighters[0].health = attack_damage();
        arena.fighters[1].health = attack_damage();
        let mut swapped = arena.clone();
        let commands = [
            ArenaCommand::Attack {
                actor: 0,
                target: 1,
            },
            ArenaCommand::Attack {
                actor: 1,
                target: 0,
            },
        ];
        let events = arena.step(&commands);
        let mut reversed = commands;
        reversed.reverse();
        assert_eq!(swapped.step(&reversed), events, "list order is irrelevant");
        assert_eq!(arena, swapped);
        assert_eq!(
            events,
            vec![
                attacked(0, 1),
                ArenaEvent::Hit {
                    actor: 0,
                    target: 1,
                    damage: attack_damage(),
                    source: Source::Spell(SpellId::attack()),
                    critical: false,
                },
                attacked(1, 0),
                ArenaEvent::Hit {
                    actor: 1,
                    target: 0,
                    damage: attack_damage(),
                    source: Source::Spell(SpellId::attack()),
                    critical: false,
                },
                ArenaEvent::Died {
                    actor: 0,
                    killer: Some(1),
                    source: Some(Source::Spell(SpellId::attack())),
                },
                ArenaEvent::Died {
                    actor: 1,
                    killer: Some(0),
                    source: Some(Source::Spell(SpellId::attack())),
                },
                ArenaEvent::Finished(RoundResult::Draw),
            ]
        );
        assert_eq!(arena.result(), Some(RoundResult::Draw));
        assert!(arena.fighters.iter().all(|fighter| fighter.health == 0));
        // A finished round refuses everything and only advances the clock.
        let tick = arena.tick();
        assert_eq!(
            arena.step(&commands),
            vec![
                rejected(0, Rejection::MatchOver),
                rejected(1, Rejection::MatchOver)
            ]
        );
        assert_eq!(arena.tick(), tick + 1);
    }

    #[test]
    fn focus_fire_hits_are_independent_and_the_last_standing_team_wins() {
        // 2v2: both enemies strike actor 0 (more than one hit's health, less
        // than two hits') and actor 2 strikes
        // back at actor 1 on the same tick. Each hit is judged on the shared
        // pre-attack state, so both land, actor 0 falls, and actor 0's own
        // attack still resolves because it acted in the same tick.
        let mut arena = close_quarters(2, 1_000);
        arena.fighters[0].health = attack_damage() + attack_damage() / 5;
        let commands = [
            ArenaCommand::Attack {
                actor: 3,
                target: 0,
            },
            ArenaCommand::Attack {
                actor: 1,
                target: 0,
            },
            ArenaCommand::Attack {
                actor: 0,
                target: 1,
            },
        ];
        let events = arena.step(&commands);
        assert_eq!(
            events,
            vec![
                attacked(0, 1),
                ArenaEvent::Hit {
                    actor: 0,
                    target: 1,
                    damage: attack_damage(),
                    source: Source::Spell(SpellId::attack()),
                    critical: false,
                },
                attacked(1, 0),
                ArenaEvent::Hit {
                    actor: 1,
                    target: 0,
                    damage: attack_damage(),
                    source: Source::Spell(SpellId::attack()),
                    critical: false,
                },
                attacked(3, 0),
                ArenaEvent::Hit {
                    actor: 3,
                    target: 0,
                    damage: attack_damage(),
                    source: Source::Spell(SpellId::attack()),
                    critical: false,
                },
                // Two hits took the fallen's last health: the second, in
                // event order, is the killing blow.
                ArenaEvent::Died {
                    actor: 0,
                    killer: Some(3),
                    source: Some(Source::Spell(SpellId::attack())),
                },
            ]
        );
        assert_eq!(arena.fighters[0].health, 0);
        assert_eq!(
            arena.fighters[1].health,
            max_health(crate::classes::Class::DEFAULT) - attack_damage()
        );
        assert_eq!(arena.result(), None, "actor 2 still stands for team 0");
        assert!([0, 1, 3].iter().all(|&actor| {
            arena.fighters[actor].cooldown_remaining(SpellId::named("pulse"))
                == SpellId::named("pulse").spell().cooldown_ticks - 1
        }));
        // Last enemy of team 0 falls: team 1 wins.
        arena.fighters[2].health = attack_damage() / 2;
        while arena.can_attack(1, 2).is_err() {
            arena.step(&[]);
        }
        assert_eq!(
            arena
                .step(&[ArenaCommand::Attack {
                    actor: 1,
                    target: 2
                }])
                .last(),
            Some(&ArenaEvent::Finished(RoundResult::Won { team: 1 }))
        );
    }

    #[test]
    fn command_list_order_never_changes_the_outcome() {
        // Every actor in a 3v3 moves, turns, jumps and attacks on one tick;
        // any permutation of the list gives the same events and state.
        let base = close_quarters(3, 1_000);
        let mut commands = Vec::new();
        for actor in 0..6 {
            commands.push(ArenaCommand::Move {
                actor,
                x: 1000 - actor as i16 * 300,
                z: 500,
            });
            commands.push(ArenaCommand::Face {
                actor,
                facing: actor as u16 * 9_000,
            });
            if actor % 3 == 0 {
                commands.push(ArenaCommand::Jump { actor });
            }
            commands.push(ArenaCommand::Attack {
                actor,
                target: (actor + 1) % 6,
            });
        }
        let mut expected = base.clone();
        let events = expected.step(&commands);
        for rotation in 1..commands.len() {
            for reverse in [false, true] {
                let mut order = commands.clone();
                order.rotate_left(rotation);
                if reverse {
                    order.reverse();
                }
                let mut arena = base.clone();
                assert_eq!(arena.step(&order), events);
                assert_eq!(arena, expected);
            }
        }
    }

    #[test]
    fn facing_is_authoritative_free_while_alive_and_frozen_when_defeated() {
        for size in 1..=3 {
            let arena = Arena::practice(fixture(), size).unwrap();
            for (index, fighter) in arena.fighters().iter().enumerate() {
                assert_eq!(fighter.facing, if index % 2 == 0 { 0 } else { HALF_TURN });
            }
        }
        let mut arena = default_arena();
        arena.step(&[ArenaCommand::Face {
            actor: 0,
            facing: u16::MAX,
        }]);
        assert_eq!(arena.fighters[0].facing, u16::MAX);
        // Turning in the air is allowed; it does not steer.
        arena.step(&[forward(), JUMP]);
        let momentum = arena.fighters[0].momentum;
        arena.step(&[ArenaCommand::Face {
            actor: 0,
            facing: 12_345,
        }]);
        assert_eq!(arena.fighters[0].facing, 12_345);
        assert_eq!(arena.fighters[0].momentum, momentum);
        assert_eq!(
            arena.step(&[
                ArenaCommand::Face {
                    actor: 0,
                    facing: 1
                },
                ArenaCommand::Face {
                    actor: 0,
                    facing: 2
                }
            ]),
            vec![rejected(0, Rejection::Duplicate)]
        );
        assert_eq!(arena.fighters[0].facing, 1, "the first facing wins");
        arena.fighters[0].health = 0;
        arena.fighters[1].health = 1;
        arena.step(&[ArenaCommand::Face {
            actor: 0,
            facing: 7,
        }]);
        assert_eq!(arena.fighters[0].facing, 1);
    }

    #[test]
    fn input_slots_bound_the_roster_and_budget() {
        let mut arena = default_arena();
        let before = arena.clone();
        let jump = ActorInput {
            jump: true,
            ..ActorInput::default()
        };
        // Missing slots are idle; extra idle slots are ignored; extra
        // non-idle slots are refused without touching anyone.
        assert_eq!(arena.advance(&[]), vec![]);
        assert_eq!(
            arena.advance(&[
                ActorInput::default(),
                ActorInput::default(),
                ActorInput::default(),
                jump
            ]),
            vec![rejected(3, Rejection::InvalidActor)]
        );
        assert_eq!(arena.fighters, before.fighters);
        assert_eq!(arena.tick(), 2);
        // A slot cannot name its actor, so an opponent's slot only moves the
        // opponent: actor identity is the slot index.
        assert_eq!(
            arena.advance(&[ActorInput::default(), jump]),
            vec![ArenaEvent::Jumped { actor: 1 }]
        );
        assert_eq!(arena.fighters[0], before.fighters[0]);
        assert!(arena.fighters[1].height > 0);
        // `step` and `advance` agree on the same intent.
        let mut a = default_arena();
        let mut b = default_arena();
        let input = ActorInput {
            movement: Some(Axes { x: 300, z: -1000 }),
            facing: Some(42),
            jump: true,
            action: ActorInput::pulse(1),
            rewind_ticks: 0,
            cast_buffer_ticks: 0,
            selected: None,
            cancel_aura: None,
        };
        assert_eq!(
            a.advance(&[input]),
            b.step(&[
                ArenaCommand::Attack {
                    actor: 0,
                    target: 1
                },
                JUMP,
                ArenaCommand::Face {
                    actor: 0,
                    facing: 42
                },
                ArenaCommand::Move {
                    actor: 0,
                    x: 300,
                    z: -1000
                },
            ])
        );
        assert_eq!(a, b);
    }

    #[test]
    fn state_hash_is_stable_and_covers_authoritative_state() {
        let mut arena = Arena {
            tick: 7,
            max_round_ticks: MAX_ROUND_TICKS,
            preparation_ticks: 0,
            layout: fixture(),
            position_history: PositionHistory::default(),
            rules: Rules::Match,
            slots: Vec::new(),
            next_id: 1,
            seed: 0,
            auto_attacks: true,
            replaying: false,
            health_permille: health_permille(Rules::Match),
            sandbox: None,
            fighters: vec![
                Combatant {
                    class: Class::Test,
                    position: Position {
                        x: -1_000,
                        z: 2_000,
                    },
                    height: 0,
                    vertical_velocity: 0,
                    momentum: Position { x: 0, z: 0 },
                    // Literal values, not the data's: the golden hash must
                    // not move when the data is retuned.
                    health: 30_000,
                    resources: Resources::from_slice(&[100, 0]).unwrap(),
                    gcd_remaining: 0,
                    lockouts: Lockouts::EMPTY,
                    cooldowns: vec![0; SpellId::count()],
                    active_cast: None,
                    buffered_cast: None,
                    facing: 0,
                    auras: Auras::EMPTY,
                    diminishing: Diminishing::EMPTY,
                    swing_remaining: 0,
                    engaged: None,
                    areas: Vec::new(),
                    anchors: Vec::new(),
                    motion: None,
                    tempo: Tempo::IDLE,
                    unit: None,
                    ledger: crate::procs::Ledger::default(),
                    stats: crate::stats::StatPoints::NONE,
                },
                Combatant {
                    class: Class::Test,
                    position: Position {
                        x: 1_000,
                        z: -2_000,
                    },
                    height: 220,
                    vertical_velocity: 200,
                    momentum: Position { x: 240, z: 0 },
                    health: 22_500,
                    resources: Resources::from_slice(&[65, 7]).unwrap(),
                    gcd_remaining: 12,
                    lockouts: Lockouts::EMPTY,
                    cooldowns: {
                        let mut cooldowns = vec![0; SpellId::count()];
                        cooldowns[0] = 30;
                        cooldowns[2] = 120;
                        cooldowns
                    },
                    active_cast: Some(ActiveCastState {
                        spell: SpellId::named("rift_bolt"),
                        target: Some(0),
                        point: None,
                        remaining_ticks: 20,
                        total_ticks: 45,
                    }),
                    buffered_cast: Some(BufferedCast {
                        spell: SpellId::named("pulse"),
                        target: Some(0),
                        point: None,
                    }),
                    facing: HALF_TURN,
                    auras: Auras::from_list(&[Aura {
                        spell: SpellId::named("blight"),
                        effect: 0,
                        caster: 0,
                        remaining_ticks: 90,
                        amount: 0,
                    }])
                    .unwrap(),
                    diminishing: {
                        let mut dr = Diminishing::EMPTY;
                        dr.set(
                            crate::diminishing::DrKind::Stun,
                            crate::diminishing::DrEntry {
                                applications: 1,
                                ticks_left: 400,
                            },
                        );
                        dr
                    },
                    swing_remaining: 0,
                    engaged: None,
                    areas: Vec::new(),
                    anchors: Vec::new(),
                    // A knockback in flight (ADR 0106).
                    motion: Some(ForcedMotion {
                        kind: Displacement::Knockback,
                        spell: SpellId::named("pulse"),
                        goal: MotionGoal::Point(Position {
                            x: 4_000,
                            z: -2_000,
                        }),
                        step_mm: 600,
                        remaining_ticks: 5,
                        untargetable: false,
                    }),
                    tempo: Tempo::IDLE,
                    unit: None,
                    ledger: crate::procs::Ledger::default(),
                    stats: crate::stats::StatPoints::NONE,
                },
            ],
            result: None,
        };
        // Golden value: the digest is a cross-build contract (server, replay,
        // browser), so its byte layout must only change deliberately.
        assert_eq!(arena.state_hash(), GOLDEN_STATE_HASH);
        assert_eq!(arena.clone().state_hash(), arena.state_hash());
        let mut seen = vec![arena.state_hash()];
        let mutations: [fn(&mut Arena); 55] = [
            |a| a.fighters[0].class = Class::PlagueDoctor,
            // What the rules remember (ADR 0114): an entry, and a capped
            // gain's second.
            |a| {
                a.fighters[1].ledger.push(crate::procs::Entry {
                    mark: crate::procs::Mark::Cooldown,
                    spell: SpellId::named("pulse"),
                    leaf: 0,
                    caster: 1,
                    other: 1,
                    ticks: 9,
                    amount: 0,
                });
            },
            |a| a.fighters[0].ledger.window[0] = 3,
            // Resource timing (ADR 0108): a hold, and a beat.
            |a| a.fighters[1].tempo.holds[1] = 30,
            // Time left in combat (ADR 0112).
            |a| a.fighters[1].tempo.combat = 30,
            |a| {
                a.fighters[1].tempo.beat = Some(crate::resources::Beat {
                    school: crate::schools::School::new(0),
                    ticks_left: 9,
                });
            },
            // What a shield holds (ADR 0103).
            |a| {
                a.fighters[1].auras = Auras::from_list(&[Aura {
                    spell: SpellId::named("test_ward"),
                    effect: 0,
                    caster: 0,
                    remaining_ticks: 89,
                    amount: 100,
                }])
                .unwrap();
            },
            |a| {
                a.fighters[1].auras = Auras::from_list(&[Aura {
                    spell: SpellId::named("test_ward"),
                    effect: 0,
                    caster: 0,
                    remaining_ticks: 89,
                    amount: 101,
                }])
                .unwrap();
            },
            |a| {
                a.fighters[1].auras = Auras::from_list(&[Aura {
                    spell: SpellId::named("blight"),
                    effect: 0,
                    caster: 0,
                    remaining_ticks: 89,
                    amount: 0,
                }])
                .unwrap();
            },
            |a| {
                a.fighters[1].auras = Auras::from_list(&[Aura {
                    spell: SpellId::named("blight"),
                    effect: 0,
                    caster: 1,
                    remaining_ticks: 89,
                    amount: 0,
                }])
                .unwrap();
            },
            |a| a.fighters[1].auras.clear(),
            |a| {
                let dr = &mut a.fighters[1].diminishing;
                dr.set(
                    crate::diminishing::DrKind::Stun,
                    crate::diminishing::DrEntry {
                        applications: 1,
                        ticks_left: 399,
                    },
                );
            },
            |a| {
                let dr = &mut a.fighters[1].diminishing;
                dr.set(
                    crate::diminishing::DrKind::Stun,
                    crate::diminishing::DrEntry {
                        applications: 2,
                        ticks_left: 399,
                    },
                );
            },
            |a| a.fighters[1].diminishing.clear(),
            |a| a.fighters[0].facing = 1,
            |a| a.fighters[1].health -= 1,
            |a| a.fighters[0].position.x += 1,
            |a| a.fighters[1].resources.as_mut_slice()[0] -= 1,
            |a| a.fighters[1].resources.as_mut_slice()[1] -= 1,
            |a| a.fighters[1].resources = Resources::from_slice(&[65]).unwrap(),
            |a| a.fighters[1].gcd_remaining += 1,
            |a| {
                a.fighters[1]
                    .lockouts
                    .lock(crate::schools::School::new(0), 1);
            },
            |a| {
                a.fighters[1]
                    .lockouts
                    .lock(crate::schools::School::new(1), 1);
            },
            |a| a.fighters[1].cooldowns[SpellId::named("pulse").index()] += 1,
            |a| a.fighters[1].active_cast.as_mut().unwrap().remaining_ticks -= 1,
            // A ground cast's point (ADR 0101), present and moved.
            |a| a.fighters[1].active_cast.as_mut().unwrap().point = Some(Position { x: 5, z: 6 }),
            |a| a.fighters[1].active_cast.as_mut().unwrap().point = Some(Position { x: 5, z: 7 }),
            |a| a.fighters[1].active_cast = None,
            |a| a.fighters[1].buffered_cast.as_mut().unwrap().point = Some(Position { x: 5, z: 6 }),
            |a| a.fighters[1].buffered_cast.as_mut().unwrap().target = None,
            |a| a.fighters[1].buffered_cast = None,
            |a| a.fighters[1].swing_remaining += 1,
            |a| {
                a.fighters[0].engaged = Some(Engaged {
                    actor: 1,
                    chosen: false,
                })
            },
            // A telegraph or zone (ADR 0102), and each of its fields.
            |a| {
                a.fighters[0].areas.push(GroundArea {
                    spell: SpellId::named("test_ground_flare"),
                    centre: Position { x: 1, z: 2 },
                    aim: 0,
                    stage: crate::zones::Stage::Telegraph,
                    remaining_ticks: 9,
                    holders: 0,
                    entered: 0,
                    anchor: None,
                })
            },
            |a| a.fighters[0].areas[0].spell = SpellId::named("test_ground_mire"),
            |a| a.fighters[0].areas[0].centre.z += 1,
            |a| a.fighters[0].areas[0].aim += 1,
            |a| a.fighters[0].areas[0].stage = crate::zones::Stage::Zone,
            |a| a.fighters[0].areas[0].remaining_ticks += 1,
            |a| a.fighters[0].areas[0].holders = 2,
            |a| a.fighters[0].areas[0].entered = 2,
            // The unit it follows (ADR 0111).
            |a| a.fighters[0].areas[0].anchor = Some(1),
            // A ground anchor (ADR 0117), idle and flaring.
            |a| {
                a.fighters[0].anchors.push(crate::anchors::Anchor {
                    kind: crate::anchors::AnchorKind(0),
                    centre: Position { x: 1_000, z: 0 },
                    remaining_ticks: 30,
                    flare: None,
                })
            },
            |a| {
                a.fighters[0].anchors.push(crate::anchors::Anchor {
                    kind: crate::anchors::AnchorKind(0),
                    centre: Position { x: 1_000, z: 0 },
                    remaining_ticks: 30,
                    flare: Some(crate::anchors::Flare {
                        spell: SpellId::named("test_collapse"),
                        remaining_ticks: 3,
                    }),
                })
            },
            // A timed move (ADR 0106), each of its fields.
            |a| a.fighters[1].motion.as_mut().unwrap().kind = Displacement::Pull,
            |a| a.fighters[1].motion.as_mut().unwrap().spell = SpellId::named("rift_bolt"),
            |a| {
                a.fighters[1].motion.as_mut().unwrap().goal = MotionGoal::Point(Position {
                    x: 4_000,
                    z: -1_999,
                })
            },
            |a| {
                a.fighters[1].motion.as_mut().unwrap().goal = MotionGoal::Unit {
                    actor: 0,
                    stop_mm: 1_500,
                }
            },
            |a| a.fighters[1].motion.as_mut().unwrap().step_mm += 1,
            |a| a.fighters[1].motion.as_mut().unwrap().remaining_ticks -= 1,
            |a| a.fighters[1].motion.as_mut().unwrap().untargetable = true,
            |a| a.fighters[1].motion = None,
            |a| a.tick += 1,
            |a| a.result = Some(RoundResult::Draw),
            |a| a.result = Some(RoundResult::TimeLimitDraw),
        ];
        for mutate in mutations {
            mutate(&mut arena);
            let hash = arena.state_hash();
            assert!(!seen.contains(&hash));
            seen.push(hash);
        }
    }
    #[test]
    fn a_round_still_running_after_twenty_minutes_is_a_time_limit_draw() {
        assert_eq!(MAX_ROUND_TICKS, 36_000);
        let mut arena = close_quarters(1, 3_000);
        assert_eq!(arena.max_round_ticks(), MAX_ROUND_TICKS);
        assert_eq!(arena.remaining_ticks(), MAX_ROUND_TICKS);
        arena.tick = MAX_ROUND_TICKS - 2;
        assert_eq!(arena.remaining_ticks(), 2);
        assert_eq!(arena.step(&[]), vec![]);
        assert_eq!(arena.result(), None);
        assert_eq!(arena.remaining_ticks(), 1);
        // The last tick still resolves, then the round ends in a time-limit draw.
        assert_eq!(
            arena.step(&[forward()]),
            vec![
                ArenaEvent::Moved { actor: 0 },
                ArenaEvent::Finished(RoundResult::TimeLimitDraw)
            ]
        );
        assert_eq!(arena.result(), Some(RoundResult::TimeLimitDraw));
        assert!(arena.result().unwrap().is_draw());
        assert_eq!(arena.tick(), MAX_ROUND_TICKS);
        assert_eq!(arena.remaining_ticks(), 0);
        // Subsequent ticks reject all commands and remaining_ticks stays at 0.
        assert_eq!(
            arena.step(&[forward()]),
            vec![rejected(0, Rejection::MatchOver)]
        );
        assert_eq!(arena.remaining_ticks(), 0);
        // An elimination on that last tick still wins.
        let mut arena = close_quarters(1, 3_000);
        arena.tick = MAX_ROUND_TICKS - 1;
        arena.fighters[1].health = attack_damage();
        assert_eq!(
            arena.step(&[ATTACK]).last(),
            Some(&ArenaEvent::Finished(RoundResult::Won { team: 0 }))
        );
        // Simultaneous mutual elimination on that last tick is a Draw, not a TimeLimitDraw.
        let mut mutual = close_quarters(1, 3_000);
        mutual.tick = MAX_ROUND_TICKS - 1;
        mutual.fighters[0].health = attack_damage();
        mutual.fighters[1].health = attack_damage();
        let events = mutual.step(&[
            ATTACK,
            ArenaCommand::Attack {
                actor: 1,
                target: 0,
            },
        ]);
        assert_eq!(
            events.last(),
            Some(&ArenaEvent::Finished(RoundResult::Draw))
        );
        assert_eq!(mutual.result(), Some(RoundResult::Draw));
        assert!(mutual.result().unwrap().is_draw());
        // Shorter round limits are bounded to 1..=MAX_ROUND_TICKS and replay deterministically.
        assert!(close_quarters(1, 3_000).with_round_limit(0).is_none());
        assert!(
            close_quarters(1, 3_000)
                .with_round_limit(MAX_ROUND_TICKS + 1)
                .is_none()
        );
        let mut short_a = close_quarters(1, 3_000).with_round_limit(3).unwrap();
        let mut short_b = short_a.clone();
        for expected_remaining in [2, 1, 0] {
            assert_eq!(short_a.step(&[]), short_b.step(&[]));
            assert_eq!(short_a.remaining_ticks(), expected_remaining);
        }
        assert_eq!(short_a.result(), Some(RoundResult::TimeLimitDraw));
        assert_eq!(short_a, short_b);
        // Tick and cooldown arithmetic near u64::MAX cannot overflow or panic.
        let mut saturated =
            Arena::restore(fixture(), u64::MAX, short_a.fighters().to_vec(), None).unwrap();
        assert_eq!(saturated.remaining_ticks(), 0);
        assert_eq!(
            saturated.step(&[ATTACK]),
            vec![
                attacked(0, 1),
                ArenaEvent::Hit {
                    actor: 0,
                    target: 1,
                    damage: attack_damage(),
                    source: Source::Spell(SpellId::attack()),
                    critical: false,
                },
                ArenaEvent::Finished(RoundResult::TimeLimitDraw)
            ]
        );
        assert_eq!(
            saturated.fighters()[0].cooldown_remaining(SpellId::named("pulse")),
            SpellId::named("pulse").spell().cooldown_ticks
        );
        assert_eq!(saturated.tick(), u64::MAX);
    }

    #[test]
    fn restored_arenas_continue_exactly_like_the_original() {
        let mut original = close_quarters(2, 1_000);
        original.step(&[forward(), JUMP, ATTACK]);
        let mut restored = Arena::restore(
            original.layout().clone(),
            original.tick(),
            original.fighters().to_vec(),
            original.result(),
        )
        .unwrap();
        assert_eq!(restored, original);
        assert_eq!(restored.state_hash(), original.state_hash());
        let commands = [forward(), ArenaCommand::Jump { actor: 3 }];
        assert_eq!(restored.step(&commands), original.step(&commands));
        assert_eq!(restored, original);
        let one = original.fighters()[0].clone();
        for count in [0, 1, 3, 8] {
            assert!(Arena::restore(fixture(), 0, vec![one.clone(); count], None).is_none());
        }
        // In-place restore updates state without cloning the layout and keeps
        // the previous state intact when given an invalid fighter count.
        let mut reusable = default_arena();
        assert!(
            reusable.restore_in_place(original.tick(), original.fighters(), original.result(),)
        );
        assert_eq!(reusable, original);
        assert_eq!(
            Arena::hash_state(original.tick(), original.fighters(), original.result()),
            original.state_hash()
        );
        for count in [0, 1, 3, 8] {
            assert!(!reusable.restore_in_place(99, &vec![one.clone(); count], None));
            assert_eq!(reusable, original);
        }
    }

    #[test]
    fn timed_casts_enforce_gcd_per_spell_cooldowns_resources_and_completion_rechecks() {
        use crate::spells::SpellId;

        // Start Rift Bolt at 10 m (within 12 m Rift Bolt range, outside 6 m Pulse range).
        let mut arena = close_quarters(1, 10_000);
        let cast_bolt = ArenaCommand::Cast {
            actor: 0,
            spell: SpellId::named("rift_bolt"),
            target: Some(1),
        };
        assert_eq!(
            arena.step(&[cast_bolt]),
            vec![ArenaEvent::CastStarted {
                actor: 0,
                spell: SpellId::named("rift_bolt"),
                target: Some(1),
                duration_ticks: SpellId::named("rift_bolt").spell().cast_ticks,
            }]
        );
        // Resource is NOT spent at cast start; GCD started (29 - 1 = 28 after tick 0);
        // personal CD not started yet.
        assert_eq!(
            arena.fighters()[0].resource(crate::classes::Resource::Mana),
            max_resource(
                crate::classes::Class::DEFAULT,
                crate::classes::Resource::Mana
            )
        );
        assert_eq!(arena.fighters()[0].gcd_remaining, 28);
        assert_eq!(
            arena.fighters()[0].cooldown_remaining(SpellId::named("rift_bolt")),
            0
        );
        assert_eq!(
            arena.fighters()[0].active_cast,
            Some(ActiveCastState {
                spell: SpellId::named("rift_bolt"),
                target: Some(1),
                point: None,
                remaining_ticks: SpellId::named("rift_bolt").spell().cast_ticks,
                total_ticks: SpellId::named("rift_bolt").spell().cast_ticks,
            })
        );

        // Cannot start another spell (even off-GCD Quell) while already casting.
        assert_eq!(
            arena.step(&[ArenaCommand::Cast {
                actor: 0,
                spell: SpellId::named("quell"),
                target: Some(1),
            }]),
            vec![rejected(0, Rejection::AlreadyCasting)]
        );
        assert_eq!(
            arena.fighters()[0].active_cast.unwrap().remaining_ticks,
            SpellId::named("rift_bolt").spell().cast_ticks - 1
        );

        // Stand still until the completion tick (tick 45): Rift Bolt completes and hits for 40.
        for _ in 2..SpellId::named("rift_bolt").spell().cast_ticks {
            assert_eq!(arena.step(&[]), vec![]);
        }
        assert_eq!(
            arena.fighters()[1].health,
            max_health(crate::classes::Class::DEFAULT)
        );
        assert_eq!(
            arena.step(&[]),
            vec![
                ArenaEvent::CastCompleted {
                    actor: 0,
                    spell: SpellId::named("rift_bolt"),
                    target: Some(1),
                },
                ArenaEvent::Hit {
                    actor: 0,
                    target: 1,
                    damage: SpellId::named("rift_bolt").spell().damage(),
                    source: Source::Spell(SpellId::named("rift_bolt")),
                    critical: false,
                },
            ]
        );
        assert_eq!(
            arena.fighters()[1].health,
            max_health(crate::classes::Class::DEFAULT)
                - SpellId::named("rift_bolt").spell().damage()
        );
        assert_eq!(arena.fighters()[0].active_cast, None);
        assert_eq!(
            arena.fighters()[0].cooldown_remaining(SpellId::named("rift_bolt")),
            SpellId::named("rift_bolt").spell().cooldown_ticks - 1
        );
        // The pool stayed full (regen capped) for the whole cast; the cost is
        // charged only now, on the completion tick.
        assert_eq!(
            arena.fighters()[0].resource(crate::classes::Resource::Mana),
            max_resource(
                crate::classes::Class::DEFAULT,
                crate::classes::Resource::Mana
            ) - SpellId::named("rift_bolt")
                .spell()
                .cost(crate::classes::Resource::Mana)
        );

        // Re-check range on completion tick: enemy walks past 12 m just before completion.
        let mut range_loss = close_quarters(1, 11_900);
        range_loss.step(&[cast_bolt]);
        for _ in 1..SpellId::named("rift_bolt").spell().cast_ticks {
            assert_eq!(range_loss.step(&[]), vec![]);
        }
        let events = range_loss.step(&[ArenaCommand::Move {
            actor: 1,
            x: 1000,
            z: 0,
        }]);
        assert!(events.contains(&ArenaEvent::CastInterrupted {
            actor: 0,
            spell: SpellId::named("rift_bolt"),
            reason: InterruptReason::OutOfRange,
            by: None,
        }));
        assert_eq!(
            range_loss.fighters()[1].health,
            max_health(crate::classes::Class::DEFAULT)
        );
        assert_eq!(
            range_loss.fighters()[0].resource(crate::classes::Resource::Mana),
            max_resource(
                crate::classes::Class::DEFAULT,
                crate::classes::Resource::Mana
            ),
            "a cast that fails its completion re-check spends nothing"
        );
        assert_eq!(
            range_loss.fighters()[0].cooldown_remaining(SpellId::named("rift_bolt")),
            0,
            "interrupted cast does not start personal cooldown"
        );

        // Re-check line of sight on completion tick: enemy ducks behind a pillar while staying in 12 m range.
        let pillar = pillars()[0];
        let mut los_loss = default_arena();
        los_loss.fighters[0].position = Position {
            x: pillar.center.x - pillar.half_x - 500,
            z: pillar.center.z + pillar.half_z + 200,
        };
        los_loss.fighters[1].position = Position {
            x: pillar.center.x + pillar.half_x + 500,
            z: pillar.center.z + pillar.half_z + 200,
        };
        assert_eq!(
            los_loss.step(&[cast_bolt]),
            vec![ArenaEvent::CastStarted {
                actor: 0,
                spell: SpellId::named("rift_bolt"),
                target: Some(1),
                duration_ticks: SpellId::named("rift_bolt").spell().cast_ticks,
            }]
        );
        for _ in 1..SpellId::named("rift_bolt").spell().cast_ticks {
            // Enemy steps behind the pillar mid-cast; cast continues until completion re-check.
            if los_loss.tick() == 10 {
                los_loss.fighters[1].position.z = pillar.center.z;
            }
            assert_eq!(los_loss.step(&[]), vec![]);
        }
        assert_eq!(
            los_loss.step(&[]),
            vec![ArenaEvent::CastInterrupted {
                actor: 0,
                spell: SpellId::named("rift_bolt"),
                reason: InterruptReason::LineOfSight,
                by: None,
            }]
        );
        assert_eq!(
            los_loss.fighters()[1].health,
            max_health(crate::classes::Class::DEFAULT)
        );
        assert_eq!(
            los_loss.fighters()[0].resource(crate::classes::Resource::Mana),
            max_resource(
                crate::classes::Class::DEFAULT,
                crate::classes::Resource::Mana
            )
        );

        // Friendly heal (Mend) heals self or teammate up to max_health(crate::classes::Class::DEFAULT), never enemy.
        let mut heal_arena = close_quarters(2, 2_000);
        heal_arena.fighters[2].health = 50;
        assert_eq!(
            heal_arena.step(&[ArenaCommand::Cast {
                actor: 0,
                spell: SpellId::named("mend"),
                target: Some(1),
            }]),
            vec![rejected(0, Rejection::InvalidTarget)]
        );
        assert_eq!(
            heal_arena.step(&[ArenaCommand::Cast {
                actor: 0,
                spell: SpellId::named("mend"),
                target: Some(2),
            }]),
            vec![ArenaEvent::CastStarted {
                actor: 0,
                spell: SpellId::named("mend"),
                target: Some(2),
                duration_ticks: SpellId::named("mend").spell().cast_ticks,
            }]
        );
        assert_eq!(
            heal_arena.fighters()[0].resource(crate::classes::Resource::Mana),
            max_resource(
                crate::classes::Class::DEFAULT,
                crate::classes::Resource::Mana
            )
        );
        for _ in 1..SpellId::named("mend").spell().cast_ticks {
            heal_arena.step(&[]);
        }
        assert_eq!(
            heal_arena.step(&[]),
            vec![
                ArenaEvent::CastCompleted {
                    actor: 0,
                    spell: SpellId::named("mend"),
                    target: Some(2),
                },
                ArenaEvent::Healed {
                    actor: 0,
                    target: 2,
                    amount: SpellId::named("mend").spell().heal(),
                    source: Source::Spell(SpellId::named("mend")),
                    critical: false,
                },
            ]
        );
        assert_eq!(
            heal_arena.fighters()[2].health,
            50 + SpellId::named("mend").spell().heal()
        );
        assert_eq!(
            heal_arena.fighters()[0].resource(crate::classes::Resource::Mana),
            max_resource(
                crate::classes::Class::DEFAULT,
                crate::classes::Resource::Mana
            ) - SpellId::named("mend")
                .spell()
                .cost(crate::classes::Resource::Mana)
        );
        assert_eq!(
            heal_arena.fighters()[0].cooldown_remaining(SpellId::named("mend")),
            SpellId::named("mend").spell().cooldown_ticks - 1
        );

        // Insufficient resource rejects cleanly without starting cooldown or GCD.
        let mut oom = close_quarters(1, 3_000);
        oom.fighters[0].set_resource(
            crate::classes::Resource::Mana,
            SpellId::named("pulse")
                .spell()
                .cost(crate::classes::Resource::Mana)
                - 1,
        );
        assert_eq!(
            oom.step(&[ATTACK]),
            vec![rejected(0, Rejection::NotEnoughResource)]
        );
        assert_eq!(oom.fighters()[0].gcd_remaining, 0);
        assert_eq!(
            oom.fighters()[0].cooldown_remaining(SpellId::named("pulse")),
            0
        );
    }

    fn press(spell: SpellId, cast_buffer_ticks: u8) -> ActorInput {
        ActorInput {
            action: Some(CastAction::Cast {
                spell,
                target: Some(1),
            }),
            cast_buffer_ticks,
            ..ActorInput::default()
        }
    }

    /// Steps idle ticks until actor 0's GCD reads `gcd` after a tick.
    fn idle_until_gcd(arena: &mut Arena, gcd: u32) {
        while arena.fighters()[0].gcd_remaining > gcd {
            assert_eq!(arena.advance(&[]), vec![]);
        }
        assert_eq!(arena.fighters()[0].gcd_remaining, gcd);
    }

    #[test]
    fn cast_buffer_holds_a_press_until_the_gcd_ends() {
        let buffered = Some(BufferedCast {
            spell: SpellId::named("rift_bolt"),
            target: Some(1),
            point: None,
        });
        let mut arena = close_quarters(1, 5_000);
        arena.advance(&[press(SpellId::named("pulse"), 0)]);

        // One tick outside the window, a window of 0, or one past the cap: rejected as before.
        idle_until_gcd(&mut arena, max_cast_buffer_ticks() as u32 + 1);
        for buffer in [max_cast_buffer_ticks(), 0, u8::MAX] {
            assert_eq!(
                arena
                    .clone()
                    .advance(&[press(SpellId::named("rift_bolt"), buffer)]),
                vec![rejected(0, Rejection::GlobalCooldown)]
            );
        }

        // Inside the window: held without a rejection, and fired on the first
        // tick the GCD is over, with no gap.
        idle_until_gcd(&mut arena, max_cast_buffer_ticks() as u32);
        let mut held = arena.clone();
        assert_eq!(
            held.advance(&[press(SpellId::named("rift_bolt"), 12)]),
            vec![]
        );
        assert_eq!(held.fighters()[0].buffered_cast, buffered);
        for _ in 1..max_cast_buffer_ticks() {
            assert_eq!(held.advance(&[]), vec![]);
        }
        assert_eq!(held.fighters()[0].gcd_remaining, 0);
        assert_eq!(
            held.advance(&[]),
            vec![ArenaEvent::CastStarted {
                actor: 0,
                spell: SpellId::named("rift_bolt"),
                target: Some(1),
                duration_ticks: crate::spells::SpellId::named("rift_bolt")
                    .spell()
                    .cast_ticks,
            }]
        );
        assert_eq!(held.fighters()[0].buffered_cast, None);

        // The latest press replaces the held spell.
        let mut replaced = arena.clone();
        replaced.advance(&[press(SpellId::named("rift_bolt"), 12)]);
        replaced.advance(&[ActorInput {
            action: Some(CastAction::Cast {
                spell: SpellId::named("mend"),
                target: Some(0),
            }),
            cast_buffer_ticks: 12,
            ..ActorInput::default()
        }]);
        assert_eq!(
            replaced.fighters()[0].buffered_cast,
            Some(BufferedCast {
                spell: SpellId::named("mend"),
                target: Some(0),
                point: None,
            })
        );

        // Cancelling with only a held spell drops it, silently.
        let mut cancelled = arena.clone();
        cancelled.advance(&[press(SpellId::named("rift_bolt"), 12)]);
        assert_eq!(
            cancelled.step(&[ArenaCommand::CancelCast { actor: 0 }]),
            vec![]
        );
        assert_eq!(cancelled.fighters()[0].buffered_cast, None);

        // A held spell is validated when it fires: moving then rejects a stationary cast.
        let mut moved = arena.clone();
        moved.advance(&[press(SpellId::named("rift_bolt"), 12)]);
        for _ in 1..max_cast_buffer_ticks() {
            moved.advance(&[]);
        }
        assert_eq!(
            moved.step(&[forward()]),
            vec![
                ArenaEvent::Moved { actor: 0 },
                rejected(0, Rejection::Moving)
            ]
        );
        assert_eq!(moved.fighters()[0].buffered_cast, None);

        // Snapshots carry the held spell: restoring keeps hash parity.
        let mut restored = arena.clone();
        assert!(restored.restore_in_place(held.tick(), held.fighters(), held.result()));
        assert_eq!(restored.state_hash(), held.state_hash());
    }

    #[test]
    fn cast_buffer_waits_out_the_spells_own_cooldown_too() {
        // Pulse's 30-tick cooldown outlasts its 29-tick GCD by one tick: a
        // second Pulse held during the GCD fires when the cooldown ends.
        let mut arena = close_quarters(1, 5_000);
        arena.advance(&[press(SpellId::named("pulse"), 0)]);
        idle_until_gcd(&mut arena, 9);
        assert_eq!(
            arena.fighters()[0].ticks_until_free(SpellId::named("pulse")),
            10
        );
        assert_eq!(arena.advance(&[press(SpellId::named("pulse"), 12)]), vec![]);
        let mut fired = None;
        for tick in 1..=max_cast_buffer_ticks() {
            let events = arena.advance(&[]);
            assert!(
                !events
                    .iter()
                    .any(|e| matches!(e, ArenaEvent::Rejected { .. })),
                "{events:?}"
            );
            if events.contains(&ArenaEvent::Hit {
                actor: 0,
                target: 1,
                damage: attack_damage(),
                source: Source::Spell(SpellId::attack()),
                critical: false,
            }) {
                fired = Some(tick);
                break;
            }
        }
        assert_eq!(fired, Some(10), "fires 10 ticks after the press read 10");
        assert_eq!(arena.fighters()[0].buffered_cast, None);
    }

    #[test]
    fn cast_buffer_fires_on_the_tick_a_cast_lands_and_drops_on_interrupt() {
        use crate::spells::SpellId;

        let mut arena = close_quarters(1, 5_000);
        arena.advance(&[press(SpellId::named("rift_bolt"), 0)]);
        // A press during the GCD part of the cast reports the cast as the blocker.
        while arena.fighters()[0].active_cast.unwrap().remaining_ticks > 5 {
            arena.advance(&[]);
        }
        assert_eq!(
            arena.fighters()[0].ticks_until_free(SpellId::named("pulse")),
            5
        );
        assert_eq!(
            arena.fighters()[0].ticks_until_free(SpellId::named("quell")),
            5
        );

        // Pulse pressed 5 ticks before Rift Bolt lands fires on its completion tick.
        // The press tick's own countdown makes the cast land 5 ticks later,
        // counting the press tick.
        let mut chained = arena.clone();
        assert_eq!(
            chained.advance(&[press(SpellId::named("pulse"), 12)]),
            vec![]
        );
        for _ in 2..5 {
            assert_eq!(chained.advance(&[]), vec![]);
        }
        assert_eq!(
            chained.advance(&[]),
            vec![
                ArenaEvent::CastCompleted {
                    actor: 0,
                    spell: SpellId::named("rift_bolt"),
                    target: Some(1),
                },
                ArenaEvent::Hit {
                    actor: 0,
                    target: 1,
                    damage: SpellId::named("rift_bolt").spell().damage(),
                    source: Source::Spell(SpellId::named("rift_bolt")),
                    critical: false,
                },
                attacked(0, 1),
                ArenaEvent::Hit {
                    actor: 0,
                    target: 1,
                    damage: attack_damage(),
                    source: Source::Spell(SpellId::attack()),
                    critical: false,
                },
            ]
        );

        // An interrupt drops the held spell along with the cast.
        let mut interrupted = arena.clone();
        interrupted.advance(&[press(SpellId::named("pulse"), 12)]);
        interrupted.step(&[ArenaCommand::Cast {
            actor: 1,
            spell: SpellId::named("quell"),
            target: Some(0),
        }]);
        assert_eq!(interrupted.fighters()[0].active_cast, None);
        assert_eq!(interrupted.fighters()[0].buffered_cast, None);
    }

    #[test]
    fn only_completed_casts_keep_their_gcd() {
        use crate::spells::SpellId;

        let cast_bolt = ArenaCommand::Cast {
            actor: 0,
            spell: SpellId::named("rift_bolt"),
            target: Some(1),
        };
        let pulse = ArenaCommand::Cast {
            actor: 0,
            spell: SpellId::named("pulse"),
            target: Some(1),
        };

        // Cancelled and moved-out-of casts refund the GCD, so Pulse fires on the next tick.
        for cancel in [ArenaCommand::CancelCast { actor: 0 }, forward()] {
            let mut arena = close_quarters(1, 5_000);
            arena.step(&[cast_bolt]);
            for _ in 0..5 {
                arena.step(&[]);
            }
            assert_eq!(arena.fighters()[0].gcd_remaining, 23);
            assert_eq!(
                arena.can_cast(0, SpellId::named("pulse"), Some(1)),
                Err(Rejection::AlreadyCasting)
            );
            let events = arena.step(&[cancel]);
            assert!(
                events
                    .iter()
                    .any(|e| matches!(e, ArenaEvent::CastInterrupted { actor: 0, .. }))
            );
            assert_eq!(arena.fighters()[0].gcd_remaining, 0);
            assert_eq!(arena.can_cast(0, SpellId::named("pulse"), Some(1)), Ok(()));
            let events = arena.step(&[pulse]);
            assert!(events.contains(&ArenaEvent::Hit {
                actor: 0,
                target: 1,
                damage: SpellId::named("pulse").spell().damage(),
                source: Source::Spell(SpellId::named("pulse")),
                critical: false,
            }));
        }

        // A completed cast keeps its GCD: it ran out during the 45-tick cast,
        // exactly as before, and an instant keeps its full GCD.
        let mut arena = close_quarters(1, 5_000);
        arena.step(&[cast_bolt]);
        for _ in 1..SpellId::named("rift_bolt").spell().cast_ticks {
            arena.step(&[]);
        }
        assert!(arena.step(&[]).contains(&ArenaEvent::CastCompleted {
            actor: 0,
            spell: SpellId::named("rift_bolt"),
            target: Some(1),
        }));
        assert_eq!(arena.fighters()[0].gcd_remaining, 0);
        arena.step(&[pulse]);
        assert_eq!(arena.fighters()[0].gcd_remaining, 28);
    }

    #[test]
    fn interrupts_off_gcd_lockout_movement_cancel_and_fake_casting_work_authoritatively() {
        use crate::spells::SpellId;

        let mut arena = close_quarters(1, 5_000);
        // Actor 1 fires Pulse (starts GCD = 29), Actor 0 starts Rift Bolt on tick 0.
        let events = arena.step(&[
            ArenaCommand::Cast {
                actor: 0,
                spell: SpellId::named("rift_bolt"),
                target: Some(1),
            },
            ArenaCommand::Attack {
                actor: 1,
                target: 0,
            },
        ]);
        assert!(
            events.contains(&ArenaEvent::CastStarted {
                actor: 0,
                spell: SpellId::named("rift_bolt"),
                target: Some(1),
                duration_ticks: crate::spells::SpellId::named("rift_bolt")
                    .spell()
                    .cast_ticks,
            })
        );
        assert!(events.contains(&ArenaEvent::Hit {
            actor: 1,
            target: 0,
            damage: attack_damage(),
            source: Source::Spell(SpellId::attack()),
            critical: false,
        }));
        // Actor 1 is on GCD (28 ticks left) and cannot cast Rift Bolt,
        // but CAN cast off-GCD Quell to interrupt Actor 0!
        assert_eq!(
            arena.can_cast(1, SpellId::named("rift_bolt"), Some(0)),
            Err(Rejection::GlobalCooldown)
        );
        assert_eq!(arena.can_cast(1, SpellId::named("quell"), Some(0)), Ok(()));
        let events = arena.step(&[ArenaCommand::Cast {
            actor: 1,
            spell: SpellId::named("quell"),
            target: Some(0),
        }]);
        assert_eq!(
            events,
            vec![
                ArenaEvent::CastCompleted {
                    actor: 1,
                    spell: SpellId::named("quell"),
                    target: Some(0),
                },
                ArenaEvent::CastInterrupted {
                    actor: 0,
                    spell: SpellId::named("rift_bolt"),
                    reason: InterruptReason::Interrupted,
                    by: Some(Interrupter {
                        actor: 1,
                        spell: SpellId::named("quell"),
                        lockout_ticks: SpellId::named("quell").spell().interrupt_lockout_ticks(),
                    }),
                },
            ]
        );
        assert_eq!(arena.fighters()[0].active_cast, None);
        // Rift Bolt's school is locked (ADR 0107), for Quell's lockout.
        let bolt_school = SpellId::named("rift_bolt").spell().school.unwrap();
        assert_eq!(
            arena.fighters()[0].lockouts.remaining(bolt_school),
            SpellId::named("quell").spell().interrupt_lockout_ticks() - 1
        );
        // The interrupted cast spent no resource, refunded its GCD, and its
        // personal cooldown did NOT start.
        assert_eq!(
            arena.fighters()[0].resource(crate::classes::Resource::Mana),
            max_resource(
                crate::classes::Class::DEFAULT,
                crate::classes::Resource::Mana
            )
        );
        assert_eq!(arena.fighters()[0].gcd_remaining, 0);
        assert_eq!(
            arena.fighters()[0].cooldown_remaining(SpellId::named("rift_bolt")),
            0
        );
        // Quell spent its cost and started its 6 s cooldown without resetting Actor 1's GCD.
        assert_eq!(
            arena.fighters()[1].cooldown_remaining(SpellId::named("quell")),
            SpellId::named("quell").spell().cooldown_ticks - 1
        );
        assert_eq!(
            arena.fighters()[1].resource(crate::classes::Resource::Mana),
            max_resource(
                crate::classes::Class::DEFAULT,
                crate::classes::Resource::Mana
            ) - crate::spells::SpellId::named("pulse")
                .spell()
                .cost(crate::classes::Resource::Mana)
                - SpellId::named("quell")
                    .spell()
                    .cost(crate::classes::Resource::Mana)
        );
        // During lockout, Actor 0 cannot cast a spell of the locked
        // school (the attack shares Rift Bolt's).
        assert_eq!(SpellId::attack().spell().school, Some(bolt_school));
        assert_eq!(
            arena.step(&[ATTACK]),
            vec![rejected(0, Rejection::Silenced)]
        );
        for _ in 0..SpellId::named("quell").spell().interrupt_lockout_ticks() {
            arena.step(&[]);
        }
        assert!(arena.fighters()[0].lockouts.is_empty());
        assert_eq!(arena.can_attack(0, 1), Ok(()));

        // Fake-casting (juke): cancelling via movement or CancelCast on the same tick
        // as an enemy Quell makes Quell whiff with no lockout!
        for juke_by_move in [false, true] {
            let mut juke = close_quarters(1, 5_000);
            juke.step(&[ArenaCommand::Cast {
                actor: 0,
                spell: SpellId::named("rift_bolt"),
                target: Some(1),
            }]);
            let mut commands = vec![ArenaCommand::Cast {
                actor: 1,
                spell: SpellId::named("quell"),
                target: Some(0),
            }];
            if juke_by_move {
                commands.push(forward());
            } else {
                commands.push(ArenaCommand::CancelCast { actor: 0 });
            }
            let mut swapped = juke.clone();
            let events = juke.step(&commands);
            commands.reverse();
            assert_eq!(swapped.step(&commands), events, "order independent");
            assert_eq!(juke, swapped);
            assert!(juke.fighters()[0].lockouts.is_empty());
            assert_eq!(
                juke.fighters()[0].resource(crate::classes::Resource::Mana),
                max_resource(
                    crate::classes::Class::DEFAULT,
                    crate::classes::Resource::Mana
                ),
                "a cancelled or moved-out-of cast spends nothing"
            );
            assert_eq!(
                juke.fighters()[0].gcd_remaining,
                0,
                "a cast that does not complete refunds its GCD"
            );
            assert_eq!(
                juke.fighters()[1].cooldown_remaining(SpellId::named("quell")),
                SpellId::named("quell").spell().cooldown_ticks - 1,
                "baited interrupt still enters cooldown"
            );
            assert!(events.contains(&ArenaEvent::CastInterrupted {
                actor: 0,
                spell: SpellId::named("rift_bolt"),
                reason: if juke_by_move {
                    InterruptReason::Moved
                } else {
                    InterruptReason::Cancelled
                },
                by: None,
            }));
        }

        // Cannot start a stationary cast while moving; CancelCast while idle rejects.
        let mut move_start = close_quarters(1, 5_000);
        assert_eq!(
            move_start.step(&[
                forward(),
                ArenaCommand::Cast {
                    actor: 0,
                    spell: SpellId::named("rift_bolt"),
                    target: Some(1),
                },
            ]),
            vec![
                ArenaEvent::Moved { actor: 0 },
                rejected(0, Rejection::Moving),
            ]
        );
        assert_eq!(
            move_start.fighters()[0].resource(crate::classes::Resource::Mana),
            max_resource(
                crate::classes::Class::DEFAULT,
                crate::classes::Resource::Mana
            )
        );
        assert_eq!(
            move_start.step(&[ArenaCommand::CancelCast { actor: 0 }]),
            vec![rejected(0, Rejection::NotCasting)]
        );

        // A lethal hit interrupts an in-progress cast as CasterDead and never leaves a dead caster casting.
        let mut lethal = close_quarters(1, 5_000);
        lethal.fighters[0].health = attack_damage();
        lethal.step(&[ArenaCommand::Cast {
            actor: 0,
            spell: SpellId::named("rift_bolt"),
            target: Some(1),
        }]);
        let events = lethal.step(&[ArenaCommand::Attack {
            actor: 1,
            target: 0,
        }]);
        assert!(events.contains(&ArenaEvent::CastInterrupted {
            actor: 0,
            spell: SpellId::named("rift_bolt"),
            reason: InterruptReason::CasterDead,
            by: None,
        }));
        assert_eq!(lethal.fighters()[0].active_cast, None);
    }

    #[test]
    fn restore_rejects_corrupted_combat_and_cast_invariants() {
        let base = close_quarters(1, 3_000);
        let valid = base.fighters().to_vec();
        let bad_cases: Vec<Vec<Combatant>> = vec![
            {
                let mut f = valid.clone();
                f[0].health = max_health(crate::classes::Class::DEFAULT) + 1;
                f
            },
            {
                let mut f = valid.clone();
                f[0].resources.as_mut_slice()[mana_slot()] = max_resource(
                    crate::classes::Class::DEFAULT,
                    crate::classes::Resource::Mana,
                ) + 1;
                f
            },
            {
                let mut f = valid.clone();
                f[0].active_cast = Some(ActiveCastState {
                    spell: SpellId::named("pulse"), // instant spell cannot be active cast
                    target: Some(1),
                    point: None,
                    remaining_ticks: 1,
                    total_ticks: 1,
                });
                f
            },
            {
                let mut f = valid.clone();
                f[0].active_cast = Some(ActiveCastState {
                    spell: SpellId::named("rift_bolt"),
                    target: Some(1),
                    point: None,
                    remaining_ticks: 0,
                    total_ticks: 45,
                });
                f
            },
            {
                let mut f = valid.clone();
                f[0].active_cast = Some(ActiveCastState {
                    spell: SpellId::named("rift_bolt"),
                    target: Some(1),
                    point: None,
                    remaining_ticks: 46,
                    total_ticks: 45,
                });
                f
            },
            {
                let mut f = valid.clone();
                f[0].active_cast = Some(ActiveCastState {
                    spell: SpellId::named("rift_bolt"),
                    target: Some(2), // out of bounds target
                    remaining_ticks: 10,
                    point: None,
                    total_ticks: 45,
                });
                f
            },
            {
                let mut f = valid.clone();
                f[0].health = 0;
                f[0].active_cast = Some(ActiveCastState {
                    spell: SpellId::named("rift_bolt"),
                    target: Some(1),
                    point: None,
                    remaining_ticks: 10,
                    total_ticks: 45,
                });
                f
            },
        ];
        for fighters in bad_cases {
            assert!(Arena::restore(fixture(), 1, fighters, None).is_none());
        }

        // A cast or held spell outside the fighter's kit (ADR 0095): the
        // test class has `slumber` and `blight`, the PlagueDoctor has not.
        let slumber = SpellId::named("slumber");
        let outside_kit: [fn(&mut Combatant); 2] = [
            |fighter| {
                fighter.active_cast = Some(ActiveCastState {
                    spell: SpellId::named("slumber"),
                    target: Some(1),
                    point: None,
                    remaining_ticks: 10,
                    total_ticks: SpellId::named("slumber").spell().cast_ticks,
                });
            },
            |fighter| {
                fighter.buffered_cast = Some(BufferedCast {
                    spell: SpellId::named("blight"),
                    target: Some(1),
                    point: None,
                });
            },
        ];
        assert!(slumber.spell().cast_ticks > 0);
        for set in outside_kit {
            let mut f = valid.clone();
            set(&mut f[0]);
            assert_eq!(f[0].class, crate::classes::Class::Test);
            assert!(Arena::restore(fixture(), 1, f.clone(), None).is_some());
            let plague = Combatant::of_class(
                crate::classes::Class::PlagueDoctor,
                f[0].position,
                f[0].facing,
            );
            f[0] = Combatant {
                class: plague.class,
                resources: plague.resources,
                ..f[0].clone()
            };
            assert!(Arena::restore(fixture(), 1, f, None).is_none());
        }
    }

    #[test]
    fn simultaneous_combat_boundaries_stay_order_independent_and_respect_movement() {
        use crate::spells::SpellId;

        // 1. Simultaneous lethal damage + Mend completion on the same tick never revives a dead target.
        let mut lethal_heal = close_quarters(2, 2_000);
        lethal_heal.fighters[0].health = attack_damage();
        lethal_heal.step(&[ArenaCommand::Cast {
            actor: 2,
            spell: SpellId::named("mend"),
            target: Some(0),
        }]);
        for _ in 1..SpellId::named("mend").spell().cast_ticks {
            lethal_heal.step(&[]);
        }
        let mut swapped = lethal_heal.clone();
        let cmds = [
            ArenaCommand::Attack {
                actor: 1,
                target: 0,
            },
            ArenaCommand::Face {
                actor: 2,
                facing: 123,
            },
        ];
        let events = lethal_heal.step(&cmds);
        let mut rev = cmds;
        rev.reverse();
        assert_eq!(swapped.step(&rev), events);
        assert_eq!(lethal_heal, swapped);
        assert_eq!(lethal_heal.fighters()[0].health, 0);
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, ArenaEvent::Healed { .. }))
        );

        // 2. Target dying before completion tick interrupts the cast as TargetDead without personal CD.
        let mut target_dead = close_quarters(2, 2_000);
        target_dead.fighters[1].health = attack_damage();
        target_dead.step(&[ArenaCommand::Cast {
            actor: 0,
            spell: SpellId::named("rift_bolt"),
            target: Some(1),
        }]);
        // Teammate kills actor 1 mid-cast; round continues because actor 3 still stands.
        target_dead.step(&[ArenaCommand::Attack {
            actor: 2,
            target: 1,
        }]);
        assert_eq!(target_dead.fighters()[1].health, 0);
        for _ in 2..SpellId::named("rift_bolt").spell().cast_ticks {
            assert_eq!(target_dead.step(&[]), vec![]);
        }
        assert_eq!(
            target_dead.step(&[]),
            vec![ArenaEvent::CastInterrupted {
                actor: 0,
                spell: SpellId::named("rift_bolt"),
                reason: InterruptReason::TargetDead,
                by: None,
            }]
        );
        assert_eq!(
            target_dead.fighters()[0].cooldown_remaining(SpellId::named("rift_bolt")),
            0
        );

        // 3. Same-tick CastStarted (RiftBolt) + enemy Quell whiffs regardless of command order.
        let mut same_tick = close_quarters(1, 5_000);
        let mut same_tick_rev = same_tick.clone();
        let pair = [
            ArenaCommand::Cast {
                actor: 0,
                spell: SpellId::named("rift_bolt"),
                target: Some(1),
            },
            ArenaCommand::Cast {
                actor: 1,
                spell: SpellId::named("quell"),
                target: Some(0),
            },
        ];
        let events = same_tick.step(&pair);
        let mut pair_rev = pair;
        pair_rev.reverse();
        assert_eq!(same_tick_rev.step(&pair_rev), events);
        assert_eq!(same_tick, same_tick_rev);
        assert!(same_tick.fighters()[0].lockouts.is_empty());
        assert!(same_tick.fighters()[0].active_cast.is_some());
        assert_eq!(
            same_tick.fighters()[1].cooldown_remaining(SpellId::named("quell")),
            SpellId::named("quell").spell().cooldown_ticks - 1
        );

        // 4. Zero-vector Move { x: 0, z: 0 } keeps stationary casts running; jumping interrupts/blocks them.
        let mut idle_move = close_quarters(1, 5_000);
        idle_move.step(&[ArenaCommand::Cast {
            actor: 0,
            spell: SpellId::named("rift_bolt"),
            target: Some(1),
        }]);
        let events = idle_move.step(&[ArenaCommand::Move {
            actor: 0,
            x: 0,
            z: 0,
        }]);
        assert_eq!(events, vec![ArenaEvent::Moved { actor: 0 }]);
        assert!(idle_move.fighters()[0].active_cast.is_some());

        // Jumping mid-cast interrupts the stationary cast as Moved.
        let events = idle_move.step(&[JUMP]);
        assert_eq!(
            events,
            vec![
                ArenaEvent::Jumped { actor: 0 },
                ArenaEvent::CastInterrupted {
                    actor: 0,
                    spell: SpellId::named("rift_bolt"),
                    reason: InterruptReason::Moved,
                    by: None,
                },
            ]
        );
        // While airborne (`height > 0`), starting a stationary cast is rejected as Moving.
        assert!(idle_move.fighters()[0].height > 0);
        idle_move.fighters[0].gcd_remaining = 0;
        assert_eq!(
            idle_move.step(&[ArenaCommand::Cast {
                actor: 0,
                spell: SpellId::named("rift_bolt"),
                target: Some(1),
            }]),
            vec![rejected(0, Rejection::Moving)]
        );
    }
    #[test]
    fn bounded_lag_comp_rewinds_fleeing_target_without_range_creep_or_overflow() {
        // Place enemy at 5,800 mm (in Pulse 6,000 mm range) and record that tick.
        let mut base = close_quarters(1, 5_800);
        base.position_history.clear();
        base.position_history.push(&base.fighters);

        // Enemy flees +X at 240 mm/tick for 3 ticks: 5,800 -> 6,040 -> 6,280 -> 6,520 mm.
        let flee = ActorInput {
            movement: Some(Axes { x: 1000, z: 0 }),
            ..ActorInput::default()
        };
        for _ in 0..3 {
            base.advance(&[ActorInput::default(), flee]);
        }
        assert_eq!(base.fighters[1].position.x, 6_520);

        // Present-tick cast (rewind_ticks = 0) rejects OutOfRange.
        let mut strict = base.clone();
        assert_eq!(
            strict.advance(&[
                ActorInput {
                    action: ActorInput::pulse(1),
                    rewind_ticks: 0,
                    ..ActorInput::default()
                },
                ActorInput::default(),
            ]),
            vec![rejected(0, Rejection::OutOfRange)]
        );

        // Rewinding 4 ticks reaches the tick before fleeing (5,800 mm, in range): succeeds!
        // Note: on the cast tick itself `pre_combat` is at 6,520 (post_tick = 4), so
        // 4 ticks ago is tick 0 (5,800 mm) and 3 ticks ago is tick 1 (6,040 mm).
        let mut rewound = base.clone();
        let events = rewound.advance(&[
            ActorInput {
                action: ActorInput::pulse(1),
                rewind_ticks: 4,
                ..ActorInput::default()
            },
            ActorInput::default(),
        ]);
        assert_eq!(
            events,
            vec![
                attacked(0, 1),
                ArenaEvent::Hit {
                    actor: 0,
                    target: 1,
                    damage: attack_damage(),
                    source: Source::Spell(SpellId::attack()),
                    critical: false,
                }
            ]
        );

        // Interpolation bracket `[clamped, clamped - 1]`: if target was in range at
        // `clamped - 1` (e.g., walking into range at 5,800 mm 4 ticks ago while at
        // 6,040 mm 5 ticks ago), `rewind_ticks = 5` still hits cleanly.
        let mut bracket = close_quarters(1, 6_040);
        bracket.position_history.clear();
        bracket.position_history.push(&bracket.fighters); // 5 ticks ago: 6,040 (out)
        let approach = ActorInput {
            movement: Some(Axes { x: -1000, z: 0 }),
            ..ActorInput::default()
        };
        bracket.advance(&[ActorInput::default(), approach]); // 4 ticks ago: 5,800 (in)
        for _ in 0..3 {
            bracket.advance(&[ActorInput::default(), flee]); // 6,040 -> 6,280 -> 6,520
        }
        let events = bracket.advance(&[
            ActorInput {
                action: ActorInput::pulse(1),
                rewind_ticks: 5,
                ..ActorInput::default()
            },
            ActorInput::default(),
        ]);
        assert!(events.iter().any(|e| matches!(e, ArenaEvent::Hit { .. })));

        // Hard cap: fleeing for MAX_LAG_COMP_TICKS + 1 ticks leaves EVERY slot in
        // history out of range; even `rewind_ticks = u8::MAX` must reject OutOfRange.
        let mut capped = close_quarters(1, 5_800);
        capped.position_history.clear();
        capped.position_history.push(&capped.fighters);
        for _ in 0..=MAX_LAG_COMP_TICKS {
            capped.advance(&[ActorInput::default(), flee]);
        }
        assert_eq!(
            capped.advance(&[
                ActorInput {
                    action: ActorInput::pulse(1),
                    rewind_ticks: u8::MAX,
                    ..ActorInput::default()
                },
                ActorInput::default(),
            ]),
            vec![rejected(0, Rejection::OutOfRange)]
        );

        // Zero range creep against stationary targets: standing 1 mm out of range
        // (6,001 mm) is ALWAYS rejected even with full `MAX_LAG_COMP_TICKS` rewind.
        let mut stationary = close_quarters(1, attack_range() + 1);
        stationary.position_history.clear();
        for _ in 0..MAX_LAG_COMP_TICKS {
            stationary.advance(&[]);
        }
        assert_eq!(
            stationary.advance(&[ActorInput {
                action: ActorInput::pulse(1),
                rewind_ticks: MAX_LAG_COMP_TICKS,
                ..ActorInput::default()
            }]),
            vec![rejected(0, Rejection::OutOfRange)]
        );
    }

    #[test]
    fn bounded_lag_comp_respects_pillar_los_no_mix_and_match_and_strict_completion() {
        use crate::spells::SpellId;
        let layout = fixture();
        let pillar = layout.pillars[0];
        // Caster sits directly south of pillar[0]; target starts east of the
        // pillar in clear view, then steps directly north behind the pillar.
        let caster_pos = Position {
            x: pillar.center.x,
            z: pillar.center.z + pillar.half_z + 1_000,
        };
        let hidden_pos = Position {
            x: pillar.center.x,
            z: pillar.center.z - pillar.half_z - 1_000,
        };
        let visible_pos = Position {
            x: pillar.center.x + pillar.half_x + 1_500,
            z: caster_pos.z,
        };
        assert!(layout.walkable(caster_pos));
        assert!(layout.walkable(hidden_pos));
        assert!(layout.walkable(visible_pos));
        assert!(layout.line_of_sight(caster_pos, visible_pos));
        assert!(!layout.line_of_sight(caster_pos, hidden_pos));
        assert!(
            caster_pos.distance_squared(hidden_pos)
                <= i64::from(SpellId::named("rift_bolt").spell().range).pow(2)
        );
        assert!(
            caster_pos.distance_squared(visible_pos)
                <= i64::from(SpellId::named("rift_bolt").spell().range).pow(2)
        );

        let mut arena = Arena::practice(layout.clone(), 1).unwrap();
        arena.fighters[0].position = caster_pos;
        arena.fighters[1].position = visible_pos;
        arena.position_history.clear();
        arena.position_history.push(&arena.fighters); // 3 ticks ago: visible & in range
        arena.fighters[1].position = hidden_pos;
        arena.advance(&[]); // 2 ticks ago: hidden
        arena.advance(&[]); // 1 tick ago: hidden

        // Present tick rejects LineOfSight; rewinding 3 ticks starts RiftBolt cleanly.
        let mut strict = arena.clone();
        assert_eq!(
            strict.advance(&[ActorInput {
                action: Some(CastAction::Cast {
                    spell: SpellId::named("rift_bolt"),
                    target: Some(1),
                }),
                rewind_ticks: 0,
                ..ActorInput::default()
            }]),
            vec![rejected(0, Rejection::LineOfSight)]
        );

        let mut rewound = arena.clone();
        let events = rewound.advance(&[ActorInput {
            action: Some(CastAction::Cast {
                spell: SpellId::named("rift_bolt"),
                target: Some(1),
            }),
            rewind_ticks: 3,
            ..ActorInput::default()
        }]);
        assert!(events.iter().any(|e| matches!(
            e,
            ArenaEvent::CastStarted { spell, .. } if *spell == SpellId::named("rift_bolt")
        )));

        // Timed cast completions (Phase 4a) do NOT rewind: target staying hidden
        // interrupts RiftBolt on its completion tick as LineOfSight.
        for _ in 1..SpellId::named("rift_bolt").spell().cast_ticks {
            assert_eq!(rewound.advance(&[]), vec![]);
        }
        assert_eq!(
            rewound.advance(&[]),
            vec![ArenaEvent::CastInterrupted {
                actor: 0,
                spell: SpellId::named("rift_bolt"),
                reason: InterruptReason::LineOfSight,
                by: None,
            }]
        );

        // No mix-and-match across ticks: target was visible but OUT OF RANGE 3 ticks ago,
        // and is IN RANGE but BEHIND PILLAR on the present tick -> must still reject!
        let far_visible = Position {
            x: caster_pos.x + 15_000,
            z: caster_pos.z,
        };
        assert!(layout.line_of_sight(caster_pos, far_visible));
        assert!(
            caster_pos.distance_squared(far_visible)
                > i64::from(SpellId::named("rift_bolt").spell().range).pow(2)
        );
        let mut mix = Arena::practice(layout.clone(), 1).unwrap();
        mix.fighters[0].position = caster_pos;
        mix.fighters[1].position = far_visible;
        mix.position_history.clear();
        mix.position_history.push(&mix.fighters);
        mix.fighters[1].position = hidden_pos;
        mix.advance(&[]);
        mix.advance(&[]);
        assert_eq!(
            mix.advance(&[ActorInput {
                action: Some(CastAction::Cast {
                    spell: SpellId::named("rift_bolt"),
                    target: Some(1),
                }),
                rewind_ticks: 3,
                ..ActorInput::default()
            }]),
            vec![rejected(0, Rejection::LineOfSight)]
        );

        // Target liveness is strictly present-tick: a dead target cannot be hit via rewind
        // (2v2 keeps the match running via the living teammate).
        let mut dead = close_quarters(2, 3_000);
        dead.position_history.clear();
        dead.position_history.push(&dead.fighters);
        dead.fighters[1].health = 0;
        assert_eq!(
            dead.advance(&[ActorInput {
                action: ActorInput::pulse(1),
                rewind_ticks: 1,
                ..ActorInput::default()
            }]),
            vec![rejected(0, Rejection::InvalidTarget)]
        );

        // Relayout clears position history so pre-relayout positions cannot be reused.
        let mut relayout_arena = close_quarters(1, 5_800);
        relayout_arena.position_history.clear();
        relayout_arena
            .position_history
            .push(&relayout_arena.fighters);
        relayout_arena.fighters[1].position.x = 6_500;
        assert!(relayout_arena.relayout(layout));
        assert_eq!(
            relayout_arena.advance(&[ActorInput {
                action: ActorInput::pulse(1),
                rewind_ticks: 1,
                ..ActorInput::default()
            }]),
            vec![rejected(0, Rejection::OutOfRange)]
        );
    }

    #[test]
    fn lag_comp_replay_is_deterministic() {
        let mut a = close_quarters(1, 5_800);
        let mut b = a.clone();
        let flee = ActorInput {
            movement: Some(Axes { x: 1000, z: 0 }),
            ..ActorInput::default()
        };
        let cast = ActorInput {
            action: ActorInput::pulse(1),
            rewind_ticks: 3,
            ..ActorInput::default()
        };
        for tick in 0..8 {
            let slots = if tick == 3 {
                [cast, flee]
            } else {
                [ActorInput::default(), flee]
            };
            assert_eq!(a.advance(&slots), b.advance(&slots));
            assert_eq!(a.state_hash(), b.state_hash());
            assert_eq!(a, b);
            assert_eq!(a.position_history, b.position_history);
        }
    }

    // Slice 1.2 (rules 14): the hash also covers each fighter's swing timer
    // and engaged enemy, and the cooldown of the fixture's `test_melee_sap`.
    // Slice 1.3a (rules 15): the same layout, with the cooldowns of the area
    // fixtures (ADR 0100) at the end of each fighter's list. Slice 1.3b
    // (rules 16): a cast's ground point after its target, active and
    // buffered (ADR 0101), and the ground fixtures' cooldowns. Slice 1.3c
    // (rules 17): each fighter's telegraphs and zones after its engaged
    // enemy (ADR 0102), and the zone fixtures' cooldowns. Slice 1.4
    // (rules 18): each aura's amount after its timer, and the shield
    // fixtures' cooldowns (ADR 0103). Slice 1.5 (rules 19): the same
    // layout, with the cooldowns of the immunity fixtures and the shared
    // Break Free (ADR 0104) at the end of each fighter's list. Slice 1.6
    // (rules 20): the same layout, with the cooldowns of the dispel
    // fixtures (ADR 0105) before Break Free's. Slice 1.7 (rules 21): each
    // fighter's timed move after its areas, and the cooldowns of the
    // movement fixtures before Break Free's (ADR 0106). Slice 1.8 (rules
    // 22): a timer per spell school in place of the one lockout timer, and
    // the school fixtures' cooldowns before Break Free's (ADR 0107). Slice
    // 1.9 (rules 23): each fighter's resource holds and beat after its timed
    // move, and the resource fixtures' cooldowns before Break Free's
    // (ADR 0108). Slice 1.10b (rules 24): each fighter's summon state after
    // its beat, and the summon fixtures' cooldowns, Test Clutch's among
    // them (ADR 0110). Slice 1.11 (rules 27): each fighter's time left in
    // combat after its beat, and the stealth fixtures' cooldowns before
    // Break Free's (ADR 0112). Slice 1.12 (rules 28): the link fixtures'
    // cooldowns before Break Free's (ADR 0113). Slice 1.13a (rules 29):
    // the proc and modifier fixtures' cooldowns before Break Free's (ADR
    // 0114); an empty ledger hashes nothing. Slice 1.13b (rules 30): the
    // channel fixtures' cooldowns before Break Free's (ADR 0115). Slice
    // 1.13c (rules 31): the spreading fixtures' cooldowns before Break
    // Free's (ADR 0116). Slice 1.14 (rules 32): the anchor fixtures'
    // cooldowns before Break Free's; each fighter's ground anchors before
    // its areas, only when it has some (ADR 0117). Slice 1.15 (rules 33):
    // the control behaviour fixtures' cooldowns before Break Free's (ADR
    // 0118). Phase 3a (data only, rules 34 unchanged): the Gladiator's kit
    // comes first in the spell list, so every spell index it hashes moved.
    // Rules 36: the shield-break fixtures' cooldowns before Break Free's.
    // Rules 38: the Nightblade's fixtures' cooldowns before Break Free's.
    // The balance slice after the Nightblade measurement (data only): the
    // shield fixtures' blow (`test_strike`) cooldown before Break Free's.
    // Rules 39: the Sunwarden's kit (Phase 3 slice 1) moved the spell
    // indices after it. The Necromancer's kit (Phase 3 slice 1, data only,
    // rules unchanged) moved them again. Rules 44: the PlagueDoctor's kit
    // (Phase 3 slice 1) replaced the shared 4-spell kit in its file, which
    // moved to the test class (so the four's spell indices, and every
    // index after the PlagueDoctor's, moved); the melee fixture takes the
    // same four from the test class (`include_tags`).
    // Rules 45: the Riftcaller's kit (Phase 3 slice 1; the byte layout
    // unchanged) filled its file, moving the spell indices after it once
    // more. Rules 46: the Bloodbinder's kit (Phase 3 slice 1; the byte
    // layout unchanged) filled its file, moving the spell indices after it
    // (the test classes' fixtures) again. Rules 47: the Tidesinger's kit
    // (Phase 3 slice 1; the byte layout unchanged) filled its file, moving
    // the test classes' spell indices once more.
    // Rules 48: the Wildkeeper's kit (Phase 3 slice 1, rules 46 on its own
    // branch; the byte layout unchanged) filled its file, moving the spell
    // indices after it (the Bloodbinder's, the Tidesinger's and the test
    // classes') once more.
    // Rules 61: the Bloodbinder's Arterial Surge proc (2026-12-21; the
    // byte layout unchanged) added a hidden ability to its file, moving
    // the spell indices after it once more.
    const GOLDEN_STATE_HASH: u64 = 17_826_154_611_072_404_010;
}

#[path = "arena_zones.rs"]
mod zone_step;

#[path = "arena_anchors.rs"]
mod anchor_step;

#[path = "arena_procs.rs"]
mod proc_step;

#[path = "arena_spread.rs"]
mod spread_step;

#[path = "arena_sandbox.rs"]
pub mod sandbox;

#[path = "arena_preview.rs"]
mod preview;
pub use preview::Preview;

#[cfg(test)]
#[path = "arena_sandbox_tests.rs"]
mod sandbox_tests;

#[cfg(test)]
#[path = "arena_effects_tests.rs"]
mod effects_tests;

#[cfg(test)]
#[path = "arena_spread_tests.rs"]
mod spread_tests;

#[cfg(test)]
#[path = "arena_events_tests.rs"]
mod events_tests;

#[cfg(test)]
#[path = "arena_mechanics_tests.rs"]
mod mechanics_tests;

#[cfg(test)]
#[path = "arena_auto_attack_tests.rs"]
mod auto_attack_tests;

#[cfg(test)]
#[path = "arena_area_tests.rs"]
mod area_tests;

#[cfg(test)]
#[path = "arena_ground_tests.rs"]
mod ground_tests;

#[cfg(test)]
#[path = "arena_zone_tests.rs"]
mod zone_tests;

#[cfg(test)]
#[path = "arena_shield_tests.rs"]
mod shield_tests;

#[cfg(test)]
#[path = "arena_immunity_tests.rs"]
mod immunity_tests;

#[cfg(test)]
#[path = "arena_dispel_tests.rs"]
mod dispel_tests;

#[cfg(test)]
#[path = "arena_movement_tests.rs"]
mod movement_tests;

#[cfg(test)]
#[path = "arena_ledge_tests.rs"]
mod ledge_tests;

#[cfg(test)]
#[path = "arena_school_tests.rs"]
mod school_tests;

#[cfg(test)]
#[path = "arena_regen_tests.rs"]
mod regen_tests;

#[cfg(test)]
#[path = "arena_resource_tests.rs"]
mod resource_tests;

#[cfg(test)]
#[path = "arena_summon_tests.rs"]
mod summon_tests;

#[cfg(test)]
#[path = "arena_companion_tests.rs"]
mod companion_tests;

#[cfg(test)]
#[path = "arena_stealth_tests.rs"]
mod stealth_tests;

#[cfg(test)]
#[path = "arena_link_tests.rs"]
mod link_tests;

#[cfg(test)]
#[path = "arena_proc_tests.rs"]
mod proc_tests;

#[cfg(test)]
#[path = "arena_channel_tests.rs"]
mod channel_tests;

#[cfg(test)]
#[path = "arena_anchor_tests.rs"]
mod anchor_tests;

#[cfg(test)]
#[path = "arena_control_tests.rs"]
mod control_tests;

#[cfg(test)]
#[path = "arena_preparation_tests.rs"]
mod preparation_tests;

#[cfg(test)]
#[path = "arena_gladiator_tests.rs"]
mod gladiator_tests;

#[cfg(test)]
#[path = "arena_nightblade_tests.rs"]
mod nightblade_tests;

#[cfg(test)]
#[path = "arena_sunwarden_tests.rs"]
mod sunwarden_tests;

#[cfg(test)]
#[path = "arena_necromancer_tests.rs"]
mod necromancer_tests;

#[cfg(test)]
#[path = "arena_plaguedoctor_tests.rs"]
mod plaguedoctor_tests;

#[cfg(test)]
#[path = "arena_riftcaller_tests.rs"]
mod riftcaller_tests;

#[cfg(test)]
#[path = "arena_bloodbinder_tests.rs"]
mod bloodbinder_tests;

#[cfg(test)]
#[path = "arena_tidesinger_tests.rs"]
mod tidesinger_tests;

#[cfg(test)]
#[path = "arena_wildkeeper_tests.rs"]
mod wildkeeper_tests;

#[cfg(test)]
#[path = "arena_class_change_tests.rs"]
mod class_change_tests;

#[cfg(test)]
#[path = "arena_cancel_tests.rs"]
mod cancel_tests;

#[cfg(test)]
#[path = "arena_stat_tests.rs"]
mod stat_tests;
