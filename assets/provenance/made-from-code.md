# Asset provenance: procedural humanoids, fonts and ported code

## Procedural humanoids (2026-11-07)

`crates/arena-client/src/humanoid.rs` and the rounded mesh cache in `graphics.rs`: original code-authored humanoid geometry, facial features, hairstyles and flat-color appearance presets, created with OpenAI GPT-6.1 Sol coding assistance. Prompt provenance: the user requested more human-like models with arms, legs, face, hair and eyes, leaving room for later configuration. No external reference imagery, downloaded character data, or asset-generation service was used for these humanoids. Repository MIT license; no additional attribution requirements. Human rendered review is pending.

Follow-up procedural movement animation in `crates/arena-client/src/animation.rs` and the humanoid joint hierarchy was authored with the same coding assistance at the user's request for walking, idle and jump motion. Original mathematical poses only; no external motion capture, animation clips, imagery or asset-generation service. Repository MIT license; human rendered review remains pending.

Rounded-model follow-up (2026-11-08): the user supplied a screenshot of this prototype and requested less boxy geometry, smooth joints/arms/legs/shoulders/hands, more expressive animation and no leg crossing during strafing. With OpenAI GPT-6.1 Sol coding assistance, the Rust builder now uses overlapping ellipsoids and thumbs, softer material finishes, chest/head articulation and an outward-only strafe gait. No external character data, motion capture, new binary assets or generation service; repository MIT terms are unchanged. Human rendered review of this refinement is pending.

### Interface fonts

Bundled from the pinned `@fontsource` packages in `package.json`, all SIL Open Font License 1.1, unchanged: Alegreya, Alegreya Sans, Marcellus, Cinzel, Spectral, Metamorphous, Inter and JetBrains Mono. Each package's `LICENSE` with its copyright line ships in the site as `assets/licenses/font-<name>-OFL.txt` (`scripts/font-licences.mjs`).

### Ported effect code

The stroke profile and the tearing thresholds of the torn ribbon paint (`crates/arena-client/src/spell_vfx/fx/torn.rs` and `torn` in `fx.wesl`) are ported from [slashfx](https://github.com/KanghyuckMoon/slashfx), **MIT**, Copyright (c) 2026 KanghyuckMoon, 2026-12-25, with Anthropic Claude Opus 5.6 assistance. Its notice is `slashfx-LICENSE.txt` beside the code and ships in the site as `assets/licenses/slashfx-MIT.txt`. No picture or other file of slashfx is used.
