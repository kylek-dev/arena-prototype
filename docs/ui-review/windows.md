# UI review: windows, menus and settings

2026-12-12: **pending human review.** Class choice ([ADR 0097](../decisions/0097-class-choice.md), slice 0.7 of the class kits plan). What to check:

- **Play window, Class tab.** A fourth tab, **Class**: Melee, Caster and Healer headings with three classes each, then Testing with the **Test kit**. Each entry shows its name in its class colour (Gladiator ember, Nightblade and Necromancer arcane, Sunwarden gold, PlagueDoctor ochre, Riftcaller sky, Wildkeeper leaf, Bloodbinder ember, Tidesinger teal, Test kit grey), the role and resources (`Caster · Mana and Toxicity`) and one sentence on the class. The chosen entry has a full border in its class colour and a light tint of it; no edge stripes, no circles, square corners. Check the colours read on the stone and the entries fit the window width.
- **In development.** The eight classes without a kit say "In development", look dimmed, and cannot be chosen by click, Enter or Space; with a screen reader they are announced as "…, in development". Only PlagueDoctor and the Test kit can be chosen today.
- **Keyboard (ARIA radio pattern).** Tab reaches the chosen class; the arrow keys, Home and End move to the next class that can be chosen and choose it, skipping those in development. With the mouse, choosing a class hands the keys back to the game as the other Play window buttons do.
- **Queue and Host tabs.** A **Class** line with the chosen class's name in its colour and **Change** (which opens the Class tab); also shown to a party member who does not lead.
- **Custom lobby.** A **Your class** row above the teams with **Change class**, which opens the picker in the lobby (two or three columns at the lobby's width) and **Done** to close it.
- **Challenges.** The card for a challenge received and the card for one's own waiting challenge have a **Your class** list (classes in development listed but disabled; the chosen name in its colour). After choosing from the list, the keys go back to the game (W walks).
- **Saved choice.** Reload the page: the chosen class stays chosen (per browser, not per account).
- **Refusals.** If the server refuses a class, the Play window, lobby or challenge card says the class is unknown or in development.
- **Own kit on the bars.** In a match as PlagueDoctor, the spellbook lists only Pulse, Rift Bolt, Quell and Mend, and action bar slots holding test spells show empty (they come back as the Test kit). Practice still plays the Test kit.

Automated Rust, DOM and domain tests passed locally; no browser was launched and no rendered pass is claimed.

2026-12-13: **pending human review (Lane B).** Class guide ([ADR 0124](../decisions/0124-class-guide.md), slice 2.5 of the class kits plan; the look is proposed, palette colours only, sans-serif). A **Class guide** window opens in the window dock, the dock's size and place: the class's name in its class colour, with the window's border tinted in that colour all round (no one-edge stripe), "In development" for a class without its kit, its role and resources, its summary, then Role, Resource, How to play (Opener, Burst window, Defensive trade, Reset), Strengths, Weaknesses and How to beat it (square markers, no round bullets), and Abilities: each ability's icon (or symbol) in a square stone frame beside its tooltip filled at that class's pool. A guide not yet checked against the class's kit says it describes the planned kit (every roster class today; the PlagueDoctor still plays the shared four spells). Previous, Next and a list by role at the foot move between classes (the classes the picker shows; `test_melee` never appears); × or Escape closes it. Open it from: the Play window's Class tab and the custom lobby's "Change class" (the button under the picker, "Test kit guide" for the chosen class; over the lobby the guide draws above it, Escape closes the guide first and it closes with the lobby), the spellbook (S, "Class guide" under the spells), a unit's menu (right-click the target frame, or **Shift+right-click** an arena frame or enemy nameplate; a plain right-click there still focuses) and the death recap ("Class guide" on the killing-blow line, for the killer's class). What to check, in both the WebGPU and WebGL2 builds:

- **Readable.** The text fits the window at 100% and 60% interface scale; the sections read in order; the tooltips under each icon line up and their facts blocks are legible.
- **Class colour.** Each class's name reads in its colour on the dark window (Nightblade and Necromancer violets, Riftcaller sky, Bloodbinder red); the border tint is visible but quiet and runs round all four sides. **Check the dark swatches especially:** the PlagueDoctor's `ochre-1` and the test kit's `night-11` may be too dark to read on the window; if so, the class colour needs a lighter swatch (the user's choice).
- **Entry points.** Each entry point opens the right class; the enemy's menu and the recap offer "Class guide" for a visible enemy but not for one hidden in stealth; Shift+right-click is discoverable enough (or say what would be).
- **Faithful.** The text matches its class file in `docs/classes/` (shortened, nothing new).

Automated tests passed locally (the loader's guide checks and the shipped guides, the generated table carrying them, the page's guide list, stepping and notices, the window's sections, abilities and tooltips, its navigation and Escape, the three entry points and the fixture and hidden-unit exclusions); no browser was launched and no rendered pass is claimed.

2026-12-17: **pending human review.** Settings → Graphics → Effects has a new row, **Camera shake** (0 to 100%, [ADR 0133](../decisions/0133-camera-shake.md)), the same slider row as Interface scale. Check: it reads 100% (0% with the system's reduced motion on) until moved, is kept after a reload, stays as it is when a preset is picked, and goes back with **Reset graphics**. Vitest tests cover the preference; no browser was run.

2026-12-21: **built, pending the user's look.** The forge and the weapon glow picker ([ADR 0150](../decisions/0150-weapon-glows.md)), in the Inventory window. To look at:
- the Forge's rows (rarity, price, Owned) and its result line after forging;
- a glow you cannot afford: its button off, the shortfall on hover;
- the picker for the Nightblade (two hands), the Gladiator (one) and a caster (none);
- your fighter changing its glow at once when you pick one.
The agent captured the window in headless Chromium over a fixture door; no logged-in browser session was run.

2026-12-21: **built, pending the user's look.** The Inventory in tabs, the bags, Titles, Infusions and the Character window ([ADR 0153](../decisions/0153-inventory-tabs-bags-and-character-window.md)), an overnight run. To look at:
- the Inventory window (**I**): five tabs (Bags, Infusions, Forge, Titles, Collection) and the level bar with Marks, Glory and Materials in the footer under each; whether five tabs fit the window's width at your interface scale;
- **Bags:** the 4×8 grid of square slots, the painted dye and banner icons at 40 px, each slot's rarity edge, the tooltip; dragging an item to an empty slot and onto another item (a swap), the icon following the pointer; the arrangement surviving a reload; a new drop landing in the first empty slot; from the keyboard (Tab to the grid, arrows, Enter, Escape);
- **Infusions:** the tiles per hand (None and each owned infusion, the worn one edged in gold), the tiles' colours, which stand in until the infusion icons arrive; "Infusion" everywhere a player reads (drop notices, chat, tooltips), no "weapon glow" left;
- **Titles:** "Shown as" with your name, each title before or after it, choosing one and None (needs the other agent's `POST /api/title`);
- **Collection:** the rarity groups with icons (spell looks show their spell's icon), the drop rates;
- the **Character** window: from **U**, the launcher's **U** and Escape → **Character**; your name with its title, the level, the three brackets;
- the 13 dye and banner icons themselves (assets/README.md): the Plain Pennant came out a square flag, and the Black Stone Banner's emblem reads as a framed square.
The agent captured both windows in headless Chromium from the dev lab over a fixture door (`/dev/inventory.html`, screenshots in `D:\Documents\inventory-review`); no logged-in game session was run, and nothing was looked at in the WASM client.

2026-12-24: **built, pending the user's look.** One home for each thing ([ADR 0192](../decisions/0192-one-home-for-each-thing.md), BROWSER.md scenario 134): class and guide in the Character window, ranked standings in Play, 120 bag slots with the drop rates over them, no Collection, Forge or Weapons. The agent looked at every changed window in headless Chrome from the dev labs over a fixture door, at 1920×1080 and 1024×600; no logged-in game session was run.

2026-12-25: **pending the user's look.** Short texts everywhere and the custom lobby in the stone kit ([ADR 0198](../decisions/0198-interface-text.md), BROWSER.md scenario 143). To look at: whether a text is now missed anywhere, the refused-cast words in a fight, "Damage" for the Ruin stat, and the lobby at 1920×1080 and 800×600 with six players.

2026-12-25: **built, pending the user's look.** Every spell text rewritten and passives with a text ([ADR 0121](../decisions/0121-tooltips-from-data.md) as amended; where entries above quote a tooltip or say passives have none, this one replaces them). To look at, in the spellbook and the Character window's class guide:
- the texts themselves: short, true, still telling a class apart without the story lines;
- "Instant, off the global cooldown" as the Cast fact;
- each class's Passives, now with what they do beside the icon.
