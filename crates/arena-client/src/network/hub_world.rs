//! A hub world's frames (ADR 0057): its roster and who holds each slot.

use arena_protocol::{Cosmetics, Handle, Snapshot, Tags, WireAppearance, WireEvent};
use arena_sim::arena::{Combatant, Occupant, Rejection, Slot};

use crate::network::events::{
    free_casts_spent, note_free_casts, teleported, told_free_casts, turned_own,
};
use crate::network::seats::{remap_motion, remap_unit, world_order};
use crate::network::{BUFFER, Phase, Received, Session, smooth, yaw};

impl Session {
    /// A hub world's snapshot: the local order from its roster, the
    /// prediction's newest state, the relayed identities for its slots, and
    /// events. Returns this player's rejections.
    pub(super) fn receive_world(
        &mut self,
        snapshot: Snapshot,
        now: f64,
        frame_ticks: &mut Vec<u64>,
    ) -> Option<Vec<Rejection>> {
        let seat = self.seat?;
        let roster = snapshot.roster.as_ref()?;
        if seat >= snapshot.fighters.len()
            || roster
                .slots
                .get(seat)
                .map(|slot| Occupant::from(slot.occupant))
                != Some(Occupant::Player)
        {
            return None;
        }
        while self
            .unacked
            .front()
            .is_some_and(|(seq, _)| *seq <= snapshot.ack)
        {
            let (_, sent) = self.unacked.pop_front().expect("checked front");
            if snapshot.tick > 0 {
                smooth(&mut self.stats.input_ms, (now - sent) * 1000.0);
            }
        }
        let mismatched = snapshot.hub_arena().is_none() || snapshot.shared_hash() != snapshot.hash;
        if mismatched {
            self.stats.hash_mismatches += 1;
        }
        if snapshot.tick > 0 {
            frame_ticks.push(snapshot.tick);
            self.pacer.observe(snapshot.queued);
            self.stats.queued = self.pacer.average();
            self.stats.queued_min = self.pacer.minimum();
        }
        self.order = world_order(seat, snapshot.fighters.len());
        let slots = roster.slots();
        let local = |server: usize| self.order.iter().position(|&a| a == server);
        let fighters: Vec<Combatant> = self
            .order
            .iter()
            .map(|&actor| {
                let mut fighter = snapshot.fighters[actor].combatant();
                if let Some(cast) = fighter.active_cast.as_mut() {
                    cast.target = cast.target.and_then(local);
                }
                if let Some(held) = fighter.buffered_cast.as_mut() {
                    held.target = held.target.and_then(local);
                }
                fighter
                    .auras
                    .remap_casters(|server| local(server).unwrap_or(server));
                for area in &mut fighter.areas {
                    area.remap_units(|server| local(server).unwrap_or(server));
                }
                remap_motion(&mut fighter, local);
                // A pet's owner, order and focus, and its claws' enemy
                // (ADR 0110 amended: pets in hub worlds).
                remap_unit(&mut fighter, local);
                fighter.engaged = fighter.engaged.and_then(|engaged| {
                    Some(arena_sim::arena::Engaged {
                        actor: local(engaged.actor)?,
                        ..engaged
                    })
                });
                fighter
            })
            .collect();
        let teleported = teleported(&snapshot.events, local);
        self.own_teleported |= !self.spectator && teleported & 1 != 0;
        let turned = !self.spectator && turned_own(&snapshot.events, local);
        let before = self
            .snapshots
            .back()
            .filter(|before| before.tick + 1 == snapshot.tick)
            .and_then(|before| before.fighters.first());
        let spent = free_casts_spent(snapshot.tick, &snapshot.events, &fighters, before, local);
        let told = told_free_casts(&mut self.free_told, local);
        note_free_casts(&mut self.free_spent, snapshot.tick, told);
        note_free_casts(&mut self.free_spent, snapshot.tick, spent);
        let local_slots: Vec<Slot> = self.order.iter().map(|&actor| slots[actor]).collect();
        // Only a player can be disconnected: the server marks every slot no
        // socket holds unattached, practice posts and pets among them, and
        // a healing dummy showed "Disconnected" (the user's report of
        // 2026-12-16).
        let connected = self
            .order
            .iter()
            .map(|&actor| {
                slots[actor].occupant != Occupant::Player || snapshot.fighters[actor].connected
            })
            .collect();
        let hidden = self
            .order
            .iter()
            .map(|&actor| snapshot.fighters[actor].hidden)
            .collect();
        if turned {
            self.turned = fighters.first().map(|own| yaw(own.facing));
        }
        let mut rejections = Vec::new();
        for event in &snapshot.events {
            match event.event {
                WireEvent::Rejected(reason) => rejections.push(reason.into()),
                other => {
                    if let Some(shown) = self.local_event(other, 0) {
                        self.events.push_back((event.tick, shown));
                        if self.events.len() > 256 {
                            self.events.pop_front();
                        }
                    }
                }
            }
        }
        self.log_events(snapshot.tick, &snapshot.events, &fighters);
        self.stats.snapshots += 1;
        self.phase = if snapshot.tick > 0 {
            // Started: the countdown is over.
            self.countdown_ends = None;
            Phase::Playing
        } else {
            Phase::Waiting
        };
        let rewound = self
            .snapshots
            .back()
            .is_some_and(|newest| newest.tick > snapshot.tick);
        if rewound || snapshot.tick < self.last_view_tick {
            self.last_view_tick = 0;
            self.view_tick = None;
        }
        while self
            .snapshots
            .back()
            .is_some_and(|newest| newest.tick >= snapshot.tick)
        {
            self.snapshots.pop_back();
        }
        self.first_tick.get_or_insert(snapshot.tick);
        self.snapshots.push_back(Received {
            tick: snapshot.tick,
            fighters,
            connected,
            hidden,
            result: None,
            scoreboard: None,
            world: Some((local_slots, roster.next_id)),
            teleported,
        });
        self.newest_at = now;
        while self.snapshots.len() > BUFFER {
            self.snapshots.pop_front();
        }
        // Deltas build only on a snapshot that checked out; otherwise they
        // wait for the next full one.
        self.last_world = (!mismatched).then(|| snapshot.clone());
        self.newest_world = Some(snapshot);
        self.relay_members();
        Some(rejections)
    }

    /// Hub worlds: the handles, tags and looks of each local slot, from the
    /// member relay and the newest roster (none for vacant slots and
    /// training enemies).
    pub(super) fn relay_members(&mut self) {
        let Some((slots, _)) = self
            .snapshots
            .back()
            .and_then(|newest| newest.world.as_ref())
        else {
            return;
        };
        let member = |slot: &Slot| {
            (slot.occupant == Occupant::Player)
                .then(|| self.members.get(&slot.id))
                .flatten()
        };
        let handles: Vec<Option<Handle>> = slots
            .iter()
            .map(|slot| member(slot).and_then(|m| m.handle))
            .collect();
        let tags: Vec<Tags> = slots
            .iter()
            .map(|slot| member(slot).map_or_else(Tags::default, |m| m.tags))
            .collect();
        let looks: Vec<Option<WireAppearance>> = slots
            .iter()
            .map(|slot| member(slot).and_then(|m| m.appearance.clone()))
            .collect();
        let cosmetics: Vec<Cosmetics> = slots
            .iter()
            .map(|slot| member(slot).map_or_else(Cosmetics::default, |m| m.cosmetics.clone()))
            .collect();
        self.handles = handles;
        self.tags = tags;
        self.cosmetics = cosmetics;
        if self.appearances != looks {
            self.appearances = looks;
            self.appearances_version += 1;
        }
    }
}
