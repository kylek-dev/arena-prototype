# Match protocol: tickets, queues, parties and match lifecycle

## Join tickets

A ticket is the postcard encoding of
`{match_id, player, role, team_size, expires, settings, account, handle, admin, classes, stats, cosmetics}`
(`account` is the logged-in player's account id, or none for guests and lobby
links; `handle` is the `Name#1234` to show: the account's own, or a
temporary `Guest#NNNN` from the queue, and none for lobby links; `admin`
marks an account holding the admin role and is never set without one;
`role` is `Player { seat }`, `Spectator` or `Hub` (a place in hub world `match_id`, with `team_size` 0 and no settings; the world server picks the slot, [ADR 0057](../decisions/0057-hub-on-the-world-server.md)), so player, spectator and hub credentials are never interchangeable; `expires` in Unix
seconds; optional versioned `MatchSettings { version: 1, map, round_seconds, allow_spectators }`
for private custom matches; `classes` is every seat's class as six
`Class::ALL` index bytes in seat order, the same in every ticket of the
match since whichever arrives first starts it: the issuer decides each
seat's class, only classes the combat data marks playable, and seats past
the match's and hub tickets hold the default `test` class,
[ADR 0095](../decisions/0095-classes-and-per-player-kits.md); `stats` is every
seat's build the same way, three bytes a seat, no points past the match's
seats and in hub tickets, a build over the budget never decoding,
[ADR 0168](../decisions/0168-stat-points.md); `cosmetics` is what others see of
the holder, [ADR 0151](../decisions/0151-display-names-titles-and-names-over-heads.md)) followed by a 32-byte HMAC-SHA256 tag over those
bytes, under a key shared by whatever issues tickets and the world servers
(`ARENA_TICKET_KEY`). The signature is checked in constant time before the
claims are parsed. Tickets are about 90 bytes without
an account or cosmetics, at most 948, and valid for two hours,
which covers the match, so a client reconnects with the same ticket. Browsers
treat tickets as opaque bytes.

**A match starts with its first ticket** ([ADR 0045](../decisions/0045-front-door-and-playtest-deployment.md)).
A world server that receives a valid ticket for a match it does not host
starts it, sized by `team_size` (and applying validated `settings` when
present, such as the custom round time limit and spectator opt-in), so whatever holds the key
creates matches without calling the server. Claims for a team size outside
1–3, a seat outside the match, a spectator ticket when `allow_spectators` is false, invalid custom settings, a seat class that is unknown or not playable, or a build over the budget get `BadTicket` and
start nothing. A match that has ended stays ended while its tickets are valid
(`MatchOver`), as long as the process runs. A draining server answers the
first ticket of a new match with `ServerShutdown`.

Accounts are optional (see [Accounts](accounts.md#accounts)). The front door (`arena-door`, `POST /api/matches`
and the `/lobby/` page) issues one join link per seat, with the ticket in
the URL fragment. With `--dev`, `POST /dev/match?team_size=1|2|3&spectators=0..N&classes=ID,ID,...&stats=S:C:D,...` on the
world server (`classes`: each seat's class by data id in seat order, an
empty or missing entry being the default `test` class, `test_melee` the
melee test fixture of [ADR 0099](../decisions/0099-melee-auto-attacks.md); an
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
messages ([ADR 0046](../decisions/0046-queues-parties-and-home-screen.md)),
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
| `{"type":"queue","mode":"1v1"\|"2v2"\|"3v3"}` | Leader only. 1v1 takes one player; 2v2 and 3v3 take players alone or parties up to the team size ([ADR 0047](../decisions/0047-accepting-matches-and-queue-status.md)). `ranked_1v1`, `ranked_2v2` and `ranked_3v3` are the ranked queues ([ADR 0089](../decisions/0089-ranked-ratings-tiers-and-queues.md)): every member must be logged in, and the door matches by rating. The queue's id comes back in `party`'s `queue`, and in `queued`, `ready_check` and `requeued`'s `mode`; `match`'s `mode` is the size. |
| `{"type":"set_class","class":"plaguedoctor"}` | The class (a data id from `assets/data/classes/`) this player plays in its next matches ([ADR 0097](../decisions/0097-class-choice.md)), signed into its seat tickets ([ADR 0095](../decisions/0095-classes-and-per-player-kits.md)); kept for the connection, so a party member's choice counts when the leader queues. `queue`, `create_lobby`, `join_lobby`, `challenge` and `answer_challenge` take the same optional `"class"` field, set before the request runs. Refused `unknown_class` (no class has that id), `class_unavailable` (its kit is not built yet, `playable = false`, or it is a test fixture, `fixture = true`, which only `/dev/match` seats, [ADR 0099](../decisions/0099-melee-auto-attacks.md)) or `class_custom_only` (a class kept for custom matches, `custom_only = true`: the test class; `set_class`, `create_lobby` and `join_lobby` may name it, `queue`, `challenge` and `answer_challenge` may not, and a queue or a challenge sent or accepted while holding it is refused too, a queue whose other party member holds it `party_class_custom_only`; [ADR 0095](../decisions/0095-classes-and-per-player-kits.md) amendment); a refused request changes nothing. No answer on success. Without any choice a seat plays the player default, the Gladiator (proposed); a queue or challenge match never plays a custom-only class. |
| `{"type":"set_stats","stats":{"cast_speed":10,"crit":10,"defense":10,"ruin":0}}` | The build (stat points, [ADR 0168](../decisions/0168-stat-points.md)) this player's next matches are played with, signed into the tickets when a match forms; kept for the connection like the class. `queue`, `create_lobby`, `join_lobby`, `challenge` and `answer_challenge` take the same optional `"stats"`, set before the request runs. A negative number or a build over the budget is refused `invalid_stats` and the request then changes nothing, its `class` included; a missing, extra or fractional field is an unreadable message. No answer on success. Without any choice a seat has the default build (10/10/10), bots included. |
| `{"type":"cancel"}` | Any member stops the party's search. |
| `{"type":"chat","channel":"public"\|"match"\|"team"\|"spectator","text"}` | Chat (see [Chat](chat.md#chat)). Refused `rate_limited`, `too_long`, `empty`, `no_such_channel`, `log_in` (guests in `public`), `muted`, `no_name`, `not_in_match`, `not_spectating` or `spectators_only`. |
| `{"type":"whisper","to":"Name#1234","text"}` | Chat to a friend. Refused like `chat`, or `not_logged_in`, `no_such_friend`, `offline`, `in_match` (they are playing). |
| `{"type":"ignore"\|"unignore","handle":"Name#1234"}` | Stop or resume hearing whoever is connected as that handle, on this connection (up to 200; refused `no_such_player`, `too_many`). The ignore follows the account or guest, not the name. |
| `{"type":"invite","handle":"Name#1234"}` | Logged-in players: invite a friend to this player's custom lobby, else party (a player on their own gets a party first). Refused `not_logged_in`, `no_such_friend` (no such handle and not a friend look alike), `offline`, `rate_limited` (5 at once, then one per 6 s per account), or as joining would be. |
| `{"type":"challenge","handle":"Name#1234"}` | Challenge the one player with that handle in this player's hub world to a 1v1 ([ADR 0060](../decisions/0060-hub-challenges.md)); guests too. Refused `not_in_hub`, `rate_limited` (one attempt per 2 s), `no_such_player` (nobody, oneself, a name two players there share, or a player either side blocked), `party_busy` (searching or in a ready check), `in_lobby` or `challenge_busy` (they hold 3 already, or one from another player of the same name). One open challenge each: a new one withdraws the old. |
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
| `rewarded` `{match_id, experience, before, after, marks, glory, materials, first_win, streak, glory_capped, wallet, drop}` | A rewarded match paid this account ([ADR 0090](../decisions/0090-rewards-and-loot.md)), once. `before` and `after` are levels `{level, into, needed}`; `wallet` is `{marks, glory, materials, glory_this_week, glory_cap}` after it; `drop` is `null` or `{id, name, kind, rarity, spell, duplicate}` (`kind`: `dye`, `banner`, `title` or `spell_look`; `rarity`: `common` … `legendary`; `spell` only on a spell look; a `duplicate` was salvaged into `materials`). |
| `error` `{code, message}` | Then the door closes: `bad_request`, `rate_limited`, `replaced` or `shutdown`. |

## Match lifecycle

- **Waiting:** the rules do not advance until every seat has connected once
  and has said that it has loaded the map (`Loaded`), or 45 s after the match
  was made (`arena-world --load-seconds`, 0 never waits), so nobody acts before
  the others arrive or can see ([ADR 0201](../decisions/0201-one-map-at-a-time.md)).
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
- **Spectating ([ADR 0050](../decisions/0050-spectating-and-anti-ghosting-delay.md)):**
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
themselves: see [client recovery](../decisions/0044-authoritative-match-server.md#disconnects-and-recovery).
