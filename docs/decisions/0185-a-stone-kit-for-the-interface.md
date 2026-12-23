# ADR 0185: A stone kit for the interface

Date: 2026-12-23. Status: **proposed**. The user reviewed the first pictures and said to go ahead with changes (the frame's joins, no grey fills); this is the second version, awaiting their look. Built for the Inventory window only, except the window frame, which every window wears.

## Context

Windows wear a painted stone frame ([ADR 0059](0059-hud-art-and-combat-feedback.md)), but everything inside it is flat CSS: hairline boxes, a tab underline, rounded tooltips. The user generated twelve textures for the missing pieces.

## Decision

- **One script makes the kit.** `scripts/prepare_ui_kit.py` turns the masters (in the gitignored `assets/ui/source/kit/`) into WebPs in `assets/ui/kit/`, at twice their drawn size, and writes their slices to `web/src/styles/kit-art.css`.
- **The art is the frame only.** Each piece is a 9-slice border with an open middle; `web/src/styles/kit.css` shows the window's own black stone there, darkened. A painted middle smeared or banded on wide controls.
- **No grey fills** (the user's words: "i do not like the grey used for the tab background and the titles list background"). State is told by edges and gold: the open tab has a gold line, brighter text and the panel's ground; a title row is carved stone (`kit-choice`) whose edge and gold light up under the pointer.
- **Thin lines are whole pixels.** Bevel, stone and gold of the button and tab frames are shrunk band by band, so the gold is 1 px at real size instead of a third of one.
- **The window frame's edges no longer show their joins.** The painted edges got darker along their length and repeated every 104 px. `scripts/prepare_ui_art.py window_frame` evens all four, joins them into one run of about 385 px for each side and matches the corners' stone to it. Same master, same corners; the border now uses `repeat` instead of `round`, so it is never stretched.
- **The footer has its own ground**, and the divider sits inside it, clear of what scrolls above. What scrolls fades into that ground over 36 px (2026-12-23): the user found the first, hard cut bad.
- **Classes are opt-in** (`kit-panel`, `kit-well`, `kit-slot`, `kit-button`, `kit-choice`, `kit-tab`, `kit-tooltip`, `kit-field`, `kit-divided`, `kit-bar`). Nothing without one changes; a unit test holds that. `Hint` takes a `className` so that only the Inventory's tooltips change.
- **Two buttons.** Below about 44 px of height the gold corners are specks, so `kit-button` has mitred corners made from the same frame. The ornate frame is for taller buttons, and in its bright gold it marks the chosen one of a set (the title worn).
- **Every button state has the normal button's shape.** Pressed and disabled are derived from the normal master, because the generated ones came out lighter than it. Hover uses its own master's brighter frame.
- **Slots stay quiet.** Their gold is halved; the colour round a filled slot is its rarity's. The stone reaches into the gap between slots, so icons and hit areas keep their size.

## Consequences

The kit adds 52 KB of pictures. Tabs are wider than before; every other control in the window keeps its box. The Inventory has no text field: `kit-field` is only on the sheet at `web/dev/ui-kit.html`.

The window frame is 980 px square instead of 360 (33 KB instead of 12), because its edges are longer. The Inventory's scrolling part is 8 px shorter.

## Checked by

- Headless Chromium at 1x and 2x on `web/dev/inventory.html` and `web/dev/ui-kit.html`: boxes of all controls against the old look, and of a button at rest, hovered and pressed. The first version left the Character window the same to the pixel; now its frame differs, as every window's does.
- Secondary text on the lightest pixel of the panel stone is 5.9:1; the fills are darker. Disabled labels are about 3.5:1.
- The frame on a small, a tall, a wide and an Inventory-sized window.
- Not seen in the game, nor in other browsers.
