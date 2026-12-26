# ADR 0205: Settings profiles on the account

Date: 2026-12-26. **Status: accepted in principle at the user's request 2026-12-26; result pending the user's review.**

## Context

Profiles (keys, bars, layout, interface settings, rites) lived in one browser's `localStorage`. On another computer, in another browser or after clearing site data a logged-in player started from the defaults.

## Decision

- **The browser's copy stays the one the game reads.** The game starts at once, and guests keep saving as before. `web/src/runtime/preference-sync.ts` keeps the account's copy in step while logged in.
- **One row per account** in the accounts database (`preferences`, migration 3): the page's JSON text, a revision and the time. It goes with the account when that is deleted. The door checks who, how large and that it is one JSON object, and reads no further; the page checks what it gets like an imported file (`parsePreferences`). Nothing in it has a say in the game's rules.
- **A save names the revision it was changed from.** If another device saved since, the door refuses it and answers with that save (`GET` and `POST /api/preferences`, docs/PROTOCOL.md).
- **The newer copy wins, the older is kept** as an extra profile, "Name (older)", for each profile that differs. Newer goes by time since the change on each side, so no clock is compared with another. If that makes more than 8 profiles nothing is merged or sent, and Settings says to delete some.
- **First login:** an account without profiles takes the browser's. An account with some wins over a browser new to it; a default profile nobody touched leaves no copy.
- **Several accounts in one browser are not mixed.** What one left unsaved waits in the browser until it logs in again.
- Changes go out together 2 seconds after the last, and when the page is hidden. Another device's are brought in at login and each time the page is come back to.
- **Graphics, sound, appearance, bags and stat builds stay in the browser.**

## Consequences

- A profile deleted on one device while another had unsaved changes comes back in the merge.
- Two pages open side by side do not follow each other live.
- An older door has no such route: the page then says the profiles are saved in this browser.
- The privacy notice names the profiles.

## Rejected

- Only the server's copy: guests could not save, and a door away would lose settings.
- The last save always wins: silently loses a layout.
