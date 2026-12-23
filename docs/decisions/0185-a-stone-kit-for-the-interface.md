# ADR 0185: A stone kit for the interface

Date: 2026-12-23. Status: **proposed**. Built for the Inventory window only; the user judges the before and after pictures before it reaches the game or another window.

## Context

Windows wear a painted stone frame ([ADR 0059](0059-hud-art-and-combat-feedback.md)), but everything inside it is flat CSS: hairline boxes, a tab underline, rounded tooltips. The user generated twelve textures for the missing pieces.

## Decision

- **One script makes the kit.** `scripts/prepare_ui_kit.py` turns the masters (in the gitignored `assets/ui/source/kit/`) into WebPs in `assets/ui/kit/`, at twice their drawn size, and writes their slices to `web/src/styles/kit-art.css`.
- **The art is the frame only.** Each piece is a 9-slice border with an open middle; `web/src/styles/kit.css` paints the middle in palette colours. A painted middle smeared or banded on wide controls.
- **Classes are opt-in** (`kit-panel`, `kit-well`, `kit-slot`, `kit-button`, `kit-tab`, `kit-tooltip`, `kit-field`, `kit-divided`, `kit-bar`). Nothing without one changes; a unit test holds that. `Hint` takes a `className` so that only the Inventory's tooltips change.
- **Two buttons.** Below about 44 px of height the gold corners are specks, so `kit-button` has mitred corners made from the same frame. The ornate frame is for taller buttons, and in its bright gold it marks the chosen one of a set (the title worn).
- **Every button state has the normal button's shape.** Pressed and disabled are derived from the normal master, because the generated ones came out lighter than it. Hover uses its own master's brighter frame.
- **Slots stay quiet.** Their gold is halved; the colour round a filled slot is its rarity's. The stone reaches into the gap between slots, so icons and hit areas keep their size.

## Consequences

The kit adds 38 KB of pictures. Tabs are wider than before; every other control in the window keeps its box. The Inventory has no text field: `kit-field` is only on the sheet at `web/dev/ui-kit.html`.

The window frame's own edge (`window-frame.webp`) repeats with visible steps in brightness along the stone. That is older art and was left alone.

## Checked by

- Headless Chromium at 1x and 2x on `web/dev/inventory.html` and `web/dev/ui-kit.html`: boxes of all controls against the old look, and of a button at rest, hovered and pressed. The Character window, which shares styles, is the same to the pixel.
- Text on the kit's fills is at least 4.5:1, worked out from the palette; disabled labels are 3.5:1.
- Not seen in the game, nor in other browsers.
