//! Who has loaded the map (ADR 0201): bounded at decode.

use arena_protocol::{DecodeError, MAX_COUNTDOWN_TICKS, MAX_FIGHTERS, ServerMessage};

fn decode(loaded: Vec<bool>, ticks: u16) -> Result<ServerMessage, DecodeError> {
    ServerMessage::decode(&ServerMessage::Loading { loaded, ticks }.encode())
}

#[test]
fn loading_round_trips_for_whole_matches_within_a_minute() {
    for (seats, ticks) in [(2, 0), (4, 1350), (MAX_FIGHTERS, MAX_COUNTDOWN_TICKS)] {
        let loaded: Vec<bool> = (0..seats).map(|seat| seat % 3 == 0).collect();
        assert_eq!(
            decode(loaded.clone(), ticks),
            Ok(ServerMessage::Loading { loaded, ticks })
        );
    }
    for (seats, ticks) in [
        (0, 1),
        (3, 1),
        (MAX_FIGHTERS + 2, 1),
        (2, MAX_COUNTDOWN_TICKS + 1),
    ] {
        assert!(
            matches!(
                decode(vec![false; seats], ticks),
                Err(DecodeError::Malformed)
            ),
            "{seats} {ticks}"
        );
    }
}
