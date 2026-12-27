# Match protocol

**Status: implemented by the server; no browser client yet.** This follows
[ADR 0044](decisions/0044-authoritative-match-server.md). The
`arena-protocol` crate (`crates/arena-protocol`) is the source of truth for
message layouts, limits and decoding, and its tests pin golden frames.
`arena-world` (`crates/arena-world`) implements the transport, tickets,
limits and match lifecycle below. The browser network mode is not written
yet.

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
  [ADR 0049](decisions/0049-bounded-targeting-lag-comp-and-adaptive-interp.md)).
  A client predicts its own fighter by replaying its unacknowledged inputs on
  the latest snapshot (`arena_protocol::prediction`).

## Client → server

| Message | Fields | Notes |
| --- | --- | --- |
| `Hello` | `protocol: u16`, `ticket: bytes (≤ 1,280; 512 before protocol 51)`, `appearance: Option<WireAppearance>`, `class: Option<WireClass>`, `stats: Option<WireStats>` | Must be the first message, within 5 s of connecting. Stays variant 0 with `protocol` first in every version; `peek_hello_protocol` reads it from any version so the server can answer `VersionMismatch`. `appearance` carries bounded ASCII identifiers (`ancestry`, `body`, `skin_tone`, `hair_color`, `facial_hair_color`, `brow_color`, `eyes`, `build: 0..=100`, `muscle: 0..=100` (`brow_color` and `muscle` since protocol 58, [ADR 0181](decisions/0181-regular-colours-brow-colour-and-muscle.md)), `≤ 24` unique `groups`, `≤ 8` unique `variants`; every identifier `1..=32` `[A-Za-z0-9_-]`, never free-form paths). A match locks it per seat on first join; a hub world shows each `Hello`'s look, a reconnect's too (protocol 46, as a `SetLook` would, waiting out its cooldown). `class` (protocol 43, [ADR 0128](decisions/0128-class-choice-applies-at-once-outside-matches.md)): the class a hub world seats the player as; since protocol 44 a hub world refuses a class it does not offer (the test class, kept for custom matches; a test fixture; a class not playable yet) with `ClassNotOffered`, and a player naming none joins as the player default, the Gladiator ([ADR 0095](decisions/0095-classes-and-per-player-kits.md) amendment); a match ignores it. `stats` (protocol 54, [ADR 0168](decisions/0168-stat-points.md)): the build a hub world seats the player with, three bytes: cast speed, critical strike and defense points. None is the default build for a newcomer and changes nothing for a player coming back; a build over the budget (`[stats]` `points`, 30) is `Malformed`; a match ignores it. |
| `Input` | `seq: u32`, `movement: [i16; 2]`, `facing: u16`, `jump: bool`, `action: WireAction`, `view_tick: u64`, `cast_buffer: u8`, `target: Option<u8>` | `seq` increases by 1 per message; gaps are allowed, repeats and regressions are dropped. Axes must lie in ±1000; the rules reject anything else. `action` is `None`, `Cast { spell, target }`, `CancelCast`, `CastAt { spell, point }` or `Attack { target }`. `CastAt` (variant 3, protocol 23): a ground spell cast at `point: WirePoint { x: i32, z: i32 }`, whole millimetres on the floor ([ADR 0101](decisions/0101-ground-point-targeting.md)); decoding refuses a point more than 1,000 m from the centre on either axis (`Malformed`), and a `CastAt` naming a spell that is not a ground spell, or a `Cast` naming a ground spell, as over limit. A `CastAt` takes no lag compensation; `cast_buffer` applies to it as to a `Cast`. `Attack { target }` (variant 4, protocol 42) is the attack input ([ADR 0125](decisions/0125-attack-input-per-class.md)), resolved by the actor's class: a class with a weapon engages `target` with no cast (refused `NoSwings` where nobody swings), a caster casts its basic spell at it, lag-compensated and buffered as that `Cast` would be; a hub drops one aimed at a player blocked from the sender, as it drops a `Cast`. A `spell` (`WireSpell`, here and in every message) is the spell's index in the combat data as a varint ([ADR 0093](decisions/0093-one-spell-list.md)): the class files in order, then each file's abilities in order, from 0; decoding refuses an index the data does not define. `view_tick` is the monotonic server tick of remote fighters rendered on the client (`0` = unspecified / present tick only); the server never trusts coordinates and clamps `view_tick` monotonically to at most `MAX_LAG_COMP_TICKS` (6 ticks = 200 ms) behind the current tick for cast-start geometry validation ([ADR 0049](decisions/0049-bounded-targeting-lag-comp-and-adaptive-interp.md)). `cast_buffer` is the player's cast buffer in ticks for this frame's `Cast` (`0` = off); the rules cap it at 12 ticks ([ADR 0058](decisions/0058-cast-buffer.md)). `target` is the actor the player has selected, or `None`: an auto attack that is on follows it, and one that names nobody the player may attack turns it off, with no refusal sent ([ADR 0099](decisions/0099-melee-auto-attacks.md)). |
| `Ping` | `nonce: u32` | Echoed in `Pong` for RTT measurement. |
| `SetClass` | `class: WireClass` | Variant 3, protocol 43 ([ADR 0128](decisions/0128-class-choice-applies-at-once-outside-matches.md)): the class the player chose, its wire index as one byte (an index past the last class is `Malformed`). A hub world swaps the sender's fighter to it between ticks when it offers the class (playable, not a test fixture, not kept for custom matches), at most once per `class_cooldown` (1 s; a change sent sooner waits for it, the latest winning), starting over as a fresh fighter of that class where it stands; any other class is refused with `ClassNotOffered` and the connection closed (protocol 44); the class already played, and every message in a match, change nothing (a match plays the class its ticket names). The page names the class in each hub `Hello` and sends `SetClass` whenever the choice changes. |
| `SetLook` | `appearance: WireAppearance` | Variant 4, protocol 46 ([ADR 0057](decisions/0057-hub-on-the-world-server.md) amended 2026-12-17): the look the player changed to, its bytes exactly as in `Hello` and checked the same way (a look `Hello` would refuse is `Malformed`, and the frame is still at most 2 KiB, 1 KiB before protocol 51). A hub world puts it on the sender's member entry and relays it to everyone who may see them, the sender too, as a fresh `Member` at once, at most once per `look_cooldown` (1 s; a look sent sooner waits for it, the latest winning, and goes out before that tick's snapshot); the look already shown, a replaced connection, and every message in a match change nothing (a match keeps the look each seat locked on joining). The page shows the player's own look at once and sends `SetLook` when a change has stood for 300 ms. |
| `Restyle` | `ticket: bytes (≤ 1,280)` | Variant 5, protocol 51 ([ADR 0151](decisions/0151-display-names-titles-and-names-over-heads.md), [ADR 0150](decisions/0150-weapon-glows.md) amended): a fresh `Role::Hub` ticket the door sent the page (`restyle`) after the player changed their display name, equipped title or worn weapon glows. A hub world checks it as it checks `Hello`'s (its key, expiry and validity) and that it names the same world and player as the connection's own; then it puts the ticket's cosmetics on the sender's member entry and relays a fresh `Member` as for `SetLook`, with the same cooldown. Any other ticket, and every message in a match, changes nothing; a ticket that fails to verify is ignored, not an error. |
| `SetStats` | `stats: WireStats` | Variant 6, protocol 54 ([ADR 0168](decisions/0168-stat-points.md)): the build the player changed to, its three bytes as in `Hello` (over the budget is `Malformed`). A hub world gives it to the sender's fighter between ticks, a cast in progress included, at most once per `stats_cooldown` (1 s; a change sent sooner waits for it, the latest winning). The build already played, a replaced connection, and every message in a match change nothing (a match plays the build its ticket names). A class change keeps the build, so a page with one build per class sends `SetClass`, then `SetStats`. |
| `Loaded` | none | Variant 7, protocol 59 ([ADR 0201](decisions/0201-one-map-at-a-time.md)). This client has the match's map on the screen. Only a word about readiness: a match that waits starts once every seat has said it, or when the loading limit is over. Ignored from spectators, in hub worlds, when repeated and once the match runs; a new connection to a seat has to say it again. |

## Server → client

| Message | Fields | Notes |
| --- | --- | --- |
| `Welcome` | `protocol`, `actor: u8`, `team_size: u8`, `tick: u64`, `tick_rate: u8`, `round_ticks: u64`, `preparation_ticks: u64`, `rules: u32`, `data: u64`, `map: u64`, `spectator: bool`, `hub: bool` | `hub` is `true` for a hub world ([ADR 0057](decisions/0057-hub-on-the-world-server.md)): `actor` is the player's slot (`< 64`, protocol 45), `team_size` is `0`, `round_ticks` is `MAX_ROUND_TICKS` (a world has no clock), never with `spectator`. When `spectator` is `true`, `actor` is `0`, `tick` is the latest already-eligible delayed tick (or `0`, never the live tick), and the connection is watch-only. `round_ticks` is the round's tick limit (`1..=MAX_ROUND_TICKS`, default 20 minutes), `preparation_ticks` the match's preparation phase before its round ([ADR 0119](decisions/0119-preparation-phase.md): ticks `0..preparation_ticks`, units behind their start rooms' gates, friendly spells only; at most `MAX_PREPARATION_TICKS`, `0` for none and always `0` in a hub world; the round clock runs from its end), `rules` is the rules version, `data` the combat data version the server plays by (`CombatData::version`, [ADR 0092](decisions/0092-combat-data-files.md)) and `map` a digest of the layout, so the remaining clock, replays and mismatches are explainable. Spell indices and every number come from the data, so a client whose embedded data has another version stops with `VersionMismatch` and reads nothing more from that connection ([ADR 0093](decisions/0093-one-spell-list.md)). |
| `Snapshot` | `tick: u64`, `ack: u32`, `queued: u8`, `hash: u64`, `result`, `fighters` (in a match its 2–6 players, then their summons, ≤ 44 in all; ≤ 64 in a hub world, protocol 45), `scoreboard` (`Option<Vec<FighterScore>>`), `roster` (`Option<WireRoster>`), `events` (≤ 256) | `roster` is `None` in a match and, in a hub world, one `WireSlot` per fighter (`occupant`: `Vacant`, `Player`, `TrainingEnemy`, `Summon` or `HealingDummy`, the last two since protocol 45: a player's summon or companion, whose fighter's `unit` names its owner's `Player` slot, and a friendly healing dummy, [ADR 0110](decisions/0110-summons-and-pet-ai.md) and [ADR 0075](decisions/0075-training-dummies-stand-still.md) amended 2026-12-15; `id`, the fighter id, never reused in that world, `0` when vacant; `home: [i32; 2]`, `home_facing`, `respawn_at: Option<u64>`) plus `next_id`. A world snapshot has any number of fighters `1..=64`, no `result`, no `scoreboard` and no `Finished` event, and its roster must pass `arena_sim::arena::valid_hub_roster` (the rules' own check: vacant slots exactly as the rules leave them, a fighter is a summon exactly in a `Summon` slot, owned by a `Player` slot, never waiting to respawn, each player within `summons.max_per_team` pets, only a pet or, since protocol 47, a player who chose it engaged (with an enemy), no pet order or focus on a vacant slot; a healing dummy never at 0 health and its `respawn_at` (the tick it drops back to 1) only while full; training enemies and healing dummies with no cast or held spell, standing still on their posts (at `home`, on the ground with no momentum, facing `home_facing`; nothing moves them, not even a fear, [ADR 0075](decisions/0075-training-dummies-stand-still.md)), no aura cast from a vacant slot, distinct ids, nothing aimed at a vacant slot); the roster is part of `hash`. A hub world sends most snapshots as `WorldDelta` (below). `ack` is the last input `seq` applied, and `queued` how many of the recipient's inputs are still waiting. `hash` is the hash of the state with every fighter concealed (`arena_protocol::shared_hash`: `Arena::hash_world` of the fighters as a spectator is sent them, protocol 31, [ADR 0109](decisions/0109-owner-only-kit-state.md); `Arena::state_hash()` before): the same for every recipient of a tick, and checkable by each from what it was sent. `result` is `None` while running, or `Won { team }`, `Draw` (simultaneous elimination) or `TimeLimitDraw` (round clock expired with both teams standing). `fighters` carries each fighter's full rule state in actor order (`class`: the fighter's class as one byte, its index in `arena_sim::classes::Class::ALL` (`0..=10`, the default `test` class is 9 and the `test_melee` test fixture 10, [ADR 0099](decisions/0099-melee-auto-attacks.md); a byte past the last class is `Malformed`, and a class that cannot be played yet fails the combat invariants), which says which resources, health pool and kit the rest is checked against, [ADR 0095](decisions/0095-classes-and-per-player-kits.md); position, height, vertical velocity, momentum, `health: u32`, `resources`: one `u32` per resource of the fighter's class in the class file's order, at most 4, each within its maximum ([ADR 0094](decisions/0094-health-at-scale.md)), `gcd_remaining`, `lockouts` (protocol 29, [ADR 0107](decisions/0107-spell-schools-and-lockouts.md): the fighter's locked spell schools, a list of `(school: u8, ticks_left: u32)` in school order, only schools locked, so one byte when none; an unknown school, a zero time or an out-of-order or repeated school is `Malformed`, and a lock on a school none of the fighter's timed spells has, or longer than the longest cast time, fails the combat invariants), per-spell `cooldowns` (a cooldown list of only the spells cooling down, below; only the recipient's own fighter carries its kit's, every other fighter only its attack spell's, protocol 31), `active_cast`, facing, `buffered_cast` (only on the recipient's own fighter, protocol 31; each with `point: Option<WirePoint>`, the ground point of a ground spell and `None` for any other, never with a target, protocol 23), `auras`: at most 16 `(spell, effect, caster, remaining_ticks, amount: u32)` buffs and debuffs, [ADR 0064](decisions/0064-effects-buffs-and-debuffs.md), `amount` (protocol 25) what a shield still absorbs and 0 on every other aura (a shield of 0, an amount on another aura, or shields together past the data's `shields.max_absorb_percent` of the fighter's maximum health fail the combat invariants, [ADR 0103](decisions/0103-shields-and-modifiers.md)); `diminishing`: one `(kind: u8, applications: u8, ticks_left)` for each DR kind with a running window, in kind order (`Stun` 0 to `Displacement` 6), a state the rules could hold (at most as many applications as landing steps, a window no longer than the reset window, none on the fallen; out of order, repeated, unknown or empty entries are `Malformed`), [ADR 0098](decisions/0098-diminishing-returns-conditions-and-passives.md); `swing_remaining: u32`: ticks until the fighter's weapon may swing again, at most its class's swing time and 0 for a class without a weapon; `engaged: Option<(actor: u8, chosen: bool)>`: the enemy its weapon is engaged with, only on a living fighter with a weapon, an enemy in a match, and in a hub world only a training enemy, a pet's (protocol 45) or one a player chose (protocol 47), [ADR 0099](decisions/0099-melee-auto-attacks.md); `areas` (protocol 24): at most 4 telegraphs and ground zones the fighter cast, each `(spell, x: i32, z: i32, aim: u16, stage: u8, remaining_ticks: u32, holders: u64, entered: u64, anchor: Option<u8>)` with stage 0 a telegraph and 1 a zone, `anchor` (protocol 33, [ADR 0111](decisions/0111-companion-relays-and-mirror.md)) the unit a circle follows (an area around a summon, or a relayed area around a companion), on the roster, `holders` and `entered` bit sets of actors (a zone's slot holders, and who has entered it this cast); a longer list or another stage is `Malformed`, and an area the rules could not hold (a spell outside the fighter's kit or without a lingering area, the same spell twice, a timer past the data's delay or duration or at 0, a telegraph with holders, more holders than the area's cap, a bit past the roster, an aim on a circle, a centre more than 1,000 m out) fails the combat invariants, [ADR 0102](decisions/0102-telegraphs-and-ground-zones.md); `motion` (protocol 28): `Option<WireMotion>`, the fighter's knockback, pull, charge, leap or dash in progress, `(kind: WireDisplacement, spell, goal, step_mm: u32, remaining_ticks: u32, untargetable: bool)` with `goal` `Point([i32; 2])` (variant 0) or `Unit { actor: u8, stop_mm: u32 }` (variant 1, a charge following its target, or since rules 48 a leap at a unit: the Wildkeeper's hound in Bowl Over and Stand Over, [ADR 0111](decisions/0111-companion-relays-and-mirror.md)); a move the rules could not hold (a step of 0 or past 4,000 mm, no ticks left or more than 90, a point more than 1,000 m out, a unit goal for anything but a charge or a leap, or past the roster, a `Teleport` kind, a spell that does not move that way, untargetable for anything but a leap or a dash, on the fallen) fails the combat invariants, [ADR 0106](decisions/0106-movement.md); `tempo` (protocol 30, [ADR 0108](decisions/0108-resource-systems.md)): the fighter's resource timing, `(holds, beat)` with `holds` a list of at most 4 `u32` (the ticks before each of its resources' waiting decay may run, in resource order, trailing zeros dropped) and `beat: Option<(school: u8, ticks_left: u32)>` (the school of its last on-GCD spell and the ticks left to answer it with another), then (protocol 35, [ADR 0112](decisions/0112-stealth.md)) `combat: u32`, the ticks left before a player's fighter is out of combat, three bytes when idle; more than 4 holds, an unknown school or a beat of 0 ticks is `Malformed`, and a hold on a resource that never waits or longer than its wait, or a beat on a class without an `OnBeat` rule or longer than its window, fails the combat invariants), so a client can rebuild the arena and check `hash`, plus `connected`: whether that fighter's player is attached (not part of the rules or `hash`). `hidden` (protocol 35): the fighter is a stealthed enemy of the recipient beyond its detection radius, sent in its hidden form ([ADR 0112](decisions/0112-stealth.md)); clients draw, plate and target it nowhere. `scoreboard` is `None` while the match runs (1 byte on the wire) and `Some(scores)` in server actor order on the final snapshot (`result.is_some()`), with one `FighterScore` (`damage_done`, `damage_taken`, `healing_done`, `healing_received`, `killing_blows`) per seat accumulated authoritatively by the world server (not part of `hash`). **Owner-only kit state** (protocol 31, [ADR 0109](decisions/0109-owner-only-kit-state.md)): a seat or hub player is sent its own fighter in full and every other fighter *concealed* (`FighterState::conceal`: every cooldown but the attack spell's (`pulse`, whose start cues another fighter's cast clip) left out, no `buffered_cast`); a spectator is sent every fighter concealed. No HUD shows another unit's cooldowns or held cast. A snapshot (or a delta's result) with more than one fighter not concealed is `Malformed`. `events` are tick-tagged events since the previous snapshot (see **Events** below): `Jumped`, `CastStarted`, `CastCompleted`, `CastInterrupted`, `Hit` and `Healed` (amounts `u32`, each with its source), `Finished`, `Rejected` only for the actor it names (`NotInKit`, variant 17, when the fighter asked for a spell outside its class's kit; `InvalidPoint`, variant 18, when a ground spell's point is not open floor; `Untargetable`, variant 19, when the target is an untargetable enemy, and `CannotAct`, variant 20, when the fighter's immunity keeps it from casting or jumping, protocol 26; `Rooted`, variant 21, when a root keeps it from a charge, leap or dash, and `TooClose`, variant 22, when the target or ground point is nearer than the spell's minimum range, protocol 28; `NoSummons`, variant 23, when the spell needs more of the caster's summons, protocol 32; `NoCompanion`, variant 24, when a relayed spell needs the caster's companion standing in control, protocol 33; `NoBond`, variant 25, when a spell at the bond partner has none to go to, protocol 36), then the aura, crowd control, death and reserved events of protocol 19, the `Immune` and `Parried` events of protocol 26 and the `DisplacementResisted` event of protocol 28. `Moved` is not sent because positions show it. |
| `Pong` | `nonce: u32` | |
| `Error` | `code` | Sent before the server closes: `VersionMismatch`, `BadTicket`, `MatchFull`, `MatchOver`, `RateLimited`, `Malformed`, `HelloTimeout`, `ServerShutdown`, `Replaced` (a newer connection with the same ticket took the seat), `ClassNotOffered` (protocol 44: a hub world was asked to seat a class it does not offer, in `Hello.class` or `SetClass`; final, retrying with the same class cannot help). Stays variant 3 (`[3, code]`). |
| `Appearances` | `Vec<Option<WireAppearance>>` (`2..=6`, even) | Sent on join (when any seat has a locked look) and broadcast whenever a seat locks a new look on first join, in server actor order. Never carries paths; clients validate against their local kit catalog and fall back to defaults. |
| `Handles` | `Vec<Option<Handle>>` (`2..=6`, even) | Each seat's `Name#1234` from the first ticket for that seat that names one, in server actor order; `None` for a seat not joined yet or joined by a lobby link. Guest handles are not unique: two guests may share one. Sent on join (when any seat has one) to the new connection and spectators, and broadcast when a seat's handle is first locked. A `Handle` is 16 name bytes (3–16 ASCII letters and digits starting with a letter, zero-padded) and a `u16` number `1..=9999`; anything else fails decoding. Clients never name themselves. |
| `Tags` | `Vec<Tags>` (`2..=6`, even; `Tags { admin: bool }`) | Each seat's tags from the same ticket as its handle, in server actor order. Sent right after `Handles` whenever any seat has a tag. The door sets `admin` from deploy configuration. |
| `Cosmetics` | `Vec<Cosmetics>` (`2..=6`, even) | Variant 12, protocol 51 ([ADR 0151](decisions/0151-display-names-titles-and-names-over-heads.md)): each seat's display name, equipped title and worn weapon glows from the same ticket as its handle, in server actor order. `Cosmetics { name: Option<DisplayName>, title: Option<String>, glows: Vec<WornGlow> }`: a `DisplayName` is 16 name bytes by a handle name's rules, a title and each glow a catalogue item id (`[a-z][a-z0-9-]{0,31}`), a `WornGlow` is `class: WireClass`, `off: bool` and `glow`, at most one per class and hand and 22 in all; anything else fails decoding. A seat's ticket carries only the glows of the class it plays. Ids only: the page names titles from the shipped catalogue and the client draws glows from its own looks, so an id it does not know shows nothing. Sent right after `Tags` whenever any seat has any, and locked with the handle. |
| `Member` | `id: u32` (not `0`), `handle: Option<Handle>`, `tags: Tags`, `appearance: Option<WireAppearance>`, `cosmetics: Cosmetics` (protocol 51) | Hub worlds only, in place of `Appearances`, `Handles`, `Tags` and `Cosmetics`: who holds fighter id `id`, from their ticket and `Hello`. Sent for everyone present when a connection is welcomed and to everyone for each arrival, before the snapshot that first shows them; keyed by id, so a slot reused by someone new is never shown with the leaver's name or look. Sent again, to everyone who may see them and to the player, when a player changes their look (`SetLook`, or a reconnect's `Hello` with another look; protocol 46) or their cosmetics (`Restyle`, or a reconnect with a newer ticket; protocol 51): a later `Member` for the same id replaces the earlier one. Training enemies have none. |
| `MemberLeft` | `id: u32` (not `0`) | Hub worlds only: fighter id `id` left; its slot may show someone else, with a new id, from the next snapshot. |
| `WorldDelta` | `base: u64`, `body: bytes` (not empty) | Hub worlds only: the next snapshot as `delta::SnapshotDelta` bytes (per-field changes, timers predicted to count down, a cooldown list of the cooldowns that did not simply count down (at least one when its mask bit is set; zero allowed), the roster when it changed, events; a changed resource sends the fighter's whole resource list; a changed class (mask bit 15, a hub slot holding someone new) is encoded first, before the fields it gives meaning to; the mask is a `u32` varint whose bits 0–21 are in use, bit 21 (`MASK_TEMPO`, protocol 30) sending the fighter's resource timing when it differs from the previous one counted down (a hold restarted, a beat began, changed school or was broken), bit 16 (`MASK_DR`, protocol 20) sending the fighter's diminishing returns when they differ from plain countdown, bit 17 (`MASK_SWING`, protocol 21) the swing timer when it did not simply count down (a swing restarted it), bit 18 (`MASK_ENGAGED`, protocol 21) the engagement when it changed, bit 19 (`MASK_AREAS`, protocol 24) the fighter's whole area list when it differs from the previous one counted down (an area reaching 0 drops out), bit 11 (`MASK_LOCKOUT`) the fighter's whole lockout list when it differs from the previous one counted down (protocol 29; a lock reaching 0 drops out), bit 20 (`MASK_MOTION`, protocol 28) the fighter's timed move when it differs from the previous one counted down (a move reaching 0 drops out; one that began, ended early or changed is sent), and a higher bit is `Malformed`) against the snapshot of tick `base` this connection was sent last. A client rebuilds it from its last snapshot (full or rebuilt) with `WorldDelta::apply`, checked as strictly as a full one, and ignores a delta whose base it does not have; a full snapshot comes at least once a second, after any frame the connection could not take, and whenever the world's roster changed length. |
| `Countdown` | `ticks: u16` (`1..=1800`, a minute) | Matches only: every seat has joined and the round starts in `ticks` server ticks ([ADR 0061](decisions/0061-pre-round-countdown.md)). Never sent for a match with a preparation phase (`Welcome.preparation_ticks > 0`): the phase replaces the countdown, starting as soon as everyone is in ([ADR 0119](decisions/0119-preparation-phase.md)). Until then the match still waits: snapshots stay at tick 0 and inputs are acknowledged but never act, so nobody moves, casts or is predicted. Sent to every connection when the countdown starts and to each connection (seat or spectator) that attaches during it, with the ticks left. The world server counts down `--countdown-seconds` (default 5; `0` starts at once). |
| `FreeCastsSpent` | `Vec<SpentFreeCast>` (1–32; `spell`, one with `free_at_aura`, `target: u8` (`< 64`), `ticks: u32` (at least 1, at most the data's longest time)) | Variant 11, protocol 48. To a seated player alone, between `Welcome` and the first snapshot, in a match and a hub world, and only when there are any: the free casts ([ADR 0114](decisions/0114-procs-and-modifiers.md)) its fighter has already spent, with the ticks left from `Welcome.tick` until the rules forget each. The ledger is in no snapshot, so a page that was away could not know, and its action bar would show a spent one ready. A hub world leaves out units hidden from the player by a block. |
| `Loading` | `loaded: Vec<bool>` (`2..=6`, even), `ticks: u16` (≤ 1,800) | Variant 13, protocol 59 ([ADR 0201](decisions/0201-one-map-at-a-time.md)). Matches only: which seats have the map on their screen, in server actor order, and the server ticks until the match stops waiting for the rest. Sent to a connection when it joins a match that waits, and to everyone (spectators included) when it changes. Nothing is sent once the countdown or the round has begun. |

**Events** ([ADR 0096](decisions/0096-spell-aware-combat-events.md)) are
`WireEvent` variants in this order; actors are `u8` indices into the
snapshot's fighters, spells `WireSpell` indices, amounts and ticks varints.

| # | Event | Fields | Sent |
| --- | --- | --- | --- |
| 0 | `Jumped` | `actor` | now |
| 1 | `CastStarted` | `actor`, `spell` (a timed spell), `target: Option`, `duration_ticks` (> 0) | now |
| 2 | `CastCompleted` | `actor`, `spell`, `target: Option` | now; for every cast that goes off, an instant one too whatever it reaches (since rules 53; before, instant interrupts only) |
| 3 | `CastInterrupted` | `actor`, `spell` (a timed spell), `reason`, `by: Option<WireInterrupter>` | now; `by` (`actor`, `spell`, `lockout_ticks`) only for an interrupt |
| 4 | `Hit` | `actor`, `target`, `damage: u32`, `source: WireSource`, `critical: bool` (protocol 55: it struck critically, [ADR 0168](decisions/0168-stat-points.md)) | now |
| 5 | `Healed` | `actor`, `target`, `amount: u32`, `source: WireSource`, `critical: bool` (protocol 55) | now |
| 6 | `Finished` | `WireResult` | now |
| 7 | `Rejected` | `WireRejection` | now, to its actor only |
| 8 | `AuraApplied` | `actor` (caster), `target`, `spell`, `effect: u8`, `duration_ticks` (> 0) | now |
| 9 | `AuraRefreshed` | as `AuraApplied` | now |
| 10 | `AuraRemoved` | `actor`, `target`, `spell`, `effect`, `reason`: `Expired`, `Dispelled`, `Broken`, `Replaced`, `Cancelled`, `Consumed` | now (`Dispelled` since protocol 25, a shield stripped, since protocol 26 crowd control, a slow or damage over time a removal took, and since protocol 27 any aura, a purge or cleanse taking buffs and debuffs, [ADR 0105](decisions/0105-dispels.md); `Broken` also a shield drained; `Cancelled`, protocol 26, an immunity, or another aura of its spell, ended early by a recast or a hostile action, [ADR 0104](decisions/0104-immunity-break-free-and-parry.md); `Consumed`, protocol 37, taken by a consume that dealt what it had left, refused for a spell no spell consumes, [ADR 0116](decisions/0116-spreading-and-consuming-damage-over-time.md)) |
| 11 | `ControlApplied` | `actor`, `target`, `spell`, `control` (`Stun`, `Incapacitate`, `Fear`, `Silence`, `Root`, `Disarm`), `duration_ticks` (> 0) | now, with the aura's own event |
| 12 | `ControlBroken` | `actor` (its caster), `target`, `spell`, `control`, `by: Option<u8>` (whose damage broke it) | now |
| 13 | `Absorbed` | `actor`, `target`, `amount`, `source`, `shield_caster`, `shield` (spell): a shield took `amount` of a blow, sent before the blow's `Hit` (whose `damage` is what reached health) | now (protocol 25, [ADR 0103](decisions/0103-shields-and-modifiers.md)); refused for 0 or a spell without a shield |
| 14 | `Dispelled` | `actor`, `target`, `spell`, `aura_caster`, `aura` (spell) | now: shields stripped by `RemoveShields` (protocol 25), crowd control, slows and damage over time taken by `RemoveControls` or `RemovePeriodicDamage` (protocol 26, Break Free among them), and since protocol 27 ([ADR 0105](decisions/0105-dispels.md)) any buff a `Purge` took (which replaces `RemoveShields`) and any debuff a `Cleanse` took, each after its `AuraRemoved` (`Dispelled`); a transfer's moved aura then lands on the cleanse's caster (`AuraApplied` or `AuraRefreshed`, `actor` its original caster). Refused unless `spell` purges and `aura` leaves a buff, `spell` cleanses and `aura` leaves a debuff, or `spell` removes and `aura` leaves crowd control, a slow or damage over time |
| 15 | `Displaced` | `actor`, `target` (the unit that moved: the caster itself for a charge, leap, dash or its own teleport), `spell`, `kind` (`Knockback`, `Pull`, `Teleport`, `Charge`, and since protocol 28 `Leap`, `Dash`), `from: [i32; 2]`, `to: [i32; 2]` (mm): a timed move starting at `from` toward `to` (where a charge's target stood; walls may end it sooner), or a teleport or swap (one event per unit swapped) from `from` to `to` | now (protocol 28, [ADR 0106](decisions/0106-movement.md)); refused unless `spell` moves that way and both points are within 1,000 m |
| 16 | `Summoned` | `actor` (the player), `unit` (the summon's actor), `spell`, `kind: u16` (its index in the unit registry) | now (protocol 32, [ADR 0110](decisions/0110-summons-and-pet-ai.md)); refused unless `spell` raises that kind, `actor` is a player and `unit` another actor |
| 17 | `Died` | `actor`, `killer: Option<u8>`, `source: Option<WireSource>` | now; since protocol 41 the auras its death cleared follow as `AuraCleared` |
| 18 | `ControlResisted` | `actor`, `target`, `spell`, `control`, `reason`: `Diminished` (diminishing returns made the target immune) or `Immune` (an immunity refused it, counting no diminishing returns) | now (protocol 20, [ADR 0098](decisions/0098-diminishing-returns-conditions-and-passives.md); `Immune` since protocol 26) |
| 19 | `AreaResolved` | `actor`, `spell`: the caster's telegraph of a spell with a delay acted (its hits and auras follow) | now (protocol 24, [ADR 0102](decisions/0102-telegraphs-and-ground-zones.md)); refused for a spell without a delay |
| 20 | `Immune` | `actor`, `target`, `source: WireSource`: `actor`'s blow, pulse or swing did nothing to an immune `target`, or its debuff, interrupt or purge was refused (refused crowd control is a `ControlResisted` instead) | now (protocol 26, [ADR 0104](decisions/0104-immunity-break-free-and-parry.md)); refused for an `Environment` source, or a spell source that neither damages nor leaves a debuff, interrupts or strips; a `Periodic` one is dropped with the other pulses when a tick is over the event limit |
| 21 | `Parried` | `actor`, `target`, `source: WireSource`: `target`'s parry stance took `actor`'s weapon blow from its front | now (protocol 26); refused unless the source is a damaging weapon ability or an `AutoAttack` from a class with a weapon |
| 22 | `DisplacementResisted` | `actor`, `target`, `spell`, `reason` (`Diminished`, `Immune` or `Rooted`): `actor`'s knockback, pull, enemy teleport or swap did not move `target` (the immune step of its Displacement diminishing returns, or displacement, crowd control or harmful immunity; or, `Rooted`, a root holding `target` against a knockback or a pull, protocol 34) | now (protocol 28, [ADR 0106](decisions/0106-movement.md)); refused when `actor` is `target` or `spell` makes no knockback, pull or teleport, and a `Rooted` one when `spell` makes no knockback or pull; `Rooted` in a `ControlResisted` is refused |
| 23 | `Despawned` | `actor` (a summon), `why` (`Expired`, `Replaced`, `Consumed`, `OwnerDied`): the summon is gone without being killed (no `Died`) | now (protocol 32); refused for a player |
| 24 | `Regrown` | `actor` (the player), `unit` (its companion): a killed companion stands again beside its owner | now (protocol 33, [ADR 0111](decisions/0111-companion-relays-and-mirror.md)); refused unless `actor` is a player and `unit` a summon |
| 25 | `Transferred` | `actor` (the dealer or healer), `from`, `to`, `amount: u32`, `kind` (`Redirected` 0, `Shared` 1, `Echoed` 2, `Overhealed` 3, `Swapped` 4), `link: Option<spell>`: a link moved part of a blow or a heal from `from` to `to` (`amount` before the receiver's own modifiers; the receiver's `Hit`, `Immune` or `Healed` follows), or a swap gave `to` `amount` health | now (protocol 36, [ADR 0113](decisions/0113-links-and-bonds.md)); refused naming one unit twice or moving nothing, a share, echo or overheal by a spell with no `Link`, a redirect by a spell with no `Link` (`None` is a guarding summon's share) or a swap by a spell with no `SwapHealth`; kept from a recipient either unit is hidden from |
| 26 | `Spread` | `actor` (the strain's caster), `from` (a unit bearing it), `to`, `spell`: a spreading strain jumped from `from` to `to`; the copies' `AuraApplied` follow | now (protocol 37, [ADR 0116](decisions/0116-spreading-and-consuming-damage-over-time.md)); refused naming one unit twice or a spell without `spread`; kept from a recipient either unit is hidden from |
| 27 | `Anchor` | `actor` (the owner), `kind: u8` (the anchor kind's index in the data), `at: [i32; 2]`, `change`: `Opened(spell)` 0, `Expired` 1, `Replaced` 2 (a newer one passed the cap), `Consumed(spell)` 3, `Dropped` 4 (its owner fell): one of `actor`'s ground anchors opened or closed | now (protocol 38, [ADR 0117](decisions/0117-ground-anchors.md)); refused for a kind the data lacks, a point off the floor, `Opened` by a spell that does not open that kind or `Consumed` by one that does not use and consume it; kept from a recipient a hidden owner is hidden from only when it opened at the owner (`at = "Caster"`) or closed under the owner's teleport onto it (everyone sees the anchors themselves) |
| 28 | `AuraCleared` | `actor` (the aura's caster), `target` (the fallen), `spell`, `effect`, `remaining_ticks: u32` (its ticks left as it fell): an aura the death cleared, one after `target`'s `Died` for each, in the order they landed | now (protocol 41, [ADR 0123](decisions/0123-combat-log-and-death-recap.md)); refused for an effect its spell does not leave as an aura; not sent to an enemy the fallen was hidden from (stealthed beyond its detection radius) as the tick began or as it fell, which the rules mark per aura (`WireEvent::for_recipient`; such a tick's events are encoded per seat, `differs_by_recipient`); teammates, the fallen, a near enemy and spectators are sent it; a link cast by a unit hidden from the recipient is withheld, as its `AuraRemoved` would be (`WireEvent::reveals`) |

`WireSource` is `Spell(spell)` (variant 0, a direct effect), `Periodic(spell)`
(1, a pulse of damage or healing over time, or a ground zone's `Tick` rule, protocol 24), `AutoAttack` (2, a weapon
swing, protocol 21, [ADR 0099](decisions/0099-melee-auto-attacks.md)) or
`Environment` (3, reserved); a pulse of Blight in a `Hit` of 5 from actor 0 to
actor 1 encodes as `[4, 0, 1, 5, 1, blight, 0]`. Decoding refuses (`OverLimit`)
any actor outside the roster, an aura effect its spell does not leave (or an
index of 8 or more since protocol 24; effects are numbered among the spell's leaves, then its zone rules' effects, a
`Conditional`'s branches flattened in place), crowd control its spell does
not apply (applied or resisted), a zero duration,
a spell source whose spell does not do what the event says (a `Spell`
source must deal direct damage for `Hit`, `Absorbed` and `Died`, or direct
healing for `Healed`, a zone rule's included, or a blow with a leech (rules 48: Vein Hook's heal of its caster); a `Periodic` one damage or healing over time, or a zone `Tick` rule's damage or healing), an
interrupter on a cast that was not interrupted or whose spell does not
interrupt or locks out for 0 ticks, an aura `Broken` that is not an
incapacitate or a shield, an aura `Dispelled` that is neither a shield nor crowd control, a slow or damage over time, an aura `Cancelled` whose spell has no immunity that ends early, an `AutoAttack` source from a fighter whose class has no
weapon (the `Hit` or `Absorbed` actor's class, the `Died` killer's, by the
snapshot's fighters) or on a `Healed`, and a `Died` with a killer but no
source or the reverse; spell indices past the data and enum values past their last
are `Malformed`. `Died` names the killing blow: the hit, in event order, that
took the last of the fallen's health (the scoreboard's killing blows count
it). A death clears every aura of the fallen with no `AuraRemoved` each. Every
event except `Rejected` goes to every player and spectator: auras are already
in each fighter's state, so aura events reveal nothing new. Hub leaves and
blocks drop auras silently (the fighter state shows it). A tick busier than 256
events is trimmed for every recipient (`arena_protocol::fit_events`): aura
events first, latest first, then periodic `Hit` and `Healed` (over time and
zone ticks; health is in the state), latest first, then the latest of the
rest, always keeping `Finished`.

**Cooldown lists** ([ADR 0093](decisions/0093-one-spell-list.md)) hold any
number of spells: a varint count, then `(gap, ticks)` varint pairs in spell
index order, where `gap` is how many indices were skipped since the previous
entry (the first entry's gap is its index). A snapshot lists only the spells
cooling down and refuses a zero; a delta lists the cooldowns that did not
simply count down. Decoding refuses any index past the spells the receiver's
combat data defines (at most `arena_sim::spells::MAX_SPELLS`, 1024), so a list
never holds more entries than spells and nothing is allocated from a claimed
count. Spell 1 at 5 ticks and spell 17 at 300 ticks encode as
`[2, 1, 5, 15, 0xAC, 0x02]`.

Snapshots go out every tick to start with. Live `PROTOCOL_VERSION = 3` combat
measurements ([netcode-measurements-2026-11-21.md](research/netcode-measurements-2026-11-21.md))
confirm that full 30 Hz snapshots remain small enough to avoid delta-state
complexity or rate reduction (which degrades targeting fairness):

- Live 30 Hz active-combat payload sizes (2026-11-21, before WebSocket and TLS
  framing): one `Input` is 15–16 bytes in v3 (+1–3 bytes in v4 for `view_tick`,
  still ≤ 20 bytes); snapshots average
  **64.0 B** in 1v1 (1.92 KB/s), **110.5 B** in 2v2 (3.31 KB/s), and
  **156.6 B** in 3v3 (**4.70 KB/s** = 37.6 kbit/s per player, 140–190 B range).
- Lossless field-mask + timer-decay delta encoding
  (`arena_protocol::delta::SnapshotDelta`; offline for matches, live for hub
  worlds as `WorldDelta` since protocol 13) cuts 3v3 payload bandwidth by 57.9%
  (to 1.98 KB/s keeping `hash`), providing a verified option if future Effects
  or larger rosters push full snapshots higher.
- A worst-case snapshot (6 fighters, 256 events, maximal integers) stays well
  under the 32 KiB server frame limit. The largest frame is a full hub world
  (44 fighters until protocol 45, each with a full fixture kit cooling down for the longest
  time data allows, every diminishing-returns kind running, 16 auras, a
  cast at a ground point, a ground spell held, four areas far out with full
  slots naming the last seats, every aura a shield holding the most an
  amount may, a timed move to the floor's far corner, every school its kit
  could have locked locked for the longest time, every resource held and a
  beat running as long as a resource rule may wait, 256 events): 30,503
  bytes (2026-12-12, protocol 30, a test fixture's kit of up to 74
  abilities cooling down; 28,756 at protocol 29 with 68, 28,569 at
  protocol 28, 26,093 at protocol 27 with 56, 24,845 at protocol 26 with
  48), 32,291 with data of more than 127 spells (30,544 at protocol 29,
  30,357 at protocol 28): 477 bytes under the limit; `the_largest_world_snapshot_fits_a_frame`
  checks it ([ADR 0100](decisions/0100-area-shapes-caps-and-friendly-rules.md)).
  Since protocol 31 only the recipient's own kit is sent; at protocol 45
  (2026-12-15, [ADR 0110](decisions/0110-summons-and-pet-ai.md) amended) a
  world is 64 fighters (20 players; 8 posts with full shields, DR windows,
  lockouts, tempo and anchors, full and waiting; 36 pets with full shields,
  DR windows, moves and orders) and its worst frame is 28,853 bytes, 30,741
  with two-byte spell indices: 2,027 under the limit. The worst match with
  summons is 20,498 (22,206). At protocol 54 each fighter's stat points take
  three bytes ([ADR 0168](decisions/0168-stat-points.md)): 29,030 (30,918,
  1,850 under the limit) and 20,630 (22,338).
  These are message payload sizes, not network-layer measurements.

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

## Versioning

`PROTOCOL_VERSION` (currently 59: `Loaded` and `Loading`, a match waits for its players to load the map ([ADR 0201](decisions/0201-one-map-at-a-time.md)); 58: a look's `brow_color` and `muscle` ([ADR 0181](decisions/0181-regular-colours-brow-colour-and-muscle.md)); 57: the rejection and the interrupt reason `NotFacing`, each last ([ADR 0167](decisions/0167-melee-needs-facing.md)); 56: Ruin ([ADR 0165](decisions/0165-ruin.md)), a fourth byte, last, in every build (`Hello.stats`, `SetStats`, `FighterState.stats` and the tickets); 55: `Hit.critical` and `Healed.critical`; 54: stat points ([ADR 0168](decisions/0168-stat-points.md)): `Hello.stats`, last, `ClientMessage::SetStats` (variant 6), and `FighterState.stats`, three bytes after `anchors` (delta mask bit 25, only when it changed), which everyone is sent, a hidden fighter's included; 53: `AuraRemoved` may be `Consumed` for an ability modifier a cast spends (`consume`, Arterial Surge, the user's request of 2026-12-21; the layout is the same); 52: `WireOccupant::TankDummy` (5) after `HealingDummy`, a hub world's tank dummy, a training enemy that swings at the nearest enemy in its reach (the user's request of 2026-12-21; a hub world now has 9 posts and 35 places for pets); 51: cosmetics ([ADR 0151](decisions/0151-display-names-titles-and-names-over-heads.md), [ADR 0150](decisions/0150-weapon-glows.md) amended): `Member.cosmetics` after `appearance`, `ServerMessage::Cosmetics` (variant 12, per seat in matches), `ClientMessage::Restyle` (variant 5), tickets that carry the cosmetics, and larger limits: `MAX_TICKET` 1,280 bytes (was 512) and `MAX_CLIENT_FRAME` 2 KiB (was 1 KiB); 50: `InputFrame.cancel_aura`, last, cancels the sender's own buffs of that spell ([ADR 0146](decisions/0146-cancel-buffs-interact-and-the-veil-toggle.md)); 49: `InputFrame.target`, the unit the player has selected, last in the frame, which the auto attack follows ([ADR 0099](decisions/0099-melee-auto-attacks.md) amended 2026-12-18); 48: `ServerMessage::FreeCastsSpent` (variant 11) tells a player who joins again its spent free casts ([ADR 0114](decisions/0114-procs-and-modifiers.md) changed 2026-12-18); 47: a hub world's snapshot may show a player engaged with a training enemy it chose, which an older decoder's roster check refuses ([ADR 0099](decisions/0099-melee-auto-attacks.md) amended 2026-12-18; the layout is the same); 46: a look change applies at once in hub worlds ([ADR 0057](decisions/0057-hub-on-the-world-server.md) amended 2026-12-17): `ClientMessage::SetLook { appearance }` (variant 4), which a hub world relays as a fresh `Member` (at most once per `look_cooldown`) and a match ignores; 45: pets and healing dummies in hub worlds ([ADR 0110](decisions/0110-summons-and-pet-ai.md) and [ADR 0075](decisions/0075-training-dummies-stand-still.md) amended 2026-12-15): `WireOccupant::Summon` (3) and `WireOccupant::HealingDummy` (4), a hub world of up to 64 fighters (20 players, 4 training enemies, 4 healing dummies and 36 places for pets), a match still 44; 44: the test kit leaves normal play ([ADR 0095](decisions/0095-classes-and-per-player-kits.md) amendment, slice 4.1 of the class kits plan): the `ClassNotOffered` error code (index 9, after `Replaced`), with which a hub world refuses a `Hello.class` or `SetClass` naming a class it does not offer and closes the connection; 43: class choice outside matches ([ADR 0128](decisions/0128-class-choice-applies-at-once-outside-matches.md)): `Hello.class: Option<WireClass>` after `appearance` and `ClientMessage::SetClass { class }` (variant 3), which a hub world applies at once and a match ignores; 42: the attack input per class ([ADR 0125](decisions/0125-attack-input-per-class.md)): the `Attack { target }` action (variant 4), which the rules resolve by the actor's class (a weapon engages the target, a caster casts its basic spell), and the `NoSwings` rejection (variant 28); 41: the death recap ([ADR 0123](decisions/0123-combat-log-and-death-recap.md)): the `AuraCleared` event (variant 28), one after a `Died` for each aura the death cleared (caster, the fallen, spell, effect, ticks left), about 7 bytes each, not sent to an enemy the fallen was hidden from in stealth, and a link cast by a unit hidden from the recipient withheld as its `AuraRemoved` would be; 40: the preparation phase ([ADR 0119](decisions/0119-preparation-phase.md)): `Welcome.preparation_ticks: u64` after `round_ticks` (a match's phase before its round, at most `MAX_PREPARATION_TICKS`; a hub world's must be 0), the `Preparation` rejection (variant 27); the round clock counts from the phase's end, which the tick and `preparation_ticks` tell, so no snapshot field; 39: control behaviour ([ADR 0118](decisions/0118-control-behaviour-and-aura-rules.md)), the byte layout unchanged: an aura of a threshold control carries in `amount` the damage counted toward breaking it (at most `MAX_AMOUNT`) or, in its grace, the grace's end marked with bit 31 (`GRACE_MARK`, its low bits at most the control's longest time), any other control 0; `AuraRemoved` may be `Broken` for any control damage may break (no longer only an incapacitate) and `Cancelled` for an aura of a `one_target` spell; the events an `ApplyAura` (a zone landing another ability's aura) causes on a unit hidden from the recipient are withheld as an area spell's; with every aura holding a marked amount the worst hub world is 25,056 bytes with two-byte spell indices, the worst match with summons 20,813; 38: ground anchors ([ADR 0117](decisions/0117-ground-anchors.md)): each `FighterState` carries `anchors` after `unit` (at most four `(kind: u8, x, z, remaining_ticks, flare: Option<(spell, ticks)>)`, oldest first, kept in a hidden form, checked against the rules: lifetime, cap, a flare only of a spell that flares that kind and within its delay), a delta's `MASK_ANCHORS` bit 24 sends them when they differ from plain countdown, the `Anchor` event (variant 27, kept from a recipient a hidden owner is hidden from when it opened at the owner or closed under its teleport) and the `NoAnchor` rejection (variant 26); with every player holding four flaring anchors at the far corner the worst hub world is 24,412 bytes with two-byte spell indices, the worst match with summons 20,089; 37: spreading and consuming damage over time ([ADR 0116](decisions/0116-spreading-and-consuming-damage-over-time.md)): the `Spread` event (variant 26), kept from a recipient either unit is hidden from, and the `Consumed` aura removal (reason 5); 36: links and bonds ([ADR 0113](decisions/0113-links-and-bonds.md)): the `Transferred` event (variant 25) and its `WireTransfer` kind, the `NoBond` rejection (variant 25); `AuraRemoved` may be `Broken` for a leashed link and `Cancelled` for a bond that moved to another unit; a recipient's fighters carry no link aura cast by a unit hidden from it, and `hash` takes every stealthed unit's links off as well, so a tether never tells where a hidden unit is; the worst match with summons is 19,409 bytes with two-byte spell indices, the worst hub world 21,364 (a fixture kit of 101 abilities); 35: stealth ([ADR 0112](decisions/0112-stealth.md)): each `FighterState` carries `hidden: bool` after `connected` (a stealthed enemy of the recipient beyond its detection radius, sent in its hidden form: `class`, `health`, `resources`, `diminishing`, `tempo`, `unit`, `areas` and `connected` kept, everything else zero or none; decoding refuses a hidden fighter not exactly in that form), a delta's `MASK_HIDDEN_FLIP` bit 23 flips it; a recipient's areas never hold the bits of a unit hidden from it and its events never carry a hidden unit's `Jumped`, `CastStarted`, `CastCompleted`, `CastInterrupted` or `Displaced`, nor anything an area or ground zone did to it (a `Hit`, `Healed`, `Absorbed`, `Immune` or `Parried` with an area spell's source, or an aura, control, dispel or resist event of an area spell, on it; `WireEvent::reveals`); `WireTempo` ends with the fighter's ticks left in combat (a varint, at most `resources.out_of_combat_ms` in ticks); `AuraRemoved` may be `Broken` for a stealth aura; `hash` is the hash of the state with every fighter concealed and every stealthed (or hidden) one in hidden form, its area bits cleared, so every seat checks the same value; 34: the user's rule review, the `Rooted` resist reason (variant 2, after `Immune`) in a `DisplacementResisted` when a root holds its target against a knockback or a pull; 33: companions, relays and mirrors ([ADR 0111](decisions/0111-companion-relays-and-mirror.md)): the `Hold(target)` order (variant 3) after `Guard`, each area's `anchor: Option<u8>` after `entered`, the `NoCompanion` rejection (variant 24) and the `Regrown` event (variant 24); a companion waiting to regrow is a summon with no health whose `expires` is the tick it regrows; the worst match with summons is 19,247 bytes with two-byte spell indices, the worst hub world 21,017; 32: summons ([ADR 0110](decisions/0110-summons-and-pet-ai.md)): a match's `fighters` are its players, then their summons (up to 44, each on its owner's team's parity, padded by gone summons; `arena_sim::arena::valid_match_roster`), each `FighterState` carries `unit: Option<WireUnit>` after `tempo` (`kind: u16`, `owner: u8`, `born` and `expires` ticks, `order` (`Free`, `Attack(target)`, `Guard(ally)`), `order_until`, `swing_percent: u16`, `focus: Option<u8>`), a delta's `MASK_UNIT` bit 22; one scoreboard entry per player; `Summoned` names the raised `unit`, the `Despawned` event (variant 23) and the `NoSummons` rejection (variant 23); a summon holds no cooldowns or held cast, so the one-fighter-in-full rule stands; 31: owner-only kit state, only the recipient's own fighter carrying its cooldowns and buffered cast and every other fighter concealed, a snapshot with two fighters in full refused, and `hash` the hash of the concealed state, the byte layout unchanged, [ADR 0109](decisions/0109-owner-only-kit-state.md); 30: each fighter's resource timing (`FighterState.tempo` after `motion`, a delta's `MASK_TEMPO` bit 21), and an interrupt of a cast in a school that is not `lockable` (Weapon) locking nothing, [ADR 0108](decisions/0108-resource-systems.md); 29: each fighter's lockouts per spell school (`FighterState.lockouts` in place of `lockout_remaining`, a delta's `MASK_LOCKOUT` carrying the list), `CastInterrupted` unchanged (its `spell` names the school locked), [ADR 0107](decisions/0107-spell-schools-and-lockouts.md); 28: each fighter's timed move (`FighterState.motion` after `areas`, a delta's `MASK_MOTION` bit 20), `Leap` and `Dash` displacements, `Displaced` sent and checked, the `DisplacementResisted` event (variant 22) and the `Rooted` and `TooClose` rejections (variants 21 and 22), [ADR 0106](decisions/0106-movement.md); 27: `Dispelled` (with `AuraRemoved` reason `Dispelled`) sent and accepted for any buff a purge took and any debuff a cleanse took, the byte layout unchanged, [ADR 0105](decisions/0105-dispels.md); 26: the `Immune` and `Parried` events (variants 20 and 21), `AuraRemoval::Cancelled`, `ControlResisted` with reason `Immune` and `Dispelled` for removals sent, the `Untargetable` and `CannotAct` rejections (variants 19 and 20) and the `Untargetable` interrupt reason (variant 10), [ADR 0104](decisions/0104-immunity-break-free-and-parry.md); 25: each aura's `amount` (what a shield holds) and the `Absorbed` and `Dispelled` events sent, [ADR 0103](decisions/0103-shields-and-modifiers.md); 24: each fighter's telegraphs and ground zones (`FighterState.areas`, a delta's `MASK_AREAS` bit) and the `AreaResolved` event (variant 19), [ADR 0102](decisions/0102-telegraphs-and-ground-zones.md); 23: the `CastAt` action, `point: Option<WirePoint>` after `target` in each fighter's `active_cast` and `buffered_cast`, and the `InvalidPoint` rejection (variant 18), [ADR 0101](decisions/0101-ground-point-targeting.md); 22: server frames up to 32 KiB (`MAX_SERVER_FRAME`, was 16 KiB), since a full hub world with full kits cooling down outgrew 16 KiB, [ADR 0100](decisions/0100-area-shapes-caps-and-friendly-rules.md); 21: each fighter's swing timer and engagement (`FighterState.swing_remaining` and `.engaged`, a delta's `MASK_SWING` and `MASK_ENGAGED` bits), `AutoAttack` hits sent and accepted only from a class with a weapon, and the `test_melee` class index, [ADR 0099](decisions/0099-melee-auto-attacks.md); 20: each fighter's diminishing returns (`FighterState.diminishing`, a delta's `MASK_DR` bit in a `u32` mask) and the `ControlResisted` event, [ADR 0098](decisions/0098-diminishing-returns-conditions-and-passives.md); 19: spell-aware events, a `WireSource` on `Hit` and `Healed`, the interrupter's spell and lockout on `CastInterrupted`, and the aura, crowd control, death and reserved events, [ADR 0096](decisions/0096-spell-aware-combat-events.md); 18: each fighter's class (`FighterState.class`), a delta's class bit, and the `NotInKit` rejection, [ADR 0095](decisions/0095-classes-and-per-player-kits.md); 17: 32-bit health and damage/heal amounts, and a list of resources per fighter (`FighterState.resources`, a delta's resource field), [ADR 0094](decisions/0094-health-at-scale.md); 16: one spell list from the combat data, `WireSpell` as the data's spell index, cooldown lists instead of a fixed array and a `u32` mask, and `Welcome.data`, [ADR 0093](decisions/0093-one-spell-list.md); 15: effects, buffs and debuffs, `FighterState.auras`, the test spells in `WireSpell`, `Stunned`/`Disarmed` rejections and interrupt reasons, and a `u32` cooldown mask and aura bit in deltas, [ADR 0064](decisions/0064-effects-buffs-and-debuffs.md); 14: `Countdown`, [ADR 0061](decisions/0061-pre-round-countdown.md); 13: `WorldDelta`; 12: hub worlds, `Welcome.hub`, `Snapshot.roster`, `Member` and `MemberLeft`, [ADR 0057](decisions/0057-hub-on-the-world-server.md); 11: `InputFrame.cast_buffer` and `FighterState.buffered_cast`, [ADR 0058](decisions/0058-cast-buffer.md); 10 added `ServerMessage::Tags`; 9 added `ServerMessage::Handles`; 8 gave `WireAppearance` `facial_hair_color` and 24 part groups for the armour slots, [ADR 0053](decisions/0053-finished-character-kits.md)) changes with any
incompatible layout change; the golden-frame test fails until it is bumped
deliberately.
`RULES_VERSION` (currently 76: in the hub a body stops at the stone it faces, and 75: the hub is the close of the Black Minster ([ADR 0195](decisions/0195-black-minster-hub.md)); 73: health comes back out of combat, resources may regenerate at another rate there, and helping a friend in combat or a summon's fight holds a player in combat ([ADR 0191](decisions/0191-regeneration-in-and-out-of-combat.md)); 72: running straight into something stops a player ([ADR 0190](decisions/0190-straight-into-things-stops.md)); 71: a higher jump ([ADR 0175](decisions/0175-one-jump.md)); 70: walking backwards is half as fast ([ADR 0174](decisions/0174-walking-backwards-is-slow.md)); 69: the hub's fountain, planters and planting stand as high as they look and can be jumped onto ([ADR 0169](decisions/0169-hub-fountain-and-planting-as-they-look.md)); 68: melee reach is 3 m, and swings and melee abilities need their enemy in front ([ADR 0167](decisions/0167-melee-needs-facing.md)); 67: melee reach is 4 m; 66: Ruin raises the damage dealt to others; 65: direct heals strike critically; 64: stat points quicken casts and the global cooldown, strike critically and lessen damage taken ([ADR 0168](decisions/0168-stat-points.md)); 63: every interrupt costs nothing and is off the global cooldown (Curdle no health, Severed Word no Energy, Throat Needle and Quell no Mana; the data refuses an interrupt with a cost), the user's request of 2026-12-21; 62: a `consume` modifier landing mid-cast neither empowers nor is spent by that cast (Arterial Surge mid-Vein Hook, the user's report of 2026-12-21); 61: the Bloodbinder retuned (Blood Tithe without its damage reduction, Coagulant Skin's two charges, crowd control paid in Blood, Vein Hook 40% stronger with Arterial Surge's instant triple-healing hook on a 10 s world-clock beat (`OnBeat`), a `consume` modifier a proc may fire; Crimson Font healing its caster, Clotting Ward on itself, Opened Artery 15,750 for 5,400 health, Bloodless Swoon 6 s), a healing dummy's reset keeping its bonds, and damage over time breaking an incapacitate, fear or root only past its `periodic_percent` of health (5%, 5%, 8%; [ADR 0118](decisions/0118-control-behaviour-and-aura-rules.md) amended), the user's requests of 2026-12-21; 60: a hub world's tank dummy in the middle of the training yard strikes the nearest enemy within `hub.tank_dummy_reach_mm` every `hub.tank_dummy_swing_ms` of the world's clock, for `hub.tank_dummy_damage` Physical damage (the user's request of 2026-12-21); 59: a unit cancels its own buffs ([ADR 0146](decisions/0146-cancel-buffs-interact-and-the-veil-toggle.md)), and a toggle (Draw the Veil) pressed again in its own stealth ends it once it has lasted the toggle's `after_ms`, then waits the toggle's cooldown; 58: blocks have tops, and feet at or above one stand on it ([ADR 0141](decisions/0141-standing-on-low-obstacles.md)); 57: an auto attack is on at the selected enemy or off, and no weapon picks one by itself, [ADR 0099](decisions/0099-melee-auto-attacks.md) amended 2026-12-18; 56: an aura with no time left frees no cast, [ADR 0114](decisions/0114-procs-and-modifiers.md) amended 2026-12-18; 55: every teleport and swap lands whoever it moves on the ground, [ADR 0106](decisions/0106-movement.md) changed 2026-12-18; 54: a hub world's player with a weapon auto attacks the training enemy it chose, [ADR 0099](decisions/0099-melee-auto-attacks.md) amended 2026-12-18; 53: every instant cast that goes off sends `CastCompleted`, [ADR 0132](decisions/0132-cinematic-spell-vfx.md) amended 2026-12-18; 43 to 52 are described beside the constant in `crates/arena-protocol/src/lib.rs`; 42: the class stack (39 to 41 below) joined with the hub class change, numbered 39 on its own branch: a hub world's player may change class between ticks, starting over as a fresh fighter of the new class where it stands with its zones, anchors and auras on others ending, and a fallen hub fighter stands up as the class it plays ([ADR 0128](decisions/0128-class-choice-applies-at-once-outside-matches.md)); 41: melee reach 5 m (was 2 m) and abilities and summons' attacks whose range is `"melee"` reaching it, so swings, the companion's heel bite, every melee ability and pet follow the one number ([ADR 0099](decisions/0099-melee-auto-attacks.md) changed by the user 2026-12-14), and a finisher's refund as it pays (`spend_all.refund`, the Nightblade's 1 Energy per 4 Dread spent, [ADR 0108](decisions/0108-resource-systems.md) amended); 40: the user's second balance pass, a proc reaching the lowest-health ally but never its bearer, so nobody when no ally is near (`LowestHealthAllyNotSelf`, Sun Tithe, [ADR 0114](decisions/0114-procs-and-modifiers.md) amended), and ambushes no parry takes (`AmbushUnparried`, the Nightblade, [ADR 0112](decisions/0112-stealth.md) amended); 39: the Sunwarden's mechanics, the condition `TargetSlowedOrRooted` ([ADR 0098](decisions/0098-diminishing-returns-conditions-and-passives.md) amended) and a `DamageTaken` in a school of its own whose dispel type that school decides ([ADR 0107](decisions/0107-spell-schools-and-lockouts.md) amended); 38: the Nightblade's mechanics, an ability's own effects putting on another ability's aura (`ApplyAura`, [ADR 0118](decisions/0118-control-behaviour-and-aura-rules.md) amended), a `Conditional` on `IsCastTarget` giving the unit a cast names its own branch of an area ([ADR 0115](decisions/0115-channels-and-casting-while-moving.md) amended) a mirror's copies dealt as its own damage categories and an area's only on its cast's target ([ADR 0111](decisions/0111-companion-relays-and-mirror.md) amended), and an ambush's damage over time raised by the ambush bonus ([ADR 0112](decisions/0112-stealth.md) amended); 37: the attack input per class, a class with a weapon engaging its target with no cast and a caster casting its class's basic spell (`attack` in its class file) instead of the fixed `pulse`, [ADR 0125](decisions/0125-attack-input-per-class.md); 36: `BreakShields` breaks every absorb shield on an enemy whatever its dispel type; 35: seeded rolls keyed on the spell's stable data id instead of its index; 34: the preparation phase before a match round (units behind their start rooms' closed gates, friendly spells only, no auto attacks, cooldowns, resources and health reset as the round starts with auras kept; the round clock runs from its end), [ADR 0119](decisions/0119-preparation-phase.md); 33: control behaviour apart from its DR category, [ADR 0118](decisions/0118-control-behaviour-and-aura-rules.md); 32: ground anchors, [ADR 0117](decisions/0117-ground-anchors.md); 31: spreading and consuming damage over time, [ADR 0116](decisions/0116-spreading-and-consuming-damage-over-time.md); 30: channels and casting while moving (timed casts whose effects act in even pulses through an area, paid as they start, with effects on completion only after a full run; a moving channel slows its caster's walk; pulses at the start position or following the caster; ended by the caster's loss of control, silence, lockout, death, moving where it may not, or another accepted cast; the active channel and its fixed point ride the existing cast fields, so no wire change), [ADR 0115](decisions/0115-channels-and-casting-while-moving.md); 29: procs and ability modifiers (event triggers on auras and passives with internal cooldowns, once per attacker, the lowest-health ally and shields sized by the blow, one level deep; buffs that make abilities instant, stronger, empowered or splashing, change their costs and cooldowns or pay health costs in a resource; charges, shared cooldowns, resets and reductions, free casts and kill refunds; a per-second gain cap and gains from marked dealers; heals stronger while the companion is down; each fighter's ledger, hashed and never sent, so concealed and hidden fighters carry none), [ADR 0114](decisions/0114-procs-and-modifiers.md); 28: links and bonds (link auras that redirect a share of each blow before or after reductions, split blows evenly across a group, echo the caster's heals and flow overheal across a bond, under a cap on what all redirects move; one bond per caster with a leash and break time; guarding summons' shares; health swaps; leech; the bond-partner target), [ADR 0113](decisions/0113-links-and-bonds.md); 27: stealth (an aura hiding its bearer from enemies beyond its detection radius, breaking on hostile use, damage dealt and an enemy's damage taken after a grace, failing enemy casts under way as it lands; a hashed in-combat timer per player, kept by damage or crowd control given or taken; ambushes and casts from behind), [ADR 0112](decisions/0112-stealth.md); 26: the user's rule review (2026-12-12): healing-taken modifiers all stack, a limited cleanse, transfer or purge tier picks at random from the match's seeded rolls, roots refuse knockbacks and pulls, swings never hit a unit under a control damage breaks ([ADRs 0099](decisions/0099-melee-auto-attacks.md), [0103](decisions/0103-shields-and-modifiers.md), [0105](decisions/0105-dispels.md), [0106](decisions/0106-movement.md)); 25: companions, relays and mirrors, [ADR 0111](decisions/0111-companion-relays-and-mirror.md); 24: summons and the pet AI, [ADR 0110](decisions/0110-summons-and-pet-ai.md); 21: knockbacks, pulls, charges, leaps and dashes as timed moves stopped by walls and pillars, teleports and swaps landing at once on open floor, the shared Displacement diminishing returns and displacement immunity on enemy moves, the move in progress in the state hash, minimum ranges (`TooClose`), the two-sided `EnemyOrFriendly` and `EnemyOrFriendlyNotSelf` target types, crowd control timed from a move's landing (`after_move`), and the melee fixture's movement spells, [ADR 0106](decisions/0106-movement.md); 20: dispel types on every aura, cleanses, purges and transfers, [ADR 0105](decisions/0105-dispels.md); 19: immunity auras (to damage, a damage category, harmful effects, crowd control, or roots and slows; untargetable, unable to act or move, damage over time paused, ended by a recast or a hostile action), refused crowd control counting no diminishing returns, removal of crowd control, slows and damage over time, abilities usable while stunned, incapacitated or feared, the shared Break Free in every playable kit, the frontal parry, and the melee fixture's immunity spells, [ADR 0104](decisions/0104-immunity-break-free-and-parry.md); 18: absorb shields and the damage and healing pipeline, [ADR 0103](decisions/0103-shields-and-modifiers.md); 17: telegraphs and ground zones (an area's `delay_ms` and `zone` with slots and rules), each caster's areas in its state and the state hash, and the melee fixture's zone spells, [ADR 0102](decisions/0102-telegraphs-and-ground-zones.md); 16: ground spells (`target_type = "Ground"` with an `AtPoint` area) cast at a point on the floor, checked for range, open floor and line of sight at the start and the end of a cast and refused `InvalidPoint` off the open floor; the point of an active or held ground cast is in the state hash, [ADR 0101](decisions/0101-ground-point-targeting.md); 15: area abilities (an ability's `area`, around the caster or its target, a cone, a line or a chain, applies its effects to each unit it picks, nearest first within the data's target caps and filters and in sight of the area's centre), the `FriendlyNotSelf` target type and the melee fixture's area test spells, with no wire change, [ADR 0100](decisions/0100-area-shapes-caps-and-friendly-rules.md); 14: melee auto attacks (a class with a weapon swings on its swing timer at the enemy it is engaged with, else the nearest in melee reach under no incapacitate, none in a hub world, stopped by casting, disarms and lost control, granting its `OnSwing` resources), abilities are weapon blows by their data `weapon` tag, and the swing timer is in the state hash, [ADR 0099](decisions/0099-melee-auto-attacks.md); 13: diminishing returns per target and DR kind, spell conditions, `Conditional` effects and count-scaled amounts, class passives, and the crit and resilience switches (off), [ADR 0098](decisions/0098-diminishing-returns-conditions-and-passives.md); 12: every fighter has a class and casts only from its class's kit, refused with `NotInKit` otherwise; the class is part of the state hash, [ADR 0095](decisions/0095-classes-and-per-player-kits.md); 11: health pools of 30,000 with spell amounts scaled 300 times, 32-bit health and amounts, and every resource of the class ticking by its own regeneration and decay, [ADR 0094](decisions/0094-health-at-scale.md); 10: spells are the combat data's abilities, numbered by their order in the data, so a replay needs the same data version, [ADR 0093](decisions/0093-one-spell-list.md); 9: timed auras, crowd control, movement and damage modifiers, and the test spells, [ADR 0064](decisions/0064-effects-buffs-and-debuffs.md); 8: cast intents shortly before the GCD or a cast ends
are held and fired when it ends, [ADR 0058](decisions/0058-cast-buffer.md); 7: a
timed cast that does not complete refunds the GCD it started; 6 charged timed casts' resource and health costs on completion
instead of at cast start; [ADR 0048](decisions/0048-server-authoritative-casting-and-resources.md))
changes when a rules change
could alter a replayed outcome, in a match or in a hub world (clients predict with both). `Welcome.map` (64-bit FNV-1a of the map file) identifies the map, which the client looks up among those built into it; a match on a map it does not have ends as `VersionMismatch`, since nobody plays on a floor they cannot see. `Welcome.data` identifies the combat data.

## Join tickets

A ticket is the postcard encoding of
`{match_id, player, role, team_size, expires, settings, account, handle, admin, classes, stats, cosmetics}`
(`account` is the logged-in player's account id, or none for guests and lobby
links; `handle` is the `Name#1234` to show: the account's own, or a
temporary `Guest#NNNN` from the queue, and none for lobby links; `admin`
marks an account holding the admin role and is never set without one;
`role` is `Player { seat }`, `Spectator` or `Hub` (a place in hub world `match_id`, with `team_size` 0 and no settings; the world server picks the slot, [ADR 0057](decisions/0057-hub-on-the-world-server.md)), so player, spectator and hub credentials are never interchangeable; `expires` in Unix
seconds; optional versioned `MatchSettings { version: 1, map, round_seconds, allow_spectators }`
for private custom matches; `classes` is every seat's class as six
`Class::ALL` index bytes in seat order, the same in every ticket of the
match since whichever arrives first starts it: the issuer decides each
seat's class, only classes the combat data marks playable, and seats past
the match's and hub tickets hold the default `test` class,
[ADR 0095](decisions/0095-classes-and-per-player-kits.md); `stats` is every
seat's build the same way, three bytes a seat, no points past the match's
seats and in hub tickets, a build over the budget never decoding,
[ADR 0168](decisions/0168-stat-points.md); `cosmetics` is what others see of
the holder, [ADR 0151](decisions/0151-display-names-titles-and-names-over-heads.md)) followed by a 32-byte HMAC-SHA256 tag over those
bytes, under a key shared by whatever issues tickets and the world servers
(`ARENA_TICKET_KEY`). The signature is checked in constant time before the
claims are parsed. Tickets are about 90 bytes without
an account or cosmetics, at most 948, and valid for two hours,
which covers the match, so a client reconnects with the same ticket. Browsers
treat tickets as opaque bytes.

**A match starts with its first ticket** ([ADR 0045](decisions/0045-front-door-and-playtest-deployment.md)).
A world server that receives a valid ticket for a match it does not host
starts it, sized by `team_size` (and applying validated `settings` when
present, such as the custom round time limit and spectator opt-in), so whatever holds the key
creates matches without calling the server. Claims for a team size outside
1–3, a seat outside the match, a spectator ticket when `allow_spectators` is false, invalid custom settings, a seat class that is unknown or not playable, or a build over the budget get `BadTicket` and
start nothing. A match that has ended stays ended while its tickets are valid
(`MatchOver`), as long as the process runs. A draining server answers the
first ticket of a new match with `ServerShutdown`.

Accounts are optional (see [Accounts](#accounts)). The front door (`arena-door`, `POST /api/matches`
and the `/lobby/` page) issues one join link per seat, with the ticket in
the URL fragment. With `--dev`, `POST /dev/match?team_size=1|2|3&spectators=0..N&classes=ID,ID,...&stats=S:C:D,...` on the
world server (`classes`: each seat's class by data id in seat order, an
empty or missing entry being the default `test` class, `test_melee` the
melee test fixture of [ADR 0099](decisions/0099-melee-auto-attacks.md); an
unknown class, one not playable yet, or more classes than seats is HTTP 400; `stats`: each seat's build as
`cast_speed:crit:defense:ruin` in seat order, an empty or missing entry being no
points, one over the budget HTTP 400) returns the match id, one hex ticket per seat, and optional watch-only `spectator_tickets`. It refuses
to listen beyond loopback.

**Before the handshake.** `/play` refuses a browser whose `Origin` is not
allowed (`--allow-origin`) with HTTP 403, and a client address holding too
many open connections (`--connections-per-address`) with 429. Both happen
before the WebSocket upgrade, so no `Error` frame is sent.

## Queues and parties

The front door's `GET /api/queue` is a WebSocket of small JSON text
messages ([ADR 0046](decisions/0046-queues-parties-and-home-screen.md)),
separate from the binary match protocol. It is checked against the page
`Origin`, limited to 12 connections per address and 10 messages per
second, and messages are at most 4 KiB. Unknown fields or types close
the connection with `error`.

| From the browser | Meaning |
| --- | --- |
| `{"type":"hello","guest":"<32 hex>"}` | First, within 5 s. One connection per guest; a newer one replaces it. |
| `{"type":"create_party"}` | Get an invite code (leaving someone else's party for a new one). |
| `{"type":"join_party","code":"K7P2QX"}` | Join a friend's party (up to 3 players, not while it searches). |
| `{"type":"leave_party"}` | Back on one's own; the next member leads. |
| `{"type":"queue","mode":"1v1"\|"2v2"\|"3v3"}` | Leader only. 1v1 takes one player; 2v2 and 3v3 take players alone or parties up to the team size ([ADR 0047](decisions/0047-accepting-matches-and-queue-status.md)). `ranked_1v1`, `ranked_2v2` and `ranked_3v3` are the ranked queues ([ADR 0089](decisions/0089-ranked-ratings-tiers-and-queues.md)): every member must be logged in, and the door matches by rating. The queue's id comes back in `party`'s `queue`, and in `queued`, `ready_check` and `requeued`'s `mode`; `match`'s `mode` is the size. |
| `{"type":"set_class","class":"plaguedoctor"}` | The class (a data id from `assets/data/classes/`) this player plays in its next matches ([ADR 0097](decisions/0097-class-choice.md)), signed into its seat tickets ([ADR 0095](decisions/0095-classes-and-per-player-kits.md)); kept for the connection, so a party member's choice counts when the leader queues. `queue`, `create_lobby`, `join_lobby`, `challenge` and `answer_challenge` take the same optional `"class"` field, set before the request runs. Refused `unknown_class` (no class has that id), `class_unavailable` (its kit is not built yet, `playable = false`, or it is a test fixture, `fixture = true`, which only `/dev/match` seats, [ADR 0099](decisions/0099-melee-auto-attacks.md)) or `class_custom_only` (a class kept for custom matches, `custom_only = true`: the test class; `set_class`, `create_lobby` and `join_lobby` may name it, `queue`, `challenge` and `answer_challenge` may not, and a queue or a challenge sent or accepted while holding it is refused too, a queue whose other party member holds it `party_class_custom_only`; [ADR 0095](decisions/0095-classes-and-per-player-kits.md) amendment); a refused request changes nothing. No answer on success. Without any choice a seat plays the player default, the Gladiator (proposed); a queue or challenge match never plays a custom-only class. |
| `{"type":"set_stats","stats":{"cast_speed":10,"crit":10,"defense":10,"ruin":0}}` | The build (stat points, [ADR 0168](decisions/0168-stat-points.md)) this player's next matches are played with, signed into the tickets when a match forms; kept for the connection like the class. `queue`, `create_lobby`, `join_lobby`, `challenge` and `answer_challenge` take the same optional `"stats"`, set before the request runs. A negative number or a build over the budget is refused `invalid_stats` and the request then changes nothing, its `class` included; a missing, extra or fractional field is an unreadable message. No answer on success. Without any choice a seat has the default build (10/10/10), bots included. |
| `{"type":"cancel"}` | Any member stops the party's search. |
| `{"type":"chat","channel":"public"\|"match"\|"team"\|"spectator","text"}` | Chat (see [Chat](#chat)). Refused `rate_limited`, `too_long`, `empty`, `no_such_channel`, `log_in` (guests in `public`), `muted`, `no_name`, `not_in_match`, `not_spectating` or `spectators_only`. |
| `{"type":"whisper","to":"Name#1234","text"}` | Chat to a friend. Refused like `chat`, or `not_logged_in`, `no_such_friend`, `offline`, `in_match` (they are playing). |
| `{"type":"ignore"\|"unignore","handle":"Name#1234"}` | Stop or resume hearing whoever is connected as that handle, on this connection (up to 200; refused `no_such_player`, `too_many`). The ignore follows the account or guest, not the name. |
| `{"type":"invite","handle":"Name#1234"}` | Logged-in players: invite a friend to this player's custom lobby, else party (a player on their own gets a party first). Refused `not_logged_in`, `no_such_friend` (no such handle and not a friend look alike), `offline`, `rate_limited` (5 at once, then one per 6 s per account), or as joining would be. |
| `{"type":"challenge","handle":"Name#1234"}` | Challenge the one player with that handle in this player's hub world to a 1v1 ([ADR 0060](decisions/0060-hub-challenges.md)); guests too. Refused `not_in_hub`, `rate_limited` (one attempt per 2 s), `no_such_player` (nobody, oneself, a name two players there share, or a player either side blocked), `party_busy` (searching or in a ready check), `in_lobby` or `challenge_busy` (they hold 3 already, or one from another player of the same name). One open challenge each: a new one withdraws the old. |
| `{"type":"answer_challenge","from":"Name#1234","accept":true\|false}` | Answer a challenge. Accepting needs both players free and still in one world, and starts a 1v1 match for the two (`match` to each, the challenger in seat 0); parties stay as they were, and a challenge the other way between them ends with it. Refused `challenge_gone` (answered, withdrawn, expired, one of them left the world, or either blocked the other since), or `party_busy` / `in_lobby` for a busy accepter, who keeps the challenge. |
| `{"type":"withdraw_challenge"}` | Take back this player's open challenge (the other player gets `challenge_ended` `withdrawn`); nothing when there is none. |
| `{"type":"accept"}` | Accepts the match on offer. |
| `{"type":"decline"}` | Declines it: the check ends for everyone, and this player's party leaves the queue. |
| `{"type":"create_lobby","mode":"1v1"\|"2v2"\|"3v3"}` | Creates a private custom lobby with a 6-char invite code (leaving any idle party). `mode` defaults to `"1v1"`. |
| `{"type":"join_lobby","code":"K7P2QX"}` | Joins a private custom lobby by invite code (never a seat credential). |
| `{"type":"leave_lobby"}` | Leaves the custom lobby; passes host to the next member or deletes it when empty. |
| `{"type":"set_lobby_slot","slot":"team_a"\|"team_b"\|"spectator"}` | Moves self to an open team or spectator slot (host may swap across full teams). |
| `{"type":"move_lobby_member","member":2,"slot":"team_a"\|"team_b"\|"spectator"}` | Host only: moves a member (or swaps across full teams). |
| `{"type":"kick_lobby_member","member":2}` | Host only: removes another member from the lobby (`lobby_left` `kicked`). |
| `{"type":"transfer_lobby_host","member":2}` | Host only: passes the host role to another member. |
| `{"type":"set_lobby_mode","mode":"1v1"\|"2v2"\|"3v3"}` | Host only: changes team size before starting (overflow moves to spectators or refuses `lobby_too_big`). |
| `{"type":"set_lobby_settings","settings":{"version":1,"map":"colosseum"\|"drowned-cathedral","round_seconds":300\|600\|900\|1200,"allow_spectators":true\|false}}` | Host only: updates versioned, allowlisted match settings enforced by the world server. |
| `{"type":"start_lobby"}` | Host only: requires both teams full; rate-limited per address via `door.creations`; issues signed seat tickets and signed watch-only spectator tickets (when allowed) while keeping the lobby open for rematches. |

| From the door | Meaning |
| --- | --- |
| `party` `{code, members, leader, queue, mates}` | The party, whenever it changes (`code` is `null` on one's own). `mates` lists the other members' handles, leader first (`null` for one the door cannot name); it is sent again when a member's name changes. The page shows mates as teammates and never shows the code. |
| `queued` `{mode, waiting, waited_ms, expected_ms}` | Searching; sent on queueing and every 2 s. `waited_ms` is this search's time on the door's clock; `expected_ms` is the median of the queue's last 20 waits, or `null` with fewer than 3. |
| `ready_check` `{mode, accepted, total, you, remaining_ms}` | A match to accept within 15 s; sent again whenever someone accepts. |
| `requeued` `{mode}` | Someone else did not accept; back at the front of the queue. |
| `stopped` `{reason}` | `cancelled`, `member_left`, `declined`, `not_accepted`, `member_declined` or `member_not_accepted`. The connection stays open. |
| `lobby` `{code, mode, settings, spectator_slots, you, host, can_start, members}` | Current custom lobby roster (`members`: `{id, slot, host, you, handle}`, where `handle` is the member's `Name#1234` or temporary `Guest#NNNN`, sent again when a member's name changes; older doors omit it), settings, and readiness. |
| `lobby_left` `{reason}` | `left` or `kicked`. |
| `invite` `{from, kind, code}` | A friend invites this player: `kind` is `party` or `lobby`; accepting is `join_party` / `join_lobby` with `code`, declining is doing nothing. |
| `invite_sent` `{to}` | The invite reached `to`. |
| `challenged` `{from, remaining_ms}` | `from` challenges this player to a 1v1; it lasts 30 s. |
| `challenge_sent` `{to}` | The challenge reached `to`. |
| `challenge_ended` `{with, reason}` | The challenge between this player and `with` closed without a match: `declined`, `expired`, `withdrawn` (the challenger withdrew it, challenged someone else, left the world or the game, or was matched), `left` (the challenged player left the world or the game, or was matched; also when they are no longer in one world, or a block came between them) or `busy` (accepted while the challenger was searching, in a ready check or in a custom lobby). `from` and `with` are the handles when the challenge was sent. |
| `chat` `{channel, from, to?, admin, text}` | A chat message. `from` and `admin` are the door's (the sender's handle and admin tag); `to` is set on the sender's own copy of a whisper. `channel` is `public`, `match`, `team`, `spectator` or `whisper`. |
| `friends_changed` `{}` | Requests or friendships changed; fetch `GET /api/friends`. |
| `refused` `{code}` | `not_leader`, `party_too_big`, `party_full`, `party_busy`, `no_such_party`, `in_lobby`, `no_such_lobby`, `lobby_full`, `not_host`, `slot_full`, `lobby_not_full`, `lobby_too_big`, `no_such_member`, `invalid_settings`, `spectators_disabled`, `spectators_occupied` or `rate_limited`; for a ranked queue also `ranked_unavailable` (the door keeps no results), `ranked_needs_account` (a member is a guest) or `ranked_locked` (a member left a ranked match within 5 minutes); for `invite` also `not_logged_in`, `no_such_friend`, `offline` or `unavailable`; for challenges also `not_in_hub`, `no_such_player`, `challenge_busy` or `challenge_gone`; nothing changed. |
| `match` `{mode, match_id, seat, spectator?, server, ticket, expires}` | This player's seat ticket (or watch-only spectator ticket when `spectator: true`). The connection stays open. |
| `rated` `{queue, standing, before, after}` | A ranked match changed this account's rating, once the door kept its result (ADR 0089). `standing` is what it counted as (`won`, `lost`, `draw`; a leaver's is `lost`). `before` and `after` are the bracket's standing: `{mode, points, tier, division, played, placements_left, wins, losses, draws}`, with `points`, `tier` (`rookie` … `prime`) and `division` (3 lowest to 1; `null` in Prime) `null` until placed. |
| `rewarded` `{match_id, experience, before, after, marks, glory, materials, first_win, streak, glory_capped, wallet, drop}` | A rewarded match paid this account ([ADR 0090](decisions/0090-rewards-and-loot.md)), once. `before` and `after` are levels `{level, into, needed}`; `wallet` is `{marks, glory, materials, glory_this_week, glory_cap}` after it; `drop` is `null` or `{id, name, kind, rarity, spell, duplicate}` (`kind`: `dye`, `banner`, `title` or `spell_look`; `rarity`: `common` … `legendary`; `spell` only on a spell look; a `duplicate` was salvaged into `materials`). |
| `error` `{code, message}` | Then the door closes: `bad_request`, `rate_limited`, `replaced` or `shutdown`. |

## Accounts

Login is optional and handled by the front door
([ADR 0055](decisions/0055-accounts-oauth-login-in-arena-door.md),
`crates/arena-world/src/identity/`, `door/auth.rs`). It is on when the door
has `ARENA_SESSION_KEY`, and then also needs `ARENA_DATABASE_URL` and the
WorkOS application (`ARENA_WORKOS_CLIENT_ID`, `ARENA_WORKOS_API_KEY`).
Players log in on WorkOS AuthKit's hosted page with email and password, an
emailed code, Google or GitHub.

| Request | Answer |
| --- | --- |
| `GET /api/auth/me` | `{account, admin, login, handle, rename_at, display_name, display_rename_at}`: the account id in hex or `null`, whether deploy configuration makes it an admin, and whether this door offers login; `display_name` is the name the game world shows (the one chosen, else the handle's name; `null` before a handle), `display_rename_at` when another may be chosen. |
| `GET /api/auth/login[?sign_up]` | 303 to WorkOS AuthKit (`provider=authkit`), with state and an S256 PKCE challenge; `sign_up` opens the sign-up screen. Sets `__Host-arena_oauth` (signed state and verifier, 10 minutes). Also the dashboard's initiate-login URI. |
| `GET /api/auth/callback?code&state` | Checks the state against that cookie, trades the code (with the verifier) for the WorkOS user id, and sets `__Host-arena_session`. Always a 303 to the game page; 400 when anything is off, including WorkOS's `error`. |
| `POST /api/auth/logout` | Clears this browser's session cookie. Answers `{"logout_url"}` (WorkOS's page that ends its session there and returns to the game; the page should open it), or 204 when there is no WorkOS session to end. |
| `POST /api/auth/logout_everywhere` | Ends every session of the account; answers like `logout`. |
| `POST /api/auth/delete` | Deletes the user at WorkOS, then the account; its sessions end at once. 502 `unavailable` (nothing deleted) when WorkOS cannot be reached. |
| `POST /api/auth/handle` `{"name"}` | Picks or changes the account's `Name#1234`. Answers `{"handle"}`, or `{"error"}`: `invalid_name` or `blocked_name` (422), `name_full` (409), `too_soon` with `rename_at` (429), `not_logged_in` (401). |
| `POST /api/auth/display_name` `{"name"}` | Changes the name the game world shows over the player's head, on frames, plates, in the log and on the scoreboard ([ADR 0151](decisions/0151-display-names-titles-and-names-over-heads.md)). A handle name's rules (3–16 ASCII letters and digits starting with a letter, no blocked words), but not unique and with no number. Once a day; the first change and a change of letter case are free; the handle's own name is the default again. Answers `{"display_name"}`, or `{"error"}`: `invalid_name` or `blocked_name` (422), `no_handle` (409), `too_soon` with `rename_at` (429), `not_logged_in` (401). A player in a hub world is shown the new name there at once (`restyle`). |
| `GET /api/preferences[?have=<revision>]` | The account's settings profiles ([ADR 0205](decisions/0205-settings-profiles-on-the-account.md)): `{revision, preferences, age}`, the profiles as the JSON text the page saved and `age` in seconds since. Only `{revision}` when the page has that revision, `{"revision": 0}` when nothing is saved. `not_logged_in` (401), `rate_limited` (429; 20, then one per 2 s, reads and saves together). |
| `POST /api/preferences` `{"base", "preferences"}` | Saves the profiles (JSON text of one object, at most 256 KiB) over revision `base`, 0 for the first. Answers `{"revision"}`. 409 `changed` with the stored `{revision, preferences, age}` when another device saved since; nothing is overwritten. Also `invalid` (422), `too_large` (413), `not_logged_in` (401), `rate_limited` (429). |

How the cookies behave:
- Both are `HttpOnly; Secure; SameSite=Lax; Path=/`, signed with
  `ARENA_SESSION_KEY`, and the session lasts 30 days.
- A session counts only if its account still exists at the same generation.
  Logging out everywhere and deleting raise the generation or remove the
  row.
- A `POST`, and the queue WebSocket's handshake, use the session only with
  an allowed `Origin`, and never when the door runs with `--any-origin`.
- The queue signs the session's account and handle into the player's seat
  or spectator ticket. A player without a handle, and every guest, gets a
  temporary `Guest#NNNN` (not unique): `NNNN` is the hello's guest id
  modulo 9999, plus one, so a browser keeps its guest name across
  connections (and after an admin clears its account's name) and its
  launcher page shows it before connecting (`guestHandle` in
  `web/src/domain/matchmaking.ts`). Guest names carry no rights. Because
  the name lasts as long as the browser's guest id, others can loosely link
  one guest's sessions; it reveals about 13 of the id's 128 bits. Links from `POST /api/matches` carry
  neither. A new handle or a revoked account reaches open queue connections
  at once.
- **Handles.** The player picks the name: 3–16 ASCII letters and digits,
  starting with a letter. Names containing a reserved or blocked word (after
  undoing digit swaps such as `4dm1n`) are refused; operators extend the list
  with `ARENA_BLOCKED_NAMES`. The door picks a random free number, so
  `Name#1234` is unique, comparing names without case. The first pick is
  allowed at any time and starts a 7-day clock; a different name is allowed
  again when it runs out. Changing only the letter case keeps the number and
  the clock. Plain substring matching refuses some innocent names (for
  example `Badminton` contains `admin`); that trade-off is tested.
  `GET /api/auth/me` also returns `handle` and `rename_at`.
- Login routes are rate-limited per address. Account ids, codes and tokens
  are never logged.

## Admin tools

The admin role comes from deploy configuration (`ARENA_ADMIN_ACCOUNTS`) and
is checked by the door on every request; the page hiding a button is never
the gate (social-identity step 5, `door/admin.rs`). `GET /api/auth/me`
reports `admin`, and match tickets carry it for the tag shown beside the
handle.

| Request | Answer |
| --- | --- |
| `GET /api/admin/maps` | `{maps: [{id, name}]}`: maps saved by admins. |
| `GET /api/admin/maps/<id>.json` | The map file. |
| `PUT /api/admin/maps/<id>.json` | Validates the body with `arena_map` (as the editor and build do) and stores it: `{id, name}`, or 422 `{error: "invalid_map", problems}` / `invalid_id`. At most 256 KiB; ids are lowercase letters, digits and dashes. |
| `POST /api/admin/mute` `{"handle", "minutes"}` | Stops a logged-in player's chat for up to a week (`0` unmutes); 204, or 404 `no_such_player`. Mutes last until the door restarts. |
| `POST /api/admin/handles/clear` `{"handle"}` | Removes a player's handle (204, or 404 `no_such_player`); they pick again with no wait. |

Everyone else gets 401 `not_logged_in` or 403 `not_admin`. Writes need an
allowed `Origin`, and with `--any-origin` the tools are off (cookies never
act there). Maps live in `maps/` beside the account store, written through
a synced temporary file; matches still play the built-in colosseum. A
change to `ARENA_ADMIN_ACCOUNTS` applies to new tickets after the door
restarts; tickets already issued keep their tag until they expire (2 hours),
as a cleared handle stays shown in a match already running.

## Friends

Logged-in players with a handle can befriend each other (social-identity
step 4, `door/friends.rs`, `identity/friends.rs`). Players are addressed by
`Name#1234` only.

| Request | Answer |
| --- | --- |
| `GET /api/friends` | `{friends: [{handle, relation, presence}], blocked: [handle]}`. `relation` is `friend`, `incoming` or `outgoing`; friends also get `presence`: `offline`, `online`, `searching`, `in_lobby` or `in_match` (a match ticket in the last 21 minutes, until the world server reports the match ended; see Chat). |
| `POST /api/friends/<request\|accept\|decline\|remove\|block\|unblock>` `{"handle"}` | `request` answers `{"relation"}` (`outgoing`, or `friend` when they had asked you); the others answer 204. Errors are `{"error"}`: `no_such_player` (404; also when they blocked you), `yourself` (422), `bad_request` (422), `already_friends`, `already_asked`, `too_many` (50 waiting requests, or 200 friends on either side), `nothing_there`, `pick_a_name_first` (409), `not_logged_in` (401), `rate_limited` (429). |

Acting needs an allowed `Origin`. Rate limits are per account:
- requests: 10 at once, then one per 6 minutes;
- other actions: 30 at once, then one per 2 s;
- list reads: 10 at once, then one per 3 s.

A block is invisible to the blocked player:
- `request` to the blocker answers like an unknown handle.
- `accept`, `decline`, `remove` and `unblock` answer `nothing_there` for
  unknown handles too.
- `block` succeeds on unknown handles.
- Neither a block nor an unblock sends the other player `friends_changed`.

Every other change reaches both players' open queue connections. Deleting an
account deletes its friendships, requests and blocks. "Log out everywhere"
also stops that account's open connections from inviting or being shown as
it. A plain logout affects only the browser it came from: other open tabs
keep receiving invites until they close.

## Chat

Chat travels over the queue WebSocket, so the game page needs nothing
else (planning/issues/chat.md, `door/chat.rs`). The client sends only text
and a channel; the door names the sender (`from`, `admin`) and picks who
hears it:

| Channel | Who hears it |
| --- | --- |
| `public` | Everyone connected to the door who is not playing a live match. Logged-in players only. |
| `match` | The players of the sender's match. |
| `team` | The sender's team in that match; outside one, their custom lobby or else their party, except members now playing a match. |
| `spectator` | The spectators of the sender's match. Players never hear it, and a spectator can post (or whisper) nowhere else. |
| `whisper` | One friend, on every open tab of theirs not playing a live match (logged-in players only). |
| `hub` | Everyone in the sender's hub instance ([ADR 0056](decisions/0056-social-hub.md)). Logged-in players only. |

One rule keeps spectators from feeding players hidden information
(ghosting), even from a second tab or account: **a player in a live match
hears only `match` and `team`, and only players of that match post there.**

A player is "in a match" from the moment the door issued their ticket from
the queue or a custom lobby until the match ends, they search again, or 21
minutes pass. With `--world-status`, the door asks the world server
(`GET /matches/{id}`, 16 hexadecimal digits, on the private network) every
5 seconds about each match it seated; `{"state":"ended"}` clears that
match's players and spectators at once (`live` and an unknown match, 404,
keep them seated until the 21 minutes run out). The match ends 5 seconds
after its round result (plus the spectator delay when it has spectators).
A match closed by a server stop is never reported `ended`: it may start
again on the next process.

A match that finished also carries its result
([ADR 0088](decisions/0088-match-results-and-history.md)):
`{"state":"ended","result":{"match_id":…,"outcome":{"kind":"won","team":0},"ticks":…,"seats":[…]}}`,
where `outcome` is `won` (with the team), `draw` or `time_limit`, and each
seat has its ticket's `player` and `account`, `joined`, `connected` and its
scoreboard row (`score`). The body is signed with the ticket key under the
label `match-result`, hex in the `x-arena-signature` header. The door keeps
the result only when the signature verifies, the report is for the match
asked about, and its seats and accounts are the ones the door issued. It
then asks about the match until the result arrives (for up to 26 minutes
after issuing it), even after every player has disconnected.

`GET /api/matches/history` on the door returns the logged-in account's
last 50 results, newest first:
`{"matches":[{"id":"<16 hex>","kind":"queue"|"challenge"|"custom","mode":"1v1"|"2v2"|"3v3","outcome":"team_a"|"team_b"|"draw"|"time_limit","standing":"won"|"lost"|"draw","team":0|1,"seconds":…,"ended":<unix>,"players":[{"handle":"Name#1234"|null,"team":…,"me":…,"standing":…,"left":…,"damage_done":…,"damage_taken":…,"healing_done":…,"healing_received":…,"killing_blows":…}]}]}`.
It answers 401 (`not_logged_in`) to a guest, 429 (`rate_limited`) past 10
reads in a burst, and 404 when the door keeps no results. A ranked match
also has `"ranked":true` and, for a match that rated the account,
`"rating":{"before":…,"after":…,"played":…,"placed":…}` (shown points; 0
while placing).

`GET /api/ranked` returns the account's standing in each bracket this
season: `{"season":{"name":"Preseason","preseason":true},"brackets":[…]}`,
one standing per bracket as in `rated`, with the same answers to guests
and without results.

`GET /api/inventory` returns the account's progress and items (ADR 0090):
`{"level":{…},"experience":…,"wallet":{…},"items":[{"id","name","kind","rarity","spell","acquired"}],"catalogue_size":…,"odds":{"drop_percent","drop_win_percent","guaranteed_after","rarity_percent":{…},"epic_rise_percent","epic_at_most","epic_now_percent","legendary_of_epic"}}`,
with the same answers to guests, and 404 when the door keeps no economy. Since protocol 51 it also carries
`"title":{"equipped": "<item id>" | null}`, and each title in `items` its
`"position"`: `"prefix"` ("Arena Veteran Rook") or `"suffix"` ("Rook the
Steady") ([ADR 0151](decisions/0151-display-names-titles-and-names-over-heads.md)).
`POST /api/title` `{"id": "<item id>" | null}` wears one owned title, or none:
`200 {"equipped": …}`, `400 {"error":"not_an_owned_title"}` for an item that
is not a title the account owns (or `bad_request` for a malformed body),
`401` for guests, and the same origin check and rate limit as
`POST /api/glows`. The world shows a worn title over the player's head and
in their unit tooltip, never on unit frames. Players who joined by a lobby link have no `match`,
`team` or `spectator` channel.

Rules:
- Text is cleaned (control characters and line separators become spaces,
  zero-width and bidi-override characters are dropped, combining marks stop
  at three per character, the ends are trimmed) and holds 1–200
  characters. Queue messages may be 4 KiB, so 200 characters fit in any
  script.
- Words containing a blocked abuse word (the `[abuse]` list in
  `identity/blocked-names.txt` and `ARENA_BLOCKED_NAMES`) are masked with
  asterisks.
- Each connection may post 5 messages at once, then one a second; `public`
  also counts per account across its tabs. Chat leaves 8 slots of each
  player's outbox free, so a busy channel never pushes out a ticket or
  ready check.
- Unknown fields close the connection, so a client cannot claim a sender,
  tag or channel such as `system`, which is reserved for the server and the
  page.
- A player stops hearing someone they ignore (per connection, by account or
  guest id) or blocked (per account). An admin can mute an account; the
  mute holds on tabs that log out.

## Hub worlds through the door

Since [ADR 0057](decisions/0057-hub-on-the-world-server.md) the hub is a
world on the world server; the door only places players (`door/worlds.rs`):

| Direction | Message | Meaning |
| --- | --- | --- |
| client → door | `world_join {friend?}` | Enter a hub world beside a friend or party-mate (`Name#number`) when given. The look goes to the world server in `Hello`. |
| client → door | `world_leave {}` | Leave the hub world (the page closes its world connection). |
| door → client | `world {instance, server, ticket, expires}` | A place in hub world `instance` (16 hex digits): connect to `server` (the world server's `/play`) and send `Hello` with `ticket` (hex, a `Role::Hub` ticket) before `expires` (Unix seconds). Sent once the directory exchange after the placement has answered, so the world server already knows the newcomer's blocks. |
| door → client | `restyle {ticket}` | The player's display name, title or weapon glows changed while placed: a fresh `Role::Hub` ticket for the same world and player, which the page sends its world connection as `ClientMessage::Restyle` ([ADR 0151](decisions/0151-display-names-titles-and-names-over-heads.md)). |
| door → client | `hub_left {reason}` | Out of the hub world: `left` (asked, or the world server stopped showing them: their world connection ended, or they never connected within 20 s), or `match` when a seat or spectator ticket was issued. |

Placement follows the rules below (beside a followed friend, else a
party-mate's world, else the connection's last world, else the fullest with
room, else a new world), with 40 players a world; players the world still
holds (within their reconnect grace) count toward its room. Refusals are the
same codes, plus `hub_unavailable` while the world server is draining. The
door asks the directory once a second while anyone is placed (and at once
after a placement), sending the blocked pairs among players sharing a world;
the `hub` chat channel reaches the speaker's world (only placements the
world has confirmed listen). Tickets are released only by an answer; when
the world server does not answer, they wait and are refused
(`hub_unavailable`) after 20 s, and unconfirmed placements end then too. A
rename or logout takes the player out of their world (`hub_left
{reason: "renamed"}`) so the page asks again with the new name; one more
exchange after the last player leaves tells the world server. Each queue connection
keeps one ticket player id while it is open, so the page reconnecting to its
world takes its own place back.

## News

The launcher page's news (`door/news.rs`): plain text, never rendered as
HTML.

- `GET /api/news`: `{news: [{id, title, body, posted, author?}]}`, newest
  first, at most 50; public, `Cache-Control: no-store`.
- `POST /api/admin/news` `{title, body}`: admins only (the role is checked
  on every request, as for the other admin tools; an allowed `Origin` is
  required). Text is cleaned (control and bidi-override characters dropped,
  line breaks kept in the body, trimmed); titles hold 1–80 characters and
  bodies 1–2000. 201 with the item, 422 `{error: "invalid_news", problem}`
  (`empty_title`, `long_title`, `empty_body`, `long_body`), 400 `bad_request` for a body over
  16 KiB or not of this shape, 401/403 as for admin tools.
- `DELETE /api/admin/news/<id>` (16 hexadecimal digits): 204, or 404.
- Posts and deletes share the door's per-address limit for login routes.
- `news.json` items that fail these checks (a hand-edited file) are dropped
  when the door starts; a file that cannot be read is set aside
  (`news.json.unreadable-<time>`) and logged, never overwritten.
- Kept in `news.json` in the `--news-dir` directory, written atomically (in
  memory without one); the oldest beyond 50 go.

## Browser telemetry

The game page reports a few scrubbed facts to the front door's
`POST /api/telemetry` ([ADR 0054](decisions/0054-observability-logs-metrics-and-local-lgtm.md),
`web/src/domain/telemetry.ts`, `crates/arena-world/src/door/browser.rs`). Each
request is one JSON object tagged by `kind`, at most 2 KB, from an allowed
`Origin`, within a per-address rate limit. Unknown kinds or fields are refused
(422), and the door answers 204 with no body.

| `kind` | Fields besides `page` |
| --- | --- |
| `error`, `rejection`, `wasm_panic` | `message` |
| `webgl_context_lost` | none |
| `startup` | `first_state_ms`; once the arena is ready also `ready_ms`, `long_tasks`, `longest_task_ms`, `blocked_pct` (main-thread long tasks during loading; optional) |
| `match_summary` | `spectator`, `seconds`, `rtt_p95_ms`, `corrections`, `reconnects`, `hash_mismatches`, `underruns`, `tick_rate`, `frame_ms` |

Because unknown fields are refused, a door must be deployed before (or with)
a page that sends new fields: an older door answers 422 to the startup
report's loading figures (added 2026-12-14), and that report is lost.

`page` is the origin and path only. Both the page and the door remove URL
passwords (`//user:pass@`), any query or fragment, and any hex run of 16 or
more digits from text, so join tickets cannot travel. Both scrubbers are
tested against the shared cases in `tests/fixtures/scrub-cases.json`.

A page load sends at most 20 error reports, each distinct message once. It
also sends one summary per finished match, with a separate cap of 200. In
`match_summary`, `frame_ms` is the median of the engine's most recent frames
(up to 3600) when the match ends. A rejoin after the link has ended starts a
new summary.

Nothing is sent when the browser sends Do Not Track or Global Privacy
Control. `?telemetry=off` also turns reports off, and the choice is
remembered on that device until `?telemetry=on`.

## Match lifecycle

- **Waiting:** the rules do not advance until every seat has connected once
  and has said that it has loaded the map (`Loaded`), or 45 s after the match
  was made (`arena-world --load-seconds`, 0 never waits), so nobody acts before
  the others arrive or can see ([ADR 0201](decisions/0201-one-map-at-a-time.md)).
  A player who has joined and still loads then starts late, behind their own
  loading screen. Connected players receive
  snapshots at tick 0; their inputs are acknowledged but never act. A match
  that has not filled within 60 s ends with `MatchOver`.
- **Running:** each tick merges every seat's queued inputs, advances the
  rules once and sends each connected player a snapshot with only their own
  rejections. A reconnect with the same ticket replaces the older connection,
  which receives `Replaced` (so it does not take the seat back), and
  restarts its `seq`. A match that every
  player has left for 30 s ends.
- **Disconnects:** a disconnected player's fighter stands idle where it
  was, and every snapshot marks it `connected: false`. A disconnect is
  never a forfeit, and nothing else changes. The player can rejoin at any
  time while the match runs and the ticket is valid; the seat, health and
  position are kept, and `connected` turns back on for everyone.
- **Finished:** after the snapshot carrying the result and `scoreboard`, the
  match stays open for 5 s, then closes every seated player connection with `MatchOver`.
  The 5 s linger is intentionally kept short so server tasks and sockets free
  promptly while still giving lagging clients time to receive the final
  snapshot; the browser retains the scoreboard locally after the connection
  closes. Connecting to an ended match also yields `MatchOver`.
- **Spectating ([ADR 0050](decisions/0050-spectating-and-anti-ghosting-delay.md)):**
  a connection authenticated with `Role::Spectator` receives `Welcome { spectator: true, actor: 0, ... }`, never marks any seat joined, has all `ClientMessage::Input` frames strictly ignored, and receives zero private `ArenaEvent::Rejected` events. By default (`--spectator-delay-seconds 0`), live combat ticks deliver in real time and mid-match joins receive the live snapshot immediately; when a non-zero delay (`1..=60` s) is configured, waiting snapshots (`tick == 0`) deliver immediately while live combat ticks (`tick >= 1`) trail live play by that delay, mid-match joins never leak the live snapshot, and finished matches continue draining delayed frames (including final `result` and `scoreboard`) for up to `spectator_delay + linger` before closing spectators with `MatchOver`. Each snapshot is serialized once and fanned out zero-copy across up to `--max-spectators` (default **4**) spectators per match (excess distinct spectators get `MatchFull`; same spectator `player` id replaces the older connection with `Replaced`).
- **Overload:** a match whose tick runs late delays the next one rather than
  bursting missed ticks, so the rules never run faster than real time;
  `arena_tick_overruns_total` counts it.
- **Shutdown:** SIGTERM or Ctrl+C makes `/readyz` fail and refuses new
  matches. Running ones continue (players may rejoin) for up to
  `--drain-seconds`, then are closed with `ServerShutdown`. A second
  signal closes them at once. `--dev` defaults to no drain; without
  `--dev` the drain must be given.

Clients must show a disconnected fighter as disconnected (greyed unit
frame and nameplate labelled "Disconnected") and should rejoin by
themselves: see [client recovery](decisions/0044-authoritative-match-server.md#disconnects-and-recovery).

## Hub worlds and the instance directory

A `Role::Hub` ticket joins hub world `match_id` on the world server, which
starts it on the first such ticket and ends it after a minute with nobody in
it (a later ticket starts a fresh one). The player id in the ticket is the
front door's id for that person: a second connection with it takes the same
place back (the older one gets `Replaced`), and a player whose connection
drops keeps their place for 10 s. A full world (40 players) answers
`MatchFull`.

`POST /worlds/report` on the world server (private network only; Caddy
routes only `/play` there) is the instance directory. The door sends JSON
`{now_ms, blocks: [[player, player], ...], players?: [player, ...]}` with header `x-arena-signature`,
the hex HMAC-SHA256 under the ticket key of `"world-directory"`, a zero byte
and the body. `now_ms` must be within a minute of the server's clock and
above the last accepted request's (`401` and `409` otherwise). The answer is
`{draining, worlds: [{instance: "<16 hex>", players: [player ids], capacity: 40}]}`
(`draining`: the server is stopping, place nobody new there). The door sends
`max(now, last + 1)` so a corrected clock is never refused, and reports
before handing out a ticket whose holder has a new block. The server keeps
the last accepted lists and every new world starts with them. `players`, when
given, lists every player id the door has placed: nobody else may join a
world (`BadTicket`) or stay in one (closed with `MatchOver`), since a ticket
outlives the placement it was issued for (leaving the hub, taking a match,
a rename or logout, the door forgetting a placement).
Each player sees every other player in the world, however far away, and
every training enemy (there is no distance limit since 2026-11-29; a world's
player cap bounds the cost). The blocks apply at once: blocked players see each other's slots as vacant,
get `MemberLeft` for each other (and `Member` again when unblocked), never
see events about each other, and cannot aim spells at each other (a cast at
a hidden slot is refused as at an empty one, and anything already aimed
when the block arrives ends); each blocked view carries the hash of the
world as that player sees it (with every fighter concealed, [ADR 0109](decisions/0109-owner-only-kit-state.md)). Presence is not fully hidden: `next_id`, the
newcomer's slot and a training enemy's health falling without a `Hit` can
hint that someone unseen is there; identity, place and actions are hidden.

Every `Welcome` starts the member list afresh: the server sends the whole
list after it, so a page drops what it knew. A `Member` or `MemberLeft` the
connection's outbox cannot take closes it (they are not repeated, unlike
snapshots), and the reconnect brings the list again. A reconnect keeps the
first connection's handle; a look its `Hello` carries (the page's current
one) replaces the old look as a `SetLook` would (protocol 46), one it does
not carry keeps it. In a world, `connected` only means
something for player slots; training enemies are never "disconnected".
Hub tickets expire like match tickets (two hours); the page asks the door
for a new one to reconnect after that.

