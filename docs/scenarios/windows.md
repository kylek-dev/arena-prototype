# Scenarios: windows, menus and settings

### Scenario 20

20. **Launcher and simpler menu (pending):** in the arena, a column of buttons sits at the right edge, among them **P**, **F** and **S**. Hover each: the tooltip names the window and what it is for (S says why it is off while spectating). **P** opens the Play window (see scenario 21 for its tabs and placement) with the 1v1/2v2/3v3 queues, Host/Join custom match, Practice mode and Reset practice, and no party invite/join or account controls (a party you are already in shows with **Leave party**); in a match it says to leave first. **F** opens Friends (logged in) or asks a guest to log in on the launcher page. **S** toggles the spellbook. The customizer has no button (scenario 135). The pressed button stays highlighted while its window is open. Escape closes an open Play or Friends window before it opens the menu (and the customizer, launcher page, custom lobby and scoreboard close them). The game menu now holds only Resume, Leave match / Rejoin, **Launcher page** (outside a match: account, name, friends and party invitations), Settings, Map editor (admins), Edit layout, Quick binding (and diagnostics with `?debug`); there are no lighting tweaks anywhere. In layout editing, move, scale and hide the launcher. Check 800×600 and 1280×720 for overlap with the opponent frames, invite prompts and chat.

### Scenario 21

21. **Window dock, Friends list and Play tabs (approved 2026-11-26):** open **S**, **F** and **P** in any order: the three windows appear at the left middle of the screen in the order Spells, Friends, Play, each the same width and height, side by side without overlapping (at 800×600 they shrink to fit). Close each with its × or with Escape (Spells first). The Play window has tabs (see scenario 22 for their style): **Practice** (team size and Reset practice), **Queue** (one full-width button per bracket: 1v1, 2v2, 3v3; the party if you are in one; the search status) and **Host** (Host custom match, or join by lobby code; the lobby and its Open/Leave actions when you are in one); hovering a tab or button shows a formal description, and no explanatory paragraphs remain. `/practice`, `/queue` and `/host` open the window on that tab. The Friends window is a list of rows (friend requests with Accept and Decline, friends with presence, requests sent, blocked players), each with a ⋮ menu (Whisper, Remove friend and Block, which ask once more; Withdraw request; Unblock; the launcher page's list also offers Invite to party), and **Add** at the bottom opens a prompt for the player's name and number with the example Name#0000, offering **Send request** or **Block player** (blocking works for anyone, friend or not; incoming and sent requests also have Block in their ⋮ menu). The ⋮ menu opens next to its button (above it near the bottom of the screen). Every message is a formal, punctuated sentence. The Settings and game menu dialogs, the customizer, map editor and layout editor keep their own placement.

### Scenario 22

22. **Center panel, party codes and Play tabs (approved 2026-11-26):** outside a network match (launcher page or practice), queue for a bracket: the search shows as a card at the top center, with the wait and **Cancel**; a found match appears in the same place without darkening the screen; an invitation from a friend shows there too with **Accept** and **Decline**; a stopped search or a lost connection explains itself there. In a network match the queue bar keeps its top-center place and invitations appear at the right edge. Nowhere in the UI is a party code shown, and there is no invite link or party-code field; invite friends from the Friends list instead. With the scoreboard, a custom lobby, the game menu or Settings open, the search keeps the top bar and invitations the right edge instead, so nothing covers those windows. A found match appears without darkening the screen. The Play window uses Radix tabs (Practice, Queue, Host) under its title: the current tab is bold, underlined and softly highlighted, and clicking a tab or a button in the Play or Friends window leaves the keys with the game (W still walks); only text fields take the keyboard.

### Scenario 24

24. **Launcher and chat defaults (approved 2026-11-26):** on a fresh profile (or one whose launcher and chat were never moved), the P/F/S/C launcher sits in the bottom-left corner and the chat box right beside it, bottoms aligned, stretching to just left of the action bar; resize the window and it follows. Drag the launcher in layout editing: the chat moves with it. Drag the chat: it detaches and stays where you put it; **Attach chat to the launcher** in the layout settings (with the chat selected) or **Reset selected** puts it back. Resizing the chat with its grip keeps your size while it stays attached. A profile whose launcher or chat you had placed yourself keeps them.

### Scenario 32

32. **Unit menus and chat size (approved 2026-11-26):** in practice 3v3, right-click the player, target, focus and each team frame: a menu opens at the pointer with the unit's name (a bot's offers Focus and Edit layout; Whisper, Invite, Add friend and Challenge to a duel are greyed with a reason). Right-click an enemy (arena) frame or nameplate: it becomes the focus at once, with no menu; a friendly nameplate opens the menu (without Edit layout). (Since 2026-12-21 a nameplate's plain right-click interacts and Shift+right-click opens its menu, item 99; frames are unchanged.) **Focus** fills the focus frame; **Edit layout** on the team frames opens layout mode with them picked. In a network match with a friend on your team, **Invite to party** invites them and **Whisper** is greyed ("Use team chat"); a stranger offers **Add friend**; in practice with a friend online, **Whisper** starts `/w Name#number ` in the chat. With a fresh profile the chat beside the launcher is as tall as the launcher and fills the width to the action bar; detached it is 432 px wide.

### Scenario 33

33. **Menus keep the game's keys; Invite in the Friends window (approved 2026-11-27):** logged in with an online friend, open **F** and the friend's ⋮ menu: **Invite to party** is first and sends the invitation. With that menu or a unit menu open, the movement and spell keys still move and cast; Escape closes only the menu (the window and game menu stay as they were); a click elsewhere closes it.

### Scenario 40

40. **Settings redesign (pending human review):** open Settings (**O**). The window keeps one size; its stone frame stays still while only the section's body scrolls inside it (scroll Keybindings and Profiles to their ends: nothing passes the frame). The sections sit in a list at the left, grouped (Interface, Controls, Game, Profiles), the chosen one marked; reopening the window returns to the last one. Keybindings: a search field and All / Movement / Targeting / Interface / Action bars filters; a table by group with Primary and Secondary keycaps (dashed when unbound) and a × to clear on hover; action bar slots are named by bar, place and spell ("Bar 1 · Slot 2 (Rift Bolt)"); typing a key's name ("tab") finds what it is bound to. Every other section uses the same groups and rows, with notes under the names. Open Edit layout: the layout editor window uses the same rows, stacked to fit, and also scrolls inside its frame.

### Scenario 76

76. **Loading pages (pending human review, the user's reports of 2026-12-11 and 2026-12-12):** open the page fresh (hard reload, both `?renderer=webgpu` and `?renderer=webgl2`) and click **Enter the game** at once. The loading page ("Arena Prototype", "Loading the arena", in the stone frame) shows one textured gold bar that fills from real progress: "Downloading the game" up to 40%, "Loading characters and textures" to 80%, "Preparing the graphics" to 100%, with the percentage at the right; the bar never moves back, and a faint sheen keeps crossing it even while the page is busy. No line claims a single opponent, no account or no multiplayer. Then the hub's page ("Entering the hub") fills the same way: "Loading the town" to 85%, then "Preparing the town" while the camera turns behind it; then the town appears. Press Ctrl+A on either page, and in the game: nothing is highlighted; Ctrl+A in the chat box still selects its text. Turn the camera all the way round at once (right drag): no stalls as buildings come into view. Leave the hub for practice and come back: the hub page lasts only a moment, with no "Preparing" stage. Queue a match from the hub and return: the same. Hub stills from `proclab` still show every building textured.

### Scenario 119

119. **Stone kit in the Inventory (in-game human review pending, [ADR 0185](../decisions/0185-a-stone-kit-for-the-interface.md), no rules change):** open the Inventory (I) over a dark and a bright scene: ground, slots, tabs, buttons and tooltips are black stone with thin gold, and no tab, title row or button has a grey fill. Icons and rarity colours stand out from the slots; buttons and title rows do not move when hovered or pressed; dragging items and the arrow keys, Enter and Escape work as before; Tab shows a gold ring; scrolled text fades out above the gold divider, and the last line can be scrolled clear of the fade. The tabs stand up behind the window's top edge with its shadow on them, the open one higher and named in gold; they fit at the largest interface scale and in a narrow window with several open. The stone frame of every window, large and small, shows no join or brightness step along any side; tooltips of spells and other windows look as before. Without the game: `npm run dev`, then `/dev/inventory.html?tab=bags|infusions|titles` and `/dev/ui-kit.html`.

### Scenario 122

122. **Character window and Spellbook in the stone kit (pending human review, [ADR 0185](../decisions/0185-a-stone-kit-for-the-interface.md)):** press **U**: stone ground, recessed rows, textured sliders with gold handles, the level under the gold divider; on a short window the rows fade out above the divider and below the title. Press **P**: two columns of icon and name, no scrollbar. Turn pages with the buttons, the wheel and, with keyboard focus in the book, Left/Right/PageUp/PageDown. Drag a spell by its icon and by its name onto a bar. Change class: the book opens at page 1. Repeat at interface scale 60% and 160%.

### Scenario 123

123. **Stone scrollbars (pending human review, ADR 0185):** in the inventory, Settings, chat, combat log, scoreboard, friends and the character creator the bar is a groove with end stones and a stone handle; its gold brightens under the pointer and while dragged; the wheel, a click in the groove and the end stones scroll; no window shows a sideways bar. In Firefox: a thin grey bar.

### Scenario 124

124. **One item list, dropdowns, headers and the spellbook's light (pending human review, ADR 0185):** Infusions: choose **Both hands**, **Right hand** or **Left hand** above the list, then wear an infusion; owned ones come first, each group from the rarest down; one not owned is dimmed and cannot be worn. Titles list the same way. Dropdowns in Settings, the Character window and the custom lobby open in stone, also with the keyboard. In the Spellbook, pointing at a spell lights its slots on the action bars, also a rite's; closing the book or turning its page puts the light out.

### Scenario 125

125. **Fonts, painted tabs, search and dragged spells (pending human review, ADR 0185):** titles and tabs are in Marcellus, all other text in Alegreya: look for text that is cut off or too small in unit frames, nameplates, action bars, tooltips, chat and the launcher. Inventory: all tabs stand behind the window, the open one lit and marked by a gold stone over the window's edge; all five names fit at interface scales from 60% to 160%. Search in the Spellbook, each Inventory tab and Settings; typing there does not move the character or cast; Escape empties the field, then closes the window. Drag a spell from the Spellbook and between slots: only its icon, the size of a slot, at any interface scale.

### Scenario 128

128. **Choice of font (pending human review, ADR 0185):** Settings → General → Font: each of the four pairs changes all text at once, nameplates, tooltips and menus included, and is still there after a reload. With each: the five Inventory tabs fit, and names and numbers on frames, bars and buttons are not cut off.

### Scenario 129

129. **Every window in the stone kit (pending human review, ADR 0185):** open Play, Friends, Hub, Rites, Character, the game menu and Settings: the same stone, header and shadow as the Inventory. Play: its three tabs open with a click, a queue starts from its row. Friends: search finds friends, requests and blocked players; the ⋮ menu, Accept, Decline and Add a player work. Settings: sliders follow the pointer, tick boxes toggle, a key prompt lies over the window and takes a key. The character creator's and the stat points' sliders have the stone handle. The scoreboard, lobby and death recap cast the same shadow. Without the game: `npm run dev`, then `/dev/windows.html?show=play,friends` (also `hub`, `rites`, `menu`, `settings`, `layout`, `lobby`, `challenge`).

### Scenario 134

134. **One home for each thing (pending human review, [ADR 0192](../decisions/0192-one-home-for-each-thing.md), no rules change):**
    - **Class.** Play's Queue and Host tabs show your class with **Change**: it opens the Character window (U) beside Play with the list of classes open. Choose one with the mouse, then with the arrow keys and Enter: the guide under it follows, and W walks again. Escape closes the list first, then the windows. In a queue and in a match the choice counts from the next match, as before; in the hub and practice at once.
    - **Custom lobby and challenges.** **Change** opens the Character window over them, in the lobby with the **Test kit** last. Escape closes the window, not the lobby; leaving the lobby closes it too.
    - **Guides.** Class guide in the spellbook opens your own; on an enemy's menu and in the death recap, theirs under its name, with a button back to yours. Your class stays as it was.
    - **Ranked.** Queue → Ranked has each bracket's tier and points, or placement matches, and the matches won and lost. The Character window has none.
    - **Bags.** 120 slots that scroll; items you had arranged are where you left them. Drag one to the bottom edge: the bags scroll and it can be dropped in the last row. Search for an item in a lower row: it scrolls into view. **Drop rates** opens and closes.
    - **Gone:** Forge and Collection in the Inventory, Character in the game menu, Weapons in Settings.
    - Look at each at 1920×1080 and in a small window, at 100% and the largest interface scale. Without the game: `npm run dev`, then `/dev/inventory.html?character` and `/dev/windows.html?show=play&ranked`.

### Scenario 143

143. **Short texts and the custom lobby in stone (pending human review, [ADR 0198](../decisions/0198-interface-text.md), no rules change):** rebuild the client, the front door and the page together (the page knows the engine's messages by their words).
