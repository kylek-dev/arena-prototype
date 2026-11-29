//! The pre-round countdown message (ADR 0061): bounded at decode.

use arena_protocol::{DecodeError, MAX_COUNTDOWN_TICKS, PROTOCOL_VERSION, ServerMessage};

fn decode(message: ServerMessage) -> Result<ServerMessage, DecodeError> {
    ServerMessage::decode(&message.encode())
}

#[test]
fn countdowns_round_trip_within_a_minute() {
    assert_eq!(PROTOCOL_VERSION, 14);
    for ticks in [1, 150, MAX_COUNTDOWN_TICKS] {
        assert_eq!(
            decode(ServerMessage::Countdown { ticks }),
            Ok(ServerMessage::Countdown { ticks })
        );
    }
    for ticks in [0, MAX_COUNTDOWN_TICKS + 1, u16::MAX] {
        assert_eq!(
            decode(ServerMessage::Countdown { ticks }),
            Err(DecodeError::OverLimit),
            "{ticks}"
        );
    }
    // Variant 10, after `WorldDelta`.
    assert_eq!(ServerMessage::Countdown { ticks: 1 }.encode()[0], 10);
}
