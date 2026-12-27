# ADR 0199: The hub's ambience and footsteps

Date: 2026-12-24. **Status: accepted in principle at the user's request 2026-12-24; sounds heard and accepted by the user the same day, the hub itself still to be heard in the game.** The forge is the recording the user chose; the church is barely audible at their wish.

## Context

The user asked: "can we do ambient sounds in the hub? walking? wind? trees rustling?" Spells ([ADR 0135](0135-game-audio.md)) and the interface ([ADR 0197](0197-interface-sounds.md)) have sounds; the hub was silent. It is being rebuilt at the same time, so nothing here may depend on where things stand today.

## Decision

- **Wind** everywhere: a steady stereo bed, and over it gusts at random (5 to 16 s of calm, then a rise, a hold and a fall of random length and strength). Leaves sound mostly in a gust.
- **Loops at things:** maples, fires, the fountain, the waterfall, the forge and the church, each with its own falloff. Only the nearest few of a kind play, at most ten loops in all. Inside the church the wind drops.
- **Found by name.** An emitter lists the names the engine gives things (`Hub fountain water`, `Hub maple-tree`, the `fx-fire` nodes of any model), so it goes where the thing goes, and a thing that is not there is silent. The one place in coordinates is the waterfall's, whose mesh is laid out in the hub's own metres.
- **No audible repeat:** each loop is 16 to 29 s long, each of another length, and starts somewhere in the middle. A loop's end is crossed into its beginning, and its file carries 50 ms of itself at either end so the seam lies inside the encoding.
- **Steps** come from the gait's clip: a foot is heard as the clip's time passes the moment it comes down (measured on the kits' foot bones, in `[steps]`), and a landing when a jump ends. The clip's time runs on for characters whose bones are posed less often ([animation.toml](../../assets/data/animation.toml)), which the bones themselves would miss. Seven steps for stone and seven for dirt, never the same twice in a row; which areas of `assets/hub/town.json` are dirt is data.
- **Whose steps:** the player's own, and more softly those of the four nearest others, at most six at once. A body the viewer is not shown is not heard ([ADR 0112](0112-stealth.md)).
- **Hub only.** Hearing steps in an arena or practice would tell where a stealthed or hidden player is. That is a question of the rules, not of sound.
- **Numbers in data:** `assets/data/ambience.toml`. All files are equally loud, so a `level_db` there is the loudness in the game: the wind's bed is at -57, its gusts and the loops at -50 to -54 beside their source, own steps at -49. The quietest spells are at about -44.
- **The engine decides, the page plays,** as for spells, but on a bus of its own that passes by the spells' limiter: the hub never ducks a spell or an alert. `crates/arena-client/src/audio/ambience.rs` sends commands, `web/src/runtime/ambience.ts` keeps what should be playing and starts it once its sound is there.
- **Loading:** nothing is fetched until the hub has stood for a second. Then one bundle of 1.6 MB comes, and is decoded off the game's thread, one sound at a time, what should be heard first. Decoded it takes about 45 MB.
- **It fades** under a loading screen, on the launcher page, in a hidden tab (with the player's setting) and as the hub goes.
- **Settings → Sound → Ambience volume** (100%). At zero nothing is fetched.

### Addition, 2026-12-27: an arena's weather (result pending the user's review)

- **An arena map with a scene of its own** (`[arenas]` in ambience.toml) has rain and lapping water without end, far thunder every 50 to 130 s, and, in the Drowned Cathedral, one toll of the fallen bell every 60 s of the match. All of it is the same wherever one stands, so it tells nobody anything. The weather is quieter than any spell. The bell, at -47 dB, is as loud as the quietest cue of one's own: at -54 dB and every 90 s the user did not notice it (2026-12-27). For its first moment it can cover the quietest cue of another player (-50 dB).
- **The toll goes by the match's tick**, which the server sends, so everyone hears it at once and it falls together with the ring over the water. Thunder is each player's own.
- **Still no steps outside the hub,** in water neither.
- **One bundle, decoded by place:** the engine says which sounds belong where, and the page decodes a place's when the player is there. All of it fades as the map goes, a toll that is still ringing too.

## Consequences

- A new clip for a gait, or a new gait, needs its feet's times in `[steps]`.
- A renamed thing goes silent, not wrong: keep `names` up to date.
- `Hub chapel` and `Hub emberfall-forge` are the old hub's names and can go with it.

## Rejected

- **Foot bones' height as the trigger:** off-screen characters are posed twice a second.
- **Ambience through the spells' mixer:** its voices would compete with spells, and its limiter would pump the wind in a fight.
- **One long recording of a whole place:** it cannot follow the player or the layout.
