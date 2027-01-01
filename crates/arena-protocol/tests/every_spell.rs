//! Every update the rules can make must be one the client takes. A refused
//! one is dropped whole, and a hub world's then stands still until its next
//! full snapshot, up to a second later: a stance cast again did that
//! (2027-01-01), because `Consumed` was not allowed for it.

use std::collections::BTreeSet;

use arena_protocol::{ServerMessage, Snapshot, TickEvent, WireEvent};
use arena_sim::arena::{Arena, ArenaCommand, ArenaEvent, AuraRemoval};
use arena_sim::classes::Class;

const SEATS: usize = 4;
/// Ticks each class plays, and how often everyone is made whole again.
const TICKS: u64 = 9_000;
const WHOLE_EVERY: u64 = 90;

/// A small generator of the same numbers every run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (self.0 >> 33) as usize % sides
    }
}

/// Four of `class` press everything they have at anyone, mostly standing
/// close. What they earn and lose by it is real; now and then health,
/// resources and cooldowns are filled up, so nothing stays out of reach.
fn mash(class: Class, refused: &mut BTreeSet<String>, seen: &mut Vec<ArenaEvent>) {
    let layout = arena_map::colosseum().layout;
    let mut arena = Arena::seated(layout.clone(), &[class; SEATS]).expect("a roster class");
    let mut dice = Dice(7);
    for tick in 0..TICKS {
        if tick % WHOLE_EVERY == 0 {
            let mut fighters = arena.fighters().to_vec();
            fighters.truncate(SEATS);
            let places: Vec<_> = fighters.iter().map(|fighter| fighter.position).collect();
            for (seat, fighter) in fighters.iter_mut().enumerate() {
                fighter.health = fighter.max_health() * (1 + dice.roll(4) as u32) / 4;
                fighter.cooldowns.fill(0);
                let kit = &fighter.class_kit().resources;
                for (held, resource) in fighter.resources.as_mut_slice().iter_mut().zip(kit) {
                    *held = resource.max;
                }
                fighter.position = places[0];
                fighter.position.x += 2_000 * seat as i32;
            }
            if let Some(whole) = Arena::restore(layout.clone(), tick, fighters, None) {
                arena = whole;
                arena.set_seed(tick);
            }
        }
        let commands: Vec<ArenaCommand> = (0..SEATS)
            .map(|actor| {
                let spells = &arena.fighters()[actor].class_kit().spells;
                let spell = spells[dice.roll(spells.len())];
                let target = dice.roll(SEATS);
                if spell.targets_ground() {
                    let point = arena.fighters()[target].position;
                    return ArenaCommand::CastAt {
                        actor,
                        spell,
                        point,
                    };
                }
                ArenaCommand::Cast {
                    actor,
                    spell,
                    target: Some(target),
                }
            })
            .collect();
        let events = arena.step(&commands);
        let connected = vec![true; arena.fighters().len()];
        let taken = |wire: Vec<TickEvent>| {
            let sent = Snapshot::capture(&arena, 0, wire, &connected).view(Some(0));
            ServerMessage::decode(&ServerMessage::Snapshot(sent).encode()).is_ok()
        };
        if !taken(Vec::new()) {
            refused.insert(format!("{}: the state itself", class.id()));
            continue;
        }
        for event in &events {
            let Some(wire) = WireEvent::for_recipient(event, 0) else {
                continue;
            };
            let wire = TickEvent {
                tick: arena.tick(),
                event: wire,
            };
            if !taken(vec![wire]) {
                refused.insert(format!("{}: {event:?}", class.id()));
            }
        }
        seen.extend(events);
    }
}

#[test]
fn the_client_takes_every_update_the_rules_make() {
    let mut refused = BTreeSet::new();
    let mut seen = Vec::new();
    std::thread::scope(|scope| {
        let runs: Vec<_> = Class::ALL
            .into_iter()
            .filter(|class| class.on_roster())
            .map(|class| {
                scope.spawn(move || {
                    let (mut refused, mut seen) = (BTreeSet::new(), Vec::new());
                    mash(class, &mut refused, &mut seen);
                    (refused, seen)
                })
            })
            .collect();
        for run in runs {
            let (no, yes) = run.join().expect("plays");
            refused.extend(no);
            seen.extend(yes);
        }
    });
    let few: Vec<_> = refused.iter().take(40).collect();
    assert!(refused.is_empty(), "{} refused: {few:#?}", refused.len());
    // The fault this was written for did come up.
    assert!(seen.iter().any(|event| matches!(
        event,
        ArenaEvent::AuraRemoved { spell, reason: AuraRemoval::Consumed, .. } if spell.key() == "coldstare"
    )));
}
