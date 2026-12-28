# Asset provenance: Gladiator icons

## Gladiator icons, part 3 (2026-12-13)

`assets/icons/spells/{vaulting-strike,serrated-draw,guardbreaker,champions-challenge,spectacle,gladiator-emblem,champions-guard}-{128,256}.webp`:
the last 7 of the Gladiator's 22 icons, so **22 of 22 are painted and none
are pending**. These were not made with `agy` or `scripts/gen-image.sh`.

- **Generated** by the user, by hand, in the Gemini web app (Google Gemini
  image generation on the user's consumer Gemini subscription) on 2026-12-13
  at about 19:46 local. Each prompt asked for a square (1:1) image and came
  with the same three style references as parts 1 and 2 (`test/clout.jpg`,
  `test/blight.jpg`, `shared/break-free.jpg`). Claude wrote the prompts: the
  brief's template from parts 1 and 2 ("Square game ability icon, a
  hand-painted stylized fantasy digital painting with visible painterly
  brushwork, ... No text, no letters, no numbers, no runes, ... no border, no
  frame, no ring, no circle, no circular halo, no badge, no UI elements, no
  watermark, no characters or faces, no brown, no wood, no leather. ...
  Background: ... filling the whole square edge to edge, darkest toward the
  corners, soft mottled brush texture, no shapes or objects in it. Match only
  the painting style, brushwork, lighting and full-bleed framing of the
  reference icons; paint the new subject above, not theirs."), with
  (subject; light; ground):
  - Vaulting Strike: a greatsword plunging point-down from above, seen from
    a low angle, cracked ground and sand bursting up beneath its tip;
    gold-white impact burst; deep teal (mobility).
  - Serrated Draw: the serrated saw-toothed back edge of a greatsword
    dragged across a piece of chain mail, leaving a ragged glowing red line;
    ragged crimson line; deep royal blue (team utility).
  - Guardbreaker: a greatsword point shattering a curved translucent pane of
    magic shield into glass-like shards; cool cyan light in the shards; deep
    royal blue.
  - Champion's Challenge: a steel gauntlet thrown down on the ground with a
    greatsword planted upright behind it, a fierce glow of defiance; fierce
    red and gold glow; deep royal blue.
  - Spectacle (passive): a single blazing iron torch raised high, showered by
    a burst of golden sparks and tossed red rose petals, like the tribute of
    a cheering arena crowd; golden sparks, firelight and red petals; deep
    royal blue.
  - The emblem `gladiator-emblem`: a greatsword planted point-down, a long
    coral-red crest plume streaming from its crossguard like a banner, as a
    proud class emblem; warm coral-red glow on the plume and a white glint on
    the blade; near-black cool blue-black night (the emblem ground).
  - Champion's Guard (reworked subject after part 2's rejection): a long
    two-handed greatsword held perfectly level and horizontal across the
    square like a barrier, seen face-on, with two other blades striking its
    edge from above and glancing off in bursts of sparks, the level blade
    spanning nearly the full width; white-gold glints and sparks; dark slate
    blue-grey (defensive).

  Three files were saved under each other's names; the orchestrator renamed
  them by what they show (the user's `champions-challenge.jpeg` is
  `guardbreaker.jpg`, `guardbreaker.jpeg` is `spectacle.jpg`, and
  `spectacle.jpeg` is `champions-challenge.jpg`), otherwise the files are
  byte for byte as saved (the hashes below match the user's files). Claude
  looked at each master against the rejection checklist (none rejected) and
  on a 128/40 px contact sheet. Gemini output carries Google's invisible
  SynthID watermark. AI assistance does not establish exclusive rights.
- **Masters** (2048² JPEG, gitignored), SHA-256, under
  `assets/icons/source/gladiator/`:
  `vaulting-strike.jpg` `13191df55961d0b4f9c8919f29f8fddecff4bc6bb5b952376338c2e1653dc53b`,
  `serrated-draw.jpg` `65ff18a187a3e10eb47dcd1175cac5dc65be0c425a0574f26fcaeaee16db5e41`,
  `guardbreaker.jpg` `bb751ab971d01626014bca795cca0f452f354d772a231341b64335018ff8b52f`,
  `champions-challenge.jpg` `2373860c1793b8fa4c4dfc249e0895887c85050ca3a12930b909cc123b749071`,
  `spectacle.jpg` `c653eb434216bdaa9ca469b666fb2630c89272ce0afdc5defe80d27f799f1a62`,
  `gladiator-emblem.jpg` `963a1f9f6c96ee084293395fd70e08c6b65ff8e1709a18f6eedf775b43fb4b12`,
  `champions-guard.jpg` `ead6979aea1ff4376d59ba5a5d11f562417db5266167fa6e601912c93875b4fa`.
- **Prepared** by `scripts/prepare_icons.py` as in part 1 (the script takes
  the whole square at any size, so the 2048 px masters go straight to the
  linear-light downscale, with no resize step).
- **Notes from the review:** Vaulting Strike's sword stands upright rather
  than plunging from a low angle, and with Champion's Challenge and the
  emblem it is a third vertical planted sword (their grounds and lights
  differ: teal and gold burst, blue and flames, night and the red plume).
  Champion's Challenge paints its glow as flames. Serrated Draw and
  Guardbreaker are cropped close (the blade runs off the frame) rather than
  centred at three quarters; both still read at 40 px. Champion's Guard's
  level blade spans about 85–90% of the width, and its three blades
  are busier at 40 px than the rest.
- **Status:** pending human review ([UI-REVIEW.md](../../docs/UI-REVIEW.md)).

## Gladiator icons, part 2 (2026-12-13)

`assets/icons/spells/{skull-ringer,heel-cutter,broadside,grit,victors-draught,headlong,unchained}-{128,256}.webp`:
7 more of the Gladiator's 22 icons, so 15 are painted. Same tool, settings,
style references and prompt template as part 1 (below); made by the
orchestrator rerunning the step d implementer's batch script unchanged after
the quota reset (2026-12-13, about 16:07–16:15 local), and checked by the
implementer against the rejection checklist and on a 128/40 px contact sheet.
Prompts (subject; light; ground):

- Skull Ringer: a sword hilt cracking against the side of an empty dented
  steel helmet, a jagged white-yellow impact flash and little dazed stars;
  white-yellow flash; deep violet (control).
- Heel Cutter: a greatsword edge slashing low across the heel of an armoured
  steel boot, a smear of bright red in pale sand beneath it; bright red
  slash; deep violet.
- Broadside: the broad flat of a greatsword swung sideways like a slamming
  door, a white shockwave of force and dust blasting away; white-blue
  shockwave; deep violet.
- Grit: a scarred, dented steel breastplate with a deep scratch, sparks
  glancing off it, unbroken; orange-gold sparks; dark slate (defensive).
- Victor's Draught: a battered pewter hip flask tilted up in salute, glowing
  golden liquid splashing from its mouth; warm gold with a healing shimmer;
  dark slate.
- Headlong: a greatsword carried low and level, rushing forward with long
  speed streaks and sand kicked up behind; pale teal-white streaks; deep teal
  (mobility).
- Unchained: an armoured steel boot striding forward, bursting through and
  snapping a tangle of thorny binding roots; bright teal-white light; deep
  teal.

Gemini output carries Google's invisible SynthID watermark. AI assistance
does not establish exclusive rights.

- **Masters** (1024² JPEG, gitignored), SHA-256, under
  `assets/icons/source/gladiator/`:
  `skull-ringer.jpg` `a1a65cff74901f5eeae0863e5398666aa9964c59a63801a662db23fd4875a6f7`,
  `heel-cutter.jpg` `d59b7b1a3528e9691a89deeeded24a16056889701e9920c4a0398998d86fcfd4`,
  `broadside.jpg` `e74927987fde7a8e30acac6b147e955353897bf9acd21f2953f5cd48fa0f4123`,
  `grit.jpg` `e330a4c43df9ea8defb78413acdb370c59622b6e2e5e7efeef9f73fbeb6991e6`,
  `victors-draught.jpg` `f21b0501f8125f98c1b913b763932fb551adb4410cd1b47901835389127d5f63`,
  `headlong.jpg` `93310e4ba10c3875800b0946e8c11c4f497f1f747c18c3b63b752d6f41e03a95`,
  `unchained.jpg` `b2950e5472ef7e081323cd2a94c30a3ebe750e952b8248f54b1531ee8165afbd`.
- **Prepared** by `scripts/prepare_icons.py` as in part 1.
- **Rejected:** Champion's Guard (prompt: a polished steel greatsword held
  crosswise as a barrier filling the square, glints and sparks where blows
  deflect; white-gold glints; dark slate). Painted as a diagonal sword with two
  glints: not held crosswise, so it does not read as a guard, and its
  silhouette repeats Two-Handed Arc's. Kept as
  `assets/icons/source/rejected/champions-guard-2026-12-13-attempt1.jpg`
  (SHA-256 `1d92b1ddbab42a1ec8b147d5bf43d15296478883aadaa25b811c814974e925b0`);
  one regeneration remains under the plan's retry rule.
- **Not generated (quota):** Vaulting Strike, Serrated Draw, Guardbreaker,
  Champion's Challenge, the passive Spectacle and the emblem `gladiator-emblem`
  failed with HTTP 429 again (reset about 4 h 50 min after 19:35 EST). With
  Champion's Guard, 7 of 22 are pending and show their text symbols. Their
  planned subjects follow the kit file's icon briefs (docs/classes/gladiator.md)
  rewritten to the brief (no figures or faces, no brown). Part 3, above,
  painted all seven.
- **Status:** pending human review ([UI-REVIEW.md](../../docs/UI-REVIEW.md)).

## Gladiator icons, part 1 (2026-12-13)

`assets/icons/spells/{two-handed-arc,sweeping-cut,crowd-pleaser,roar-of-the-stands,millwheel,decapitate,pommel-crack,fistful-of-sand}-{128,256}.webp`:
the first 8 of the Gladiator's 22 icons (Phase 3 Gladiator step d of the class
kits plan; [ADR 0120](../../docs/decisions/0120-icon-ids-and-the-icon-pipeline.md)
as amended), painted to the brief in
[ART-PRODUCTION.md](../../docs/ART-PRODUCTION.md) "Spell icons". `two-handed-arc`
is the weapon attack's icon (the class file's passive Two-Handed Arc).

- **Generated** by Claude (the step d implementer) on 2026-12-13 with
  `scripts/gen-image.sh`: Google Gemini image generation (Nano Banana) through
  the Antigravity CLI (`agy` 1.5.30, its image-generator subagent, default
  orchestrating model) on the user's Gemini subscription, authorised for this
  plan. One image per call, 1:1, with three reference images for style only
  (the sample masters `test/clout.jpg`, `test/blight.jpg`, `shared/break-free.jpg`,
  all from the same tool), the prompt ending "Match only the painting style,
  brushwork, lighting and full-bleed framing of the reference icons; paint the
  new subject above, not theirs." Every prompt is the brief's template with
  (subject; light; ground):
  - Two-Handed Arc: a heavy greatsword swung diagonally down with one long
    curved slash trail; pale white-gold trail; deep crimson (damage).
  - Sweeping Cut: a greatsword slashing sideways in a wide low sweep, trailing
    a fan of glittering pale gold sand; gold glitter and a white edge glint;
    deep crimson.
  - Crowd-Pleaser: a greatsword raised straight up for an overhead blow, seen
    from below, dark against a blazing burst; gold and white sunburst; deep
    crimson.
  - Roar of the Stands: a greatsword held point-up in triumph, wrapped in a
    rising swirl of gold dust; gold dust; deep crimson.
  - Millwheel: a greatsword spinning flat seen from above, sweeping a spiral
    whirlwind of flung pale sand; pale gold sand and white streaks; deep
    crimson.
  - Decapitate: an empty dented steel helmet from the side, a greatsword edge
    cutting level across its neckline with one thin scarlet line of light;
    deep crimson.
  - Pommel Crack: a greatsword's pommel smashing a small wisp of blue-white
    magic into sparks; blue-white sparks and a white flash; deep violet
    (control).
  - Fistful of Sand (made later the same day, 2026-12-13, when the
    orchestrator reran the implementer's batch script unchanged, before the
    quota ran out again): a spray of glittering golden sand flung at the
    viewer from a steel gauntlet at the lower edge, bursting into a blinding
    cloud; golden sand and a hazy glare; deep violet. Painted as an open
    steel gauntlet with the sand bursting from the palm; a thin strip of
    leather shows at the wrist (accepted: small, not brown-dominant).
  Each master was looked at against the rejection checklist (none rejected)
  and on a contact sheet at 128 and 40 px. Gemini output carries Google's
  invisible SynthID watermark. AI assistance does not establish exclusive
  rights.
- **Masters** (1024² JPEG, gitignored), SHA-256, under
  `assets/icons/source/gladiator/`:
  `two-handed-arc.jpg` `214127ff7acd5efb7cb8429951c87944e5a1f82ec4b2f7aca3cb8408770dcdd7`,
  `sweeping-cut.jpg` `f70df229009be5e844151422fa1764e30edd73196a6c0d1093e8d26866f06651`,
  `crowd-pleaser.jpg` `180031998d8977f4d05173024b76947451729a594f5b10c64857a54bb8b4fd9c`,
  `roar-of-the-stands.jpg` `934e6215697bf93705909c4b512b19ac609d465eba75c7867c28d6993f2b7211`,
  `millwheel.jpg` `310274685bf12f1ceb132081f15ab891ec4df8175ff2e79ccc1f842dbe7a4cad`,
  `decapitate.jpg` `e464240e4b6de388f445536c563a264e0e6d9b0b059da4ecdd8e6454b526d768`,
  `pommel-crack.jpg` `4bf7d292ffaedaf31470c8b7c71786f476f1bb2ca48c0127d59566fc97a32940`,
  `fistful-of-sand.jpg` `8c3abb8bd56aca64542c93d2a35c84ffd004a43cbf7914ece52e32137eeb654c`.
- **Prepared** by `scripts/prepare_icons.py`: the whole square, darkest tones
  lifted to palette `night-1`, Lanczos downscale in linear light to 128 px and
  256 px, WebP quality 90.
- **Not generated in part 1 (failures):** Skull Ringer failed twice (first
  call and one retry): the subscription's image quota was exhausted (HTTP 429
  `RESOURCE_EXHAUSTED`, reset in about 4 h 50 min). The rerun made Fistful of
  Sand, then hit the quota again. Part 2, above, painted most of the rest.
- **Status:** pending human review ([UI-REVIEW.md](../../docs/UI-REVIEW.md)).
