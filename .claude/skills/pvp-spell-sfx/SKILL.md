---
name: pvp-spell-sfx
description: Design, verify, and deterministically mix layered spell SFX for high-fantasy PvP combat using Sonniss library indexing, ElevenLabs texture generation, and automated Python audio telemetry QA. Use whenever creating, iterating on, or fixing ability/spell sound effects.
---

# PvP Spell SFX Pipeline

You cannot hear audio. Never judge a sound by its filename, prompt, or generation success alone. Every raw layer and final mix MUST pass automated telemetry verification before being accepted.

## Directory & Tooling Contract
Expect the following scripts in `.claude/skills/pvp-spell-sfx/scripts/`:
- `index_sonniss.py` — One-time acoustic indexer that outputs `sonniss_index.json` (duration, peak dBFS, onset strength, spectral centroid, band energy, folder tags).
- `analyze_sfx.py <file>` — Returns compact JSON telemetry for a single WAV/OGG file.
- `mix_spell.py <recipe.json> <out.wav>` — Deterministically trims, filters, gain-stages, sums, and limits layers.

If `sonniss_index.json` does not exist, run `index_sonniss.py` before selecting any Sonniss assets.

## Hard Rules
1. **No blind acceptance:** Run `analyze_sfx.py` on every ElevenLabs output and every final mix. Reject and regenerate/swap anything that fails QA thresholds.
2. **No multi-stage AI prompts:** Never ask ElevenLabs for a complete spell (e.g., *"frostbolt cast and shatter"*). Generate isolated, single-slot textures only.
3. **Real Foley for transients:** Prefer Sonniss over ElevenLabs for Slot 1 (Transient). AI transients are frequently smeared or padded with silence.
4. **Max 3 retries per slot:** If ElevenLabs fails telemetry QA 3 times for a slot, stop generating and substitute a pitch-shifted or filtered Sonniss candidate from `sonniss_index.json`.
5. **No prose bloat:** Do not write unsolicited markdown summaries or sound design essays. Output only the recipe JSON, telemetry pass/fail status, and final file path.

## Mandatory 4-Slot Spell Architecture
Every spell SFX must be structured as a 4-slot recipe. Omit a slot only if the spell explicitly does not warrant it (e.g., omit Sub on a lightweight buff or dispel).

| Slot | Timing Window | PvP Role | Preferred Source | Default HPF | Target Gain |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `transient` | 0–150ms | Instant 100ms silhouette (snap, crack, glass, whip) | Sonniss (`onset > 0.7`) | 180 Hz | -3.0 dB |
| `body` | 40–600ms | Elemental identity (fire, frost, blood, arcane, lightning) | ElevenLabs or Sonniss | 80 Hz | -6.0 dB |
| `sub` | 0–300ms | Weight/impact punch (60–120 Hz) for heavy hits/ults | Synthesized sine drop or Sonniss (`low_pct > 0.55`) | 30 Hz | -6.0 dB |
| `tail` | 200ms–1.5s | Magical decay, shimmer, crackle | ElevenLabs or pitched Sonniss | 250 Hz | -10.0 dB |

## ElevenLabs Prompting Rules
Describe **physical materials and acoustic behavior**, never game jargon:
- **Bad:** *"high fantasy arcane bolt spell impact"*
- **Good:** *"isolated dry electric arc crackle and crisp glass chime, sharp attack, no reverb, no room tone, no background noise, 0.8 seconds"*
- Always specify: `isolated`, `dry`, `no reverb`, `no music`, `no vocals`, and a tight duration (`0.5s–1.5s`).

## Audio Telemetry QA Gate
Run `analyze_sfx.py <file>` and enforce these hard thresholds before accepting any layer or final mix:

### Per-Layer Gates
- **Not silent / not dud:** `peak_dbfs >= -24.0` and `rms_dbfs >= -38.0`
- **No digital clipping:** `peak_dbfs <= -0.5`
- **Transient slot (`transient`) only:** `onset_strength >= 0.65` and `attack_ms <= 35` (after auto-trimming leading silence below `-45 dBFS`)
- **Sub slot (`sub`) only:** `band_energy.low >= 0.50` and `spectral_centroid_hz <= 350`
- **Tail slot (`tail`) only:** `duration_ms >= 350` and `spectral_centroid_hz >= 1200`
- **No mud stacking:** Never combine two `body` or `transient` layers whose `spectral_centroid_hz` are within `300 Hz` of each other without pitch-shifting one by at least `±4` semitones.

### Final Mix Gates
- **Leading silence:** `<= 15ms` (must hit immediately on button press)
- **Peak:** `-1.5 dBFS` to `-0.8 dBFS` (enforced by `-1.0 dBTP` limiter)
- **Integrated LUFS:** `-16.0` to `-12.0 LUFS` for standard abilities; `-12.0` to `-10.0 LUFS` for ultimates/heavy impacts
- **Total duration:** `<= 1800ms` for standard cast/impact SFX so teamfights stay readable

## Deterministic Recipe Schema
Write a recipe file (`<spell_name>.recipe.json`) and execute `mix_spell.py <spell_name>.recipe.json <spell_name>.wav`:

```json
{
  "spell": "frost_shatter_impact",
  "target_lufs": -14.0,
  "limiter_ceiling_db": -1.0,
  "layers": [
    {
      "slot": "transient",
      "path": "sonniss/Glass/glass_snap_04.wav",
      "offset_ms": 0,
      "trim_silence_db": -45.0,
      "pitch_semitones": 2.0,
      "hpf_hz": 200,
      "lpf_hz": null,
      "gain_db": -3.0,
      "fade_out_ms": 40
    },
    {
      "slot": "body",
      "path": "generated/el_dry_ice_crack_02.wav",
      "offset_ms": 25,
      "trim_silence_db": -45.0,
      "pitch_semitones": -1.5,
      "hpf_hz": 90,
      "lpf_hz": 12000,
      "gain_db": -6.0,
      "fade_out_ms": 120
    },
    {
      "slot": "sub",
      "path": "sonniss/Impacts/sub_thud_09.wav",
      "offset_ms": 0,
      "trim_silence_db": -45.0,
      "pitch_semitones": 0.0,
      "hpf_hz": 30,
      "lpf_hz": 180,
      "gain_db": -6.0,
      "fade_out_ms": 150
    },
    {
      "slot": "tail",
      "path": "generated/el_ice_shimmer_01.wav",
      "offset_ms": 120,
      "trim_silence_db": -45.0,
      "pitch_semitones": 3.0,
      "hpf_hz": 300,
      "lpf_hz": null,
      "gain_db": -10.0,
      "fade_out_ms": 350
    }
  ]
}
