# ADR 0185: A stone kit for the interface

Date: 2026-12-23. Status: **proposed**. The user reviewed the first pictures and said to go ahead with changes (the frame's joins, no grey fills); this is the second version, accepted for the Inventory by the user ("Inventory UI is fine"). The Character window wears it since 2026-12-23 (below), awaiting their look. The window frame is on every window.

## Context

Windows wear a painted stone frame ([ADR 0059](0059-hud-art-and-combat-feedback.md)), but everything inside it is flat CSS: hairline boxes, a tab underline, rounded tooltips. The user generated twelve textures for the missing pieces.

## Decision

- **One script makes the kit.** `scripts/prepare_ui_kit.py` turns the masters (in the gitignored `assets/ui/source/kit/`) into WebPs in `assets/ui/kit/`, at twice their drawn size, and writes their slices to `web/src/styles/kit-art.css`.
- **The art is the frame only.** Each piece is a 9-slice border with an open middle; `web/src/styles/kit.css` shows the window's own black stone there, darkened. A painted middle smeared or banded on wide controls.
- **No grey fills** (the user's words: "i do not like the grey used for the tab background and the titles list background"). State is told by edges and gold: the open tab stands higher, lighter, its name in gold; a title row is carved stone (`kit-choice`) whose edge and gold light up under the pointer.
- **Thin lines are whole pixels.** Bevel, stone and gold of the button frames are shrunk band by band, so the gold is 1 px at real size instead of a third of one.
- **The window frame is smooth and stretched.** The first frame's chipped edges showed their repeat, even evened and joined into a longer run. The user supplied a frame of smooth polished stone (2026-12-23): `scripts/prepare_ui_art.py window_frame` evens the light along it, and the border uses `stretch`, so no window has a join at any size.
- **Tabs stand up from behind the window** (2026-12-23, the user's wish; they did not like tabs inside it). They are above its top edge, on a layer below it, and the window's shadow falls on them. They wear the window's own frame, smaller, so the painted tab pictures are gone. The window's ground is a layer of its own (`kit-tabbed`), because a child cannot be drawn under its parent's background.
- **The footer has its own ground**, and the divider sits inside it, clear of what scrolls above. What scrolls fades into that ground over 36 px (2026-12-23): the user found the first, hard cut bad.
- **Classes are opt-in** (`kit-panel`, `kit-well`, `kit-slot`, `kit-button`, `kit-choice`, `kit-tabbed`, `kit-tabs`, `kit-tab`, `kit-tooltip`, `kit-field`, `kit-divided`, `kit-bar`, `kit-slider`). Nothing without one changes; a unit test holds that. `Hint` takes a `className` so that only the Inventory's tooltips change.
- **Two buttons.** Below about 44 px of height the gold corners are specks, so `kit-button` has mitred corners made from the same frame. The ornate frame is for taller buttons, and in its bright gold it marks the chosen one of a set (the title worn).
- **Every button state has the normal button's shape.** Pressed and disabled are derived from the normal master, because the generated ones came out lighter than it. Hover uses its own master's brighter frame.
- **Slots stay quiet.** Their gold is halved; the colour round a filled slot is its rarity's. The stone reaches into the gap between slots, so icons and hit areas keep their size.

### The Character window (2026-12-23)

- **What it wears:** the panel's stone, recessed rows for the stats and the ranked brackets, the kit's bar for the level, and the kit's button for Reset to default and the close button. It has no tabs, item slots, tooltips or 3D preview.
- **One new piece, `kit-slider`:** the bar's texture in the stat's colour up to a square gold handle, on a black track. It replaces the brown sand texture and needs no new picture. The slider keeps its 18 px high box and 8 px handle.
- **The level is in a footer** under the gold divider, as in the Inventory, so that the rows have something to fade into. A guest reads the log-in line there. The rows stand closer together, so at the normal scale nothing needs scrolling.
- **It fades at the top too**, over 12 px, since there is no line under the title.
- **The character creator is a window of its own** and keeps its look.

### The Spellbook (2026-12-23)

The user: "it should be a two column spell list with an icon and the name next it, paged, not scrollable."

- **An open book.** Two columns with a fold between them, read down the left and then the right: the icon in the kit's slot, the name beside it, and one quiet line at most, the key it is cast with or "Passive". The rest stays in the tooltip, which also names the key now. A spell on no action bar keeps its gold ring, without the glow.
- **Pages, never a scrollbar.** `domain/spellbook.ts` works out, from the space the window has, how many whole rows fit and how large icons and text are, so the interface scale and other open windows are both followed: 18 spells a page at 100%, 14 at 60%, a whole class on one page at 160%. The last page keeps the same places.
- **Turning.** The two buttons beside "Page 1 of 2", the mouse wheel (one page a notch, at most one in 250 ms, for touchpads), and Left, Right, Page Up and Page Down while the book has the keyboard focus. No turning while a spell is held for dragging. The place is kept while the window is open, also when a resize changes the page size; another class starts at the first page.
- **The whole entry is the handle:** icon and name are one button to drag, point at or focus. It replaces the 64 px action slot of [ADR 0009](0009-pointer-spell-placement.md); the drag itself is the same.
- **No headings.** The list has no groups, tabs or search today, so the pages know none.
- **The spell tooltip in the kit's look** has no filled heading: the school is the line under it. Only the Spellbook uses it; the action bars' tooltips are unchanged.

## Consequences

The kit adds 52 KB of pictures. Tabs are wider than before; every other control in the window keeps its box. The Inventory has no text field: `kit-field` is only on the sheet at `web/dev/ui-kit.html`.

The window frame is 360 px square (12 KB). The Inventory's scrolling part is 8 px shorter.

## Checked by

- Headless Chromium at 1x and 2x on `web/dev/inventory.html` and `web/dev/ui-kit.html`: boxes of all controls against the old look, and of a button at rest, hovered and pressed. The first version left the Character window the same to the pixel; now its frame differs, as every window's does.
- Secondary text on the lightest pixel of the panel stone is 5.9:1; the fills are darker. Disabled labels are about 3.5:1.
- The frame on a small, a tall, a wide and an Inventory-sized window.
- The Character window in headless Chromium at 1x and 2x on `web/dev/inventory.html?only-character` (with `&guest`, `&empty` and `&scale=`), at interface scales 60%, 100% and 160%, and on a short screen.
- The Spellbook on `web/dev/spellbook.html` (`?class=`, `&scale=`, `&bars=`, `&locked`), every class at 100% and 60%, one at 160%, and on a short screen; turning by button, wheel and keys. Dragging from it is covered by the interface tests, not by hand.
- Not seen in the game, nor in other browsers.

## Scrollbars (2026-12-23)

Every scrolling place wears the kit's scrollbar: a groove between two end stones, 14 px wide, and a stone handle whose gold brightens under the pointer and while it is held. It is drawn by `::-webkit-scrollbar` in `web/src/styles/scrollbars.css` for all elements, unlike the rest of the kit, so a new panel needs nothing. A browser without those pseudo-elements (Firefox) gets a thin grey bar. `scrollbar-color` and `scrollbar-width` must not be set elsewhere: Chromium then ignores the painted parts. The fade above a gold divider stands in the scrolling panel, so it ends beside the bar.

## Headers, dropdowns and one list (2026-12-23)

Asked for by the user:

- **Header:** the title in the light gold, lamplight on the stone behind it and a thin gold line with the divider's stone under it, on every window with `kit-panel`. Titles use `--font-display`.
- **Dropdowns** stay native `select` elements, dressed by `web/src/styles/select.css` with `appearance: base-select`. Browsers without it show their own.
- **Infusions** choose the weapon in a dropdown and show one list. Infusions, Titles and Collection list everything: the owned first, then the rest, each from the rarest down (`web/src/domain/collection.ts`, from the catalogue shipped with the page).
- **Spellbook:** a spell's key is a small mark on its icon, as on the action bar, not a line "Key 1". The spell pointed at, or focused, lights its slots on the action bars.

## Fonts, painted tabs, search and dragged spells (2026-12-23)

Asked for by the user:

- **Fonts:** Marcellus for titles, section names and tabs, Alegreya for all other text, chosen by the user from three samples; both OFL-1.1, bundled and pinned like the Inter they replace. Alegreya's small letters are low, so `font-size-adjust` draws every font with small letters half as high as its size; numerals stand on the line everywhere. **Settings → General → Font** (asked for next) keeps that pair as the default and offers Cinzel with Alegreya Sans, Metamorphous with Spectral, and plain Inter; the choice is saved with the interface profile, and a browser fetches only the files of the pair in use.
- **Tabs** have pictures of their own: a dim bronze frame, and for the open one a gold frame. All are the same height and stand behind the window; the open one is lit, and marked by a gold stone over the window's edge. The stone is a piece of its own and the glow is painted by the stylesheet, so tabs are as wide as their names. A first version had icons and a larger open tab in front of the window; the user found it cramped. The icons and the small top stone are kept in the kit, unused.
- **Search** in the Spellbook, every Inventory tab and Settings (`web/src/ui/SearchField.tsx`, `web/src/domain/search.ts`): every word must be in the name, the rarity, the kind or the description, in any order. The bags dim what does not match, so that nothing leaves its slot; lists leave it out. Settings searches all sections at once and shows the found settings, ready to change, under their sections' names. Escape empties the field before it closes the window.
- **A dragged spell** is its icon alone, as wide as the slots are on screen (measured, whatever their scale), without the spell's name over it.

## Every window (2026-12-23)

Asked for by the user, after approving the tabs: the rest of the interface, the Inventory's drop shadow on all windows, and two new pictures for sliders.

- **`kit-panel` is the default.** `DockWindow`, `Modal` and `MovableWindow` wear it with the same header and close button, so Play, Friends, Hub, Rites, the class guide, the game menu, Settings, the layout and map editors and all prompts look like the Inventory. The class guide gives up its border in the class colour (ADR 0124); its name keeps the colour.
- **One shadow**, `--window-shadow` in `obsidian.css`, for every window; also the scoreboard, custom lobby, death recap and character creator, which are otherwise not in the kit yet.
- **Buttons** in windows come from `web/src/ui/Button.tsx`: the main one of a set is lit, `color="red"` marks one that takes something away. `kit-pick` is a choice without a frame (Unranked/Ranked, the sections of Settings), `kit-menu` a menu; tick boxes and text fields in a window need no class.
- **Sliders** have a painted track and a handle set with a stone, everywhere: Settings, stat points, the character creator.
- **Play** has the Inventory's tabs. Its rows no longer say Ranked or Unranked: the switch above does.
- **Friends** is one list under headings with counts (requests, online, offline, sent, blocked), so a row only says what its heading does not, with a search over all of it. Presence is a small cut stone.
- A prompt opened from Settings lay behind it, since Settings became a floating window (ADR 0166): dialogs now lie over floating ones.

Texts in windows keep their size in pixels at every interface scale, as before, while Radix buttons grow. Lab: `web/dev/windows.html`.

## The rest of the interface (2026-12-25)

The user asked to "continue with the UI styling for each missing area". Built, pending the user's look; the list of parts is in [UI-REVIEW.md](../UI-REVIEW.md) (2026-12-25).

- **`kit-plate`** is the ground of a small HUD part: the tooltip's stone in a button's plain rim, drawn over the part's own 1 px border, so nothing moved or grew. `--kit-lamp` lights it from below in the colour of its news. The clock, preparation, results, queue, match status, summons, loss of control, spectator bar, FPS display, combat log and death recap stand on it. No new picture was made.
- **Chat and the combat log** are on screen for hours, so at rest their ground is plain near black at 90%, without texture. They were a see-through tint, unreadable over a bright arena.
- **Action slots** are the kit's slot. Every state is a line inside the rim (`--slot-ring`): out of range or no target in ember with a red wash, not usable now in grey without a line, locked out in violet with the school's name, ready by a proc in bright gold with a glow, held in white. The icon stays recognisable under a cooldown.
- **Every tooltip** (`Hint`) and the unit card wear `kit-tooltip`.
- **Refused casts** stand on a band of dark that fades to both sides, not in a box.
- **The scoreboard** is a window in the window frame; the outcome is told by its title and the light behind it, no longer by a coloured border.
- **The character creator's** swatches are square and its view buttons a plate; the launcher page, the account menu and the match history use the kit's pieces.

Lab: `web/dev/hud.html?show=…` (the parts are listed in `web/dev/hud-lab.tsx`).
