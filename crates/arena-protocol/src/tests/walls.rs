//! Walls that rise in a fight (ADR 0232) as a client predicts them: a
//! player whose inputs run ahead of the server, fed only what the wire
//! carries, is never corrected while one rises, stands, breaks and goes.

use super::*;
use crate::delta::SnapshotDelta;
use crate::prediction::Predictor;
use arena_sim::walls::{self, Wall};

const WALL: &str = "test_wall";

fn p(x: i32, z: i32) -> Position {
    Position { x, z }
}

/// The player at `start` and an enemy caster north of it, both of the
/// fixture class.
fn duel(start: Position) -> Arena {
    let layout = arena_map::colosseum().layout;
    let mut server = Arena::seated(layout.clone(), &[Class::TestMelee; 2]).unwrap();
    server.set_auto_attacks(false);
    let mut fighters = server.fighters().to_vec();
    (fighters[0].position, fighters[0].facing) = (start, 0);
    (fighters[1].position, fighters[1].facing) = (p(0, -9_000), 0x8000);
    assert!(server.restore_in_place(0, &fighters, None));
    server
}

/// What the player does on input `seq`.
type Script = fn(u32) -> ActorInput;

fn walk(x: i16, z: i16) -> ActorInput {
    ActorInput {
        movement: Some(Axes { x, z }),
        ..ActorInput::default()
    }
}

/// Plays `script` with the client `lead` inputs ahead of the server, the
/// enemy raising its wall at `point` on tick 5 and, with `broken`, the wall
/// struck down on that tick after it turned solid. Every snapshot crosses
/// the wire as the server sends it, after the first as a delta. Returns the
/// player's path.
fn play(
    start: Position,
    point: Position,
    lead: u32,
    broken: Option<u64>,
    script: Script,
) -> Vec<Position> {
    let layout = arena_map::colosseum().layout;
    let mut server = duel(start);
    let mut predictor = Predictor::default();
    predictor.reconcile(&layout, 0, server.fighters().to_vec(), None, 0, 0);
    let spell = SpellId::named(WALL);
    let mut guesses = Vec::new();
    let mut shown: Option<Snapshot> = None;
    let mut path = Vec::new();
    for seq in 1..=300u32 {
        guesses.push(predictor.apply(seq, script(seq)).unwrap());
        let Some(ack) = seq.checked_sub(lead).filter(|&ack| ack > 0) else {
            continue;
        };
        if let (Some(after), Some(wall)) = (broken, server.fighters()[1].wall)
            && server.tick() == wall.solid_at + after
        {
            let mut fighters = server.fighters().to_vec();
            // As by a blow of the tick about to run.
            fighters[1].wall = Some(Wall {
                health: 0,
                ends_at: server.tick() + 1 + u64::from(wall.rule().crumble_ticks),
                ..wall
            });
            assert!(server.restore_in_place(server.tick(), &fighters, None));
        }
        let caster = ActorInput {
            action: (ack == 5).then_some(CastAction::CastAt {
                spell,
                point,
                turn: 0,
            }),
            ..ActorInput::default()
        };
        let events = server.advance(&[script(ack), caster]);
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, ArenaEvent::Rejected { .. })),
            "{events:?}"
        );
        // Over the wire.
        let sent = Snapshot::capture(&server, ack, Vec::new(), &[true, true]);
        let seen = match &shown {
            None => match ServerMessage::decode(&ServerMessage::Snapshot(sent.clone()).encode()) {
                Ok(ServerMessage::Snapshot(seen)) => seen,
                other => panic!("{other:?}"),
            },
            Some(prev) => {
                let (delta, _) = SnapshotDelta::from_pair(prev, &sent).unwrap();
                SnapshotDelta::apply(prev, &delta.encode()).unwrap()
            }
        };
        assert_eq!(seen, sent);
        let moved = predictor.reconcile(
            &layout,
            seen.tick,
            seen.fighters.iter().map(FighterState::combatant).collect(),
            None,
            0,
            ack,
        );
        shown = Some(seen);
        assert_eq!(moved, Some(0), "lead {lead}, input {seq}: corrected");
        // And what was shown for this input is what the server made of it.
        let truth = &server.fighters()[0];
        let guess = &guesses[ack as usize - 1];
        assert_eq!(
            (truth.position, truth.height, truth.momentum),
            (guess.position, guess.height, guess.momentum),
            "lead {lead}, input {ack}"
        );
        path.push(truth.position);
    }
    assert_eq!(predictor.corrections(), 0);
    path
}

/// The longest lead every case here holds for: 200 ms of round trip.
const LEADS: [u32; 3] = [1, 3, 6];

#[test]
fn a_walker_is_never_corrected_as_one_rises_stands_and_goes() {
    for lead in LEADS {
        // Straight at it: stopped while it stands, through once it is gone.
        let path = play(p(0, 9_000), p(0, 2_000), lead, None, |_| walk(0, -1_000));
        let stopped = path.iter().filter(|at| at.z > 2_000).count();
        assert!(
            stopped > 100,
            "lead {lead}: {stopped} ticks on the near side"
        );
        assert!(path.last().unwrap().z < 0, "lead {lead}");
        // Along it, jumping, and round its end.
        play(p(-2_000, 6_000), p(0, 2_000), lead, None, |seq| {
            ActorInput {
                jump: seq % 25 == 0,
                ..walk(600, -800)
            }
        });
        // Back and forth over its line.
        play(p(1_000, 4_000), p(0, 2_000), lead, None, |seq| {
            walk(
                if seq % 7 < 3 { 500 } else { -400 },
                if seq % 40 < 20 { -900 } else { 900 },
            )
        });
    }
}

#[test]
fn whoever_is_eased_out_of_its_way_predicts_it() {
    for lead in LEADS {
        for start in [p(0, 2_000), p(300, 2_200), p(3_900, 1_900)] {
            let path = play(start, p(0, 2_000), lead, None, |_| ActorInput::default());
            assert_ne!(*path.last().unwrap(), start, "it was moved");
        }
        // Walking on its line all the while.
        play(p(-3_000, 2_000), p(0, 2_000), lead, None, |_| walk(700, 0));
    }
}

#[test]
fn a_broken_one_goes_without_a_correction() {
    for lead in LEADS {
        let path = play(p(0, 9_000), p(0, 2_000), lead, Some(40), |_| {
            walk(0, -1_000)
        });
        let whole = play(p(0, 9_000), p(0, 2_000), lead, None, |_| walk(0, -1_000));
        let behind = |path: &[Position]| path.iter().filter(|at| at.z > 2_000).count();
        assert!(behind(&path) + 60 < behind(&whole), "it opened early");
    }
}

/// The rule's own times carry the margin: what a client must be told ahead
/// of is at least as far off as the longest lead tried here.
#[test]
fn the_notice_it_gives_covers_the_leads_tried() {
    let rule = walls::rule_of(SpellId::named(WALL)).unwrap();
    let longest = *LEADS.iter().max().unwrap();
    assert!(rule.crumble_ticks >= longest);
    assert!(rule.rise_ticks / 2 >= longest);
}

#[test]
fn a_wall_outlives_its_owners_hiding_and_bad_ones_are_refused() {
    let mut server = duel(p(0, 9_000));
    server.step(&[ArenaCommand::CastAt {
        actor: 1,
        spell: SpellId::named(WALL),
        point: p(0, 2_000),
    }]);
    let snapshot = Snapshot::capture(&server, 1, Vec::new(), &[true, true]);
    let mut hidden = snapshot.fighters[1].clone();
    hidden.hide();
    assert!(hidden.wall.is_some());
    assert_eq!(hidden.wall, snapshot.fighters[1].wall);
    let bad: [fn(&mut WireWall); 4] = [
        |wall| wall.half_length = 9_000_000,
        |wall| wall.ends_at = wall.solid_at,
        |wall| wall.x = i32::MAX,
        |wall| wall.spell = WireSpell::named("pulse"),
    ];
    for change in bad {
        let mut snapshot = snapshot.clone();
        change(snapshot.fighters[1].wall.as_mut().unwrap());
        assert!(ServerMessage::decode(&ServerMessage::Snapshot(snapshot).encode()).is_err());
    }
}
