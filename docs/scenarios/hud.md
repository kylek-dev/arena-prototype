# Scenarios: HUD, frames, bars and tooltips

### Scenario 9

9. **Unit tooltips:** hover the player/opponent in the arena and every live unit frame. Verify one shared tooltip stays at its saved anchor (bottom-right initially), displays current health without changing selection/focus, clears on exit and ignores units behind pillars. Check camera dragging, Escape, window blur, menus, spell dragging and binding suppression. In Layout, drag the `unitTooltip` preview, change scale/visibility/lock, reset it and reload/export/import the profile. Check pointer pass-through and bounds at 800×600 and larger. World hover requires a rebuilt engine. Human review remains pending.

### Scenario 10

10. **World nameplates:** verify a health-only bar above the enemy, never the player (including self-target/focus). Orbit/zoom/move/jump and resize/change display density: the bar must remain anchored without HUD-throttle stepping. Check offscreen/behind-camera hiding, continued visibility and target/focus clicks through pillars, damage/defeat/reset, no camera gestures or context menus on bar clicks, and no target from a dragged left press. World-model hover and Pulse must still respect pillar occlusion/line of sight. Toggle V/Shift+V, remap them, verify typing/menu suppression, independent settings, profile switch/reload/export/import and preservation of custom V bindings. Friendly appearance awaits a real teammate roster. Human rendered review of the through-pillar correction is pending, separately from the earlier approval.

### Scenario 13

13. **Player cast bar frame (pending):** while casting, your cast bar appears centred just above the action bars (not in the player frame) at 800×600, 1280×720 and 1920×1080 without overlapping the bars. In layout editing, drag, scale, hide and lock the sample bar and reset it; enable **Attach player cast bar to the player frame** and confirm the bar moves into the player frame. Target, focus and nameplate cast bars stay where they were.

### Scenario 34

34. **Party members' frames (approved 2026-11-27):** in a party with a friend, in practice (they are not in your match), right-click their greyed frame in the team frames: the menu offers **Whisper** (starts `/w Name#number `), **Edit layout** (the team frames), and greys **Invite to party** (already in your party), **Add friend** (already a friend), **Challenge to a duel** and **Focus** (not in this match). Right-click your own player frame: **Leave party** leaves it. When the friend leaves the party, an open menu on them closes.

### Scenario 39

39. **Cast bar gradient, trough inset and smaller sparks (pending human review):** cast a spell with a cast time (Rift Bolt) with the player's cast bar detached and attached, and target an enemy that casts: every cast fill runs from deep amber where it began to bright gold at its leading edge, and sits centred in the art's dark trough with an even dark margin above, below and at both ends (no fill touching the grey stone). The sparks at the leading edge of every health, resource and cast bar, on frames and nameplates, are small: a short streak and a thin spike barely past the bar.

### Scenario 41

41. **Bar text style (pending human review):** Settings → General → Unit frames. **Health and resource text** set to Percentage: every unit frame's bars read `100%`, `50%` and so on (a nearly dead unit 1%, a scratched one 99%); back to Value they read `3232/3232`. Tick **Show the text only on hover**: the values disappear from every frame and show while the pointer is over a frame (or a frame has keyboard focus), then fade again. Saved with the profile.

### Scenario 42

42. **Low health and low resource alerts (pending human review):** Settings → General → Alerts. With the defaults, a unit at 25% health or less pulses ember on its frame and nameplate, and a unit at 20% resource or less pulses its resource bar's edge blue (slower). Move **Low health below** to 40% and hit the practice dummy past it: the pulse starts at 40%. Untick **Low health alert**: no frame or nameplate pulses at any health, and its slider greys out; untick **Low resource alert** likewise for the resource bar. Saved with the profile; with reduced motion the pulses stop.

### Scenario 43

43. **Nameplate settings (pending human review):** in practice 3v3, Settings → Nameplates. **Nameplate scale** grows and shrinks every plate (on top of the interface scale). Zooming in and out, plates and the names on them keep one size on screen; with a side's nameplates off, its names over heads grow and shrink with the bodies. Stand where two enemies line up so their plates overlap, and set **When nameplates overlap** to Stack: the higher plate moves up until neither covers the other, and moving the camera keeps them apart without jitter; Overlap puts them back over their units, the nearer unit's plate and name always in front of the farther's (the target's in front of all). **Enemy bars** and **Friendly bars** recolour the bars (low health still turns them ember). **Target highlight**: Orbiting light (as before), Steady glow, or None. **Enlarge the target's nameplate** draws it larger and above the others; **Fade other nameplates while you have a target** dims the rest until the target is cleared.

### Scenario 44

44. **Cooldown numbers (pending human review):** Settings → General → Cooldowns. Cast Pulse and Quell: both buttons show the seconds left over the sweep. Untick **Show cooldown numbers**: no button shows a number, and the sweeps still run. Saved with the profile.

### Scenario 45

45. **Layout grid and snapping (pending human review):** open Edit layout. A faint grid covers the screen under the frames (a stronger line every fourth, the screen's centre lines in gold). Drag a frame: its top-left corner jumps to the grid lines; drag an action bar or the cast bar near the middle: it centres exactly. Arrow keys move the selected frame a whole grid step. In the editor window's **Grid** group, untick **Snap to grid** (frames move freely again, the grid dims), change **Grid size**, or untick **Show grid while editing**. The editor window itself never snaps. Saved with the profile.

### Scenario 46

46. **Nameplate corners and cast labels (pending human review):** target an enemy and look closely at its nameplate (raise Settings → Nameplates → scale to see it big): rounded outside, and no lighter sliver of the fill at any inner corner, the target's light running along the rounded edge. Cast Rift Bolt and target a casting enemy: on the frames' cast bars, the player's own bar and the nameplates, the spell name and time sit centred inside the gold fill, clear of its top and bottom.

### Scenario 48

48. **Player buffs and debuffs (reviewed by the user 2026-12-05, ADR 0064):** cast Quicken and Fervor on yourself: two square icons appear in the top-right corner (jade inner line), each with its time left at the bottom and a shade sweeping down as it runs out; hovering one shows the spell, what it does and the time left, and does not take the keyboard from the game. Have an enemy (a second profile, or a training enemy's caster in the hub) cast Blight, Hobble and Clout on you: a second row of debuffs below (ember line, crowd control arcane, Clout first). A section is hidden while empty. Edit layout shows both with samples; move and scale them, reload: they keep their place. Check 800×600 and 1920×1080, and that nothing covers the opponent frames. Clicking or dragging the camera on the empty part of a section reaches the arena.

### Scenario 49

49. **Unit frame buffs and debuffs, crowd control portraits (reviewed by the user 2026-12-05, ADR 0064):** target an enemy (practice 3v3, or a hub training enemy) and cast Blight, Hobble, Mark of Ruin and Clout on it: under the target frame, below the room its cast bar takes (cast Slumber on yourself from an enemy to see both), a row of debuffs (Clout first) with their times, and beside its enemy (arena) frame, toward the screen's middle, the same as smaller icons without times; Wellspring or Bulwark on a teammate shows a buffs row to the right of its party frame; no frame moves when icons appear or go; set focus and check the focus frame too. While Clout holds the enemy, its portrait socket glows arcane (pulsing unless reduced motion) and shows Clout's symbol, "Stunned" and the time left, on every frame showing that unit, the player's own included when you are held. With **Show portrait** off, the frame's name plaque says it instead. Hovering an icon shows its tooltip; clicking it targets the unit like the frame. Check that party and enemy lists stack as before and the rows beside them stay on screen, at 800×600 too. The spectator HUD's frames show the portrait crowd control (no rows there). Edit layout shows sample rows under the target, focus, party and enemy frames.

### Scenario 50

50. **Crowd control alert (reviewed by the user 2026-12-05, ADR 0064):** have an enemy (a second profile) Thornbind you: a panel in the middle of the screen, about a third of the way down, shows the spell's symbol, ROOTED and the seconds left in an ember line, a bar draining underneath; Clout on top of it switches the panel to STUNNED in arcane (losing control outranks the root), and it goes when nothing holds you. A screen reader announces "Stunned by Clout" once. Settings → Interface → General → Alerts: untick **Crowd control alert** (no panel), or set **Alert for** to Losing control (a root or silence alone no longer shows it). Edit layout shows a sample to move or scale; clicks and camera drags through it reach the arena. Check it reads at 800×600 and does not cover the round clock or combat errors.

### Scenario 77

77. **FPS and latency display (pending human review, the user's request of 2026-12-12):** it is off at first. Settings → Interface → General → Performance → **Show FPS and latency** (or type `/fps`; `/ping` and `/latency` do the same) shows a small dark box at the top, right of centre: **FPS** (with the frame time) and **Latency** (to the server), each a number coloured green (55 FPS and up; 80 ms and under), gold (30–54 FPS; 81–150 ms) or red, no graphs. In practice, latency says "offline"; in the hub or a match it shows the round trip. Right-clicking it opens the game's own menu ("FPS and latency": **Edit layout**, **Hide**), never the browser's; **Edit layout** picks it in layout mode to move and scale. `/fps` again hides it; the choice is kept with the interface profile after a reload.

### Scenario 79

79. **Second resource bar (pending human review, [ADR 0094](../decisions/0094-health-at-scale.md) as amended 2026-12-14, the user's report of 2026-12-14):** rebuild the client (`./scripts/build-web.sh`). Choose the **Nightblade** in the hub or practice: the player frame wears the frame painted with a third trough (the user's art of 2026-12-15; with and without the portrait, mirrored on target and focus), the same size as a one-resource frame, its third trough holding the violet **Dread** bar below the moon-yellow Energy bar, with a pale notch on the trough's edges at 40% (where the finishers open) that brightens once Dread reaches it. Build Dread with Twinfang Cut and spend it with a finisher: the bar fills and empties, its text following Settings → Interface (style, and mouseover only). Target and focus a Nightblade (a second browser, or a bot): the target, focus, team and opponent frames show it too, mirrored frames filling from the left. A Gladiator (one resource) shows no second bar, and its empty Momentum never pulses; the hub's training dummies (the Test kit, with an unused Toxicity) show none either. Low resource pulses only the Energy bar, in its own colour. In layout mode every sample frame shows the third trough (the player's with your class's resources); a frame is the same size whether its unit has a second resource or not (target a Gladiator, then a Nightblade: the target frame does not move or change size); with the default layout at 1280×720, the team list sits below the player frame; with and without the portrait, at a large layout scale, no frame overlaps its neighbours, and the cast bar and aura rows under the target hang clear of the frame. Stun a unit with a painted-icon control: the icon fills the round socket inside its stone rim, on normal and mirrored frames at any layout scale, with the label and time readable over it. Check both `?renderer=webgpu` and `?renderer=webgl2`.

### Scenario 81

81. **Mouse bindings and clearer slot keys (the user's requests of 2026-12-15; the clearer keys approved by the user the same day, mouse bindings pending):** enter practice or the hub.
    - **Slot keys.** Each action slot's key sits in its top right corner in bold sans-serif, light with a dark outline, sized with the slot (Settings → Action bars: try the smallest and largest slot sizes). It reads clearly over bright and dark icons alike. Long names are shortened: `SE` for Shift+E, `N5` for numpad 5, `M3` for the middle button, `M4`/`M5` for the side buttons, `WU`/`WD` for the wheel. Only the first binding shows; the slot's tooltip names both in full.
    - **Binding a mouse button.** In Settings → Keybindings, click a slot's Primary or Secondary and press the middle mouse button, a side button, or turn the wheel up or down; with Shift held too, a Shift chord. Quick binding (`/quickbind`) does the same over a hovered slot. Left and right clicks never bind.
    - **Using them.** Over the game, the middle and side buttons press their slot as a key does (the slot lights while held). A bound wheel direction presses its binding once per notch, at most ten times a second, and no longer zooms the camera; an unbound direction still zooms. A side button never sends the page back or forward while it is bound. Over a window (Settings, Spells, the combat log) the mouse is the window's: a bound middle click there does nothing, and the wheel scrolls it.

### Scenario 82

82. **Tooltip sections (pending human review, the user's request of 2026-12-15):** hover a spell on the action bar, in Spells (**P**) and in the class guide, and an aura on a unit frame.
    - **Heading:** the spell's icon sits beside its name in a square socket, with its key as a small chip on the right. The heading is tinted by the spell's school: Umbral pale violet, Shadow violet, Blood red, Nature green, Radiant gold, and so on.
    - **Facts:** they come next, in a darker well. The cost is in its resource's colour (Energy gold, Mana blue, Flux pale violet...) and the school in its own colour.
    - **Description:** it comes after the facts, with its numbers in gold.
    - **Status:** a Ready badge in green, or the reason (recharging, not enough of a resource, out of range) in red; the global cooldown and your own cast show as plain text, with no badge.
    - **Footer:** the drag hint sits below a line.
    - **Fit:** no tooltip scrolls sideways, at 800×600 and 1280×720 and at the largest interface scale.

### Scenario 85

85. **Status words on one line (pending human review, the user's request of 2026-12-16, docs/UI-REVIEW.md):** the round portrait socket shows no words, only an icon with a short number: a crowd control's spell icon filling the round opening with its seconds large over the middle (stun a training dummy; changed 2026-12-18, the user's request), a lock icon with the seconds of a school lockout on a small black stone tablet at the socket's foot (interrupt one), an eye icon on an unseen enemy. The words run on one line across the health bar in place of its number while the status lasts: "STUNNED 3.2", "NECROMANCY LOCKED 2.1", "UNSEEN", "DISCONNECTED", never wrapping, also with the frame's layout scale at its smallest (Edit layout) and with the portrait turned off (the bare frame shows the icon and number beside the name). A disconnected player's frame (a second browser that closes its tab in a match or in the hub) keeps its stone art at full strength with empty bars, the name dimmed and "DISCONNECTED" across the health bar; its nameplate reads "Name · Disconnected" on one line. A party member not in the match looks the same, with "NOT IN THIS MATCH" on the health bar.

### Scenario 105

105. **Arena frames: diminishing returns and cast bars (pending human review, the user's request of 2026-12-21; no protocol or rules change, [ADR 0098](../decisions/0098-diminishing-returns-conditions-and-passives.md)'s windows now shown):** rebuild the client (`./scripts/build-web.sh`) and start a 3v3 practice match.
    - **Diminishing returns row:** stun the first enemy (arena 1). Under its frame a badge appears reading **Stun**, **1/2** (gold edge) and the seconds until it resets (from 20), its tinted sweep emptying with them. Stun it again: the badge reads **Immune** (arcane edge). Wait out the window: the badge goes. Root, silence, fear, incapacitate, disarm and knock it back too: each kind gets its own badge (Root, Silence, Fear, Incap, Disarm, Knock), side by side; an enemy with nothing diminished shows no row.
    - **Cast bar row:** when an arena enemy casts, its bar shows on its own row **left of its frame**, outside it: the spell's icon, its name, the bar filling and its time; under it **→ you** (in ember) when you are the target, or the teammate's or enemy's name. Move the opponent frames in Edit layout: the bar and the DR row move with them (the layout preview shows a sample of both). An interrupt still flashes on that row. The buffs and debuffs left of the frame stay above the cast row.
    - **Setting:** Settings → Interface → Unit frames → **Show enemy cast targets**: off, the bars keep their spell and time but name no target; on (the default) again, the names return.

### Scenario 144

144. **Unit frame parts, combat mark and default layout (pending human review, [ADR 0202](../decisions/0202-unit-frame-parts-and-default-layout.md), no protocol or rules change):** rebuild the client (`./scripts/build-web.sh`). Attack the practice bot: a mark of crossed swords appears on your frame, the target's and the enemy frame, and goes when the fight is over. In a match an unseen enemy's frame never has it. Game menu → **Edit layout**, select **Enemy frames**: each part gets a dashed outline; drag one and all three frames follow. Pick a part in the window: show, size, growth side and **Reset part**; the arrow keys move it. **Gap between frames** spreads the list. **Reset all positions** gives the new default: check it in a 3v3 at your screen's size. An older profile must look as it did until then. Without the engine: `npm run dev`, then `/dev/hud.html` (`?edit&frame=opponents`, `?held`, `?class=sunwarden`).

### Scenario 145

145. **The HUD in the stone look (pending; [ADR 0185](../decisions/0185-a-stone-kit-for-the-interface.md), "The rest of the interface"):** in a match, look at the action bars: a spell out of range is washed red, one that cannot be used now is grey, one on cooldown darkens and clears clockwise, and a proc glows gold; each is told apart at a glance. Rest the pointer on a spell and on a unit: both cards are the same stone. Refuse a cast ("Cooldown 2.4 s"): the line reads over a bright wall. Then queue, accept a match, be stunned, die, open the combat log and end the match: every part has the stone rim, no grey box is left. Set an action bar's background in the layout editor from 0 to 100%: only the stone behind the slots changes.

### Scenario 150

150. **Layout editor, low and wide (pending human review, page only):** open Edit layout. The window is about 680 × 300 px with tabs on its top edge: Selected, Parts, Action bars and General; Reset all positions and Done stay at its foot. Click a frame: Selected opens. Click a part of the selected frame: Parts opens, and stays while you click other unit frames. Drag the window to each edge: its tabs stay on the screen.

### Scenario 146

146. **HUD updates (pending human review, [ADR 0204](../decisions/0204-hud-updates.md), page only):** rebuild the client (`./scripts/build-web.sh`) and play a 3v3. Everything must look as before. Look closely at the sparks on the bars (they flicker in steps of 0.1 s), the shades over buffs and debuffs, nameplates while you walk and turn (they stand on whole pixels), and a hit's trail. Then try to make something stale: change target quickly, hold a slot's tooltip open while its cooldown runs, die, lose the connection and return, enter a second match, change class, edit a rite that is on the bar.

168. **One icon a spell (reviewed by the user 2026-12-31, [ADR 0064](../decisions/0064-effects-buffs-and-debuffs.md) amended 2026-12-31):** in the hub, cast Molten Vigil (Sunwarden) or Roar of the Stands (Gladiator) on yourself, and Plague Bell (Plague Doctor) on a training enemy. Each shows one icon, not three or four. Hover it: the tooltip lists what it does. Cast Breakwater Veil (Tidesinger): one icon with the shield's time; the tooltip gives the speed its own, shorter time. Right-click your own buff: all of it goes.

### Scenario 169

169. **Own effects on nameplates (pending human review, [ADR 0064](../decisions/0064-effects-buffs-and-debuffs.md) amended 2026-12-31, page only):** in the hub, put two or three debuffs on a training enemy (as a Sunwarden, Slagburn). Each shows as one small icon over the enemy's name, with its seconds. In the last 3 seconds the icon turns gold, there and on the target frame; renew it and it goes dark again. Effects shorter than 6 seconds never light. Click and turn the camera through the icons: they never take the mouse. Another player's debuffs show on the target frame only. Heal an ally over time: the same over their name. With two enemies close together, no plate covers another's icons (When nameplates overlap: Stack). Settings → Nameplates → **Show my effects** turns them off. Stages have no spell yet; to see one without the engine: `npm run dev`, then `/dev/hud.html?show=plates`.

### Scenario 173

173. **Casts nobody can interrupt, instant casts and quick tooltips (pending human review, the user's requests of 2027-01-01):** as a Soultaker, press Sealed Phylactery and start casting: the cast bar is violet and the spell's picture at its left is set in a shield, on your bar, on frames and on nameplates; both turn back in mid-cast when the 10 seconds run out. Every other cast bar has the picture in a plain square at the same place, also as the cast ends; nothing overlaps the bar. Get a proc that makes a cast instant and use it: no cast bar flashes. Move the mouse along the action bars, slowly and fast, also upward through the tooltip: the tooltip is there at once and always names the spell under the mouse.

### Scenario 174

174. **Loading screens (pending human review, the user's art of 2027-01-01):** enter the hub: the picture of the hub fills the screen and the gargoyle bar fills low on it from the press of Enter the game until you stand there, one bar all the way; the fill stays inside the frame's opening from 0 to 100%, slanted ends included. Try a narrow and a tall window. There is no box and there are no words on it. The first loading screen and an arena's have the same bar on their dark page.
