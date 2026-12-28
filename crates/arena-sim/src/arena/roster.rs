//! Who is in the world: the kinds of world, the slots of a hub, seating a
//! match, and the checks a roster must pass.

use super::*;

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
}

/// Whether a summon place is held (ADR 0110, ADR 0111): by a standing
/// summon, or a companion waiting to regrow.
pub(super) fn holds_place(fighter: &Combatant) -> bool {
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

/// A vacant hub slot's fighter: fallen, so nothing acts for it, and never
/// targeted because its slot is vacant.
pub fn vacant_fighter() -> Combatant {
    let mut fighter = Combatant::new(Position { x: 0, z: 0 }, 0);
    fighter.health = 0;
    fighter.resources = fighter.resources.emptied();
    fighter
}

pub(super) fn count_players(slots: &[Slot]) -> usize {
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

pub(super) fn valid_fighters(fighters: &[Combatant]) -> bool {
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
