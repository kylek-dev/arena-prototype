# Asset provenance: icons of the shared spells

## Spell icons: Break Free, Blight and Clout (2026-12-13)

`assets/icons/spells/{break-free,blight,clout}-{128,256}.webp`: the first
icons painted to the style brief in
[ART-PRODUCTION.md](../../docs/ART-PRODUCTION.md) "Spell icons" (slice 2.1 of the
class kits plan, [ADR 0120](../../docs/decisions/0120-icon-ids-and-the-icon-pipeline.md)):
Break Free (the shared ability, defensive ground), and the test class's Blight
(damage ground) and Clout (control ground).

- **Generated** by Claude (the slice 2.1 implementer) on 2026-12-13 with
  `scripts/gen-image.sh`: Google Gemini image generation (Nano Banana) through
  the Antigravity CLI (`agy` 1.5.30, its image-generator subagent, default
  orchestrating model) on the user's Gemini subscription, authorised for this
  plan. One image per call, 1:1, no reference image. Every prompt is the brief's
  prompt template with:
  - Break Free: one large broken iron shackle close up, its chain snapped with
    links flying apart; a pale white-gold flash at the break; a dark slate
    blue-grey ground. (Second attempt: the first, kept as
    `assets/icons/source/rejected/break-free-2026-12-13-attempt1.jpg`, read as
    grey on grey at 40 px.)
  - Blight: a cracked glass vial tipping over, poison vapour and drops pouring
    out; acid green glow; a deep crimson ground.
  - Clout: a heavy iron mace head smashing down, a concussion burst at the
    impact; white-yellow flash and sparks; a deep violet ground.
  Gemini output carries Google's invisible SynthID watermark. AI assistance
  does not establish exclusive rights.
- **Masters** (1024² JPEG, gitignored), SHA-256:
  `shared/break-free.jpg` `283b7742589ad14e2852830006c97de1f575aeb256775779c17b4265825166e3`,
  `test/blight.jpg` `90170345debb23a243fa72a0b3cc721ae04bd5d77e1236d7879f4ea188ee80f1`,
  `test/clout.jpg` `c5b52ce722f447d35f251a5173f78bd269c80157af2efdb010b5827e90866115`
  (under `assets/icons/source/`).
- **Prepared** by `scripts/prepare_icons.py`: the whole square, darkest tones
  lifted to palette `night-1`, Lanczos downscale in linear light to 128 px and
  256 px, WebP quality 90.
- **Status:** pending human review ([UI-REVIEW.md](../../docs/UI-REVIEW.md)).

## Spell icons: Pulse, Rift Bolt, Quell and Mend (2026-11-26)

`assets/icons/spells/{pulse,rift-bolt,quell,mend}-{128,256}.webp`: the action
icons of the four current spells, shown in action slots, the spellbook and the
drag preview.

- **Generated** by the user with Google Gemini, model Neon 4 on a Gemini Pro
  plan, on 2026-11-26, one icon per image, from the briefs: Pulse, an electric-blue sphere bursting outward with
  jagged lightning spikes; Rift Bolt, a violet arcane bolt tearing out of a
  rift in space; Quell, a glowing pale-cyan spell sigil shattered by a steel
  blade; Mend, cupped hands holding a swirling orb of green-gold healing
  light. The user states that the Pro plan licenses this output for
  commercial use (recorded 2026-11-27). Gemini output carries Google's
  invisible SynthID watermark. AI assistance does not establish exclusive
  rights.
- **Masters** (2048² JPEG, kept out of Git in the gitignored
  `assets/icons/source/`; since 2026-12-13 copied unchanged to
  `plaguedoctor/{pulse,rift-bolt,quell,mend}.jpg`, the paths the icon
  pipeline read, ADR 0120; since the PlagueDoctor got its own kit
  (2026-12-14) the four belong to the `test` class, so the pipeline reads
  them from `test/` and the copies must move there before the next run),
  SHA-256:
  `spell-pulse.jpg` `393355f52f45d406878155788fd8e8938cd214f91b06fa77474ef53e04e5d56e`,
  `spell-riftbolt.jpg` `34c90035104874293d947b261ce05c8c7ed08c7af965ec631af84a23713fd937`,
  `spell-quell.jpg` `344182bf1f160f2411a1c256d28d5ed1643651114c5b40ba32f16473b2add5d2`,
  `spell-mend.jpg` `c451f73ddd53007f4a2aaa973498de5aef392a77e80165248ef0462c1a9196e2`.
- **Prepared** by `scripts/prepare_icons.py`: square crop around the bright
  core (Mend: a hand-picked 1500 px crop centred on the orb), black ground
  lifted to palette `night-1`, Lanczos downscale in linear light to 128 px and
  256 px, WebP quality 90.
- **Status:** placeholders until the user accepts them in the browser
  ([ADR 0052](../../docs/decisions/0052-art-scope-and-quality-bar.md)).
- Also in `assets/icons/source/` and unused: `icons1.jpg` and `icons2.jpg`,
  two 10 × 10 sheets of generic fantasy icons from the same model and plan
  (2026-11-26).
