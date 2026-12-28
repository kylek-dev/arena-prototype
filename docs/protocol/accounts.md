# Match protocol: accounts, admin tools and friends

## Accounts

Login is optional and handled by the front door
([ADR 0055](../decisions/0055-accounts-oauth-login-in-arena-door.md),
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
| `POST /api/auth/display_name` `{"name"}` | Changes the name the game world shows over the player's head, on frames, plates, in the log and on the scoreboard ([ADR 0151](../decisions/0151-display-names-titles-and-names-over-heads.md)). A handle name's rules (3–16 ASCII letters and digits starting with a letter, no blocked words), but not unique and with no number. Once a day; the first change and a change of letter case are free; the handle's own name is the default again. Answers `{"display_name"}`, or `{"error"}`: `invalid_name` or `blocked_name` (422), `no_handle` (409), `too_soon` with `rename_at` (429), `not_logged_in` (401). A player in a hub world is shown the new name there at once (`restyle`). |
| `GET /api/preferences[?have=<revision>]` | The account's settings profiles ([ADR 0205](../decisions/0205-settings-profiles-on-the-account.md)): `{revision, preferences, age}`, the profiles as the JSON text the page saved and `age` in seconds since. Only `{revision}` when the page has that revision, `{"revision": 0}` when nothing is saved. `not_logged_in` (401), `rate_limited` (429; 20, then one per 2 s, reads and saves together). |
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
