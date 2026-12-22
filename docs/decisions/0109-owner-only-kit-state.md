# ADR 0109: Frame room: owner-only kit state

Date: 2026-12-12. **Status: proposed (implemented on `auto/mech-summons`, slice 1.10a of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)).** Follows [ADR 0100](0100-area-shapes-caps-and-friendly-rules.md) (the 32 KiB frame), [ADR 0093](0093-one-spell-list.md) (cooldown lists), [ADR 0058](0058-cast-buffer.md) (the buffered cast), [ADR 0057](0057-hub-on-the-world-server.md) (per-player world views) and [ADR 0108](0108-resource-systems.md) (the last frame measurement).

## Context

Every snapshot carried every fighter's whole rule state, including each kit's cooldowns and the buffered cast. With the fixture kit of 74 abilities, the worst-case hub world snapshot (44 fighters, every one with its whole kit cooling down) was 30,503 bytes, or 32,291 counting two-byte spell indices, of the 32,768-byte `MAX_SERVER_FRAME`. That left 477 bytes. Slice 1.10b puts summoned units on the wire, so the frame needed room first.

Only a fighter's own player needs that fighter's cooldowns and held cast: the action bars, tooltips, cast feedback and local prediction all read the local player. We checked every reader of another unit's cooldowns:

- Web HUD (unit frames, nameplates, spectator HUD, action bars, spellbook): reads only the player's own spells (`spells`, `player.buffered` in the bridge JSON). No enemy trinket or Break Free tracker exists.
- `arena-client` `character_animation`: plays a fighter's cast clip when its **attack spell's** (`pulse`) cooldown starts. Instant casts send no event, so this cooldown edge is the only cue for another fighter's Pulse.
- Bots (`arena_headless::policy::decide`, used by `arena-bot`): read only their own fighter's cooldowns.
- Prediction (`Predictor::reconcile`, `reconcile_hub`): replays only the local actor's inputs, and already removes every buffered cast before replaying.

## Decision

- **Others get a concealed fighter.** `arena_protocol::conceal` (also `FighterState::conceal`) clears every cooldown except the attack spell's and removes the buffered cast. A seat or hub player gets its own fighter in full and every other fighter concealed. A spectator gets every fighter concealed: the spectator HUD has no action bars.
- **The attack spell's cooldown stays public.** It is the cast-clip cue above, at most one cooldown-list entry per fighter, and the only cooldown other clients get. The cue is global: `arena_sim::spells::ATTACK_SPELL` (`"pulse"`) for every class, not a per-class choice. A later option is a cast-started event for instant casts (an instant `CastCompleted`, or a new event), which would let the client animate any instant cast and drop this cooldown from the public subset too.
- **Deliberately public: `gcd_remaining`, `swing_remaining` and `lockouts`.** They stay on every fighter. The cast and interrupt events everyone already receives give them away: a cast starting or completing shows the GCD began, an `AutoAttack` hit shows the swing restarted, and `CastInterrupted` carries the lockout's school and length. Hiding them would save little and hide nothing.
- **One hash for everyone.** `Snapshot.hash` is now `shared_hash`: `Arena::hash_world` of the state with every fighter concealed. This is a pure refactor of `Arena::state_hash`, whose values are unchanged. The hash is the same for every recipient of a tick and comes from the sim state, not from one recipient's view. Each client can check it from what it was sent (`Snapshot::shared_hash`). The cross-seat comparison in `arena-bot` (`check_hash`, used by `server-smoke.sh`) still compares identical values across seats. The owner's kit cooldowns are outside the hash; reconciliation already treats them as the server's. A hub view that hides blocked players still hashes what that player sees, concealed.
- **Server paths.**
  - Matches: `EncodedSnapshotBody` encodes each fighter concealed once per tick. It also encodes in full any fighter that has more state for its owner. `encode_for_seat(viewer, …)` splices the seat's own fighter into its frame, so the per-tick encode-once cost stays.
  - `Session::snapshots` (the unencoded path) and `attach`, including a rejoin, send `Snapshot::view(Some(seat))`. Spectators, live or delayed, get `view(None)`.
  - Hub worlds: the world is captured and concealed once a tick (`World::capture`), and each player's view swaps in their own fighter in full, as the match path does. Deltas are computed per connection against the last view that connection was sent, so they stay lossless whoever's view it is (tested across a change of viewer, and to and from a spectator's view).
- **Decoding refuses more than one fighter in full.** A snapshot, or a delta's result, in which more than one fighter is not concealed is `Malformed`, so a server leak is caught. A fighter with no private state now looks concealed, which is still valid. In slice 1.10b, with summons on the wire, this rule becomes "only units one player owns": the recipient's fighter and its pets may be in full (see the comment at `valid_snapshot`).
- **Replays** record inputs and the sim, not snapshots, so they are unaffected. `arena-headless` and its state hashes are unchanged.
- **Versions:** `PROTOCOL_VERSION` 31 (Rust, `web/src/domain/network.ts` and both golden Hello frames). The byte layout is unchanged. `RULES_VERSION` stays 23: no rule changed.

## Frame budget

`the_largest_world_snapshot_fits_a_frame` now measures one player's view. That view has the player's own fixture kit of 74 abilities cooling down plus its buffered cast. Every other fighter keeps everything else the old worst case gave it (casts, 16 full shields, every DR kind, four areas, a move, locked schools, the longest tempo) and has its attack cooldown at the longest time. The snapshot also carries 256 events. The two-byte index allowance now counts seven cooldown gaps for the owner only, and one attack gap per fighter.

| | Bytes | With two-byte spell indices |
| --- | --- | --- |
| Before (protocol 30, every kit sent) | 30,503 | 32,291 |
| After (protocol 31, one recipient's view) | 19,065 | 20,597 |

That leaves 12,171 bytes of the 32,768-byte frame (13,703 without the two-byte allowance) for slice 1.10b's units and later per-fighter state. A kit's size now costs only its owner's frame.

## Consequences

- Other players cannot see an enemy's cooldowns or queued spell over the wire, which removes an information leak a modified client could read.
- A future HUD element that shows another unit's cooldown (for example, Break Free tracking on enemy frames) must add that spell to the public subset and record it here.
- The client's `hash_mismatches` check now uses the shared hash. A mismatch still means the client's rebuild of what it was sent diverged.
- `Snapshot::capture` still returns the full state for tests and offline tools. Anything sent over the wire goes through `Snapshot::view`.

## Alternatives considered

- **A per-fighter private digest in the snapshot**, so clients could check the full `state_hash`. It costs 8 bytes per fighter and verifies nothing a client can act on.
- **A larger frame.** It only defers the problem and grows every hub frame with every kit.
- **Sending others' cooldowns as deltas only.** A keyframe would still carry every kit.

## Note, 2026-12-13 ([ADR 0125](0125-attack-input-per-class.md))

- `ATTACK_SPELL` is gone: the attack input is per class. The public cooldown above is still Pulse's, now read as the default class's basic spell (`SpellId::attack()`), for every class; a per-class cue stays the later option named above.

## Note, 2026-12-17 (the page's spells: the player's kit only)

- The bridge JSON's `spells` held every spell in the data (about 400 with the nine class kits and the test kits), each with a status from a full cast check, on every drawn frame. A profile of the user's hub at about 72 FPS put that at about 0.8 ms of each 13.9 ms frame, before the page parsed and validated it.
- The engine now publishes only the player's own kit, and works those entries out again only when the sim state, the target or the tick rate changes (`SpellsJson` in `arena-client`), not every frame. The page reads a spell left out as "Not in your kit"; it validates the entries it is sent and ignores keys it does not know.
- These statuses remain display predictions: the server judges every real cast.
