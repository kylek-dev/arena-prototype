//! The free casts a player spent before it joined again (ADR 0114 amended
//! 2026-12-18): bounded at decode.

use arena_protocol::{DecodeError, MAX_WORLD_FIGHTERS, ServerMessage, SpentFreeCast, WireSpell};

fn decode(spent: Vec<SpentFreeCast>) -> Result<ServerMessage, DecodeError> {
    ServerMessage::decode(&ServerMessage::FreeCastsSpent(spent).encode())
}

#[test]
fn spent_free_casts_round_trip_within_the_rules() {
    let good = SpentFreeCast {
        spell: WireSpell::named("shadeslip"),
        target: 2,
        ticks: 150,
    };
    for spent in [vec![good], vec![good; arena_sim::procs::MAX_ENTRIES]] {
        assert_eq!(
            decode(spent.clone()),
            Ok(ServerMessage::FreeCastsSpent(spent))
        );
    }
    for spent in [
        vec![],
        vec![good; arena_sim::procs::MAX_ENTRIES + 1],
        vec![SpentFreeCast { ticks: 0, ..good }],
        vec![SpentFreeCast {
            ticks: u32::MAX,
            ..good
        }],
        vec![SpentFreeCast {
            target: MAX_WORLD_FIGHTERS as u8,
            ..good
        }],
        // A spell that is never cast free.
        vec![SpentFreeCast {
            spell: WireSpell::named("quell"),
            ..good
        }],
    ] {
        assert_eq!(decode(spent), Err(DecodeError::OverLimit));
    }
}
