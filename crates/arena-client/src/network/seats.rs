//! Local and server numbering: the local player is actor 0, and summons keep
//! their places.

use arena_protocol::FighterState;
use arena_sim::arena::Combatant;

use crate::network::Session;

/// Local order for `seat` among `count` actors: `order[local] = actor`.
pub fn seat_order(seat: usize, count: usize) -> Vec<usize> {
    let team = seat % 2;
    let friends: Vec<usize> = std::iter::once(seat)
        .chain((0..count).filter(|actor| actor % 2 == team && *actor != seat))
        .collect();
    let enemies: Vec<usize> = (0..count).filter(|actor| actor % 2 != team).collect();
    (0..count)
        .map(|local| {
            if local % 2 == 0 {
                friends[local / 2]
            } else {
                enemies[local / 2]
            }
        })
        .collect()
}

/// Local order in a hub world of `count` slots for the player in `seat`:
/// their slot first, then the others in slot order. Stable while the world
/// grows, since new slots only ever come at the end.
pub fn world_order(seat: usize, count: usize) -> Vec<usize> {
    std::iter::once(seat)
        .chain((0..count).filter(|slot| *slot != seat))
        .collect()
}

impl Session {
    /// The server's actor at local place `local`, by the newest snapshot's
    /// roster: a player by the order, a summon by its place (ADR 0111).
    pub(super) fn server_actor(&self, local: usize) -> Option<usize> {
        SummonPlaces::new(&self.order, self.server_len.max(self.order.len()))
            .server(&self.order, local)
    }
}

/// How a match's summon places map to local ones (ADR 0110): the players
/// come first in the local order; a summon keeps its place while the
/// player's team is even on the server, else swaps with its pair's, so
/// its local parity is still its team's (a gone summon pads the roster to
/// an even count then).
#[derive(Clone, Copy, Debug)]
pub(crate) struct SummonPlaces {
    pub(super) seats: usize,
    /// The server's roster length.
    pub(super) len: usize,
    flip: bool,
}

impl SummonPlaces {
    pub(crate) fn new(order: &[usize], len: usize) -> Self {
        let seats = order.len();
        let flip = order.first().is_some_and(|&seat| seat % 2 == 1);
        Self { seats, len, flip }
    }

    /// The server's actor at the local place `local`: a player by the
    /// order, a summon by its place (ADR 0111); `None` past the roster or
    /// for a pad.
    pub(crate) fn server(&self, order: &[usize], local: usize) -> Option<usize> {
        if local < self.seats {
            return order.get(local).copied();
        }
        let server = if self.flip { local ^ 1 } else { local };
        (server >= self.seats && server < self.len).then_some(server)
    }

    /// The local number of the server's actor `server`.
    pub(crate) fn local(&self, order: &[usize], server: usize) -> Option<usize> {
        if server < self.seats {
            order.iter().position(|&actor| actor == server)
        } else if server < self.len {
            Some(if self.flip { server ^ 1 } else { server })
        } else {
            None
        }
    }

    /// The server's actor at each local place; `None` for a pad.
    pub(crate) fn server_order(&self, order: &[usize]) -> Vec<Option<usize>> {
        let extra = self.len.saturating_sub(self.seats);
        let local_len = if self.flip {
            self.seats + extra.next_multiple_of(2)
        } else {
            self.len
        };
        order
            .iter()
            .map(|&actor| Some(actor))
            .chain((self.seats..local_len).map(|place| {
                let server = if self.flip { place ^ 1 } else { place };
                (server < self.len).then_some(server)
            }))
            .collect()
    }

    /// Fills the pads `server_order` left (default fighters) with a gone
    /// summon of the place's team, as the rules pad a roster.
    pub(crate) fn pad(&self, fighters: &mut [Combatant]) {
        let Some(model) = fighters.iter().find_map(|fighter| fighter.unit) else {
            return;
        };
        for place in self.seats..fighters.len() {
            if fighters[place].unit.is_none() {
                let owner = place % 2;
                let mut gone = Combatant::summoned(
                    model.kind,
                    owner,
                    fighters[owner].class,
                    (arena_sim::arena::Position { x: 0, z: 0 }, 0),
                    model.born,
                );
                gone.health = 0;
                fighters[place] = gone;
            }
        }
    }
}

/// Renames a summon's owner, order and focus (ADR 0110) by `local` from
/// the server's actors.
pub(super) fn remap_unit(fighter: &mut Combatant, local: impl Fn(usize) -> Option<usize>) {
    use arena_sim::summons::Order;
    let Some(unit) = fighter.unit.as_mut() else {
        return;
    };
    unit.owner = local(unit.owner).unwrap_or(unit.owner);
    unit.order = match unit.order {
        Order::Free => Order::Free,
        Order::Attack { target } => Order::Attack {
            target: local(target).unwrap_or(target),
        },
        Order::Guard { ally } => Order::Guard {
            ally: local(ally).unwrap_or(ally),
        },
        Order::Hold { target } => Order::Hold {
            target: local(target).unwrap_or(target),
        },
    };
    unit.focus = unit.focus.and_then(local);
}

/// How many players lead a match snapshot's fighters (ADR 0110).
pub(super) fn seats_of(fighters: &[FighterState]) -> usize {
    fighters
        .iter()
        .take_while(|fighter| fighter.unit.is_none())
        .count()
}

/// Renames the unit a charge follows (ADR 0106) by `local` from the
/// server's actor, as auras and zones are.
pub(super) fn remap_motion(fighter: &mut Combatant, local: impl Fn(usize) -> Option<usize>) {
    if let Some(motion) = fighter.motion.as_mut()
        && let arena_sim::forced::MotionGoal::Unit { actor, .. } = &mut motion.goal
    {
        *actor = local(*actor).unwrap_or(*actor);
    }
}
