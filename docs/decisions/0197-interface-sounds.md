# ADR 0197: Interface sounds

Date: 2026-12-24. **Status: accepted in principle at the user's request 2026-12-24; result pending the user's review.** The user has heard the first set ([amended](#amended-2026-12-24-cues-are-music)); the nine sounds made again after it were chosen by measurement and are not yet heard.

## Context

The user asked for interface sounds from ElevenLabs, at most 3,000 credits, with settings of their own. Spells have sounds ([ADR 0135](0135-game-audio.md)); the interface was silent. The user has turned down harsh, loud and clanging takes and mostly picks the airy version.

## Decision

- **23 events, 22 files.** The typed list is `UI_SOUNDS` in `web/src/domain/ui-sounds.ts`:
  - *Touch:* `press`, `confirm` (the lit button), `toggle` (checkbox, choice, dropdown), `tab`, `slider` (the toggle's file, faster and under half as loud), `page`, `pick_up`, `put_down`. Each tells that the click arrived.
  - *Windows:* `window_open`, `window_close`.
  - *Results:* `equip`, `forge`, `denied`. They come after the server's answer, so they mean something the click does not.
  - *Alerts:* `queue_joined`, `match_found`, `countdown` (the last five seconds), `invite`, `whisper`. The player may be looking elsewhere.
  - *Rewards:* `reward`, `level_up`, `item_rare`, `item_epic`, `item_legendary`. Only the best thing in a match's pay is heard.
- **Silent on purpose:** hovering; disabled controls; a tab or choice already made; action slots; refused casts (they come many times a minute in a fight, and the text says why); public chat; common and uncommon drops, which are part of `reward`; a rating change; cancelling one's own search.
- **Character** of touches, windows and results: leather, parchment, felt, stone and hide drums, as dry recordings. No bell, chime, beep or clang.
- **One action, one sound.** What is asked for within one click or key is collected, and only the highest `priority` plays. Each event has a shortest interval, and at most four sound at once unless a more important one comes.
- **Hooked in centrally.** `ui-sound-controls.ts` listens to the page: any button, tab, checkbox, dropdown or slider sounds without code. The window kinds in `web/src/ui/` sound as they open and close. `ui-sound-events.ts` watches the stores. `data-ui-sound="…"` on an element names another sound, or `none`; `playUi("forge")` plays one from anywhere.
- **The page plays them, not the engine.** They are part of the HUD, are needed on the launcher page, and changing them needs no engine build. They share the spells' AudioContext but not their limiter, so a fight never ducks them. Their bundle is separate (about 550 KB) and loads after the first click, never under a loading screen; no sound starts under one either.
- **Numbers in data:** `assets/data/ui-sounds.json`. `scripts/audio/ui_sounds.py` makes the files and writes their lengths and gains. Files stay private as in ADR 0135; without them the interface is silent.
- **Settings → Sound:** interface volume (100%; 0 is off, since [ADR 0198](0198-interface-text.md) removed the separate checkbox), kept with the others on the device. Master volume, mute and mute in the background rule them too. Moving the slider plays a press at the new level.

## Consequences

- A match found is heard while the tab is in the background, whatever "Mute while the tab is in the background" says (the user, 2026-12-24); every other sound keeps to it. Mute and the volumes still silence it.
- A window not built on `web/src/ui/` needs `useWindowSound()`, or its store named in `ui-sound-events.ts` (the custom lobby, the scoreboard and the close-up are).
- During the first load the interface is silent.

## Alternatives considered

- **Through the engine's mixer** (`sounds.toml`): needs an engine build for each change, and nothing before the engine runs.
- **A call in every feature:** new windows would be silent until someone remembered.
- **A second AudioContext:** a second output stream for nothing.

## Amended 2026-12-24: cues are music

The user listened: the touches and results stay; `window_open` is take 3. They turned down the alerts and rewards: match found is "not drums, needs to sound more heroic", joining the queue "needs to be more heroic/epic", an invite is "not knocking"; whisper, level up and all items were bad.

- **Two styles.** What the hand does stays dry foley. What the game announces (`queue_joined`, `match_found`, `invite`, `whisper`, `level_up`, `reward` and the items) is a short orchestral cue: horns, low brass, strings, wordless choir and dark shimmer in a warm hall. No drums, knocks, clangs or bright chimes.
- **Two families.** Queue, match found, invite and level up are rising horn calls. Reward, rare, epic and legendary come from one idea, a rising harp figure in dark shimmer, that gains strings, then choir, then full horns.
- Cues are stereo and keep their tails. They sit a little above the touches; match found is under the legendary item.

**2026-12-24, the user's picks:** window open 3, queue joined 11, match found 11, invite 11, whisper 11, reward, level up and the items 13 (take numbers). The other takes stay in the private takes folder for later use, at the user's request.
