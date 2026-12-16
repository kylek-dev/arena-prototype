# ADR 0120: Icon ids in the data and the icon pipeline

Date: 2026-12-13. **Status: proposed (implemented on `auto/icon-pipeline`, slice 2.1 of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)); the style brief and the three sample icons are pending the user's review ([UI-REVIEW.md](../UI-REVIEW.md)).** Builds on [ADR 0052](0052-art-scope-and-quality-bar.md) (art scope), [ADR 0092](0092-combat-data-files.md) (combat data files), [ADR 0093](0093-one-spell-list.md) (generated spell tables) and [ADR 0104](0104-immunity-break-free-and-parry.md) (shared abilities).

## Context

The four painted icons (Pulse, Rift Bolt, Quell, Mend) were wired by hand: a dict of icon ids to master files in `scripts/prepare_icons.py` and eight imports with a spell-to-icon map in `web/src/domain/abilities/catalog.ts`. Phase 3 adds an icon for every ability of nine kits (about 200), so the list must come from the data, a missing icon must be caught, and every icon must follow one brief.

## Decision

- **`icon_id` on an ability** (class files and `[[shared_abilities]]`): presentation only, the rules never read it. Lowercase ASCII letters and digits in words joined by single hyphens, starting with a letter, at most 40 characters (`data::is_icon_id`), so it names a file anywhere. Hyphens, not the ability id's underscores, to keep the existing file names (`rift-bolt`).
- **Required** on every ability of a playable roster class (`playable` and `Class::on_roster`: not `test` or `test_melee`) and on every shared ability, since players see those on their bars. **Optional** on the two test classes' abilities, which show their text symbol without one. A header-only class (`playable = false`) needs none until its kit goes playable. **Unique:** one ability's alone, so each master paints one button.
- **Manifest:** the spell table generator (`crates/arena-sim/tests/spell_tables.rs`) also writes `assets/icons/manifest.json`, every ability with an icon in spell order with its class folder (`shared` for a shared ability), and fails when it is stale, like the spell tables. The table's rows carry `icon` (the id or null) to the page.
- **Masters** live in the gitignored `assets/icons/source/<class>/<icon_id>.png` (or `.jpg`), made by `scripts/gen-image.sh` from the brief. `scripts/prepare_icons.py` reads the manifest (no list of its own), prepares every icon or the ids given into `assets/icons/spells/<icon_id>-{128,256}.webp` (tracked), and exits 1 without writing anything when an icon's master is missing or ambiguous, naming the file to make; `--check` checks without Pillow. Masters painted to the brief are used whole; the four first icons keep their crops (reproduced byte for byte).
- **The page** finds the prepared files by the table's `icon` (`iconImage`, a Vite glob of `assets/icons/spells/`) and shows the spell's text symbol when an icon is not prepared, so a kit can go playable (slice a of a class) before its icons are painted (slice d). Symbols stay in `catalog.ts` until slice 2.2.
- **One style brief** for all icons in [ART-PRODUCTION.md](../ART-PRODUCTION.md) "Spell icons": square and full-bleed, no text, painted, readable at 40 px, palette colours except the spell's light, the role shown by the ground's colour (the ability's template category: damage crimson, healing green, control violet, defensive slate, mobility teal, utility blue), a prompt template and a rejection checklist.

## Proposed (user to confirm)

- The role cue as the ground's colour per template category, and its six swatch pairs.
- Test spells may have painted icons (the sample: Blight, Clout), optional.
- The four first icons stay as they are (black ground, no role cue) until a class kit replaces their spells.

## Consequences

- A data change that adds an `icon_id` changes the manifest; `cargo test` fails until it is regenerated. The gates never need the masters (they are not in Git), so only someone preparing icons sees a missing master.
- An ability of a kit going playable without an `icon_id` fails validation; one with an id but no prepared files shows its symbol and `prepare_icons.py` fails until the master exists.
- The frozen loader fixture's PlagueDoctor names its four icons (it is a playable roster class).
- **Tests:** the page test checks that every prepared pair the data names is picked up and that an unprepared or missing icon shows the symbol. The script's tests run in `check.sh` without Pillow; its image tests run there too under `uv` (pinned Pillow and NumPy) where `uv` is installed, and the check that the tracked WebPs are what their masters make runs only on a machine holding the masters (they are not in Git), skipping elsewhere.
- **Follow-up (before Phase 3 step d):** passives (`[[passives]]`) and class emblems have no `icon_id` and are not in the manifest yet; the plan's step d paints both, so both need an id (a passive's `icon_id`, a class's `emblem_icon_id` or similar) and manifest entries first. Done in the amendment below.

## Amendment: passives and class emblems (2026-12-13, Phase 3 Gladiator step d)

**Status: proposed (implemented on `auto/gladiator-icons`); the Gladiator's icons are pending the user's review ([UI-REVIEW.md](../UI-REVIEW.md)).**

- **A passive's `icon_id`** (`[[passives]]`), in the ability form: **required** on every passive of a playable roster class, optional on the test classes' (the `test` class's Keen Verdict has none). The class guide lists a class's passives (those of its includes first, as the rules apply them) after its abilities, each with its icon or, until prepared, the text symbol ◈.
- **A class's `emblem`**, an icon id in the same form, **optional**: a class gets one with its icons (step d of its kit), so the PlagueDoctor, whose kit is still the shared four spells, has none yet. The class picker shows it as a 40 px square tile left of the entry's text and the class guide as a 48 px tile left of the name, each in the thin black stone edge of the guide's ability icons; without a prepared emblem both show the name alone, as before.
- **One namespace:** every icon id of the data (abilities', passives', a weapon's `attack.icon_id`, emblems') is one thing's alone (`validate_icons`), since each names one file in one folder. The weapon attack's id was only checked for its form before.
- **Manifest:** after the abilities (spell order), each class in data order adds its weapon attack's icon, its passives' and its emblem's, all in the class's folder. Every entry says its `kind` (`ability`, `attack`, `passive`, `emblem`) and the `id` of what it paints (an ability or passive id, `attack`, or the class id), replacing the `ability` field; `prepare_icons.py` names both in its messages and prepares every kind the same way into `assets/icons/spells/` (one folder, so the page's one glob finds them all).
- **Class table:** each class row carries `emblem` (the id or null) and `passives` (`{ id, name, icon }`). The page finds both with `iconImage`, as abilities (`domain/class-icons.ts`).
- **Brief:** passives take their role's ground; an emblem has no role, so its ground is near-black night (`night-1` to `night-2`) and the class colour is its light ([ART-PRODUCTION.md](../ART-PRODUCTION.md) "Spell icons").
- **The Gladiator** names `two-handed-arc` (its weapon attack, the class file's passive Two-Handed Arc), `spectacle` and `gladiator-emblem`; with its 19 abilities that is 22 icons (Break Free is shared and already painted). All 22 are painted, none pending: eight in step d and seven in a follow-up run after the quota reset (both with `scripts/gen-image.sh`), and the last seven (Champion's Guard repainted from a reworked subject after its first master was rejected, and six the image quota had stopped, HTTP 429) made by the user by hand in the Gemini web app from the same prompts and references ([assets/README.md](../../assets/README.md), part 3). `prepare_icons.py --check` finds every master.
- **The Nightblade** names `paired-blades` (its weapon attack, the class file's passive Paired Blades), `from-the-dark` and `nightblade-emblem`; with its 22 abilities that is 25 icons (Break Free is shared). All 25 are painted, none pending or rejected, made by the user by hand in the Gemini web app from prompts in the same template with the same references ([assets/README.md](../../assets/README.md), Nightblade icons). `prepare_icons.py --check` finds all 54 masters.
- **The Sunwarden** names `forge-hammer` (its weapon attack's forge hammer), `white-heat`, `sun-tithe` and `sunwarden-emblem`; with its 22 abilities that is 26 icons (Break Free is shared). All 26 are painted, none pending: 13 with `scripts/gen-image.sh` before the image quota ran out, and 13 made by the user by hand in the Gemini web app from the same prompts and references, Sun Tithe regenerated once from a tightened prompt ([assets/README.md](../../assets/README.md), Sunwarden icons). `prepare_icons.py --check` finds all 26 Sunwarden masters.
- **The Necromancer** names `ledger-of-souls`, `the-hollow-host` and `necromancer-emblem` (no weapon: its attack input casts Pallid Bolt); with its 21 abilities that is 24 icons (Break Free is shared). All 24 are painted, none pending, made with Meshy's image-to-image from prompts in the same template with the same references (below); Dread Visitation and Rend the Ward were remade once from tightened prompts ([assets/README.md](../../assets/README.md), Necromancer icons). `prepare_icons.py --check` finds all 24 Necromancer masters.
- **Another source (2026-12-16):** a master may also come from Meshy's image-to-image (model `nano-banana-2-1`) through the Meshy API, with the same three style references (`test/clout.jpg`, `test/blight.jpg`, `shared/break-free.jpg`) and the brief's prompt, as the Necromancer's did. It writes the same masters; provenance records the model and, where kept, its task ids.

## Alternatives considered

- **The script reads the TOML files itself.** Duplicates the loader's ownership and requirement rules in Python; the generated manifest keeps one source and is checked for staleness.
- **Icon id = ability id.** Ties file names to ability renames and forbids sharing art deliberately later; a separate id costs one line per ability.
- **Fail the gates on a missing prepared WebP.** Would block a class's data slice until its icons are painted; the symbol fallback and the script's failure cover it.
- **A corner tab or edge stripe for the role.** Against the user's UI taste (no one-edge accent stripes, no circles); the ground carries it without a shape.
