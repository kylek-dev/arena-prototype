//! Summoned units (ADR 0110, matrix rows M41, M43 and M46): the units an
//! ability raises, kept as fighters of the arena so targeting, areas,
//! auras, the damage pipeline, diminishing returns, immunities, zones and
//! moves treat them as they treat players.
//!
//! The rules, in short:
//!
//! - **Where they live:** a match's roster is its players (actors
//!   `0..seats`), then summon places. A summon takes a place of its owner's
//!   parity, so team rules (actor parity) hold for it; a place whose summon
//!   is gone (fallen, dissolved, replaced or consumed: health 0) is reused
//!   first. A team has at most `summons.max_per_team` living summons, so a
//!   match roster never passes [`crate::arena::MAX_MATCH_ROSTER`]. A hub
//!   world (ADR 0110 amended 2026-12-15) seats each pet in a `Summon` slot
//!   of its own: the first vacant one, else a new one, else the fair-share
//!   rule's (`Arena::raise`); a player has at most `max_per_team` there.
//! - **Life:** a unit has its registry entry's health pool and lasts its
//!   lifetime; it dies with its owner; past its cap (raised while the
//!   owner bears a `cap_raised_by` aura) the owner's oldest of the kind
//!   dissolves, and past the team's limit the owner's oldest summon of any
//!   kind (none to replace: it does not rise).
//! - **Rounds:** only players decide a round: it ends when every player of
//!   a team is down, whatever summons stand.
//! - **AI** (server side, deterministic, read from the state as the tick
//!   begins): an `Attack` order's target while it lives; else the owner's
//!   engaged enemy or the enemy it last cast a hostile spell at, unless the
//!   owner holds it under a fear or an incapacitate; else the nearest enemy
//!   player, then the nearest enemy summon, within the leash of the owner;
//!   else back to within `follow_mm` of the owner. A `Guard` order stays by
//!   its ally and strikes enemies in reach. Units walk with the map's
//!   slide, like players, and crowd control stops them as it stops players.

use crate::arena::{AXIS_LIMIT, Axes, Combatant, MOVE_PER_TICK, Position};
use crate::auto_attacks::Engaged;
use crate::classes::Class;
use crate::spells::{ClassKit, Passives, SummonId};

/// The class kit a summon plays by: no spells, resources, passives, gain
/// rules or weapon (its swing is its registry entry's).
pub static UNIT_KIT: ClassKit = ClassKit {
    class: Class::Test,
    playable: false,
    max_health: 0,
    resources: Vec::new(),
    spells: Vec::new(),
    passives: Passives {
        effects: Vec::new(),
    },
    auto_attack: None,
    attack: None,
    gains: Vec::new(),
    thresholds: Vec::new(),
    beat_window: 0,
    companion: None,
    ambush_percent: 0,
    ambush_unparried: false,
    aura_damage: Vec::new(),
    procs: Vec::new(),
};

/// What a unit was ordered to do (ADR 0110, M43).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Order {
    /// Follows its owner's lead.
    #[default]
    Free,
    /// Attacks this enemy while it can.
    Attack { target: usize },
    /// Stays by this ally and strikes enemies in reach.
    Guard { ally: usize },
    /// Holds this enemy (ADR 0111: Clutching Dead's grappling Ghoul):
    /// stands still and strikes nothing.
    Hold { target: usize },
}

/// `order_until` of an order that lasts until another replaces it (a
/// companion's, ADR 0111).
pub const UNTIL_REPLACED: u64 = u64::MAX;

/// What makes a fighter a summon (ADR 0110).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unit {
    pub kind: SummonId,
    /// The player that raised it: a player of its team.
    pub owner: usize,
    /// The tick it rose: an owner's oldest is replaced first.
    pub born: u64,
    /// The first tick it is gone (born plus its lifetime).
    pub expires: u64,
    pub order: Order,
    /// The first tick its order is over (`order` is `Free` from then).
    pub order_until: u64,
    /// Swing speed added while the order lasts, in percent (100 swings
    /// twice as fast).
    pub swing_percent: u32,
    /// The enemy its owner last cast a hostile spell at.
    pub focus: Option<usize>,

    pub summon_cost: u32,

}
impl Unit {
    /// A fresh unit of `kind` for `owner`, rising at `tick`.
    pub fn new(kind: SummonId, owner: usize, tick: u64) -> Self {
        Self {
            kind,
            owner,
            born: tick,
            expires: tick.saturating_add(u64::from(kind.unit().lifetime_ticks)),
            order: Order::Free,
            order_until: 0,
            swing_percent: 0,
            focus: None,
            summon_cost: 0,
        }
    }

    /// Its order at `tick` (`Free` once it is over).
    pub fn order_at(&self, tick: u64) -> Order {
        if tick < self.order_until {
            self.order
        } else {
            Order::Free
        }
    }

    /// Whether it swings at `tick` (ADR 0111): a mirror never does, nor a
    /// unit holding an enemy.
    pub fn swings(&self, tick: u64) -> bool {
        self.kind.unit().mirror.is_none() && !matches!(self.order_at(tick), Order::Hold { .. })
    }

    /// A companion's lifetime does not end (ADR 0111): while it stands its
    /// `expires` is its `born`; once killed, `expires` is the tick it
    /// regrows. Whether it is a fallen companion waiting to regrow.
    pub fn awaits_regrowth(&self, health: u32) -> bool {
        health == 0 && self.kind.unit().is_companion() && self.expires > self.born
    }

    /// Ticks between its swings at `tick`, an order's haste included.
    pub fn swing_ticks(&self, tick: u64) -> u32 {
        let base = self.kind.unit().swing_ticks;
        if tick < self.order_until && self.swing_percent > 0 {
            (u64::from(base) * 100 / (100 + u64::from(self.swing_percent))).max(1) as u32
        } else {
            base
        }
    }

    /// Whether this could be a summon on a roster of `roster_len`: a known
    /// kind, an owner and aims on the roster, an order with time and its
    /// lifetime no longer than its kind's.
    pub fn is_valid(&self, roster_len: usize) -> bool {
        if self.kind.index() >= SummonId::count() {
            return false;
        }
        let def = self.kind.unit();
        let aims = match self.order {
            Order::Free => self.order_until == 0 && self.swing_percent == 0,
            Order::Attack { target } => target < roster_len,
            Order::Guard { ally } => ally < roster_len,
            Order::Hold { target } => target < roster_len,
        };
        // A companion's `expires` is its regrowth (ADR 0111), with no
        // lifetime to bound it.
        let lifetime = def.is_companion()
            || self.expires.saturating_sub(self.born) <= u64::from(def.lifetime_ticks);
        aims && self.owner < roster_len
            && self.focus.is_none_or(|focus| focus < roster_len)
            && self.expires >= self.born
            && lifetime
            && self.swing_percent <= 300
    }
}

/// Whether `owner` holds `enemy` under a control its pets must not break
/// (ADR 0110: M43, the Hollow Host): one that takes control away and that
/// damage may break (ADR 0118), a fear or an incapacitate by default.
pub fn held_by(enemy: &Combatant, owner: usize) -> bool {
    enemy
        .auras
        .iter()
        .any(|aura| aura.caster == owner && aura.spec().is_some_and(|spec| spec.pauses_attacks()))
}

/// What a unit does this tick (ADR 0110): where it walks and faces, and
/// the enemy its swings are engaged with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Steer {
    pub movement: Option<Axes>,
    pub facing: Option<u16>,
    pub engaged: Option<Engaged>,
}

/// The pet AI (ADR 0110) for the summon at `unit`, from `fighters` as the
/// tick begins; `enemies(a, b)` says whether two actors are enemies.
pub fn steer(
    fighters: &[Combatant],
    unit: usize,
    tick: u64,
    enemies: impl Fn(usize, usize) -> bool,
) -> Steer {
    let me = &fighters[unit];
    let Some(state) = me.unit else {
        return Steer::default();
    };
    let Some(owner) = fighters.get(state.owner) else {
        return Steer::default();
    };
    if me.health == 0 {
        return Steer::default();
    }
    let def = state.kind.unit();
    // A mirror stands where it rose, facing the unit it repeats blows on
    // (ADR 0111).
    if def.mirror.is_some() {
        let facing = match state.order {
            Order::Attack { target } => fighters
                .get(target)
                .and_then(|bound| face(me.position, bound.position)),
            _ => None,
        };
        return Steer {
            movement: None,
            facing,
            engaged: None,
        };
    }
    let leash = i64::from(def.leash_mm).pow(2);
    let target_ok = |enemy: usize| {
        enemy != unit
            && enemies(unit, enemy)
            && fighters.get(enemy).is_some_and(|other| {
                other.health > 0
                        && !other.untargetable()
                        // Unseen in stealth by this unit (ADR 0112).
                        && !crate::stealth::hidden_from(me, other)
            })
    };
    let free = |enemy: usize| {
        target_ok(enemy)
            && !held_by(&fighters[enemy], state.owner)
            && owner.position.distance_squared(fighters[enemy].position) <= leash
    };
    // Unordered, a summon leaves alone any enemy under a control that
    // damage breaks, whoever cast it (a teammate's sap included).
    let calm = |enemy: usize| free(enemy) && !fighters[enemy].auras.under_breakable_control();
    let reach = i64::from(def.reach_mm);
    // Close to well within reach, so the swing that follows reaches.
    let stop = reach - (reach / 4).min(300);
    let chase = |enemy: usize, chosen: bool| Steer {
        movement: approach(me, fighters[enemy].position, stop),
        facing: face(me.position, fighters[enemy].position),
        engaged: Some(Engaged {
            actor: enemy,
            chosen,
        }),
    };
    let follow = |to: Position| Steer {
        movement: approach(me, to, i64::from(def.follow_mm)),
        facing: None,
        engaged: None,
    };
    // A companion harries only within its leash of its owner (ADR 0111);
    // past it the order lapses at the end of the tick.
    let leashed = |target: usize| {
        !def.is_companion() || owner.position.distance_squared(fighters[target].position) <= leash
    };
    match state.order_at(tick) {
        // An order chooses its target, never the owner's own fear or
        // incapacitate; like the owner's own chosen swings, its claws pause
        // while the target is under any control damage breaks (a
        // teammate's sap included) and resume when it ends (ADR 0099,
        // changed by the user 2026-12-12).
        Order::Attack { target }
            if target_ok(target) && !held_by(&fighters[target], state.owner) && leashed(target) =>
        {
            return chase(target, true);
        }
        Order::Guard { ally } if fighters.get(ally).is_some_and(|ally| ally.health > 0) => {
            return follow(fighters[ally].position);
        }
        // Holding an enemy (ADR 0111): it stands still and swings at
        // nobody.
        Order::Hold { target } if fighters.get(target).is_some_and(|held| held.health > 0) => {
            return Steer {
                movement: None,
                facing: face(me.position, fighters[target].position),
                engaged: None,
            };
        }
        _ => {}
    }
    // A companion with no order heels (ADR 0111): it follows its owner and
    // bites the nearest enemy striking its owner in melee (engaged with
    // the owner, within melee reach of it).
    if def.is_companion() {
        let melee = i64::from(crate::data::CombatData::embedded().rules().melee_reach_mm).pow(2);
        let biter = (0..fighters.len())
            .filter(|&enemy| {
                calm(enemy)
                    && fighters[enemy]
                        .engaged
                        .is_some_and(|engaged| engaged.actor == state.owner)
                    && owner.position.distance_squared(fighters[enemy].position) <= melee
            })
            .min_by_key(|&enemy| {
                (
                    me.position.distance_squared(fighters[enemy].position),
                    enemy,
                )
            });
        return match biter {
            Some(enemy) => chase(enemy, false),
            None => follow(owner.position),
        };
    }
    // The enemy its owner chose (cast at, or engaged by a cast), then the
    // one its owner last cast at, then the one its owner swings at. None is
    // chosen for the summon: its swings still spare breakable controls.
    let chosen = owner.engaged.filter(|engaged| engaged.chosen);
    let automatic = owner.engaged.filter(|engaged| !engaged.chosen);
    let lead = chosen
        .map(|engaged| engaged.actor)
        .into_iter()
        .chain(state.focus)
        .chain(automatic.map(|engaged| engaged.actor))
        .find(|&enemy| calm(enemy));
    if let Some(enemy) = lead {
        return chase(enemy, false);
    }
    // The nearest enemy player, then the nearest enemy summon, ties to the
    // lowest actor.
    let nearest = (0..fighters.len())
        .filter(|&enemy| calm(enemy))
        .min_by_key(|&enemy| {
            (
                fighters[enemy].unit.is_some(),
                me.position.distance_squared(fighters[enemy].position),
                enemy,
            )
        });
    match nearest {
        Some(enemy) => chase(enemy, false),
        None => follow(owner.position),
    }
}

/// Axes that walk `me` toward `to`, ending `stop_mm` short without passing
/// it; `None` once within `stop_mm`.
fn approach(me: &Combatant, to: Position, stop_mm: i64) -> Option<Axes> {
    let from = me.position;
    let gap = (from.distance_squared(to).unsigned_abs()).isqrt() as i64;
    if gap <= stop_mm.max(0) {
        return None;
    }
    let pace = i64::from(MOVE_PER_TICK) * i64::from(me.speed_percent()) / 100;
    let length = i64::from(AXIS_LIMIT) * (gap - stop_mm).min(pace.max(1)) / pace.max(1);
    let x = (i64::from(to.x) - i64::from(from.x)) * length / gap;
    let z = (i64::from(to.z) - i64::from(from.z)) * length / gap;
    (x != 0 || z != 0).then_some(Axes {
        x: x as i16,
        z: z as i16,
    })
}

/// The heading from `from` toward `to`, `None` when they meet.
fn face(from: Position, to: Position) -> Option<u16> {
    (from != to).then(|| {
        crate::arena::binary_atan2(
            i64::from(from.x) - i64::from(to.x),
            i64::from(from.z) - i64::from(to.z),
        )
    })
}
