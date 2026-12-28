# Iteration log: December 2026, except the class kits

## 2026-12-14 — The user's melee reach (5 m), finisher Energy refund and Gladiator healing
- **Branch / Commit:** `auto/melee-reach` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/balance-pass-2` (#233), stacked
- **Lane:** A
- **Task:** the user: "melee range is too small, can we extend it to 5m"; "nightblade finishers should restore energy depending on how much dread was used"; Gladiator healing −30%; Millwheel and Broadside to 6 m; summons at melee reach.
- **Changes:** `melee_reach_mm` 5,000; `range_mm = "melee"` and a unit's `reach_mm = "melee"` resolved at load, with clear errors; 30 abilities and every summon follow it; bot rules that meant "in melee" read an ability's range (`range_of`, also on `EnemiesWithin`); Millwheel and Broadside 6 m; `spend_all.refund` (1 Energy per 4 Dread) on the four finishers; Victor's Draught −30%; rules version 41; texts, guides, snapshots, ABILITIES, TEMPLATE, BOTS, PROTOCOL, ADRs 0099 and 0108.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1564 Rust, 70 Python plus 10 under uv, 75 node, 113 Vitest files / 832 tests; headless winner 0; smoke 1139 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** two passes, no Critical or Important. Minor (fixed): the guide's decay wording, unit `"melee"` documented, `range_of` for area rules, Shadeslip's bot distance, the Necromancer doc's Ghoul reach, range error messages.
- **Learnings:** 16 games per pairing swing by several wins between runs (Nightblade vs Gladiator 1v1 went 8–8 then 1–15 with only the Gladiator's healing cut between); more seeds are needed before acting on one run.
- **Next Recommended Slice:** join this stack with the UI stack for one playtest line; the Necromancer.

## 2026-12-13 — Hotfix: Hollow Rend ended the session (aura contract)
- **Branch / Commit:** `auto/fix-aura-amount`
- **Base / PR:** `auto/balance-pass-1` (#227), stacked beside the Sunwarden's PRs
- **Lane:** A
- **Task:** the user's report: pressing Hollow Rend as the Nightblade "crashes the game".
- **Changes:** the client's `write_auras_json` publishes `amount` only for shields (a scaled or ambush damage over time, a leashed link, a threshold control's grace mark kept other values there, which the page's strict `isValidAura` refused, ending the session); an aura lengthened past its data duration publishes its time left as its duration; a shared fixture checked by a Rust test and a Vitest test; ADR 0064 note.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1515 Rust, 70 Python plus 10 under uv, 75 node, 113 Vitest files / 831 tests; headless winner 0; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important; every other `isValidAura` and snapshot check traced to a rules bound. Minor (left): stealth not in the fixture; a lengthened control's sweep stays full until its time falls to the data duration; a scaled DoT's real pulse is not shown.
- **Learnings:** the bridge contract had no test from the rules' side, only from the page's; a shared fixture now ties both, and a new class's first real play found what bots in headless runs could not.
- **Next Recommended Slice:** the class swap fixes, then the Sunwarden's icons and slice 3.

## 2026-12-13 — The user's request: class choice applies at once outside matches
- **Branch / Commit:** `auto/class-swap` (built in the worktree `/home/kskel/pitborn-classswap`)
- **Base / PR:** `auto/fix-aura-amount` (#230), stacked
- **Lane:** A
- **Task:** the user: "even in the hub it should immediately swap to the class I pick so I can set up my bars/UI/keybinds".
- **Changes:** protocol 43 (`SetClass`, `Hello.class`); the world swaps a hub player's unit at once (full reset; at most one a second, from server limits); a fallen hub player rises as their class; matches ignore it; rules 39; practice plays the chosen class; per-class action bars and slot keys with migration; Class tab text, BROWSER scenario, UI-REVIEW entry, ADR 0128.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1526 Rust, 70 Python plus 10 under uv, 76 node, 114 Vitest files / 839 tests; headless winner 0; smoke 1140 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** Important (fixed): no server limit on swaps; a Test flash and bars flip on every hub entry (now joins as the chosen class). Minor (fixed or recorded in the ADR): a delta test, anchors and zones on a swap, preferences version kept at 1 with reasons.
- **Learnings:** a client-side debounce is no limit; the hub's first snapshot is sent before any later message is read, so anything the first frame needs belongs in `Hello`.
- **Next Recommended Slice:** the Sunwarden's slice 3 and icons.

## 2026-12-14 — The user's bug reports: class picker overlap, slow rewards, Shadeslip facing
- **Branch / Commit:** `auto/user-bugs-1` (worktree `/home/kskel/pitborn-classswap`, which the user's local stack runs from)
- **Base / PR:** `auto/class-swap` (#231), stacked
- **Lane:** A
- **Task:** three bugs the user found playing the Nightblade and the Gladiator.
- **Changes:** `dock.css` and `PlayWindow.tsx` (the tab row keeps its height; only the panel shrinks and scrolls); the world reports a match result from the deciding tick, the door asks every second (`DoorConfig::match_check_every`), ADR 0088 and DEPLOYMENT amended; the client adopts the rules' heading after a teleport that turns the caster (online and practice), ADR 0106 notes the brief flip opponents may see.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1528 Rust, 70 Python plus 10 under uv, 77 node, 114 Vitest files / 839 tests; headless winner 0; smoke 1136 hash checks, 0 mismatches, 17/17 rejoins; `npm run build`; WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** no Critical or Important (rewards cannot be paid twice or for a wrong result; the heading is adopted only on the facing teleport). Minor (fixed): ADR 0088 wording, the DEPLOYMENT row, a doc comment, a stronger network test; the flip documented.
- **Learnings:** the client sends its own heading with every input, so any rules-side facing change must be adopted by the client or it is undone a tick later.
- **Next Recommended Slice:** a second-resource bar on unit frames (Dread, Zeal).

## 2026-12-14 — The user's request: a second-resource bar (Dread, Zeal) and the portrait icon fix
- **Branch / Commit:** `auto/second-resource-bar` (worktree `/home/kskel/pitborn-classswap`)
- **Base / PR:** `auto/user-bugs-1` (#234), stacked
- **Lane:** B
- **Task:** the user: "when playing nightblade there was no way in the UI to track dread"; and a screenshot of the crowd-control icon drawn as a square over the portrait socket.
- **Changes:** default frame positions (team list, target, focus) so none overlap at common sizes; unit frames draw a second resource in its own stone trough (colour by resource, a notch at the finishers' smallest minimum spend from data, the bar-text setting); frames with one grow and what sits under them moves; the portrait's crowd-control icon is clipped to the socket's opening under the rim; ADR 0094 amended; UI-REVIEW entry; BROWSER scenario 79.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1528 Rust, 70 Python plus 10 under uv, 83 node, 115 Vitest files / 847 tests; headless winner 0; `npm run build`; smoke and WASM clippy skipped by `--auto` for a page-only change, WASM clippy run by the implementer); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** Important (fixed): frames grew with a second resource, so they moved when the target changed class and the layout editor's previews could not show it (every frame now keeps the room); the default player frame and team list overlapped more (moved; the default target and focus also overlapped the player frame below 1920 wide, fixed, with a test over 1280×720, 1366×768 and 1920×1080). Minor (fixed): the trough's glow and art size, bar text computed once, the bare plaque's status.
- **Learnings:** the first version read as a loose strip at the frame's edge; a headless screenshot looked at before the user sees it caught it.
- **Next Recommended Slice:** join the class stack and this stack into one playtest line; the Necromancer.

## 2026-12-14 — Crossed Blades' cooldown 15 s (the user's decision)
- **Branch / Commit:** `auto/crossed-blades`
- **Base / PR:** `auto/join-stacks` (#237), stacked
- **Lane:** A
- **Task:** the user's decision after the 64-game Nightblade vs Gladiator measurement.
- **Changes:** `crossed_blades` cooldown 60 s → 15 s; kit file, tooltip snapshot, generated tables. Rules version unchanged (data-only, as earlier balance passes).
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1579 Rust, 850 Vitest, headless winner 0, WASM clippy; smoke skipped by `--auto` for a data-only change, run by the implementer); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** data-only, one number; the orchestrator checked the diff.
- **Learnings:** a defensive with a health-threshold bot rule barely uses a shorter cooldown (1.9 uses a 1v1 match); bot rules can hide a data change.
- **Next Recommended Slice:** the loading fix onto the joined line; the Necromancer.

## 2026-12-14 — The user's report: PC audio glitches during the loading screen (spread loading out)
- **Branch / Commit:** `auto/staggered-loading` (worktree `/home/kskel/pitborn-classswap`)
- **Base / PR:** `auto/second-resource-bar` (#235), stacked
- **Lane:** A
- **Task:** the user: "fix the initial loading problem breaking my audio, maybe don't load it all in parallel". The game has no audio; the page's main thread was saturated (every hub model, about 150 MB, fetched during the arena's own load).
- **Changes:** hub models load after the arena is ready, 2 at a time (`assets/data/loading.toml`); the hub cover waits while models still finish (60 s with no progress releases it); arena and model mips share one 6 ms per-frame budget; a long-task observer and per-phase timestamps under `loading` in `?debug` and in the telemetry startup report (optional fields; the door must deploy before the page, PROTOCOL).
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1534 Rust, Python, node and Vitest, headless winner 0, server build and smoke, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** Important (fixed): the hub cover could lift before its models were in on a slow connection, and late models' shaders were never swept. Minor (fixed): one shared mip budget, the observer stops at ready, tests for a failed load freeing its slot, PROTOCOL deploy order, the hub still's frame cap checked (217 of 1500).
- **Learnings:** headless software rendering measures the shape (peak requests 204–213 → 33, asset-phase long tasks 39 → about 10, longest 2.0 → 1.2 s), not the user's GPU; the new `loading` numbers let the user's own machine report it.
- **Next Recommended Slice:** merge into the joined line; the Necromancer.

## 2026-12-14 — Merge the loading fix into the main line
- **Branch / Commit:** `auto/join-loading` (a merge of `auto/staggered-loading` into `auto/crossed-blades`)
- **Base / PR:** `auto/crossed-blades` (#238); brings in #239
- **Lane:** A
- **Task:** keep one playtest line (as #237).
- **Changes:** no code conflicts; this log kept both sides.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1585 Rust and the rest, headless winner 0, smoke and WASM clippy as reported in the PR); `./scripts/build-web.sh` pass.
- **Fresh-Eyes Review:** a clean merge; the orchestrator checked it.
- **Learnings:** none new.
- **Next Recommended Slice:** the Necromancer's slice 1 (running, based on #238; it merges this line before its commit).

## 2026-12-15 — Fix: the second resource bar on units that do not use it, and its gap
- **Branch / Commit:** `auto/fix-second-bar` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/class-kits-summary` (#261)
- **Lane:** B (UI)
- **Task:** the user's report: the Dread-style bar showed on every unit (the training dummies' 0/100) and hung below the frame with a gap.
- **Changes:** a frame shows its second bar only when the class does something with the resource (an ability of its kit costs, spends, gains or reads it, a passive keys on it, or an aura, cast or heal pulse builds it). The hub's training dummies play the Test kit, which has carried an unused Toxicity since slice 0.5. Layout samples, whose class is unknown, keep the bar. The trough's stone tucks 4 px up under the frame's lower edge, behind its art and shadow, while the bar stays in front of them; the room below each frame shrinks by those 4 px plus the old 2 px gap, so frames and a two-resource frame's cast bar sit 6 px closer, with the same gaps as before. Checked in a headless screenshot of a static frame mock.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1875 Rust, 885 Vitest, headless, smoke, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass. The tucked trough first sat behind the frame's shadow and glows, so they washed over the bar's top edge; now only the stone goes behind. The log's claim of unchanged spacing corrected. Classes, `classId` and tests checked with no issue.
- **Next Recommended Slice:** Phase 3 step d (icons) when a source is chosen.

## 2026-12-15 — Every resource bar coloured
- **Branch / Commit:** `auto/resource-colours` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/fix-second-bar` (#262)
- **Lane:** B (UI)
- **Task:** the user's request: the resource bars should be coloured. Until now only Blood, Cadence and Life Essence had their own colour on the first bar; every other first bar was the same sky blue.
- **Changes:** each resource's colour is set on its track by data id, on whichever bar shows it, so its fill, spark and lit notch take it: Mana sky-4; Momentum ember-4 (spark gold-5); Energy gold-5; Dread arcane-4; Zeal gold-3; Suffering arcane-3; Souls teal-4 (was arcane-3, now apart from Suffering above it); Toxicity leaf-5 (spark ochre-1); Flux arcane-6 (spark sky-7); Blood, Cadence and Life Essence unchanged. A test checks that every offered class's resources have a colour, that a class's two bars differ, that none is health's leaf-4 and that no two resources share one. Proposed, to confirm with the user; checked in a headless screenshot of all nine classes' frames.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1875 Rust, 885 Vitest, headless, `npm run build`); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** none: a colour change in data-keyed CSS, checked by the new test and the screenshot.
- **Next Recommended Slice:** Phase 3 step d (icons) when a source is chosen.

## 2026-12-15 — The low resource warning only for pools spent down, in the bar's colour
- **Branch / Commit:** `auto/resource-colours` (worktree `/home/kskel/pitborn-sunwarden`), a second commit on #263
- **Lane:** B (UI)
- **Task:** the user's report: the Gladiator's empty Momentum pulsed the low resource warning, in sky blue.
- **Changes:** the warning now fires only for a first resource its class starts full and spends down (Mana, Energy). Builders that start empty or part-full (Momentum, Zeal, Flux, Suffering, Blood, Cadence, Life Essence) never warn. A class or resource the tables don't know keeps the old behaviour. The pulse glows in the bar's own spark and colour, not sky. Proposed, to confirm with the user.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1875 Rust, 886 Vitest, headless, `npm run build`); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** none: a small rule with a test for every class.

## 2026-12-15 — The user's two-resource frame art
- **Branch / Commit:** `auto/frame-two-troughs` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/resource-colours` (#263)
- **Lane:** B (UI art)
- **Task:** the user supplied frame art with a third trough for a class with two resources, with and without the portrait. Use it instead of the separate stone trough hung under the frame.
- **Changes:** the masters are in the gitignored `assets/ui/source/` (`unit-frame-two.png`, `unit-frame-bare-two.png`). `scripts/prepare_ui_art.py` prepares both: each is drawn as wide as its one-resource form, with its own pre-shrunk ladder and measured troughs (`.two-resources` blocks in `unit-frame-art.css`). The existing frame files come out byte-identical. A unit with a second resource wears that art, and its bar sits in the painted third trough. The trough cut from the bare art under the frame is gone. The forms are painted nearly alike in shape (2.862 against 2.851 for the portrait frame), so every frame now keeps only the fraction of a pixel between its form and the tallest of its kind, not the old 17.6 px of room. Frames and lists sit tighter, and the cast bar hangs 2 px below any frame. In a two-resource frame, the first bar's text is 8 px like the second's, since its trough is about half as tall. Checked in a headless screenshot of all four forms.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1875 Rust, 886 Vitest, headless, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass.
- **Fresh-Eyes Review:** one pass, no bugs found. It checked the removed variables, frame sizes, mirrored frames, the ladder pattern, the bare width and the measured troughs against the masters. ADR 0094, UI-REVIEW, BROWSER scenario 79 and a test comment still described the old trough; all updated.
- **Next Recommended Slice:** Phase 3 step d (icons) when a source is chosen.

## 2026-12-15 — The thin resource bars' text fitted to their troughs
- **Branch / Commit:** `auto/frame-two-troughs` (worktree `/home/kskel/pitborn-sunwarden`), a second commit on #264
- **Lane:** B (UI)
- **Task:** the user's report: in the two-resource frame, the resource text overlapped the thin bars.
- **Changes:** each thin resource bar (both bars in a two-resource frame) is a size container. Its text is 136% of the bar's inner height, so the digits (about 0.72 em) fill the trough's inside, nudged down past the font's descender room. A tight dark outline replaces the drop shadow. The finisher notch keeps to the rims (2 px, 1 px out). At the frame's base size the digits are about 4.5 px tall, the most a 6.5 px trough holds; a larger layout scale enlarges them with the frame. Checked in headless screenshots at 1× and 3×.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1875 Rust, 886 Vitest, headless, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass.
- **Fresh-Eyes Review:** none: CSS sizing checked by screenshot and a test.

## 2026-12-15 — The thin bars' text centred whatever the font
- **Branch / Commit:** `auto/frame-two-troughs`, a third commit on #264
- **Lane:** B (UI)
- **Task:** the user's report: the first resource bar's text still sat too low, outside the bar. The fixed 0.1 em nudge suited the Linux headless font. On Windows (Inter if installed, else Segoe UI), the digits sit lower in the line, so the nudge pushed them out.
- **Changes:** the thin bars' text box is trimmed to its digits (`text-box: trim-both cap alphabetic`), so the bar centres them by their own height in any font, at 125% of the trough's inside height. Without the pulse (reduced motion), the low resource edge is now in the bar's colour, not sky. Checked in headless screenshots with the Windows Segoe UI files and with DejaVu Sans.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1875 Rust, 886 Vitest, 88 node unit tests, headless, `npm run build`, WASM clippy); `./scripts/build-web.sh` pass, with 19 font files in `dist/assets`.
- **Fresh-Eyes Review:** none: CSS centring, checked in two fonts and by a test.
- **Also in this commit, the user's request:** make the fonts the same on every OS and browser. The game now bundles its own fonts, Inter Variable for all text and JetBrains Mono Variable for codes and identifiers (`@fontsource-variable/*`, OFL-1.1, pinned; Latin and other subsets load by unicode range). They are imported before the Radix styles. `--font-sans` and `--font-mono` in `base.css` replace the system stacks (`Inter, ui-sans-serif, system-ui`; `ui-monospace, monospace` in eight places), and Radix Themes' font variables point at them. A new test checks that every `font-family` uses them. The lockfile gains only the two packages (the local npm's format churn reverted). `web/privacy.html`, a standalone page, keeps its system font.

## 2026-12-15 — Training dummies never fall
- **Branch / Commit:** `auto/dummy-never-dies` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/frame-two-troughs` (#264)
- **Lane:** A (rules)
- **Task:** the user's request: training dummies still heal to full but never go below 1 HP, so a rotation spammed on one is never cut off.
- **Changes:** in a hub world, a training enemy brought to 0 health keeps 1, once every blow of the tick has landed and before deaths are counted. It never falls, gives no kill or refund and stays a target. It heals to full at the end of the tick its combat timer runs out (6 s after the last blow, ADR 0112); before, it fell and stood up at full 5 s later. Players are unchanged. Rules version 49. ADR 0075 amended; BROWSER scenarios 35 and 61 updated. The hub test now checks that a minute of spam never fells it, that it reaches 1 health, that it stays hurt while in combat and that it is full the tick combat ends.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1875 Rust, 886 Vitest, headless, smoke 1139 cross-seat hash checks with 0 mismatches and 17/17 rejoins, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass, one High finding, fixed. The first version floored health only at the end of the tick, so within a tick that hit a dummy at 1 health it read 0. Auras landing with the blow, consumes and procs skipped it, and each hit's number was capped at 1. Health now stops at 1 where blows land, and hit numbers on a training enemy are their whole amount (tested). It found nothing after the floor that could leave a dummy at 0, no client divergence from the end-of-tick heal, and nothing that relies on dummies dying.
- **Next Recommended Slice:** Phase 3 step d (icons) when a source is chosen.

## 2026-12-15 — Clearer slot keys and mouse bindings
- **Branch / Commit:** `auto/mouse-binds` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/dummy-never-dies` (#265)
- **Lane:** B (UI)
- **Task:** the user's requests: "I can't really see the keybinds well on the action bar, can you make them clearer" and "I need to be able to use mouse keybinds, scroll up/down middle click".
- **Changes:**
  - **Slot keys:** each action slot's key is bold Inter, light with a dark outline, scaled with the slot (24%, at least 12 px). Before, it was the browser's 10 px monospace.
  - **Short labels:** `shortLabel` shortens the key: `SE`, `N5`, `M3`, `M4`, `M5`, `WU`, `WD`, `` ` ``. Only the first binding shows, and the tooltip names both.
  - **New binding codes:** `MouseMiddle`, `Mouse4`, `Mouse5`, `WheelUp` and `WheelDown`, plain or with Shift. Saved profiles keep them.
  - **Mouse buttons:** the input router takes the middle and side buttons as held keys, anywhere but a text field or a window. A bound button suppresses autoscroll and page back/forward.
  - **Wheel:** over the game canvas, a bound wheel turn is one press (at most one every 100 ms) instead of zoom. An unbound direction still zooms.
  - **Capture:** the bindings editor and quick binding capture mouse buttons and wheel turns. Left and right clicks never bind.
  - **Docs:** BROWSER scenario 81 is new, and the controls note and UI-REVIEW are updated.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1875 Rust, 891 Vitest, web build); `./scripts/build-web.sh` pass (315 resources).
- **Human Review:** the user approved the clearer keys ("much better approved", 2026-12-15) after testing on the local stack.
- **Fresh-Eyes Review:** one pass found three bugs, a cosmetic issue and a palette nit, all fixed. Each fix is tested except the dead `title`, which was removed.
  - **Hover cursor:** any mouse press cleared it, so a ground spell on a mouse button lost its aim point. Now only the camera's left and right buttons clear it.
  - **Wheel limit:** it relied on held state, which an action opening a panel cancels, so one gesture could fire twice. It is now counted by time, and its timers are cleared on dispose.
  - **Menu button:** the menu's own mouse button could not close it. It now does, as its key does.
  - **Cosmetic:** the dead `title` on the key label is gone.
  - **Palette nit:** a CSS comment is reworded.
- **Next Recommended Slice:** Phase 3 step d (icons) when a source is chosen.

## 2026-12-15 — Tooltip sections and colour
- **Branch / Commit:** `auto/tooltip-sections` (worktree `/home/kskel/pitborn-tooltips`)
- **Base / PR:** `auto/mouse-binds` (#266)
- **Lane:** B (UI)
- **Task:** the user's request: "the UI for the tooltips needs to be improved, needs to show the icon and color sections of the tooltip to be very clear."
- **Changes:**
  - **`TooltipCard`:** takes an `icon`, a `school` that tints the heading, per-fact tones (a resource or a school) and a `ready` status. It now orders heading, facts, description, status, footer.
  - **`markNumbers`:** marks the description's numbers.
  - **Spell tooltips:** show the spell's icon. The cost is in its resource's colour and the school in its own.
  - **Aura tooltips:** show their icon.
  - **Styles (`tooltip.css`):** sections, school and resource tones from the palette, and the spell card fitted to the tooltip so it never scrolls sideways.
  - **Docs:** ADR 0121 amended, BROWSER scenario 82 and UI-REVIEW.
- **Checks Observed:** `run-critics.sh --auto` exit 0 (1875 Rust, 893 Vitest, web build); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass found two bugs and four minor issues, all fixed. The first two are tested.
  - **Class guide:** it showed each icon twice, since its row already draws one. The card now takes `icon={false}` there.
  - **Number marking:** `markNumbers` coloured the comma or full stop after a number, and a digit inside a word such as "1v1". It now marks whole numbers only.
  - **Status case:** the status's uppercase spelled units as "3.2 S". It now keeps its case.
  - **Red flash:** the global cooldown and a cast of the player's own flashed red after every cast. They now show plain text with no badge.
  - **Unit tooltip:** it took the facts well. The well is now on spell cards only.
  - **Import:** a duplicate import is merged.
- **Next Recommended Slice:** Phase 3 step d (icons) when a source is chosen.

## 2026-12-15 — Shadeslip lands on the ground
- **Branch / Commit:** `auto/shadeslip-grounds` (worktree `/home/kskel/pitborn-plague`)
- **Base / PR:** `auto/tooltip-sections` (#267)
- **Lane:** A (rules)
- **Task:** the user's request: "I want shadeslip to put you on the ground if you press it mid jump."
- **Changes:**
  - **Data:** a `Teleport` effect gains `grounded` (default false). With it, the caster lands on the floor at the landing point: height 0, no rise or fall, momentum cleared as before. The jump is over, so it may jump again on the next tick. Shadeslip sets it; its tooltip says "on your feet even mid-jump". No other teleport changes.
  - **Rules:** the instant move (`Moving::Teleport`) carries the flag from the effect, a proc's teleport to the companion included. A teleport without it keeps the jump as before: the caster reappears at its height and rises or falls on, landing where it appeared on the tick the jump would have.
  - **Client:** no change. Casts are never predicted, so the prediction takes the landing from the snapshot (height and vertical velocity are on the wire) and replays the inputs since from the ground.
  - **Docs:** ADR 0106 amended (the user's request, 2026-12-15), ABILITIES §4.8 and the effect table, the Nightblade's design doc, BROWSER scenario 83 (pending human review); generated spell data regenerated. Rules version 50.
  - **Tests:** Shadeslip mid running jump lands on the ground where a cast from the ground lands, stays put and jumps again the next tick; the same at a hub training enemy; an ungrounded teleport (`test_shadestep`) keeps the jump tick for tick; `grounded` parses; the prediction replays a jump after the landing from the ground.
- **Checks Observed:** `run-critics.sh --auto --base auto/tooltip-sections` exit 0 (1879 Rust, 893 Vitest, headless, smoke 1138 cross-seat hash checks with 0 mismatches and 17/17 rejoins, web build, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass found no blocking bugs, two low findings and one doc inaccuracy, all fixed.
  - **Swallowed jump:** jump and Shadeslip pressed together from the ground lost the jump but still sent `Jumped`. A caster still on the floor now keeps its jump, and this is tested.
  - **BROWSER scenario:** it promised no bob online, but a cast is not predicted. It is reworded.
  - **ADR text:** the ADR's sentence on a same-tick jump is corrected.
  - **Checked and found fine:** flat floors everywhere (`height` is above the floor), no other airborne state, `grounded` only on `Teleport`, and the generated data matching.
- **Next Recommended Slice:** ask whether Threadwalk, Stepthrough and Sink to the Roots' teleport to the companion should land on the ground too; then Phase 3 step d (icons) when a source is chosen.

## 2026-12-15 — Pets and healing dummies in the hub
- **Branch / Commit:** `auto/hub-summons` (worktree `/home/kskel/pitborn-sunwarden`)
- **Base / PR:** `auto/shadeslip-grounds`
- **Lane:** A (rules)
- **Task:** the user's bug report: "there's a bug with summons in the hub, its not summoning my umbral, i also noticed this on the other classes not summoning their pets". `Arena::raise` returned early outside a match (ADR 0110 said hub worlds raise nothing). In the same slice, the user's decisions on room (20 players a world, a roster of 64) and their request for healing dummies: "I need healing dummies, that are friendly and health acts opposite of the enemy training dummies, starts 1 and when it reaches 100 will reset back to 1 after a second. make them have a green shade on the training dummy model and add 4 of them to Hub."
- **Changes:**
  - **Pets in hub worlds:** each pet takes a slot of its own (`Occupant::Summon`, team 0, a fresh fighter id): the first vacant slot, else a new one. A player has at most `summons.max_per_team` pets. Companions rise beside a standing player at the start of a tick. Pets swing at training enemies; players still never engage in a hub. A leaver's pets go with it, as do a player's when it changes class. A fallen or gone pet's slot is freed at the next tick's start, and the pet never stands up again.
  - **Room:** `MAX_ROSTER` 44 → 64 (the `u64` bit sets' ceiling, asserted); matches keep 44 (`MAX_MATCH_ROSTER`). `HUB_PLAYER_CAP` 40 → 20. A world is 20 players, 4 training enemies, 4 healing dummies and 36 pet places. In a full world a rising pet replaces the oldest pet of the player with the most, if that player has more than the raiser would; otherwise it does not rise (proposed). An arrival never fails for pets: it takes a gone pet's slot, else the fair-share rule's pet. This can only happen when fewer than 20 players hold more than 36 pets.
  - **Healing dummies:** four friendly posts (`Occupant::HealingDummy`, `hub::HEALING_POSTS`, a second row in the training yard, facing south). Each starts at 1 health, is pinned and never falls, and has no regeneration. Full, it stays full for `hub.healing_dummy_reset_ms` (1,000, data, proposed) and then drops back to 1, its auras cleared (proposed). The client shades the wooden dummy toward the palette's `leaf-4`; the HUD names them Healing Dummy 1–4, as friends.
  - **Wire and checks:** `WireOccupant::Summon` (3) and `HealingDummy` (4); `valid_hub_roster` checks both. The world server hides a blocked player's pets and scrubs pet orders at hidden slots. The client remaps pet owners, orders and engagement to local order and lists hub pets for the page. Rules 51, protocol 45.
  - **Docs:** ADR 0110 and ADR 0075 amended (dated sections, proposed parts marked), ADR 0057 (20 players), PROTOCOL (occupants, 64, protocol 45, frame sizes), BROWSER scenarios 35 (summon your pet in the hub) and 61 (green healing dummies).
- **Checks Observed:** `run-critics.sh --auto --base auto/shadeslip-grounds` exit 0 (1894 Rust, 896 Vitest, headless, smoke 1137 cross-seat hash checks with 0 mismatches and 17/17 rejoins, web build, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass, five findings, all addressed.
  - **High:** a healing dummy's reset timer was set when it filled and never cleared, but the roster check refuses a timer on a dummy that is not full. A health swap within the wait (Exchanged Hearts with a hurt Bloodbinder) left the server in a state clients refuse. The timer is now synced as the tick's last step: set while full, cleared as soon as it is not, so it starts over the next time it is full. Tested with Exchanged Hearts; the healing dummy tests now check the roster is valid every tick.
  - **Frame budget:** the worst-world test gave the 8 posts no auras and no wait, and the pets state a unit never holds. Posts now carry everything the roster check allows but a move (full shields, every DR window, lockouts, tempo, anchors, full health and the longest wait), and pets only what a unit may hold. Worst world 28,853 bytes, 30,741 with two-byte spell indices (2,027 under the limit); worst match with summons unchanged at 20,498 / 22,206.
  - **Stale docs:** `MAX_ROSTER`'s doc said 4 training enemies and 40 pet places (now 8 posts and 36); other 40/44 leftovers fixed (`MAX_HUB_PLAYERS`' doc, a client comment). Older dated BROWSER performance notes keep their 40.
  - **Test gap:** a world-server test now checks that a blocked owner's pets are hidden with them and that another pet's order and focus at the hidden player are scrubbed.
  - **Low, documented:** a replaced pet's slot is reused within the tick, and client prediction in local order may place a predicted pet in another slot than the server. Both are noted in ADR 0110 as a pop the next snapshot corrects.
- **Next Recommended Slice:** the user's browser check of scenarios 35 and 61 (pets in the hub, healing dummies); then Phase 3 step d (icons) when a source is chosen.

## 2026-12-16 — Hub fixes: healing dummies, free Shadeslip, latency, status words, the yard's rows
- **Branch / Commit:** `auto/hub-fixes`
- **Base / PR:** `auto/sunwarden-icons` (#270), stacked
- **Lane:** B (frame look, nameplates and the yard pending human review)
- **Task:** the user's reports on the test server after #269: "the healing dummies say disconnected... and my shadeslip still has a cooldown after using shade pact on them - shouldn't it skip the cd? Latency to the server now shows '...' instead of a number for some reason"; then "the cooldown starts when I shadeslip the shade pacted dummy, even though the cooldown should not start"; "Disconnected frame looks ugly and I don't want any text to wrap in the portrait, lets figure out a different way to put text that doesn't wrap ugly like that"; "place the enemy dummies in opposite positions to the healing dummies so they are lined up and clean, also don't number them, they all can have the same names"; "also make the enemy dummies face the healing dummies".
- **Changes:**
  - **Latency "…":** the page's status check (`parseStatus`) refused any seat of 6 or more, a match's bound. A hub player's seat is its slot, and since #269 the first eight slots are posts, so every hub status was refused and `rttMs` never reached the page (pings and pongs were measured all along). The bound is now 64. The user's FPS of 163 ruled out frame stalls.
  - **"Disconnected" healing dummies:** the server marks every slot no socket holds unattached. The client now counts only a player as disconnected (`receive_world`), and the page never marks a healing dummy so.
  - **Free Shadeslip:** a free cast (`free_at_aura`) now applies whether or not the spell is cooling down and never starts it (ADR 0114 amended, the user's decision; rules 52). `Arena::is_free_cast` is the public query. The action bar shows Shadeslip ready, with no sweep, while the free cast is there at the target. A network client keeps its own record of the free casts it spent (no ledger on the wire) and puts it on its rebuilt fighter. The probe became a hub test (ready and cooling, at a healing dummy), with a fixture test and a client test of the bar in a network hub session. Shade Pact's tooltip and the Nightblade guide say it.
  - **Status words:** the portrait socket shows only an icon with a number (control spell icon, lock and eye glyphs); the words go on one line across the health bar ("STUNNED 3.2", "NECROMANCY LOCKED 2.1", "UNSEEN", "DISCONNECTED"). Disconnected frames keep the art at full strength with empty troughs and a dimmed name; party members away look the same. A disconnected plate's name runs on one line.
  - **The yard:** training posts at x −12, −6, 6, 12 m, z −20 m, under the healing dummies, facing north at them (ADR 0075 amended; rules 52). Posts are named "Training Dummy" and "Healing Dummy", no numbers.
  - **Docs:** ADR 0114 and 0075 amended, ABILITIES, the Nightblade guide, BROWSER 35, 61 and 83 amended and 84, 85 added, UI-REVIEW entry.
- **Checks Observed:** `run-critics.sh --auto --base auto/sunwarden-icons` exit 0 (1901 Rust, 898 Vitest, headless, smoke 1135 cross-seat hash checks with 0 mismatches and 17/17 rejoins, web build, WASM clippy); `./scripts/build-web.sh` pass (315 resources).
- **Fresh-Eyes Review:** one pass, no blocking bugs; all addressed. The health meter's text now carries the status for screen readers ("Disconnected" alone for an unplugged unit); the client records a spent free cast only with the snapshot of the tick before; tests for a ready free cast recorded spent, a fresh pact freeing it again and a Welcome or new socket forgetting the record; ADR 0114's full-ledger wording; the socket's seconds on a black stone tablet below the icon, and health bar text above the fill's edge and spark with a dark outline.
- **Next Recommended Slice:** the user's browser check of scenarios 61, 83, 84 and 85 on the test server (redeploy client and world server together: rules 52); then the Necromancer's icons.

## 2026-12-18 — Weapons auto attack in the hub, at the enemy you chose
- **Branch / Commit:** `auto/hub-auto-attacks`
- **Base / PR:** `main` (base of `auto/teleports-stay-grounded`)
- **Lane:** A (rules and wire tests) + B (the hub attack slot, pending human review)
- **Task:** The user's playtest note "Autoattacks don't work in the hub?" ([BACKLOG.md](../BACKLOG.md)).
- **Changes:** It was true for every class with a weapon (Gladiator, Nightblade, Sunwarden) and by ADR 0099's own rule: the attack input was refused (`NoSwings`), a cast engaged nobody, the swing step skipped players. A player's weapon now swings there at the training enemy the player chose, by the attack input or a cast, and still never picks one by itself. `RULES_VERSION` 54; ADR 0099 and 0125 amended.
- **Checks Observed:** the 4 new tests of `tests/hub_world.rs` and the wire test of `arena-world` failed before the fix (`Err(NoSwings)`, "refused: NoSwings") and pass with it; `run-critics.sh --auto --base main` exit 0 (2056 Rust tests passed, 0 failed, 3 ignored; 111 + 10 + 8 Python tests OK with 12 skipped; 936 Vitest; headless `winner=Some(0)`; server smoke; WebGL2 WASM clippy; web build not selected); WebGPU WASM clippy clean.
- **Fresh-Eyes Review:** by the coordinating agent, after the above. Important: the snapshot decoder calls `valid_hub_roster`, so an older client would refuse a hub player's engagement as malformed; `PROTOCOL_VERSION` 47 (this branch had said no wire change). Stale lines that nobody swings in a hub corrected (ADR 0110, ADR 0125, ABILITIES, CLASS-MECHANICS, PROTOCOL, the `NoSwings` comment). Again after the fixes: `run-critics.sh --smoke --wasm` exit 0 (2056 Rust tests passed, 0 failed, 3 ignored; 111 + 10 + 8 Python tests OK with 12 skipped; 936 Vitest; headless `winner=Some(0)`; server smoke; WebGL2 and WebGPU WASM clippy clean; `tsc --noEmit` and `vite build` into a temporary folder, as the user's running game serves this worktree's `dist`).
- **Next Recommended Slice:** `auto/teleports-stay-grounded`.

## 2026-12-18 — Every teleport and swap lands on the ground
- **Branch / Commit:** `auto/teleports-stay-grounded`
- **Base / PR:** `auto/hub-auto-attacks`, stacked (base of `auto/refresh-keeps-cooldowns`)
- **Lane:** A (rules, prediction and session tests) + B (the landings, pending human review)
- **Task:** The user's playtest note "Teleports drop you mid air, you should stay on the ground, like we fixed for shadeslip" ([BACKLOG.md](../BACKLOG.md)).
- **Changes:** One place in the rules (`put_down`) puts whoever a teleport or swap moves on the floor: Stepthrough, Threadwalk, Sink to the Roots' rise, Misplace's target, both units of Crossing Seam and Trade Ground. The `grounded` option is removed. The client draws the player's own teleport where it landed at once (one under 2 m eased down out of the jump). `RULES_VERSION` 55; ADR 0106 changed.
- **Checks Observed:** the 2 new rule tests failed before the fix ("misplace: unit 1 hangs in the air", height 1060) and the 2 new session tests with the client fix turned off; all pass with it. `run-critics.sh --smoke --wasm` exit 0 (2059 Rust tests passed, 0 failed, 3 ignored; 111 + 10 + 8 Python tests OK with 12 skipped; 936 Vitest; headless `winner=Some(0)`; server smoke; WebGL2 WASM clippy); WebGPU WASM clippy clean; the web build's commands (`tsc --noEmit`, `vite build`) pass with the output in a temporary folder, not `--auto`, because the user's running game serves this worktree's `dist`.
- **Fresh-Eyes Review:** by the coordinating agent, after the above. A doc line of the removed `grounded` option still dangled in the generated spell types: removed. A jump pressed on the teleport's own tick had only Shadeslip's test: now one for the caster, a moved target and both units of a swap, which fails if the landing drops the jump. Again after the fixes: `run-critics.sh --smoke --wasm` exit 0 (2060 Rust tests passed, 0 failed, 3 ignored; 111 + 10 + 8 Python tests OK with 12 skipped; 936 Vitest; headless `winner=Some(0)`; server smoke; WebGL2 and WebGPU WASM clippy clean; `tsc --noEmit` and `vite build` into a temporary folder, as the user's running game serves this worktree's `dist`).
- **Learnings:** A test that walks every ability's effects in the data and fails for one it does not name keeps a rule like this true for later kits.
- **Next Recommended Slice:** `auto/refresh-keeps-cooldowns`.

## 2026-12-18 — A refresh mid match keeps and shows every cooldown
- **Branch / Commit:** `auto/refresh-keeps-cooldowns`
- **Base / PR:** `auto/teleports-stay-grounded`, stacked
- **Lane:** A (session, socket and action bar tests) + B (the bar after a reload, pending human review)
- **Task:** The user's playtest note "Cooldowns are reset on refresh, need to make sure this cannot be abused mid match to reset cds, hub is fine" ([BACKLOG.md](../BACKLOG.md)).
- **Changes:** The match server already kept a seat's whole fighter, so nothing could be gained; tests now pin it. One display was wrong: a refreshed page forgot its spent free casts and showed a spent Shadeslip ready under a running Shade Pact. `ServerMessage::FreeCastsSpent` (variant 11, `PROTOCOL_VERSION` 48) tells a joining player its own, right after `Welcome`. ADR 0114 changed, ADR 0044 noted. The hub still starts a refreshed page afresh.
- **Checks Observed:** the bar test failed with the client ignoring the message ("shown free, held by the server"), the two server tests with the server not sending it, and the tick-for-tick test with an attach that cleared cooldowns (a guard: the server had no such bug); all pass now. `run-critics.sh --smoke --wasm` exit 0 (2065 Rust tests passed, 0 failed, 3 ignored; 111 + 10 + 8 Python tests OK with 12 skipped; 937 Vitest; headless `winner=Some(0)`; server smoke; WebGL2 WASM clippy); WebGPU WASM clippy clean; `tsc --noEmit` and `vite build` pass with the output in a temporary folder, for the reason in the entry above.
- **Fresh-Eyes Review:** by the coordinating agent, after the above. The second free Shadeslip on Shade Pact's last tick, first left in the backlog, is a mid-match way past a cooldown: fixed in a commit of its own (`free_cast` ignores an aura with no time left, `RULES_VERSION` 56; its test failed before at "0 left"). The refresh test now starts with a spent charge and a free cast in the ledger, and runs during preparation and for a fallen fighter too; an attach made to give back only the charge, only the ledger or every cooldown fails it. ADR 0044 named talents, which no message carries. The message's version became 48. Again after the fixes: `run-critics.sh --smoke --wasm` exit 0 (2069 Rust tests passed, 0 failed, 3 ignored; 111 + 10 + 8 Python tests OK with 12 skipped; 937 Vitest; headless `winner=Some(0)`; server smoke; WebGL2 and WebGPU WASM clippy clean; `tsc --noEmit` and `vite build` into a temporary folder, as the user's running game serves this worktree's `dist`).
- **Learnings:** State the client works out from events dies with the page; whatever the HUD shows from it must be told again on joining.
- **Next Recommended Slice:** the user's other playtest notes ([BACKLOG.md](../BACKLOG.md)).

## 2026-12-18 — The Nightblade fights with a dagger in each hand
- **Branch / Commit:** `auto/nightblade-animations`
- **Base / PR:** `auto/refresh-keeps-cooldowns` (#284), stacked (base of `auto/nightblade-effects`)
- **Lane:** B (the animations, pending human review)
- **Task:** [Overnight goal, 2026-12-18]: complete the Nightblade's kit; its animations come first (the user's order), with the dagger faults the user named: sheathed blades touching the legs at rest, and blades through the leg in a jump.
- **Changes:** A class may have a `stance` (ADR 0138): the Nightblade's own idle, gaits and jump, and nine strikes for a dagger in each hand, 17 clips a body, made by `scripts/blender/dagger_clips.py`. Strikes land by 67 ms, play waist up over moving legs, and weapon swings alternate hands. A Call gesture was added beyond the agreed list, since the shared cast drove a blade through the hip.
- **Checks Observed:** `dagger_clips.py` on both bodies: every blade clear of the body, strikes over every gait and the jump included. Films of seven abilities in the native lab, male body only; the female only in Blender strips. Gates: the PR's checks section.
- **Fresh-Eyes Review:** one pass, no Critical; two Important fixed with tests (sheathing on the run restarted the gait; a standing strike was hidden by a fading running one), the minors fixed except that the same layered strike asked twice at once snaps. The wider blade check asked for found a real cut (the double strike on the strafe), fixed.
- **Learnings:** A gate wrapper must print the gate's own exit code: one that ended in a `grep` hid a failing Clippy. A test that expects "in 3 days" from exactly 3 days ahead fails when WSL's clock steps back: leave half an hour.
- **Next Recommended Slice:** `auto/nightblade-effects`.

## 2026-12-18 — The Nightblade's spell effects, dark and cinematic
- **Branch / Commit:** `auto/nightblade-effects`
- **Base / PR:** `auto/nightblade-animations` (#285), stacked (base of `auto/nightblade-ghost-bodies`)
- **Lane:** B (24 looks, pending human review)
- **Task:** [Overnight goal, 2026-12-18]: complete the Nightblade's kit with new effects, without asking; better whatever falls short of earlier decisions.
- **Changes:** All 22 abilities, the weapon swings and the shade's rising are second-generation looks in two matters, cold steel and torn black ink (the class doc's new "How it looks"). Three new sprite layers (`ink`, `ribbon-ink`, `blade-cut`); five that no look named were taken out, so the sheet is smaller than before (3.08 MB, was 3.45). The drawing code can mirror the left hand's swing, roll an upright sprite (`tilt`) and take an instant cast with only a `flash`. No rule changed.
- **Checks Observed:** `cargo test -p arena-client --lib`: 561 passed, 0 failed, 3 ignored. Every look filmed in the native lab, several in the sun as well; the weapon swings not. No browser was run. Gates: the PR's checks section.
- **Fresh-Eyes Review:** a fresh reviewer of the films passed 8 of 22 looks and named one or two faults in 14; all 14 were changed and filmed again by the agent (the stun's crown, states that trailed behind a running body, clean white hoops, Gloomscar drawn like Hollow Rend, flat cuts at the floor). No second outside verdict. A code reviewer found no Critical and three Important, all fixed: a stun's mark was not drawn on a target already bearing three others (older than this slice; controls are drawn first now, with a test seen failing without it), Nightburst's dark fell short of its 5 m, and Pall of Night's mist was far larger than its zone. Minors fixed: a timed cast must show something, the unused `crescent` projectile shape is gone.
- **Learnings:** An old-form test that failed caught a real omission (Hiltfall had lost its chop). "Unused" needs every field that can name a layer (`bend` too), not only `sprite`. A lasting state needs `space = "local"`, or a running body leaves it behind. With `fit`, every size is multiplied by the area's radius.
- **Next Recommended Slice:** `auto/nightblade-ghost-bodies`.

## 2026-12-18 — The Veil and Umbral Double's shade are drawn as shadows of the body
- **Branch / Commit:** `auto/nightblade-ghost-bodies`
- **Base / PR:** `auto/nightblade-effects`, stacked
- **Lane:** B (two looks, pending human review)
- **Task:** [Overnight goal, 2026-12-18]: the Nightblade's two placeholders, the glass capsule round a stealthed unit and the small teal body of Umbral Double's shade.
- **Changes:** `shade.rs` and `shade.wesl` draw any body, its hair, gear and weapons as a dark, see-through shadow: each mesh gets a twin in a shadow material while the mesh itself is hidden, so nothing of the body is changed and it comes back as it then is. The Veil uses it (ADR 0112 amended), and the shade, which is now lent its owner's look and stance at full size (ADR 0111 amended). The VFX lab follows a raised mirror with one more blow, so its repeated strike is seen. No rule changed.
- **Checks Observed:** `cargo test -p arena-client`: 570 passed, 0 failed, 3 ignored. Native lab films of both looks, close and at the game's camera. Every shadow pipeline was seen made behind the loading screen, none in the fight. No browser was run. Gates: the PR's checks section.
- **Fresh-Eyes Review:** one reviewer, code only: no Critical. Fixed: pinholes in a solid shadow, a shadow keeping the old mesh when model detail changes, a body drawn plainly for a frame when its unit went into shadow while its mesh waited on the loading screen, and the last owner's body showing when a shade's place passes to another's. Left for the human review: how a moving shadow looks with TAA, which the native lab could not draw.
- **Learnings:** Films showed no daggers until the prepared assets were made again (`ARENA_ASSETS_ONLY=1 ./scripts/build-web.sh`): a worktree's `web/public/assets` is ignored by Git and goes stale. The first shade of a round flashed the placeholder body while its kit spawned; only the film's single frames showed it.
- **Next Recommended Slice:** `auto/nightblade-sounds`.

## 2026-12-18 — Sounds for the whole Nightblade
- **Branch / Commit:** `auto/nightblade-sounds`
- **Base / PR:** `auto/nightblade-ghost-bodies`, stacked
- **Lane:** B (sounds, pending human review by ear)
- **Task:** [Overnight goal, 2026-12-18]: the second half of the Nightblade pilot, by the `spell-sounds` skill.
- **Changes:** 28 sounds for 22 abilities in `sounds.toml`, their recipes, the plan `scripts/audio/plans/nightblade.toml` and provenance in `assets/README.md`. The sound files stay out of Git (ADR 0135). The tool now names a take that is only bass (`thin`), records who picked (`choose --by`), and refuses a prompt over 450 characters before spending. In the client one press is heard once: what a shade repeats, and an aura another spell of the same cast lays, no longer sound beside it.
- **Checks Observed:** `cargo test -p arena-client --lib`: 572 passed, 0 failed, 3 ignored; the tool's 10 tests pass. Every chosen take is without a measured fault and above the score floor; in the mix under the films the attack of each blow falls within about 80 ms of the strike. 1,466 of the 3,000 ElevenLabs credits allowed were spent. Nobody has listened, and no browser was run. Gates: the PR's checks section.
- **Fresh-Eyes Review:** one reviewer, code only: one Critical (the new `thin` fault broke the tool's own test) and three Important (Hollow Rend and Twinfang Cut sounding Gloomscar as well, the shade doubling its owner's sounds, Hiltfall louder than the finishers), all fixed, both doublings with a test seen failing without the fix. Minors fixed: a take lost on the way counts against the budget, a pick of the user's survives a later `choose`, an agent may pick only among the well measured.
- **Learnings:** The score loves a low hum: the first round's picks were nearly all sub-bass that small speakers drop. A correction does not outweigh a prompt that itself says "deep". The loudness meter also overrates a pure hum, so quick ones needed a few dB more.
- **Next Recommended Slice:** the user's verdicts on the Nightblade, by eye and ear; then sounds for weapon swings.

## 2026-12-18 — An auto attack on the selected enemy only, and heard
- **Branch / Commit:** `auto/swings-follow-target`
- **Base / PR:** `auto/nightblade-sounds`, stacked
- **Lane:** A + B (rules; sounds pending human review by ear)
- **Task:** the user's two notes of the evening: attack only the current target and stop on deselecting; a sound for the weapon connecting.
- **Changes:** ADR 0099 and 0135 amended: an on/off auto attack that follows `InputFrame.target` (rules 57, protocol 49), no weapon of a player's picks an enemy, `[swings.<class>.hit]` in `sounds.toml`, `[swing.hit]` in a sound plan, two variations for the Nightblade's daggers (30 credits).
- **Checks Observed:** see the commit's gates; no browser was run and nobody has listened.
- **Fresh-Eyes Review:** one reviewer, reading only: one Important (the auto attack outlived its enemy, so the next unit selected was swung at unasked), five Minor, all fixed, the rules' ones with tests.
- **Learnings:** A rule "the weapon never picks" must exempt summons: a guard's AI sends it at nobody and relied on the pick; only a headless scenario caught it. The page's own `PROTOCOL_VERSION` must follow the server's.
- **Next Recommended Slice:** the ready and idle stances (`auto/ready-stance`), then weapon sounds for the Gladiator and the Sunwarden.

## 2026-12-18 — The simpler animations back, and a dagger hit that sounds real
- **Branch / Commit:** `auto/simple-animations`
- **Base / PR:** `auto/swings-follow-target`, stacked
- **Lane:** B (at the user's word; the result pending in the game)
- **Task:** the user, after playing: the auto attack logic is good, the animations are "basically all bad", the dagger sound "not real enough"; then "go back to the simpler animations for now" and "B is the best sound".
- **Changes:** The Nightblade's own clips, their scripts and the code that played them are gone, with the left hand's mirrored swings (one shared strike, one hand). An engaged enemy still draws the weapons. The dagger hit is the stab the user picked, three takes in turn; a plan's weapon hit is asked for as a recording, not as magic.
- **Checks Observed:** see the commit's gates; no browser was run by the agent.
- **Fresh-Eyes Review:** none: a removal, with the kept part covered by tests.
- **Learnings:** Clearance, planted feet and film strips all passed on movement no one would call human. Motion is judged moving, by a person, one clip at a time, before a library is built on it.
- **Next Recommended Slice:** the user's look at this in the game; then sounds for the Gladiator's and the Sunwarden's weapons, the same way.

## 2026-12-18 — A captured dagger slash for the Nightblade's auto attack
- **Branch / Commit:** `auto/nightblade-real-slash`
- **Base / PR:** `auto/simple-animations`, stacked
- **Lane:** B (the move approved by the user as a film: "looks good")
- **Task:** put the one slash the user picked from Meshy's library into the game as the right-hand auto attack.
- **Changes:** ADR 0139: `motion_clips.py` fits the move to both bodies; `swing_clip.rs` winds it up before the blow the rules will deal, and plays it on the upper body over a gait or a jump. No rule, server or wire change.
- **Checks Observed:** see the commit's gates; no browser was run by the agent.
- **Fresh-Eyes Review:** none yet; the user judges the movement in the game.
- **Learnings:** A long strike fits an instant hit when the hits are evenly spaced: wind up for the next one. A clip without curves for the legs is a layer without any mask.
- **Next Recommended Slice:** the user's look at it in the game, then the next move of their choice.

## 2026-12-19 — The slash on a body that stands like a person, and hands that hold the daggers
- **Branch / Commit:** `auto/nightblade-real-slash`
- **Base / PR:** `auto/simple-animations`, stacked
- **Lane:** B (worked out with the user in a live Blender; accepted by them in the game)
- **Task:** the user, after playing: the body is hunched and its arms bent at weird angles; then the armpits, the shirt's edge, the grip, and a shoulder and a wrist after the cut.
- **Changes:** ADR 0140: a stance over the captured move and a straight way back to the guard; both kits mended round the shoulders, her hem; a solved grip for the daggers, put on over every clip by the client, with the hand turned so the blades clear the legs. No rule, server or wire change.
- **Checks Observed:** see the commit's gates; no browser was run by the agent.
- **Fresh-Eyes Review:** the user, live, frame by frame.
- **Learnings:** Films at game size hid what a turning view showed in seconds. A joint limit is a better repair than a new pose: one set of limits serves the next moves too. After a new grip, measure every clip again, not only the one on the bench.
- **Next Recommended Slice:** the next move of the user's choice; a hold for the Gladiator's greatsword the same way.

## 2026-12-19 — The female Nightblade's stances, draw and sheathe, and a face that moves
- **Branch / Commit:** `auto/nightblade-idles`
- **Base / PR:** `main`
- **Lane:** B (worked out with the user in a live Blender; accepted there, pending in the game)
- **Task:** the user: idle animations that are not stiff, from the one in the game; the unsheathing and sheathing they loved, back; eyes, brows and eyelids repaired.
- **Changes:** ADR 0143: a third clip library, for the female only; `stances.rs` picks the stance and the move between two; weapon sockets and a face that clips move; `face.py` on her kit. No rule, server or wire change.
- **Checks Observed:** see the commit's gates; filmed in the VFX lab; no browser was run by the agent.
- **Fresh-Eyes Review:** the user, live, frame by frame, in Blender.
- **Learnings:** Export what was accepted, not the recipe: the library is made from the accepted poses and measured against them. A node that one clip moves needs a curve at rest in all the others, or a blend leaves it where it was.
- **Next Recommended Slice:** the user's look at it in the game; then the male's, at their word.
