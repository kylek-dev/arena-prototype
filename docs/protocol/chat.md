# Match protocol: chat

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
| `hub` | Everyone in the sender's hub instance ([ADR 0056](../decisions/0056-social-hub.md)). Logged-in players only. |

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
([ADR 0088](../decisions/0088-match-results-and-history.md)):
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
Steady") ([ADR 0151](../decisions/0151-display-names-titles-and-names-over-heads.md)).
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
