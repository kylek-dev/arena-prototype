# How these scripts fit the game

`SKILL.md` is the user's and stays as they wrote it. Where it and the game differ, this holds.

- **Loudness.** A finished sound meets the skill's LUFS and peak gates as a file. How loud it is in a match is `gain` in `assets/data/sounds.toml`, set so that it sits with the approved classes' sounds of the same weight. The game's own master curve is the user's; leave it.
- **Length and leading silence.** 1.8 s and 15 ms hold for releases, hits, impacts and endings (`"kind": "hit"`). A cast's build-up is as long as the cast and may begin softly (`"kind": "cast"`).
- **Less abrasive wins.** One leading transient a hit; every other layer may begin slowly. A layer that misses the onset gate, or a dark tail that misses the brightness gate, says so in its recipe's `waive` with the reason. `analyze_sfx.py`'s `abrasion` is for comparing with the approved sets, not a gate: aim under their upper quarter for `bright_ms` (244) and near their median for `roughness` (0.32 to 0.35).
- **More than the schema.** `mix_spell.py` takes further optional fields (its docstring lists them), for a cast that swells, a layer that lands on a moment, and one shared room. `gain_db` is the level of a layer's loudest 120 ms against the others.
- **Where things are.** `sonniss/NAME.wav` is `$PITBORN_LIBRARY`, `generated/...` is `$PITBORN_TAKES`, the index is `sonniss_index.json` beside the private assets. None of them, and no finished sound, may enter Git (ADR 0135), and no recording of the library may go to a generator.
- **Recipes** are in `scripts/audio/compositions/CLASS/`, one file a cue and variant. `sound_taste.py`'s score rewards short single hits; do not choose layered sounds by it.
