---
name: spell-sounds
description: "Use when making, replacing or judging the sound effects of Pitborn's spells: one spell or a whole class, without the user choosing each take ('do the sounds for the Nightblade', 'this spell needs audio', 'the sound is too harsh/late/loud'). Covers the plan file, prompts in the approved magical style, generating with ElevenLabs under a credit budget, measuring and choosing takes, timing them to the spell's film, loudness, and entering them in the game. Not for music, voices or interface sounds."
---

# Spell sounds

How the Riftcaller's kit got its sounds, as a tool that can run a class by itself. The looks come first (spell-vfx skill): a sound is timed to its film.

**You cannot hear.** Everything here works round that: start from the style the user always accepted, measure what can be measured, and say in the report what was chosen by measurement and not yet heard. Do not write that a sound "sounds good".

## Rules

- **Credits are the user's money.** Generate only with a cap they gave for this class; it goes in the plan's `budget`, and the tool will not pass it. Do not raise it.
- The key is read from `~/.config/pitborn/elevenlabs.env` by the tool. Never print it, put it in a command or commit it.
- **Never commit a sound**, a take or an encoded copy (ADR 0135: the terms forbid it, the repository is public). Takes live in `~/dev/pitborn-gen/audio`, game files in `~/pitborn-assets/audio`.
- The master level in `sounds.toml` (`ceiling`, `drive`) is the user's: "volume is good now". Balance with weights.

## The run

    S="uv run --no-project --with numpy==2.2.6 --with soundfile==0.14.0 python scripts/audio/spell_sounds.py"
    $S check nightblade                     # the plan is whole; what a round costs at most
    $S generate nightblade                  # spends; three versions of each part
    $S choose nightblade                    # measures, picks, names the poor ones
    $S retake nightblade feast_of_fear/hit-2:harsh   # then generate and choose again
    $S mix nightblade --films target/vfx-review/film --out <scratchpad>/mix
    scripts/vfx/film_to_mp4.sh <scratchpad>/mix/reel 30 reel.mp4 1 <scratchpad>/mix/reel.wav
    $S apply nightblade                     # recipes, sounds.toml, game files, provenance

Generate one spell first and read its measurements before paying for the class.

### The plan: `scripts/audio/plans/<class>.toml`

```toml
budget = 2500          # the credits the user agreed to

[spells.hiltfall.hit]
weight = "heavy"       # faint, small, medium, heavy, finisher
seconds = 1.2
frame = 16             # the film's frame it belongs to (a charge: where the cast ends)
prompts = [
  "…",                 # 1 soft low breath and air
  "…",                 # 2 a warm hum that blooms and bends
  "…",                 # 3 a reversed or underwater swell
]
```

Parts are the cues of `sounds.toml`: `charge`, `release`, `flight`, `hit`, `aftermath`, `leave`, `arrive`, `aura_start`, `aura_end`, `ground_open`, `ground_end`. Optional: `louder_db`, `delay_ms`, and `film` on the spell.

- **The weapon**: `[swing.hit]` is the class's auto attack connecting (ADR 0135 amended). Its three prompts are variations of one sound, not three styles: `choose` keeps every whole one (`nightblade_swing=13` takes 1 and 3) and the game takes turns; one prompt given three times will do. `frame` may be a list, one a swing. Under a second, `small`. **It is realistic, not magical**: a blade or hammer meeting leather, cloth and flesh, still without a ringing clang. The tool adds `REAL` in place of `MAGIC`, and the score, learned from spells, says nothing about it: offer the user three or four kinds to pick from by ear. The one they took: the Nightblade's plan.
- **One or two parts a spell.** Usually the release or the hit, and an ending for what lasts. A quick spell gets one.
- **No loops.** Nothing sounds for as long as an aura or an area lasts.
- **Frames** come from the text file the lab writes beside the film (cast, release and impact in ms; 30 frames a second) and from looking at it. A sound lands on the frame the eye sees the blow.
- **Weight by importance**: pressed every second is `small`; control `medium` or `heavy`; one or two `finisher`s a class. A lasting buff's start is `faint` or `small`.
- `charge` must be at least as long as the cast; the tool cuts it so its height falls on the release.

### Prompts

The tool adds the approved style to each one (`MAGIC`: otherworldly, smooth, deep, soft edges, nothing harsh, metal, bell, voice or music). You write what happens, in the same order of three styles for every part.

- **Magic, never material.** The first round asked for glass, stone, torn air and fire and lost nine spells of twenty-two whole: "too real and gritty, need more of a magic feel", "too ambrasive, should be more gental". Nine magical rounds lost none.
- Even a blade is magic: "a soft dark rush of air that closes like a breath held", not "a sword slash". Never ask for clang, ring, crackle, debris or impact noise: "I do NOT like the loud clang".
- Say its shape in time: "one soft deep bloom, immediate, gone in half a second".
- Give the class one shared thread (a kind of breath, a depth) and each spell its own movement: closing, opening, rising, falling, turning back.

Accepted ones to learn from: `prompts.json` in each spell's folder under `~/dev/pitborn-gen/audio`, with the user's verdicts.

### Choosing, and how far to trust it

`sound_taste.py` holds ten measurements of the 168 takes the user judged, and their verdicts. Tested on spells it had not seen: a take they picked outscores one they rejected 85 times in 100; of three versions it names their pick 12 times in 22 (guessing: 7), and with the small preference for the hum 7 times in 9 on magical rounds. So trust it to turn away a bad batch, less to find the best of three good ones. Nine rounds is little evidence.

- `*` marks the choice. "retake or write new prompts for" lists spells whose best version is broken or under the floor.
- Faults: `silent`, `clips`, `late` (the attack comes after the blow is seen), `tick`, `cut`, `rings` (a pitch stands out: the clang), `thin` (only bass: small speakers drop it).
- **The score loves a low hum.** For the Nightblade it first picked version 2 in twenty-one spells of twenty-two, most of them `thin`. A retake with the reason `thin` did not help while the prompt itself said "deep" or "low": write "a warm breathy hum in a middle voice" instead, keep "deep" for two or three spells, and see that all three styles are used. `choose --by agent SPELL=N` records a pick of yours; without it a pick is recorded as the user's.
- **A prompt, its corrections and the style together are at most 450 characters**; `generate` refuses before it spends.
- `retake` reasons add a correction: `harsh`, `rings`, `late`, `sharp`, `tick`, `thin` (only bass, lost on small speakers), `cut`, `again`. After two retakes write a new prompt.
- The user's own choice always wins: `$S choose nightblade hiltfall=3`, then `apply`.

### Checks

1. **Timing**: in the mix, each sound's attack is on the frame where the strike is seen. Look at that frame.
2. **Across the class**: `choose` prints every score; two spells with the same prompt shape will sound alike. Change one.
3. **Hiding**: nothing of a unit hidden from the viewer may sound. The client does this for every cue; do not add a cue that would give away where it went.
4. `cargo test -p arena-client --lib --locked audio` and `./scripts/check.sh`; `npm run build` and `./scripts/build-web.sh` pack the sounds.
5. `assets/README.md` has a row for each sound (`apply` writes the table); add the class to the paragraph above it: what was made, when, who chose.

### What the user gets

One reel of the class with its sounds in the Review tab, and the finished class in the game. With `mix --all` a spell plays all three versions in a row, for the few you are least sure of. Report the credits spent, the retakes, the lowest scores, and that no person has heard them yet.

When they judge: `choose` with their picks, `apply`, and add the measurements and verdicts to `taste.json` (`sound_taste.measure`), so the next class starts from more than this one did.
