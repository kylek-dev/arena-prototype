# ADR 0135: Game audio, spell sounds first

Date: 2026-12-18. **Status: accepted for implementation**, as the user's request for spell sounds; the user listened to the first three spells in the game and accepted their sounds, timing and level the same day. Amended the same day with the moments of what lasts, opens and goes through (below). The user has since picked the sounds of the other twenty Riftcaller spells too, so the whole class sounds.

## Context

The game has been silent. The user approved generated sounds for Sundering Lance and wants to hear that one spell properly in a real match, on a system the other spells join with data alone. Four things bound the design: a sound must never tell a player what it may not see ([ADR 0112](0112-stealth.md)); loading must not disturb the user's machine again ([ADR 0039](0039-render-warmup-behind-loading-screen.md)); a native client is planned; and the sounds' terms forbid offering them as separate audio files, while this repository is public.

## Decision

### The sounds are private

- **No sound file, encoded copy or bundle is ever committed or put in a CI artifact.** They live in a private folder beside the repository: `$PITBORN_PRIVATE_ASSETS`, by default `../pitborn-assets` (so one folder serves every worktree), game-ready under `audio/` as `<spell>/<name>.ogg`. Git ignores the audio extensions, and a unit test fails if one is ever tracked.
- `scripts/audio/recipes.toml` says how each is made from its take and `scripts/audio/prepare_sounds.py` (by hand, not part of a build) makes it, refusing to write inside a Git checkout. `assets/README.md` records where they came from, with hashes.
- `scripts/build-web.sh` runs `scripts/audio/pack_sounds.py`: the sounds that `assets/data/sounds.toml` names go end to end into one file, `assets/audio/sounds-<hash>.bin`, cut up by `assets/audio/index.json`. Without the folder, and always on a CI runner (its build is uploaded as an artifact), it says so in one line and writes an index that names no bundle. The game then runs silently, without an error.
- **A build made with the folder contains the sounds.** Deploying one serves them as part of the game, which is what the terms allow; sharing its `dist/` as a download is not.
- The format is Ogg Vorbis: its timing is exact to the sample, where MP3 adds silence at the start. Safari before 18.4 cannot decode it and stays silent.

### What plays is data, decided apart from the browser

- **`assets/data/sounds.toml`** holds every number: the cues of each ability (charge, release, flight, hit, aftermath, and those [below](#what-lasts-opens-and-goes-through)), their layers and variations, distances, priorities, voice limits, fades, the mix and the limiter. It is read and range-checked as the client starts, and a wrong entry is refused by name. It is presentation only, outside the hashed combat data. A spell joins by adding a block there and its files to the private folder.
- **`crates/arena-client/src/audio/mixer.rs`** takes what the player is shown this frame and returns commands: start, move, stop, silence. It knows nothing of a browser. `audio.rs` fills the frame from the visuals and hands the commands on as numbers in one reused buffer.
- **`web/src/runtime/audio.ts`** carries them out with the Web Audio API, which mixes on the browser's own thread, so a slow frame cannot make it crackle. `bevy_audio` was not used: its browser output is fed from the game's thread. A native client would carry out the same commands with a library of its own.

### When

- Sounds start from the moments the visuals draw (`spell_vfx`): the release as the cast completes, the hit **as the projectile is seen to land**, not when the server says so. Damage over time is not a hit; each fall of a lasting area (Ashfall Breach's, every second) is.
- **A charge ends with its cast.** Its sounds are as long as the usual cast; a shorter one (haste) joins partway, and when a pushback moves the end by more than 160 ms it crosses over to the right place in 90 ms. Its speed, and so its pitch, never changes. An interrupt, a cancel, a death or the caster vanishing fades it in about a tenth of a second.
- A new round, another match, the hub or a loading screen silences what was playing. What happened while the tab was away is not played in a burst on return.

### What lasts, opens and goes through

- **An aura** is heard as it is laid (`aura_start`) and as it is gone (`aura_end`), **a ground area** as it opens and ends (`ground_open`, `ground_end`), from the same comparison of one frame's state with the last that draws their endings ([ADR 0132](0132-cinematic-spell-vfx.md), `spell_vfx/edges.rs`), whether or not the look draws one. So the same things are silent: an aura or area started over, a death, a round starting or the gates opening, another world, a reconnect, a new unit in the slot, the tab returning.
- **Nothing sounds for as long as an aura or an area lasts.** A dozen quiet loops would be a constant drone in a 3v3, and tell nothing that its start and end do not. An opening's sound may run on for a few seconds (Ashfall Breach's 4 s), and stops if the area goes first.
- **A teleport or swap** is heard where the unit was (`leave`) and where it came out (`arrive`).
- **An anchor** (a Tear, [ADR 0136](0136-the-tear.md)) has sounds of its kind as it opens and shuts (`[anchors.tear]`), the same whichever spell opened or used it, and those of the spell it flares for (`flare`, `crush`: Seam Collapse). Why one shut is not told apart, as it is not drawn apart. Its moments pass the same test as the edges above (`Edges::continues`), so a new round does not shut every Tear of the last one.
- A cue for a moment its ability can never have (an aura's end of a spell that lays none) is refused by name as the client starts.

### Where

- **Loudness falls with the distance from the player** (what the camera looks at), **left and right follow the camera's view.** Measured from the camera, zooming out would make your own spells quieter; panned by the way the character faces, a sound would come from another side than where it is seen.
- Your own spells, and those aimed at or striking you, are more present: everyone else's are at 0.7 of their level.
- At most 32 sounds play at once, and each cue has a limit of its own. The least important goes first, then the quietest, then the oldest; what is aimed at you ranks above your own, and that above the rest.
- A limiter that a single spell never reaches holds back many at once, followed by the soft curve the approved mixes were made with.

### Fairness

The mixer gets a place only for units the viewer is shown, by the same test the visuals use. A unit hidden from it (ADR 0112) has none: nothing of it starts, what was playing of it stops within 60 ms, even if its cast or a blow on it reached this client. Where a hidden caster's blow lands on someone visible, it is heard there, as it is drawn there, from no one. A ground area or an anchor of a hidden owner is drawn for everyone, so it is heard by everyone, at its place and as no one's: it plays at the level of someone else's spell, and its sound does not stop as its owner hides, which would tell of it. An aura that a unit carries out of hiding did not start then. Tests cover this in the mixer and through the real event path.

### Settings and loading

- **Settings → Sound:** master volume (80%), effects volume (100%), mute, and mute while the tab is in the background (on). Kept on the device like the graphics settings. **M** toggles the same mute, in the hub, in a match and while spectating, and is rebindable; a saved profile that already uses M keeps it, and the mute key is then unbound.
- Browsers allow no sound before the player touches the page. Nothing is asked: it starts with the first click or key.
- The bundle is fetched once the game has been in play for 1.5 s without a loading screen, then decoded one sound at a time with a pause between, and waits whenever a loading screen is up. A download that fails for a reason that may pass (no connection, a server error) is tried again after 15 s. While muted from the start, nothing is loaded.

## Consequences

- The first second or two in the hub can be silent.
- An enemy's charge tells a player that it is the target by being a little louder. The client already receives whom a cast is aimed at, and the user asked for this presence; it is worth knowing in a competitive game.
- Sounds pass through pillars: a shown unit behind one is heard.
- Keyed by ability, not by look: a cosmetic look cannot change its sound yet.
- CI builds are always silent, so nothing there can hear a wrong sound.

## Alternatives considered

- **`bevy_audio`.** No fades, curve or limiter of its own in the browser, decoding and mixing on the game's thread, and a new engine feature in both builds.
- **Changing a charge's speed to fit the cast.** It changes its pitch, so haste would sound like another spell.
- **One request per sound.** Every file would sit at its own address, closer to offering them separately, and the requests add up with every spell.
- **Committing the sounds encrypted or encoded.** Still a public copy.

## Amended 2026-12-18: a class's sounds in one tool

The Riftcaller's sounds were made with scripts outside the repository, and the user chose every take by ear. They asked for the process as a skill, to run the next class without them picking. `scripts/audio/spell_sounds.py` now does it from a plan a class (`scripts/audio/plans/`): it generates within a credit budget the user sets, measures, chooses, lays the choice under the spell's film and enters it in the game. `.claude/skills/spell-sounds/` says how.

- **The choice is a measurement, not an ear.** `scripts/audio/taste.json` holds ten numbers for each of the 168 takes the user judged, with the verdicts and no audio. On spells the fit had not seen, a picked take outscores a rejected one 85 times in 100, but of three versions it names the user's own 12 times in 22 (guessing: 7). What helps more is the prompt: all nine rounds in the magical style had a version the user took, against thirteen of twenty-two that named materials.
- **So a chosen sound is marked** "chosen by measurement, not yet heard by the user" in `recipes.toml` and `sounds.toml` until they have judged it, and their pick always overrules.
- Only prompts, measurements and recipes are in the repository; takes and game files stay private as before.
- **One press is heard once** (2026-12-18): a mirror's repeated blow (ADR 0111) and an aura that another ability of the same cast lays or renews are drawn, not heard (`audio::once`).
- **What small speakers drop is a fault** (the Nightblade, the first class made this way): the score liked the lowest hums best, and gave it one almost everywhere, with nearly nothing above the bass. A take whose middle band lies more than 42 dB under the rest (`THIN`; the lowest the user ever picked is at 45) is now turned away as `thin`. `choose --by agent` marks a pick made so that a class does not sound all alike.

## Amended 2026-12-18: weapons are heard connecting

The user asked for "sounds for the weapon connecting for auto attacks". `sounds.toml` takes `[swings.<class>.hit]` for a class with a weapon, and the client plays it at the struck unit as a swing lands (`Moment::Struck`): not when it is parried or met by an immunity, and never at a unit the viewer is not shown. It comes every second, so it sits under the spells (`small`, a little quieter) and two or three variations take turns, made equally loud by their recipes (`level`). In a plan the part is `[swing.hit]`, its three versions being variations of one sound. **A weapon hit is realistic, not magical** (the user, 2026-12-18): the first ones, two soft padded thuds in the spells' style, were "not real enough, since this is a physical dagger hitting other physical materials". `spell_sounds.py` asks for `[swing.hit]` as a close, dry recording (`REAL`), and the taste score, learned from spells, does not judge it; the faults still do. The Nightblade's daggers have the stab the user picked of four kinds (three takes in turn; 138 credits in all); the Gladiator, the Sunwarden and summons' claws have none yet.

## Amended 2026-12-19: the Sundering Lance's style, and blades for blades

The user asked for every spell sound again except the dagger's hit and the Sundering Lance, and chose the first three by ear.

- **Magic keeps a real layer.** Repulse Seam is a deep blast in the lance's style with a quiet layer of real cracking under it. This replaces "magic, never material" for spells made from now on.
- **A physical ability sounds physical.** Magical versions of Hollow Rend and Twinfang Cut were turned down: "the physical nightblade abilities need to be more physical sounding". Hollow Rend is one big slash; Twinfang Cut is two short steel cuts over the dagger's own hits, and 4 dB louder than the sound it replaces, also the user's choice.
- **`blend` in `recipes.toml`** lays several takes over each other as one sound, strike on strike, so that a blend the user approved is one file in the game, with one gain, and its parts cannot drift apart.

## Amended 2026-12-20: every interrupt is known by one sound

The user: "all interrupts should have a common sound when they are cast as well as this" (the ability's own). `sounds.toml` takes `[interrupts.release]`, and the client plays it at the caster beside the ability's own cues, for any ability with an interrupt effect, whatever its class. It belongs to the cast, not to its success: an interrupt thrown at nothing is heard too, as its cooldown is spent all the same. Nothing is listed by name, so a new class's interrupt has it from the start. As everything else, it is never heard of a unit the viewer is not shown.

## Amended 2026-12-28: every parry is known by one sound

The user wanted a parry to have its own short sound, "real steel on steel". `sounds.toml` takes `[parries.hit]`, and the client plays it at the one who parried as the turned blow is seen to arrive, for any ability with a `Parry` effect, by whatever name. The attacker, the parrier and everyone near hear it; nobody hears it of a parrier they are not shown. The turned swing itself stays silent, as before. Three sounds take turns, layered only from the licensed recordings below: full strength within 2 ms, over in a quarter of a second. Their choice awaits the user's ear.

## Amended 2026-12-20: weapon hits from licensed recordings

Generated weapon hits never satisfied: "i don't like the auto attack sounds", in the style of the user's references, and measured, they rose to full strength in 35 to 47 ms where a recorded blade bites in 2. The user downloaded the Sonniss #GameAudioGDC 2026 bundle and asked for "our own unique variants" made from it.

- **Recordings, layered, not generated.** The Nightblade's dagger hit is now six slices in turn, each a thick blade hiss that swells over 50 to 70 ms with a thick middle under it and, in some, a low thump or boom; no blood ("too wet", four times). The recipe was measured from three hits the user likes that this game may not use; they were analysed, never mixed in.
- **The licence** allows commercial use and changes without credit, and forbids training AI with the sounds: their measurements never go into `taste.json`, and they are never given to a generator. Like generated takes, the recordings and what is made of them stay outside this repository.
- Several rounds came before it: a crisp 2 ms click, splashes and padding were each turned down. A weapon's hit is a short swell of steel, not a tick and not a splash.

## Amended 2027-01-01: stances, marks and raised walls are heard

The Soultaker's new kit (ADRs 0231 and 0232) had moments no cue reached. `sounds.toml` takes six more, each read from what the client already shows:

- **`stance_off`**: a stance thrown off for the one it swaps with; `aura_start` is the stance taken up.
- **`toll`**: a mark coming due, whether it hurts or a shield takes it, once.
- **`echo`**: a blow that made an aura of its caster's hurt once more (Marrow Shard on Soulwither), as it lands; the cue's `delay_ms` sets it on the burst. Without the aura there is none.
- **`wall_rise`, `wall_break`, `wall_crumble`**: a raised wall coming up, beaten down, or out of time. They come from comparing one frame's walls with the last, as auras do, so practice and online need no event, and a new world or the loading screen starts silent.

A cue on a spell without a stance, a mark or a wall is refused when the table is read.
