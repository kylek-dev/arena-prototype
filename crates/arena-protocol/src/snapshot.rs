//! A world as sent, [`Snapshot`], its roster and scores, the checks it must
//! pass and the state hash both sides compare.

use super::*;

/// Authoritative per-seat combat totals delivered in a finished match's final
/// [`Snapshot`] (in server actor order). Not part of `Arena::state_hash()`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FighterScore {
    pub damage_done: u32,
    pub damage_taken: u32,
    pub healing_done: u32,
    pub healing_received: u32,
    pub killing_blows: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    /// The tick this state follows (`Arena::tick()` after advancing).
    pub tick: u64,
    /// The last input `seq` applied for the recipient.
    pub ack: u32,
    /// The recipient's inputs still queued after this tick. Clients pace
    /// their sending to keep it near one (`prediction::Pacer`).
    pub queued: u8,
    /// [`shared_hash`] of this state (ADR 0109; `Arena::state_hash()`
    /// before protocol 31): the same for every recipient of a tick.
    pub hash: u64,
    pub result: Option<WireResult>,
    /// Every fighter in actor order, with enough state to rebuild the
    /// arena for prediction and to check `hash`. Only the recipient's own
    /// fighter carries its kit's cooldowns and buffered cast; every other
    /// is [`FighterState::conceal`]ed (ADR 0109, protocol 31).
    pub fighters: Vec<FighterState>,
    /// Authoritative end-of-match per-seat totals in server actor order.
    /// Always `None` while the match is running; populated on the final
    /// snapshot (`result.is_some()`). Not part of `hash`.
    pub scoreboard: Option<Vec<FighterScore>>,
    /// A hub world's slots, one per fighter (ADR 0057); `None` for a match.
    /// Part of `hash`.
    pub roster: Option<WireRoster>,
    pub events: Vec<TickEvent>,
}

/// Who holds a hub world slot. `Summon` and `HealingDummy` since protocol
/// 45 (ADR 0110 and ADR 0075 amended, 2026-12-15); `TankDummy` since 52.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WireOccupant {
    Vacant,
    Player,
    TrainingEnemy,
    Summon,
    HealingDummy,
    TankDummy,
}

impl From<Occupant> for WireOccupant {
    fn from(occupant: Occupant) -> Self {
        match occupant {
            Occupant::Vacant => Self::Vacant,
            Occupant::Player => Self::Player,
            Occupant::TrainingEnemy => Self::TrainingEnemy,
            Occupant::Summon => Self::Summon,
            Occupant::HealingDummy => Self::HealingDummy,
            Occupant::TankDummy => Self::TankDummy,
        }
    }
}

impl From<WireOccupant> for Occupant {
    fn from(occupant: WireOccupant) -> Self {
        match occupant {
            WireOccupant::Vacant => Self::Vacant,
            WireOccupant::Player => Self::Player,
            WireOccupant::TrainingEnemy => Self::TrainingEnemy,
            WireOccupant::Summon => Self::Summon,
            WireOccupant::HealingDummy => Self::HealingDummy,
            WireOccupant::TankDummy => Self::TankDummy,
        }
    }
}

/// A hub world slot on the wire ([`Slot`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireSlot {
    pub occupant: WireOccupant,
    pub id: u32,
    pub home: [i32; 2],
    pub home_facing: u16,
    pub respawn_at: Option<u64>,
}

impl From<Slot> for WireSlot {
    fn from(slot: Slot) -> Self {
        Self {
            occupant: slot.occupant.into(),
            id: slot.id,
            home: [slot.home.x, slot.home.z],
            home_facing: slot.home_facing,
            respawn_at: slot.respawn_at,
        }
    }
}

impl From<WireSlot> for Slot {
    fn from(slot: WireSlot) -> Self {
        Self {
            occupant: slot.occupant.into(),
            id: slot.id,
            home: Position {
                x: slot.home[0],
                z: slot.home[1],
            },
            home_facing: slot.home_facing,
            respawn_at: slot.respawn_at,
        }
    }
}

/// A hub world's roster: its slots in actor order and the next fighter id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireRoster {
    pub slots: Vec<WireSlot>,
    pub next_id: u32,
}

impl WireRoster {
    /// The roster of `arena`, or `None` for a match.
    pub fn of(arena: &Arena) -> Option<Self> {
        (arena.rules() == Rules::Hub).then(|| Self {
            slots: arena.slots().iter().map(|&slot| slot.into()).collect(),
            next_id: arena.next_id(),
        })
    }

    pub fn slots(&self) -> Vec<Slot> {
        self.slots.iter().map(|&slot| slot.into()).collect()
    }
}

impl Snapshot {
    /// The arena's current state, every fighter in full, carrying `events`
    /// already filtered with [`WireEvent::for_recipient`]. `connected[i]`
    /// says whether actor `i`'s player is attached; missing entries are
    /// disconnected. A server sends a recipient its [`Self::view`]
    /// (ADR 0109): decoding refuses a snapshot with more than one fighter
    /// in full.
    pub fn capture(arena: &Arena, ack: u32, events: Vec<TickEvent>, connected: &[bool]) -> Self {
        Self {
            tick: arena.tick(),
            ack,
            queued: 0,
            hash: shared_state_hash(arena),
            result: arena.result().map(WireResult::from),
            fighters: arena
                .fighters()
                .iter()
                .enumerate()
                .map(|(index, fighter)| {
                    FighterState::new(fighter, connected.get(index).copied().unwrap_or(false))
                })
                .collect(),
            scoreboard: None,
            roster: WireRoster::of(arena),
            events,
        }
    }

    /// This snapshot as `viewer`'s player is sent it (ADR 0109): every
    /// other fighter [`FighterState::conceal`]ed. `None` (a spectator)
    /// conceals every fighter. The hash is already the same for everyone.
    ///
    /// A player is sent every stealthed enemy beyond its detection radius
    /// in hidden form ([`FighterState::hide`], ADR 0112), its bits cleared
    /// from every area, and none of the events that tell where it is or
    /// what it does ([`WireEvent::reveals`]); teammates and spectators see
    /// every unit.
    pub fn view(mut self, viewer: Option<usize>) -> Self {
        let hidden = viewer.map_or(0, |viewer| self.hidden_from(viewer));
        if hidden != 0 {
            self.events.retain(|item| !item.event.reveals(hidden));
        }
        for (index, fighter) in self.fighters.iter_mut().enumerate() {
            if Some(index) != viewer {
                fighter.conceal();
            }
            if index < 64 && hidden & (1 << index) != 0 {
                fighter.hide();
            }
        }
        if hidden != 0 {
            for fighter in &mut self.fighters {
                for area in &mut fighter.areas.0 {
                    area.holders &= !hidden;
                    area.entered &= !hidden;
                }
                // A link a hidden unit cast tells where its tether runs
                // (ADR 0113).
                drop_links_of(&mut fighter.auras.0, hidden);
            }
        }
        self
    }

    /// The fighters hidden from `viewer` (ADR 0112), as a bitset by actor:
    /// its enemies, stealthed, beyond their detection radius from where
    /// `viewer` stands (teams as the rules read them).
    pub fn hidden_from(&self, viewer: usize) -> u64 {
        let Some(observer) = self.fighters.get(viewer) else {
            return 0;
        };
        let from = Position {
            x: observer.x,
            z: observer.z,
        };
        let slots = self
            .roster
            .as_ref()
            .map(WireRoster::slots)
            .unwrap_or_default();
        let mut hidden = 0u64;
        for (index, fighter) in self.fighters.iter().enumerate().take(64) {
            if arena_sim::arena::enemies(&slots, viewer, index)
                && (fighter.hidden
                    || arena_sim::stealth::hidden_at(
                        from,
                        Position {
                            x: fighter.x,
                            z: fighter.z,
                        },
                        &fighter.auras.0,
                    ))
            {
                hidden |= 1 << index;
            }
        }
        hidden
    }

    /// The fighters this snapshot carries hidden (ADR 0112), as a bitset
    /// by actor.
    pub fn sent_hidden(&self) -> u64 {
        self.fighters
            .iter()
            .enumerate()
            .take(64)
            .filter(|(_, fighter)| fighter.hidden)
            .fold(0u64, |bits, (index, _)| bits | 1 << index)
    }

    /// [`shared_hash`] of what this snapshot shows: what its `hash` must
    /// be, whoever received it (a fighter sent hidden counts as
    /// stealthed).
    pub fn shared_hash(&self) -> u64 {
        let fighters: Vec<Combatant> = self.fighters.iter().map(FighterState::combatant).collect();
        let hidden = self.sent_hidden();
        shared_hash_hiding(
            self.tick,
            &fighters,
            hidden,
            self.result.map(RoundResult::from),
            self.roster.as_ref(),
        )
    }

    /// Rebuilds the hub world this snapshot shows (`None` for a match or an
    /// inconsistent roster), as a client predicting in a hub does.
    pub fn hub_arena(&self) -> Option<Arena> {
        let roster = self.roster.as_ref()?;
        Arena::restore_hub(
            self.tick,
            roster.slots(),
            self.fighters.iter().map(FighterState::combatant).collect(),
            roster.next_id,
        )
    }

    /// Attaches authoritative per-seat end-of-match totals to this snapshot.
    pub fn with_scoreboard(mut self, scoreboard: Vec<FighterScore>) -> Self {
        self.scoreboard = Some(scoreboard);
        self
    }
}

/// The hash a snapshot carries (ADR 0109): [`Arena::hash_world`] of the
/// state with every fighter [`conceal`]ed and every stealthed one in its
/// hidden form, its bits cleared from every area ([`hide`], ADR 0112), so
/// it is the same for every recipient of a tick and each one can check it
/// from what it was sent.
/// `roster` is a hub world's (`None` for a match).
pub fn shared_hash(
    tick: u64,
    fighters: &[Combatant],
    result: Option<RoundResult>,
    roster: Option<&WireRoster>,
) -> u64 {
    shared_hash_hiding(tick, fighters, stealthed_units(fighters), result, roster)
}

/// [`shared_hash`] with `hidden` (a bitset by actor) taken in hidden form
/// besides every stealthed fighter: what a recipient sent some fighters
/// hidden computes.
fn shared_hash_hiding(
    tick: u64,
    fighters: &[Combatant],
    hidden: u64,
    result: Option<RoundResult>,
    roster: Option<&WireRoster>,
) -> u64 {
    // Every stealthed fighter in hidden form (ADR 0112): each recipient
    // sees some of them in full and the rest hidden, so the hash covers
    // only what all of them are sent.
    let hidden = hidden | stealthed_units(fighters);
    let mut shown: Vec<Combatant> = fighters
        .iter()
        .enumerate()
        .map(|(index, fighter)| {
            let mut fighter = fighter.clone();
            conceal(&mut fighter);
            if index < 64 && hidden & (1 << index) != 0 {
                hide(&mut fighter);
            }
            fighter
        })
        .collect();
    clear_area_bits(&mut shown, hidden);
    // So are the links they cast, wherever they lie (ADR 0113).
    for fighter in &mut shown {
        drop_links_of(&mut fighter.auras, hidden);
    }
    let slots = roster.map(WireRoster::slots);
    Arena::hash_world(
        tick,
        &shown,
        result,
        slots.as_deref().zip(roster.map(|roster| roster.next_id)),
    )
}

/// [`shared_hash`] of `arena`'s state now.
pub fn shared_state_hash(arena: &Arena) -> u64 {
    shared_hash(
        arena.tick(),
        arena.fighters(),
        arena.result(),
        WireRoster::of(arena).as_ref(),
    )
}

pub(super) fn valid_snapshot(snapshot: &Snapshot) -> bool {
    let count = snapshot.fighters.len();
    if snapshot.events.len() > MAX_EVENTS {
        return false;
    }
    // Only the recipient's own fighter is sent in full (ADR 0109). A
    // summon (ADR 0110) holds nothing `conceal` hides (no cooldowns, no
    // held cast), so it is concealed as every recipient sees it, its
    // owner's included, and this stays a count of one player.
    if snapshot
        .fighters
        .iter()
        .filter(|fighter| !fighter.is_concealed())
        .count()
        > 1
    {
        return false;
    }
    // A fighter sent hidden is exactly its hidden form (ADR 0112).
    if snapshot
        .fighters
        .iter()
        .any(|fighter| fighter.hidden && !fighter.is_hidden_form())
    {
        return false;
    }
    if let Some(roster) = &snapshot.roster {
        // A hub world: no round, no scoreboard, a roster the rules could
        // have produced (the sim's own check).
        let fighters: Vec<Combatant> = snapshot
            .fighters
            .iter()
            .map(FighterState::combatant)
            .collect();
        if !(1..=MAX_WORLD_FIGHTERS).contains(&count)
            || snapshot.result.is_some()
            || snapshot.scoreboard.is_some()
            || !arena_sim::arena::valid_hub_roster(&roster.slots(), &fighters, roster.next_id)
            || snapshot
                .events
                .iter()
                .any(|item| matches!(item.event, WireEvent::Finished(_)))
        {
            return false;
        }
    } else {
        // A match: its players, then its summons (ADR 0110), the shape
        // the rules give a roster; one score a player.
        let fighters: Vec<Combatant> = snapshot
            .fighters
            .iter()
            .map(FighterState::combatant)
            .collect();
        if !(2..=MAX_MATCH_FIGHTERS).contains(&count)
            || !arena_sim::arena::valid_match_roster(&fighters)
            || !snapshot.result.is_none_or(valid_result)
        {
            return false;
        }
        if let Some(scores) = &snapshot.scoreboard
            && (snapshot.result.is_none() || scores.len() != arena_sim::arena::seats_of(&fighters))
        {
            return false;
        }
        if !fighters.iter().all(|fighter| fighter.is_valid(count))
            || !arena_sim::arena::valid_engagements(&fighters)
        {
            return false;
        }
    }
    let classes: Vec<Class> = snapshot
        .fighters
        .iter()
        .map(|fighter| fighter.class.0)
        .collect();
    let units: Vec<bool> = snapshot
        .fighters
        .iter()
        .map(|fighter| fighter.unit.is_some())
        .collect();
    let tanks: Vec<bool> = snapshot.roster.as_ref().map_or_else(Vec::new, |roster| {
        roster
            .slots
            .iter()
            .map(|slot| slot.occupant == WireOccupant::TankDummy)
            .collect()
    });
    snapshot
        .events
        .iter()
        .all(|item| item.event.is_valid_with(&classes, &units, &tanks))
}
