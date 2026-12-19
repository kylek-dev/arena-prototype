# ADR 0044: Authoritative match server, fair tick resolution and scaling topology

Date: 2026-11-15. **Status: mixed.** The fair tick resolution and authoritative
facing in `arena-sim`, the `arena-protocol` message layer and the
`arena-server` match server, the `arena-bot` load tester and the browser's
network transport, authoritative view (Phase 5a) and match UI (Phase 5b)
are **accepted and implemented**. Human browser review of the match UI was marked
complete by the user on 2026-11-21 ([UI review](../UI-REVIEW.md)). The scaling topology is **proposed**: it stays open
until load measurements from the bot exist.

Builds on [ADR 0001](0001-stack.md) (Axum/Tokio, WebSockets, one regional
match process first) and the network-duel stage in
[the roadmap](../../planning/ROADMAP.md).

## Context

The user asked to start the authoritative server: the server must decide
cooldowns, position, range, line of sight, resources and health for
thousands of concurrent users, and asked whether that means one large
vertically scaled server or horizontal scaling.

Before this change `Arena::step` resolved commands in the order the caller
listed them, so the first actor in the list won ties (for example, it could
kill an opponent before the opponent's same-tick attack was checked).
Commands also carried their own `actor` field, and facing lived only in the
browser presentation.

## Decision

### Authority is the server running the rules

The server is not a separate validation layer. It runs the shared
`arena-sim` rules at a fixed 30 Hz and is the only place outcomes are
produced. Ingress validation only checks message shape, size and rate. A
client can only submit intent: movement axes, facing, jump, attack target.
Whatever the rules check (cooldowns, range, line of sight, health, and later
resources and cast times) is therefore authoritative on the server with no
server-specific code. Resources, cast times and the GCD come from wiring the
existing, currently uncompiled `casting`, `combat_state` and `spells`
modules into the arena **after** the network duel works (user decision).

### Per-actor input slots and simultaneous resolution (implemented)

- `Arena::advance(&[ActorInput])` takes one slot per actor per tick. The
  slot index *is* the actor, so an input cannot act for another actor, and a
  slot holds at most one movement, one facing, one jump and one attack:
  the per-tick command budget. The server fills slot `i` only from the
  connection whose join ticket was issued for seat `i`.
- Ticks resolve in phases, never in caller order: airborne momentum →
  movement and facing → jumps → attacks → vertical motion. Movement and jumps
  are independent between actors. Every attack is validated against the same
  post-movement state, and all damage lands together.
- **Two lethal hits on the same tick both land** (user decision). An actor
  killed on a tick still resolves its own attack that tick. When both teams
  are eliminated together the round is a `RoundResult::Draw`; otherwise
  `Won { team }`. `Hit.damage` is each hit's own amount against the
  pre-attack health, so simultaneous hits never see each other.
- `Arena::step(&[ArenaCommand])` remains as a convenience for scripts and
  tests. It bins commands into slots; a second command of the same kind for
  one actor is rejected as `Duplicate` (first wins) and an unknown actor as
  `InvalidActor`.
- `Rejected` events now carry the actor so the server can route each
  rejection only to that player.
- `Combatant.facing` is a `u16` binary angle (65536 per turn, 0 faces −Z,
  counter-clockwise from above). It is authoritative state relayed to other
  players and is free to change while alive (also airborne, without
  steering); the dead keep their heading. Team 0 spawns at 0, team 1 at a
  half turn. No rule reads facing yet. This supersedes ADR 0002's
  "facing belongs to the presentation adapter".
- `Arena::state_hash()` is a 64-bit FNV-1a digest of the tick, result and
  every fighter, pinned by a golden test. It lets the server, replays and a
  future predicting client detect divergence. The layout is excluded: it is
  fixed per match and versioned separately.

### Protocol (implemented) and transport (planned)

Secure WebSocket binary frames, encoded with `serde` + `postcard` and a JSON
debug dump for diagnostics (user decision). The `arena-protocol` crate
mirrors rule types as wire types instead of adding `serde` to `arena-sim`,
which keeps the rules dependency-free. Exhaustive conversions fail to compile
when the rules gain a variant. Decoding rejects empty, oversized,
truncated, trailing-byte, unknown-variant and over-limit frames. New pinned
dependencies: `postcard =1.1.3` (with `cobs` and `thiserror`). `serde` and
`serde_json` were already pinned in the workspace. The browser's TypeScript runtime
owns the socket and passes frames to WASM through the existing narrow bridge
(user decision). See the draft [protocol](../PROTOCOL.md).

### Match server (implemented)

`arena-server` is an Axum/Tokio binary. Each match is one Tokio task owning
a pure, clock-free `Session` state machine (waiting, running, finished,
ended), driven by a fixed interval that delays rather than bursts when late.
Connections must send `Hello` within 5 s, verify an HMAC-SHA256 join ticket
(`ticket.rs`) and are then attached to the seat the ticket names. After that
they only forward inputs and answer pings. Every limit in the
[protocol](../PROTOCOL.md) is enforced at ingress, and `/metrics` exposes
Prometheus text counters. Development mode (`--dev`, loopback only)
generates a key and offers `POST /dev/match`. Production requires
`ARENA_TICKET_KEY`.

New pinned dependencies: `axum =0.8.9` (http1, ws, query, json),
`tokio =1.54.1`, `hmac =0.13.0`, `sha2 =0.11.1`, `getrandom =0.4.3`, and for
tests only `tokio-tungstenite =0.29.0` (the version axum uses) and
`futures-util =0.3.34`. Each release is older than two weeks. `arena-bot`
uses those two at runtime and tokio's `test-util` feature in tests; it adds
no other crates.

### Disconnects and recovery (user decision)

A disconnected player is **not** forfeited. Their fighter stands idle in
place and stays targetable, and the round continues. The server marks each
fighter `connected` in every snapshot (implemented), so other players can
see who is gone. The player can rejoin at any time while the match runs,
using the same join ticket. The seat, state and identity are kept.

Browser behavior (Phase 5a implemented unless marked 5b):

- After an unexpected close, the runtime reconnects automatically with
  capped exponential backoff (0.5 s doubling to 8 s) while the ticket is
  valid. The same ticket retakes the seat.
- The ticket, server address and expiry are stored when joining, in two
  places. Per tab (`sessionStorage`): a reload or a restored tab rejoins
  automatically. Per browser (`localStorage`): the last match is
  remembered and offered as a "Rejoin match" control (5b). This refines the
  original requirement of rejoining automatically from `localStorage`: two
  tabs would otherwise both claim one seat and keep replacing each other.
- `MatchOver`, `BadTicket`, `VersionMismatch` and `MatchFull`, or an expired
  ticket, end the link and delete both stored copies. Other errors (such as
  `ServerShutdown`) keep retrying.
- (5b) A disconnected fighter is shown greyed out, with "Disconnected" on its
  unit frame and nameplate, until `connected` returns. A match banner shows
  connecting, waiting for players, "Connection lost · reconnecting…", why a
  match ended (with Dismiss), and "Rejoin match" when the browser remembers
  an open match. The menu offers Leave match during a match (hiding the
  practice-only mode and reset controls) and Rejoin last match afterwards.
  Network opponents are named "Opponent N" rather than "Enemy Bot".
- The ticket is a bearer credential for one seat in one match only and
  expires (two hours by default). It is never logged or sent in a query
  string. Development join links (`scripts/dev-match.sh`) carry it in the
  URL fragment, which browsers do not send to servers, and the page removes
  it from the address bar on load.

### Browser network mode (Phase 5a implemented)

The TypeScript runtime (`web/src/runtime/network.ts`) owns the WebSocket.
Browsers pause a background tab's animation frames, and the whole engine
runs on them, so the runtime does not wait for the engine to join. When a
socket opens it sends the `Hello` itself, and it reads the server's
two-byte `Error` frames itself. A background or still-loading tab therefore
keeps its seat, and stops on a final error even while paused. These are
the only two protocol messages the runtime handles. Their bytes are pinned
by golden tests on both sides (`arena-protocol` and
`tests/domain/network.test.ts`).

Each frame, Rust reads `[generation, ...frames]` through
`arenaShell.readNetwork`. `generation` increases with every newly opened
socket. A closed socket keeps its generation until its last frames have
been read, so the server's final word is never discarded. Rust sends
inputs and pings through `sendNetwork` and reports status through
`onNetwork`. Rust (`arena-client/src/network.rs`) decodes welcomes,
snapshots and errors with `arena-protocol`. When a background tab's
backlog overflows (512 frames, about 17 s), the oldest frames are dropped,
but never the `Welcome` that says which seat this is.

**Correction after the first browser test (2026-11-15).** Originally Rust
sent the `Hello`. Two join links opened as tabs in one browser window
failed: the background tab could not greet the server within 5 s, the
server dropped it, and the error that said so was discarded with the
closed socket's generation. Each tab then saw the other seat disconnected
until the match timed out. In a separate (incognito) window both pages
stayed active and the match worked. Three changes fix it: the runtime
greets, the runtime reads errors, and closed sockets keep their
generation. They were verified by a temporary live test against the real
server: two links joined, nothing read their frames for 7 s, and the match
ran (tick over 100) with no `HelloTimeout`. Human browser retesting is
pending.

**Seat takeover.** A second connection with the same ticket (another tab or
window) takes the seat, and the older connection now receives `Replaced`.
It stops instead of reconnecting, which previously made two tabs flap
between each other forever. The seat stays remembered in that tab, which
offers "Play here" to take it back. The server logs one line per seat
change: match created, seat joined, refused, taken over, disconnected, and
match ended. Tickets are never logged. A join link pasted into an
already-open tab (a fragment-only change, which does not reload the page)
also joins.

- **Local numbering.** The client assumes it is actor 0, with friends on
  even and enemies on odd indices. A session renumbers the server's actors
  so this seat is local 0, friendly seats `2k` and enemy seats `2k + 1`.
  The rules, HUD, picking and nameplates work unchanged; attack targets and
  events are translated at the boundary.
- **Authoritative view.** `Arena::restore` rebuilds the rules state from
  each snapshot. The view trails the newest snapshot by 3 ticks (100 ms) on
  a clock that runs at real time and eases toward its target, snapping only
  after large gaps. Positions and facings are interpolated between
  snapshots; when snapshots stop, the view holds the newest state rather
  than extrapolating (an "underrun"). Hits, jumps and the result show when
  the view reaches their tick. The player's own rejections show at once.
  Every snapshot is checked against its state hash.
- **Own movement is predicted** (see below). Other fighters stay on the
  delayed, interpolated view. The session reports smoothed ping,
  input-to-acknowledgement time, view delay, underruns, hash mismatches,
  inputs predicted ahead and corrections.
- During a match the client plays on the server's map (the colosseum),
  ignores local reset and practice-size changes and defers map-editor
  edits. A different map digest is reported. When the runtime ends the
  match, a fresh local practice round starts.
- Snapshot roster entries carry `connected` during a match. The
  diagnostics overlay (`?debug=1`) shows the link phase and attempts, the
  match phase and error, ping, input-to-acknowledgement time, view delay,
  snapshots, underruns and hash mismatches.

### Bots and load testing (implemented)

`arena-bot` plays real matches against a `--dev` server through ordinary
inputs only. Each direction passes through a simulated link with base RTT
plus jitter (in-process, TCP ordering kept), and the bots measure ping RTT,
input-to-acknowledgement latency, snapshot spacing, bandwidth and rejoins.
They also cross-check that every seat of a match receives the same state
hash per tick. It exits non-zero on any error, unexpected close, hash
mismatch or failed rejoin. Results are in
[the load baseline](../research/match-server-load.md). The bots found one
server bug: a connection could close without delivering `MatchOver` when
the match ended while an input was in flight. It is fixed.

### Shutdown and draining (implemented; deployment guidance proposed)

A match lives in one server process and does not migrate. A process that
is removed while hosting matches ends them: its players see a disconnect,
and a rejoin is answered with `MatchOver`. A fixed drain time (the first
version waited 60 s) is therefore the wrong tool. Matches have no time
limit, so no drain can promise they finish. Locally, Ctrl+C simply hung
for a minute when a match was left open (user feedback).

- **On SIGTERM or Ctrl+C** the server stops taking new matches
  (`/readyz` fails) and lets running ones continue, with rejoins still
  allowed, for `--drain-seconds`. It then closes what is left with
  `ServerShutdown`. Progress is printed every 10 s, and a second signal
  closes everything at once. With `--dev` the drain defaults to zero, so
  Ctrl+C exits immediately. Without `--dev` it must be given.
- **Deployment guidance (proposed; there is no deployment yet).** Set
  `--drain-seconds` to the termination grace period the platform allows
  (Kubernetes' `terminationGracePeriodSeconds`). The more important rule
  is not to remove a process that hosts matches. Scale-downs and rolling
  updates should only take empty instances: Agones marks hosting game
  servers as allocated, and plain Kubernetes can use the cluster
  autoscaler's `safe-to-evict: false` annotation while matches run. Then
  only real failures interrupt matches.
- **Bounded rounds (user decision).** A round lasts at most 20 minutes;
  one still running then ends in a draw (`MAX_ROUND_TICKS`,
  `RULES_VERSION` 2). A match therefore ends at most 20 minutes after it
  starts, plus the 5 s linger, or up to 60 s more while waiting for players.
  A drain of `--drain-seconds 1210`, with a termination grace period a few
  seconds longer, lets every match a server is hosting finish. Shorter
  drains are a trade-off between match completion and deploy speed.

### Scaling topology (proposed; first measurements)

Arena matches are small (2–6 players), self-contained and short-lived, which
makes them the easiest kind of game server to scale horizontally. Industry
practice for session-based games separates:

1. **A stateless front door** (HTTP: lobby, matchmaking, later accounts),
   horizontally scaled behind a load balancer.
2. **Stateful match servers.** A process hosts many matches, each one Tokio
   task with its own fixed tick and no shared mutable state. Capacity grows
   by adding processes and machines. Matches never migrate; a draining node
   refuses new matches and finishes current ones.
3. **Signed, short-lived join tickets** (match, player, seat, expiry) issued
   by the front door. The client connects straight to the assigned match
   server, which derives actor identity from the ticket alone. (Implemented
   in [ADR 0045](0045-front-door-and-playtest-deployment.md): tickets also
   carry the team size, and a match starts when its first ticket arrives.)
4. **Regional deployments**, because latency, not CPU, is usually the
   binding constraint for players.

We reject one large vertically scaled server as the architecture: one
failure ends every match, distant players get poor latency, and capacity has
a hard ceiling. Vertical sizing still applies inside each node (a process
should use its cores).

First measurement ([load baseline](../research/match-server-load.md),
loopback on a shared WSL2 development machine): one process held about
2,000 concurrent 3v3 bots at 30 Hz on about 4.5 logical CPUs, with no late
ticks and no state divergence. Server latency added at most one tick to the
simulated network. CPU grows faster than linearly, and per-message I/O
rather than the rules appears to dominate. So we build shared-nothing from
the start but deploy one match process per region first, as ADR 0001
proposed. Fleet tooling (Agones, Kubernetes or a hosted allocator) waits
until measurements on the intended host and real networks justify it.

### Client-side prediction of own movement (implemented)

Without prediction, the player's own movement appeared after a round trip
plus the 100 ms view delay: about 130 ms on localhost and about 250 ms at
100 ms ping. Prediction removes that wait for the player's own fighter.

- **One input per server tick.** The server previously merged every input
  that arrived between ticks (the latest movement won), so jitter that
  delivered two inputs in one tick dropped a step. Each tick now applies
  one queued input per seat, oldest first, so input `n` is exactly one
  tick of rules. A tick with nothing queued is idle
  (`arena_inputs_starved_total`). Only a queue that stays above four
  inputs for a whole second has its excess folded into a tick
  (`arena_inputs_folded_total`). A clump drains one input per tick,
  exactly as the client predicted. The per-seat queue holds 32 inputs.
  `arena_input_arrivals_total` counts ticks by how many inputs a seat
  received since the previous tick, which shows clumped delivery
  directly.
- **Pacing (an adaptive jitter buffer).** Each snapshot reports how many
  of the recipient's inputs are still queued. `prediction::Pacer` tracks
  the queue's lowest point over the last second, and the client stretches
  or shrinks its fixed input interval by up to 4%. If the queue ran dry it
  speeds up; if even the low point kept two or more it slows down. The
  queue settles just deep enough to cover however clumpy delivery is.
  Pacing on the average (the first version) read clumps as surplus and
  slowed down, which deepened the gaps. A client sends at most
  two inputs per frame. The rest of a catch-up burst (a tab returning
  from the background) is neither sent nor predicted, so both sides agree.
- **Following the server's measured tick rate.** Each client measures
  the server's ticks per second on its own clock (`prediction::TickRate`).
  It sends inputs at that rate, adjusted by pacing, and advances its
  interpolated view by it. A client never assumes the nominal 30 Hz, so
  clock skew between client and server is absorbed. Delivery delay must
  not look like clock rate. After a background-tab stall, queued snapshots
  trickle in late for seconds. A first-and-last-sample estimate read that
  as a slow server: the overlay showed 10 ticks/s, 8 inputs/s sent, and
  the player moved in slow motion for 5–10 s. The estimate now follows
  the lower edge of the samples, as network time protocols do. It keeps
  the fastest snapshot of each half second over 20 s and fits a line,
  repeatedly discarding points over 20 ms above it. It holds its last
  value across rewinds and stays within 15% of nominal. A test replaying
  that stall misjudged the rate by up to 32 ticks/s with the old
  estimator and under 0.5 with the new one. Snapshots one rendered frame receives
  together are a backlog, not timing evidence: a frame with more than two
  is ignored, otherwise its newest counts, and an estimate needs a second
  of local time. Without this, a page that loaded behind a backlog started
  with an estimate 15% high and folded about 27 inputs (about 7
  corrections) in its first seconds.
- **`TCP_NODELAY`.** The server disables Nagle's algorithm on accepted
  connections. Before, small snapshots and pongs waited for
  acknowledgements, and loopback ping p95 was 34.6 ms; it is now 2.5 ms.
- **`arena_protocol::prediction::Predictor`**, shared by the browser and
  the bots. It applies each input to the shared rules as it is sent. On
  each snapshot it rebuilds from the server's state and replays the inputs
  not yet acknowledged. Attacks are never predicted, and other fighters
  are left to the server, because bodies do not collide. Inputs are
  recorded from the moment the player joins. While the match waits,
  `acknowledge` drops the inputs the server discarded, so ones still in
  flight when the match starts are replayed rather than causing a
  correction.
- **Presentation.** The player's fighter is drawn part-way through the
  current fixed tick, like local practice. The HUD's range and sight
  checks use the predicted position. A correction shifts the prediction
  but not, at first, the drawn position: the difference fades over about
  80 ms, and anything larger than 2 m snaps.
- **Server fix found by measuring.** A reconnect kept the seat's old
  acknowledgement, so a rejoined client discarded unapplied inputs and was
  corrected on every snapshot. A new connection now starts with
  acknowledgement 0.
- **Found in the browser.** The first browser test corrected about once a
  second while moving (242 mm each), with 107 ms input acknowledgement and
  30 ms ping on localhost. The server had folded 1,129 inputs. The browser
  times inputs by frames, so the queue drifted past the original limit of
  two, and tab switches added bursts. The bots send on timers out of phase
  with the server's ticks, so they never showed it. Pacing,
  `TCP_NODELAY`, the higher fold limit and the frame cap were the first
  response. A second browser test still corrected steadily: the queue sat
  at the fold limit with pacing at its maximum slowdown, and ping was
  22 ms on "localhost". The browser runs on Windows and the server in
  WSL2, whose localhost relay is suspected of forwarding in clumps (the
  arrivals metric will confirm it on the next test). Folding only on a
  lasting backlog and pacing by the low point address that. Simulated
  against the real session for 60 s with a background-tab burst: paced
  with smooth delivery, and paced through 50 ms relay clumps with a 0.5%
  fast clock, both folded and corrected nothing (1 starved tick, average
  queue 1.8 and 2.1). Unpaced with a 2% fast clock, it folded 34 inputs
  and corrected 19 times.
- **The actual cause: clock skew.** Per-seat diagnostics (a `--dev`
  server line every 5 s, and the overlay's send rate) showed the browser
  sending 29 inputs a second by its clock while the server received
  31.4–31.6 a second by its own, at 30 ticks a second. The development
  server runs in WSL2, whose monotonic clock was measured 9% slow against
  Windows (30.2 s for 32.9 s; the kernel logged "Adjusting tsc more than
  11%"). The server's 30 Hz was about 27.5 ticks per real second, and no
  pacing within ±4% of a nominal 30 Hz could keep up. Following the
  measured tick rate fixes it. A simulated client 9% fast against the
  server, through 50 ms relay clumps, folded and corrected nothing and
  never starved. Production hosts drift by parts per million, but a
  skewed development VM also runs game time slow; switching WSL's clock
  source (see `docs/DEVELOPMENT.md`) avoids that.
- **Browser result (2026-11-15, user-reported).** Two tabs in one window
  against the WSL2 dev server, after this change. The overlay showed the
  server at 27.50 ticks/s on the browser's clock, 28 inputs/s sent, queue
  1.0 with low point 1, pace 100%, input-to-acknowledgement 74.8 ms and 0
  corrections. The server's per-seat lines showed inputs received equal
  to applied at 30.00/s, with no folds, no starved ticks and a queue of
  1..1 once the rate estimate settled. Folds happened only in the first
  ten seconds, while tabs were switched and the rate was still being
  measured. The user judged it good. This is a user test, not an
  exhaustive review; the full match UI checklist remains open.
- **Measured** ([load baseline](../research/match-server-load.md#prediction)).
  The bots predict exactly as the browser does. 1v1 at 0, 50, 100 and
  200 ms with jitter had no corrections. 3v3 load with drop-outs had 0.1
  per 1000 inputs at 100 ms and 0.3 at 200 ms. The remaining cases are
  real disagreements: a player killed while still predicted to move (up to
  latency ÷ 33 ms steps), and a late input mid-jump, where an idle tick
  still advances the arc (at most one tick of motion). Human browser
  review of how prediction feels is pending.

## Consequences

- A caller can no longer win a tie by listing its command first. Scripts that
  depended on in-list ordering (for example a second jump being rejected as
  `Airborne`) now see `Duplicate`.
- The local practice client builds actor 0's slot and sends its heading as
  facing every tick. Opponent presentation still uses the client's spawn
  facing toward the enemy team's centre. Networked opponents will use the
  authoritative facing instead.
- Clients must wait for the server to see their own movement until prediction
  exists. Interpolation is measured first, as the roadmap requires.

## Verification (2026-11-15)

New rules tests cover: simultaneous lethal hits and the resulting draw; that
every rotation and reversal of a full 3v3 command list produces identical
events and state; focus fire judged on shared pre-attack state; facing
authority (spawn headings, airborne turning, duplicates, frozen when
defeated); roster bounds for input slots and agreement between `step` and
`advance`; and a golden state hash that changes with every authoritative
field. A client test covers the yaw-to-binary-angle conversion and that the
practice tick sends the player's heading.

Server tests: 15 unit tests cover ticket forgery (every flipped bit),
expiry and keys, the waiting/running/finished/ended lifecycle, input
merging that matches the rules advanced directly, stale, foreign and
overflowing inputs, reconnect takeover, per-player rejections, grace-period
abandonment, shutdown, and disconnected seats reported as idle without a
forfeit and restored on rejoin. 7 WebSocket tests against a live server on
loopback cover a full two-player match where only the sender's fighter
moves and an out-of-range attack is refused to its sender only; every
hostile handshake (tampered, expired, foreign-key and wrong-seat tickets,
missing match, future protocol, text, garbage, input before `Hello`,
silence, oversized frame, second `Hello`); rate limiting; reconnect
takeover; a player whose socket closes mid-match showing as disconnected
and idle to the other player, with no forfeit, then rejoining with the same
ticket; health, readiness and metrics; the development guards; and
draining shutdown. They passed five consecutive runs locally (about 0.3 s
each). The binary was also started by hand: it served `/healthz`, created a
2v2 match and drained cleanly on SIGTERM, and it refused to start without a
key or with `--dev` on `0.0.0.0`.

Protocol tests cover round trips of every message within its frame limit,
pinned golden frames, rejection of every malformed-frame class, 20,000
deterministic random and mutated frames that never panic, reading the
version of a future `Hello`, input merging between ticks, per-recipient
event filtering, and snapshot contents matching the arena and its hash.

Observed locally on 2026-11-15: `./scripts/check.sh` passed (25 `arena-sim`
tests, 129 `arena-client` tests with 1 pre-existing ignore, 204 Vitest
tests), and WASM Clippy with warnings denied passed. No browser was
launched. The practice client's only behavioral change is phase ordering,
which a lone player cannot observe; human rendered review is not required
for this step but has not been performed.

## Note, 2026-12-18: a refresh mid match gains nothing

The user asked to make sure a page refresh cannot reset cooldowns mid match; what they saw was the hub, where a refresh leaves the world and arrives as a fresh fighter ([ADR 0057](0057-hub-on-the-world-server.md)), which stays.

- **The server holds the fighter, not the page.** A seat is its ticket's: rejoining (a reload, a reconnect, another tab, after a visit to the hub) only moves the connection. The rules run on meanwhile with no input from the seat. Cooldowns, charges, the global cooldown, resources, auras and debuffs, diminishing returns, health, position, the swing timer and a cast under way stay as the rules leave them; a class or a look asked for on the way back is ignored (the look stays the one locked on joining).
- **A match that is over cannot be started again by its tickets** (`MatchOver`), and a match is one round, reset once when its preparation ends, never by someone joining.
- Pinned by tests: the same match with and without a refresh stays equal tick for tick (`a_refresh_mid_match_changes_nothing_the_rules_hold`), and over real sockets (`a_refresh_mid_match_gets_the_same_fighter_back_with_its_cooldowns`).
- **Practice in the page** is a local round against bots: a refresh starts a new one, with nobody to gain an advantage over and nothing reported.
