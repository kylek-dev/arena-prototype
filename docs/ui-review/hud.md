# UI review: HUD, frames, bars and tooltips

2026-12-05: **reviewed by the user in their browser; merging approved.** The effects stack (ADR 0064: test spells, player and unit frame buffs and debuffs, crowd control portraits and alert), the dressed hub (ADR 0063), shadows and sky light (ADR 0065), procedural scenery (ADR 0066) and the WebGPU build (ADR 0067), on `feat/scenery-lighting-webgpu`. Their feedback, fixed before merge: aura icons a little small, their times cluttered over the icon and a text cursor over them (icons larger, times underneath, no I-beam); the hub's sun extremely bright (the hub's own exposure, EV100 10); every cooldown hanging at 0.1 s in the hub (the local WSL clock runs about 8% slow, so the page now converts timers with the measured server rate). Browser scenarios 47–53; the individual checklist items and the renderer were not itemized.

2026-12-12: **pending human review.** Shields on the HUD ([ADR 0103](../decisions/0103-shields-and-modifiers.md), slice 1.4 of the class kits plan). The shield test spells (`test_ward`, `test_clot_ward`, `test_hide`, `test_tithe_ward`, `test_guardbreak`) are on the `test_melee` fixture only: seat it with `POST /dev/match?team_size=1&classes=test_melee,test_melee` on a `--dev` world server and put them on the bars from the spellbook. What to check, in both the WebGPU and WebGL2 builds:

- **Absorb band.** Cast Test Ward on yourself while hurt: the player frame's health bar shows a hatched pale-sky band (`sky-5` to `sky-7`) starting where the health ends, as wide as the shield is against your maximum health (6,000 of 30,000 is a fifth). It never reads as health, sits under the bar's text, and shrinks as hits drain the shield; it vanishes when the shield breaks, is stripped or expires.
- **Overfull.** At full health the band lies over the right end of the bar instead of past it; it is never drawn past the bar's edge.
- **Adding shield.** Cast Test Tithe Ward on yourself several times: the band grows with each cast up to a fifth of the bar (its own cap), then stops growing.
- **Other frames and nameplates.** The target, focus, team and arena frames and the world nameplates draw the same band for their unit; a disconnected unit's frame does not.
- **Tooltips.** The unit tooltip lists **Absorb** with the total; the shield's aura icon tooltip says "Absorbs 6,000" (the amount left).
- **"Absorbed" text.** Strike an enemy whose shield takes the whole blow: the floating text says **Absorbed** in sky blue, a little smaller than the numbers, in its own lane. A blow that breaks through shows only the health number.

Automated Rust, DOM and domain tests passed locally; no browser was launched and no rendered pass is claimed.

2026-12-12: **pending human review (Lane B).** Summons and companions on the HUD ([ADR 0111](../decisions/0111-companion-relays-and-mirror.md), slice 1.10c of the class kits plan; the look is proposed, palette colours only). A match's summons now have tags (`Summon{n}`), smaller nameplates in their side's colour, combat text, click and Tab targeting (Tab picks enemy players first, then enemy summons; an untargetable shade is never picked), and a pet frame under the player frame: one row a summon you own, your companion first, each with its name, order (Heel, Harry, Guard, Hold; Free or Attack for other summons) and health on the frames' textured bar, or "Regrows in n s" while a killed companion waits; a row click targets it, and a focus on a summon stays while it stands. While a heal goes through your hound, a thin teal beam (an enemy's: ember) runs from the hound to the target (a placeholder for the relay thread). The test spells are on the `test_melee` fixture only: seat it with `POST /dev/match?team_size=2&classes=test_melee,test_melee,test_melee,test_melee` on a `--dev` world server and put `test_call_hound`, `test_send`, `test_relay_mend`, `test_bowl`, `test_oath`, `test_trade`, `test_rise`, `test_gnaw`, `test_umbral`, `test_bloom` and `test_raise` on the bars from the spellbook. What to check, in both the WebGPU and WebGL2 builds:

- **Pet frame.** Test Call Hound shows a "Test Hound · Heel" row under your frame; Test Send on an enemy reads Harry, on an ally Guard, on yourself Heel. Killing the hound (an enemy's Test Burst) shows "Regrows in 25s" counting down, then the row fills again. Test Raise adds Ghoul rows after the hound. Each row sits in a black stone border like the other frames (an obsidian edge with a grey bevel, teal inside when the row's unit is your target). If the ally the hound guards falls, the row goes back to Heel. Check the rows sit cleanly under the player frame at small and large HUD scales and in the layout editor (the rows hide there).
- **Plates and targeting.** Summon plates are smaller than players' and in the right side's colour; clicking a summon or its plate targets it and the target frame shows it; Tab reaches enemy summons only after the enemy players in the cone; Test Umbral's shade is never Tab-picked and an enemy's click on it is refused.
- **Relay thread.** Test Relay Mend on an ally beyond 30 m whose guarding hound is near it draws the beam for the cast's second; it goes when the cast ends.
- **Combat text.** Hits and heals on summons float over them like over players.
- **Unchanged.** The party and enemy frames, scoreboard, seat count and spectator view still list players only; no console errors from either seat (team B included).

Automated Rust, DOM and domain tests passed locally; no browser was launched and no rendered pass is claimed.

2026-12-12: **pending human review (Lane B).** Charges and modified spells on the action bar ([ADR 0114](../decisions/0114-procs-and-modifiers.md), slice 1.13a of the class kits plan; placeholder looks, palette colours only). A spell with charges shows the charges it holds as a small gold count in the bottom-right corner of its slot; the slot stays ready while any charge is left; with none, it greys and the cooldown sweep shows the time to the next charge. While a buff changes a spell (instant, stronger, cheaper, a shorter cooldown, a splash) its slot gets a gold rim (a school lockout's or an unusable slot's rim shows instead while either holds), and its cost and cast time are the changed ones. A spell's tooltip ends with its charges, shared cooldown, kill refund and free cast (Test Lunge, Test Quickdraw). Proc and ability-modifier buffs show in the aura rows like any buff. The proc test spells (`test_retort`, `test_drill`, `test_quarantine`, `test_rally`, `test_bell`, `test_quickdraw`, `test_lunge`) are on the `test_melee` fixture only: seat it with `POST /dev/match?team_size=2&classes=test_melee,test_melee` on a `--dev` world server and put them on the bars from the spellbook. What to check, in both the WebGPU and WebGL2 builds:

- **Charges.** Test Quickdraw shows 2; each cast lowers it, the slot stays ready at 1, and at 0 it greys with the sweep until a charge returns and the count goes up. The count reads against the icon without hiding the keybind.
- **Modified.** Under Test Rally, Test Quickdraw gets the gold rim and casts at once; under Test Bell, Test Lunge's Mana cost on the bar halves. The rim goes when the buff ends, and does not read as the GCD, a proc glow or a range warning.

Automated Rust, DOM and domain tests passed locally; no browser was launched and no rendered or networked pass is claimed.

2026-12-12: **pending human review (Lane B).** Channel bars ([ADR 0115](../decisions/0115-channels-and-casting-while-moving.md), slice 1.13b of the class kits plan; the look is proposed, palette colours only). A channel's cast bar drains from full to empty instead of filling, in deep to bright teal (`teal-2` to `teal-5`, the spark `teal-5`) rather than the cast's gold, and the frame bars (player, target, focus, team, spectator) carry faint dark notches between its pulses; nameplate bars drain in teal without notches. Its ending (completed, cancelled, interrupted) plays as a cast's does, in teal, starting from where the drained bar stood (never jumping back to full), a completed one flashing and bursting teal. Others see a channel as they see casts. The channel test spells (`test_millwheel`, `test_floodtide`, `test_wake`, `test_draught`) are on the `test_melee` fixture only: seat it with `POST /dev/match?team_size=2&classes=test_melee,test_melee` on a `--dev` world server and put them on the bars from the spellbook. What to check, in both the WebGPU and WebGL2 builds, with some latency (the `?debug` overlay shows corrections):

- **Draining.** Test Floodtide's bar starts full and empties steadily over 4 s with 7 notches; Test Millwheel's with 3, Test Wake's with 1. A plain cast (Rift Bolt on the `test` class) still fills in gold. The two never read alike at a glance, and the notches read as pulse marks, not as a broken bar.
- **Walking.** Walk during Test Millwheel: you move at 70% speed with no rubber-banding and no corrections counted, and full speed returns the moment it ends. Walking during Test Floodtide ends it; Test Draught's 1 s cast completes while you walk.
- **Ending.** Pressing another spell mid-channel ends it (cancelled drain) and casts; Escape cancels it; an enemy's interrupt or stun shows it interrupted.

Automated Rust, DOM and domain tests passed locally; no browser was launched and no rendered or networked pass is claimed.

2026-12-13: **pending human review (Lane B).** Spell tooltips from the data ([ADR 0121](../decisions/0121-tooltips-from-data.md), slice 2.2 of the class kits plan; the look is proposed, palette colours only, sans-serif). Every spell tooltip (action bar slots and the spellbook) now reads its text from the data's `tooltip` template with its numbers filled in (or, for a test spell without one, a description from its effects), and closes with one facts block in the same order on every spell: Cost (with the resource's name from the data), Cast (Instant, a time, a channel's length and pulses, or Passive), Cooldown (with charges), Range, School, then for those that have them Area (shape, side and cap), Dispel (always the type, or "Cannot be dispelled") and Diminishing returns. The facts are label and value rows (small muted capitals beside the value) between the card's two hairlines instead of the old three-column grid, and the card is 300 px wide; the old Damage/Heal and Lockout facts moved into the text. A buff that changes the spell shows its live cost, cast time and cooldown. Unit frames' resource bar shows the class's first resource (no Mana assumed; unchanged for every class today). Play the default `test` class and the `test_melee` fixture (`/dev/match?classes=`) and hover spells on the bar and in the spellbook. What to check, in both the WebGPU and WebGL2 builds:

- **Readable.** The rows line up, long values (an area, a cost with a finisher's spend) wrap without crowding, and the card stays inside the window at the smallest and largest UI scales and near screen edges.
- **Words.** The filled text reads naturally (units, plurals, "15% of their maximum health"), and the auto descriptions of the fixture spells are acceptable stand-ins until kits write templates.
- **Facts.** Whether this set and order are the right ones before Phase 3 (GCD, line of sight, a target line?).

Automated Rust, DOM and domain tests passed locally; no browser was launched and no rendered pass is claimed.

2026-12-13: **pending human review (Lane B).** Combat log and death recap ([ADR 0123](../decisions/0123-combat-log-and-death-recap.md), slice 2.4 of the class kits plan; the look is proposed, palette colours only, sans-serif). **L** opens and closes the combat log (Settings → Key bindings → Interface: "Combat log"), a panel at the right above the action bars, in a black stone border (as the pet frames') over a light night tint so the arena shows through; no circles, stripes, avatars or brown. Each line leads with its spell's icon (or symbol) and reads like "Thornbind (Riven) roots you for 3 s — Root DR 1/3", "Your Haft Strike hits Riven for 2,400 (Martial) — 600 absorbed", "Your Kinbond moved 300 damage to Tamsin" or "Test Fever spread from Alder to Brin"; damage you take is ember, healing green, control violet, deaths gold. Chips filter Damage, Healing, Control and Auras (deaths always show) and All / Me / Target; a third chip cycles the height Short → Medium → Tall; Close shuts it. It draws the newest 200 lines and stays at the newest unless you scroll up; it hides while the layout editor, quick binding, a key capture, the menu or settings are open. When you die the **death recap** opens by itself in the middle of the screen: "You died", the window covered (the last 10 s), the killing blow with its icon and amount, damage taken, absorbed and healing taken, the top three damage sources with a share bar, the crowd control and interrupts on you, the auras the death cleared (debuffs ember, buffs green, each with its caster and time left) and a timeline with each line's seconds before the death. Dismiss closes it; **K** reopens it (and closes it). After the match the scoreboard lists every death the log saw ("You · 0:42", "Brin · 1:05"); each opens its recap above the scoreboard. Play the default `test` class in practice (die to the bot, or let Blight and Mark of Ruin run out your health), a `--dev` 1v1 or 2v2 (`POST /dev/match?team_size=2`) from both seats, and the `test_melee` fixture for links, spreads, shields and moves (`classes=test_melee,test_melee`). What to check, in both the WebGPU and WebGL2 builds:

- **Readable.** Lines are short enough at 100% and 60% interface scale; the colours tell what you took from what you dealt; icons line up.
- **Hiding.** With Test Veil on an enemy out of your detection radius, nothing in the log places it (no area hits on it, no casts, no tether events), and its death lists no cleared auras to you while its teammates (and a spectator) see them.
- **Placement.** The panel does not cover the action bars, chat or unit frames at any height; the recap is readable over the arena and over the scoreboard.
- **Recap.** The numbers add up against the log; the killing blow is the last blow you saw.

Automated tests passed locally (the sim's death auras, the protocol's hiding and golden frame, the client feed's JSON, the page's line, filter, ring and recap maths and the panels); no browser was launched and no rendered pass is claimed.

2026-12-13: **pending human review (Lane B).** The weapon attack slot ([ADR 0125](../decisions/0125-attack-input-per-class.md), Phase 3 Gladiator step b; the look is proposed). For a class with a weapon (today only the `test_melee` fixture is playable; the Gladiator once it is), the action bar's attack slot (the slot holding Pulse) shows a crossed-swords symbol (U+2694 in text presentation) in place of Pulse's icon (or the weapon attack's painted icon, `attack.icon_id`, once step d prepares one), an "Attack" tooltip with its key and, when refused, the engine's reason ("Select an enemy", "Weapons rest here"), greyed like an unusable spell while refused. Pressing it sends the attack input alone. Check:

- **Symbol.** The crossed swords render as a glyph, not an emoji, at the slot's size, and read as "attack" beside painted spell icons (or say what icon it should have).
- **Tooltip.** The text and the refusal footer read clearly.

Automated tests passed locally (the class table's attack per class, the slot's weapon detection, the attack slot sending field 2 alone for a weapon class and the basic spell's cast for a caster, a refusal sending nothing). No browser check was run.

2026-12-14: **pending human review.** A second resource bar on unit frames ([ADR 0094](../decisions/0094-health-at-scale.md) as amended 2026-12-14, the user's report "when playing nightblade there was no way in the UI to track dread"; [BROWSER.md](../BROWSER.md) scenario 79). A unit whose class has a second resource (Nightblade Dread, Plague Doctor Toxicity, Necromancer Souls) shows it in its own stone trough under the frame (cut from the bare frame art's resource trough, about 60% of its height; no new art). Every unit frame keeps that trough's room below it (about 24 px), so a frame's size and place never change with the unit it shows; the default team list moved down (y 0.24 to 0.40) to clear the player frame down to 1280×720. Without the portrait, a crowd-controlled frame's name plaque shows the control's icon and time beside the name (its name is in the button and tooltip). The same change fixes the user's report of 2026-12-14 that a crowd control's icon drew as a square over the round portrait socket: it now fills the socket's inner opening, clipped round and dimmed, with the label and time over it. What to check, in both the WebGPU and WebGL2 builds:

- **Look.** The thin bar sits in a stone trough like the bars above, with their insets, its fill in the bars' black border, inner shadow and texture; Dread is violet (arcane), Toxicity teal, Souls deep violet. Does the trough read as part of the frame, with and without the portrait, and mirrored on target and focus frames? Is its 8 px text readable?
- **Finisher mark.** A pale notch on the trough's top and bottom edges at 40% of the Dread bar (the least the Nightblade's finishers spend, read from the data) brightens once Dread reaches it. Visible but quiet, and clear of the centred text?
- **Superseded 2026-12-15.** The user's painted two-resource frame art replaces the stone trough below: a unit with a second resource wears a frame with a third trough, the same size as any other frame, so the 24 px of room is gone and the bar no longer shows on units that never use it (the Test kit's training dummies). Check the new frames instead, with and without the portrait and mirrored: do the bars sit in the painted troughs, and is the 8 px text of both resource bars readable? Each resource now has its own colour, and the low resource alert pulses only Mana and Energy, in the bar's colour ([ADR 0094](../decisions/0094-health-at-scale.md) as amended 2026-12-15).
- **Fit.** Frames are about 24 px taller in the layout than before (the trough's room, empty for one-resource units: does the gap under a Gladiator's frame look acceptable?). In layout mode every sample frame shows a trough; at 1280×720, 1366×768 and 1920×1080 the default frames do not overlap each other or other windows, the target's cast bar and aura rows hang clear below the trough, and the trough lights with its frame on hover and when targeted. New default places (saved layouts keep theirs; Reset layout shows them): team list y 0.40, target (0.32, 0.17) right of the player frame and below the queue bar (it overlapped the player frame below 1920 wide), focus x 0.68 (clear of the opponents list at 1280). Do these places suit you, especially the target now lower and further from the player at 1920?
- **Crowd control in the socket.** Stun a training enemy (or any unit) with a painted-icon control: the icon fills the round socket inside the stone rim (no square corners over the rim), on the player and mirrored target and focus frames, at small and large layout scales, and the label and time stay readable over it. Without the portrait, a small icon sits beside the label in the name plaque.

Automated tests passed locally (the bar for a two-resource unit and none for one-resource units, values and aria, the mark from the data, the bar text setting, low resource on the primary only, the frame growing only with a second resource, and the socket icon's round fit). A headless Chromium still of static frames (no game) was taken for the agent's own check only; no browser session of the game was run and no rendered pass is claimed.

2026-12-15: **pending human review.** Clearer slot keys and mouse bindings (the user's requests). Action slots show their key in bold sans-serif (Inter), light with a dark outline and sized with the slot (24% of its size, at least 12 px; 15 px at the default 64 px), in place of the browser's 10 px monospace; long names are shortened (`SE`, `N5`, `M3`, `WU`). The middle and side mouse buttons and the wheel up and down can be bound like keys, plain or with Shift; a bound wheel direction replaces the camera zoom for that direction. Check scenario 81 in `docs/BROWSER.md`. The agent looked at a headless Chromium mock of the old and new labels over eight spell icons; no browser was launched on the game.

2026-12-15: **pending human review.** Tooltip sections ([ADR 0121](../decisions/0121-tooltips-from-data.md) amended, the user's request). Spell and aura tooltips show:
- the icon beside the name;
- a heading tinted by the spell's school;
- the facts in a well before the description, with the cost in its resource's colour and the school in its own;
- the description's numbers in gold;
- the status as a READY (green) or reason (red) badge;
- the footer below a rule.

The spell card now fits the tooltip's 320 px exactly. Before, it was 2 px too wide and could scroll sideways. Check scenario 82 in `docs/BROWSER.md`. The agent rendered real spell and aura tooltips (Shadeslip, Pallid Bolt, Vein Hook, Rift Bolt, an aura) to static markup with the real stylesheets in headless Chromium. That check caught the icon escaping its socket and the sideways scroll, and both are fixed. No browser was launched on the game.

2026-12-16: **pending human review.** Status words on one line, and the disconnected look (the user's request: "Disconnected frame looks ugly and I don't want any text to wrap in the portrait"). On every unit frame:
- the round portrait socket shows no words, only an icon with a short number: a crowd control's spell icon with its seconds, a lock glyph with a school lockout's seconds, an eye glyph on an unseen enemy (the glyphs are small inline line drawings in the status's colour). The icon sits in the upper part of the opening and the seconds on a small black stone tablet at the socket's foot, never over the icon;
- the status's words go on one line across the health bar in place of its number while it lasts ("STUNNED 3.2", "NECROMANCY LOCKED 2.1", "UNSEEN", "DISCONNECTED"), coloured as the status (arcane for a control, ember for a lockout), and shown even when the bar text waits for the mouse. Health bar text (the plain number too) now sits above the fill's edge and spark with a dark outline. Screen readers hear the status in the health meter's text ("Stunned 3.2, health 21,400/30,000"; "Disconnected" alone);
- a frame without its portrait shows the icon and number beside the name, the words on the health bar likewise;
- disconnected: the frame art at full strength (no more grey wash at 60%), the bars empty troughs, the name dimmed and "DISCONNECTED" across the health bar; a party member away from the match looks the same with "NOT IN THIS MATCH";
- a disconnected nameplate's "Name · Disconnected" runs past its plate on one line instead of ending in an ellipsis; "Healing Dummy" and "Training Dummy" (no numbers now, ADR 0075 amended) fit their plates.

Check scenarios 85 and 61 in `docs/BROWSER.md`. The agent rendered the frame (normal, disconnected, stunned, incapacitated, a Necromancy lockout, unseen; portrait and bare, mirrored, and at the 0.6 layout scale) and four nameplates to markup with the real stylesheets in headless Chromium, measured that no status word or plate name overflows or wraps and that no seconds' tablet covers its icon, and looked at the sheet and at zoomed views of the full and 0.6 scales; no game session was run.

2026-12-18: **pending human review.** The crowd control icon fills the round portrait, its seconds over it (the user's request: "it does not fit to the whole portrait like it should and it shows the number under instead of ontop of the icon"). The spell's icon covers the socket's whole opening inside the stone rim, and the seconds sit large and white over its middle, with a black outline and a soft dark spot behind them. This replaces the small icon above a number tablet of 2026-12-16 for crowd control only: a school lockout and an unseen enemy keep their glyphs, and a bare frame keeps its small icon beside the name. The agent rendered the player, target and two-resource frames with whole and tenths of seconds in headless Chromium. Check in the hub: Pocket Fold or Soundless Rift on a training dummy.

2026-12-18: **pending human review.** A refresh mid match keeps every cooldown, and the action bar of the page that comes back shows them all, a spent free Shadeslip under Shade Pact included ([ADR 0114](../decisions/0114-procs-and-modifiers.md) changed, the user's report "Cooldowns are reset on refresh"). Automatic session, socket and action bar tests only; no browser was launched and no rendered pass is claimed. Check docs/BROWSER.md scenario 95.

2026-12-21: **built overnight, pending the user's look.** Display names, titles and names over heads ([ADR 0151](../decisions/0151-display-names-titles-and-names-over-heads.md)), and other players' weapon glows ([ADR 0150](../decisions/0150-weapon-glows.md) amended). To look at:
- **Names over heads** in the hub and in a match: friends and enemies in their side's colour, readable on the pale floor and the dark one, sitting on each plate; with a side's plates off, the names alone over heads; tall and short characters (the woman's anchor sits lower).
- **Titles** in their places: "Arena Veteran Rook" before, "Rook the Steady" after; never on unit frames.
- **Settings → Nameplates → Names**: "Show my own name" (off by default) puts your name over your own head; "Show other characters' names" turns the rest off.
- **The unit tooltip**: name with title, then a Player line with the full handle.
- **The account menu**: "Change display name…", its rules, the daily wait, and "as Rooky" beside the handle.
- **Other players' glows**, in a match and in the hub, changing at once in the hub when they wear another.
- **Stealth**: an enemy hidden in stealth shows no name and no glow.
Automated tests only. A headless Chromium (software WebGL2) run against a local dev door put two guests in one hub world and found both names in the page ("Guest" over the other guest, and over the player's own with that setting on), but the hub never finished loading in software rendering within 25 minutes, so there is no still. No logged-in browser session was run.

2026-12-21: **built, pending the user's look.** Playing with windows open ([ADR 0166](../decisions/0166-windows-leave-the-keys-with-the-game.md)). To look at:
- the game menu and Settings over the game: no dimming behind them; walking, turning the camera with the mouse, autorun and spells all work, and a key held while one opens stays held;
- the scoreboard and the custom lobby: the dimmed background lets the mouse through; the windows themselves do not;
- a match-ready prompt while walking: it takes no key, so Space jumps and Accept needs a click;
- in Settings: a slider, a checkbox and a dropdown each give the keys back once used; a text field keeps them;
- Escape closes Settings or the menu, once.
Automated tests only: no browser was run.

2026-12-26: **pending the user's look.** The layout editor is a low, wide window with tabs, at the user's request (BROWSER.md scenario 150).

2026-12-25: **pending the user's look.** Combat mark, unit frame parts and the new default layout ([ADR 0202](../decisions/0202-unit-frame-parts-and-default-layout.md), BROWSER.md scenario 144). To look at:
- the mark: seen at a glance, not mistaken for a buff or a control icon;
- the default in a real 3v3: whether the target and focus frames stand where the eye goes, and whether the bars at 85% and the launcher at 75% are large enough;
- stacked nameplates in a melee, now the default for new profiles;
- the editor: whether parts are easy to find and to take.

2026-12-25: **pending the user's look.** The rest of the interface in the stone look ([ADR 0185](../decisions/0185-a-stone-kit-for-the-interface.md), "The rest of the interface"; BROWSER.md scenario 145). The agent looked at each part in headless Chrome from the HUD lab (`web/dev/hud.html?show=…`), at 1920×1080 or 1280×720, over a dark and a bright picture; no game session was run. Inventory:

| Part | State |
| --- | --- |
| Windows, unit frames, cast bars, nameplates, custom lobby, unit menu, invitations | done before |
| Action bars: slots, empty slots, keys, cooldown sweep, charges, every state, the bar's ground | done |
| Spell tooltips, window buttons' tooltips, unit card | done |
| Chat: box, channels, field, whisper, suggestions, error line | done |
| Match clock, preparation, countdown, round result, queue bar, match found, match status | done |
| Summons' frames | done |
| Reward, rank and party notices, save error, refused casts, loss of control | done |
| Scoreboard with rewards and death recaps, combat log, death recap | done |
| Window buttons, FPS display, `?debug` panel, spectator bar and team names, quick binding | done |
| Launcher page, news, account menu, match history, loading screens, character creator | done |
| Aura times and an enemy cast's target | darker outline only; the icons keep their dispel and school colours |
| Map editor, admin panel | left: tools, in the kit's windows, with some plain fields inside |
| Crowd control icons and nameplate details | left: they belong to the unit frames, accepted as they are |

To look at:
- the action bars in a fight: whether out of range, unusable, on cooldown and locked out are told apart without thinking;
- the chat box and the combat log: dark enough to read, or too much black in the corner;
- the scoreboard without its green or red border;
- the launcher page, still mostly empty;
- where parts lie over each other, which this change did not touch: at 1280×720 the preparation, results and refused casts lie on the target and focus frames, and the 3-2-1 lies on the loss of control alert.

2026-12-25: **pending the user's look.** The HUD draws only what changed ([ADR 0204](../decisions/0204-hud-updates.md), BROWSER.md scenario 146). Nothing should look different. To look at:
- the sparks' flicker, now ten steps a second;
- nameplates while the camera turns slowly: on whole pixels, steady rather than swimming.

2026-12-31: **pending the user's look.** Own effects on nameplates, lit in their last 3 seconds there and on the target frame, and icons with stages ([ADR 0064](../decisions/0064-effects-buffs-and-debuffs.md) amended, scenario 169). The agent looked at them in headless Chrome from the HUD lab (`/dev/hud.html?show=plates`) at 1920×1080 and 1280×720; no game session was run. To look at:
- whether 22 px icons are large enough to know a spell by in a fight;
- whether the gold edge is seen at once without drawing the eye all the time;
- whether the focus frame should light too.
