# ADR 0166: Windows leave the keys with the game

Date: 2026-12-21. **Status: requested by the user** ("when the game menu is up it should allow you to walk around still via mouse / keyboard and your binds should still work. none of the popups/alerts/actions/menus should take keyboard focus automatically").

## Decision

- **Play goes on behind every window over the arena**: the game menu, Settings, the scoreboard, the custom lobby and the match-ready prompt, as it already did behind the docked windows. Walking, the camera, autorun and binds keep working, and opening one releases no held key. The menu and Settings have no scrim; the scoreboard and the lobby keep their dimmed background, but the mouse goes through it.
- **Nothing takes keyboard focus by itself.** A window's field or button has focus only once clicked or reached with the keyboard (Shift+Tab where it is free, as before). Accept, Queue again and the add-friend field no longer start focused in the game.
- **Only typing keeps the keys.** A slider or checkbox gives them back when let go, a dropdown when its choice is made or its list is closed.
- **Still exclusive**, because they need the keys themselves or there is no game behind them: a key being bound and its conflict prompt, quick binding, the layout editor, the character close-up and the launcher page.
- **Escape** closes the menu or Settings, once; in a text field it stays that field's. With the scoreboard or the lobby open it closes the docked windows over them first.
- Nameplates, the round clock, the combat log, tooltips and the spectator bar stay visible behind the menu and Settings, since the player is still playing.
- Changing a setting releases held keys only when it changes the profile, the binds or the bars.

## Consequences

- `blocksGameplay()` no longer counts the menu, Settings, the scoreboard or the lobby. A new window must not set `data-keyboard-owner` or `autoFocus` unless it is one of the exclusive modes above.
- Keys pressed for the game no longer answer a prompt by accident (a jump on a focused Accept), but answering one from the keyboard now needs focus moved to it first.
