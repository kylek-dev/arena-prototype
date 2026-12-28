# Match protocol: principles, transport, time and limits

## Principles

- Clients send **intent**, never results. The server never accepts an actor
  ID, coordinates, health, damage, resource, cast progress or cooldown state from a client.
- The server derives the sender's actor (seat) from its join ticket only.
- Every message is versioned. A `protocol` mismatch is refused at `Hello`.
- Everything is bounded: frame size, messages per tick, queue depth and the
  time allowed before `Hello`.

## Transport

- Secure WebSocket (`wss://`; `ws://` on loopback in development) at
  `/play`. One connection per player per match. The server disables
  Nagle's algorithm (`TCP_NODELAY`) so small frames are not held back.
- **Binary frames only**, each one message, encoded with `postcard`
  (`serde`). Text frames close the connection.
- The browser's TypeScript runtime owns the socket. It sends the `Hello`
  and recognizes `Error` frames itself, so a background tab whose engine
  is paused keeps its seat. All other frames pass raw into WASM through
  the bridge.
- A JSON rendering of every message type exists for diagnostics (server logs
  with a debug flag, browser debug overlay). It is never accepted on the wire.

## Time

- The server ticks at 30 Hz (`TICKS_PER_SECOND`). Tick numbers are `u64` and
  start at 0 for each match.
- Each tick applies **one** queued input per seat, oldest first, so input
  `n` is exactly one tick of rules and a client can predict its own
  movement by replaying its unacknowledged inputs. A tick with nothing
  queued is idle for that seat. A clump of inputs simply drains one per
  tick. Only if more than four inputs stay waiting for a whole second is
  the excess folded into one tick with `InputFrame::merge_into` (the
  latest movement, facing and non-empty combat action win, and a jump from any of
  them is kept), so a client that sends too fast cannot build up delay.
  Each snapshot's `queued` tells the recipient how many of its inputs are
  still waiting. Clients pace their input interval to keep the queue's
  lowest point over a second at one (`prediction::Pacer`).
- Clients interpolate other fighters' snapshots behind the newest one
  received, adapting smoothly from ~42 ms (`1.25` ticks) on low-jitter links up
  to ~167 ms (`5` ticks) under jitter or stalls (`prediction::InterpDelay`,
  [ADR 0049](../decisions/0049-bounded-targeting-lag-comp-and-adaptive-interp.md)).
  A client predicts its own fighter by replaying its unacknowledged inputs on
  the latest snapshot (`arena_protocol::prediction`).

## Limits (initial values)

| Limit | Value | On violation |
| --- | --- | --- |
| Client frame size | 1 KiB | The WebSocket layer closes the connection without an `Error` |
| Server frame size | 32 KiB (protocol 22) | A client refuses a larger frame (`DecodeError::Oversized`); the server never sends one: it skips the frame, logs an error and counts it (`frames_oversized_total`) |
| Inputs queued per seat | 32 (about a second) | Drop the oldest and count it |
| Messages (inputs, pings, and WebSocket control pings/pongs) per connection per fixed 1 s window | 2 × tick rate (60) | Close with `RateLimited` |
| Outgoing frames queued per connection | 64 | Drop the frame and count it (snapshots carry full state) |
| `Hello` deadline | 5 s | Close |
| Undecodable message (truncated, unknown variant, invalid tag, trailing bytes) | — | Close with `Malformed` |
| Over a field limit (ticket, `Welcome` team/seat/rate/`round_ticks`/hub fields, fighters, `scoreboard` present without `result` or length ≠ the players, a match roster whose summons are not after its players on their owners' teams, a hub `roster` the rules could not produce, a `Member` or `MemberLeft` id `0`, events, result team, or combat/cast invariants) | — | Close with `Malformed` |

Closing completes the WebSocket close handshake: after its `Error` and Close
frames the server keeps reading, and discards, whatever the client had
already sent until the client answers the Close, hangs up, or 1 s passes. The
door's `/queue` socket closes the same way. Dropping the TCP socket while a
flooding client's frames are still unread would make the kernel reset the
connection, which can discard the `Error` before the client reads it.
