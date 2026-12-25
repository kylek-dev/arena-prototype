import { interaction, setMode, setPanel } from "./session";
import { createStore } from "./store";

/** The settings section the layout editor was opened from (Settings →
 * Action bars → Edit layout), so its window can offer the way back; null
 * when the editor was opened any other way. */
export const layoutReturn = createStore<string | null>(null);

/** The section Settings shows next, once: back from the layout editor, or
 * asked for by name (`/keybinds`). */
export const settingsReturn = createStore<string | null>(null);

/** Closes Settings and opens the layout editor, remembering the section. */
export function editLayoutFrom(section: string) {
  // Opening a panel always ends layout mode, so this toggles it on, as the
  // "layout" command does.
  if (interaction.get().layout) setPanel(null);
  setMode("layout");
  layoutReturn.set(section);
}

/** Closes the layout editor and reopens Settings on the section it came from. */
export function backToSettings() {
  settingsReturn.set(layoutReturn.get());
  layoutReturn.set(null);
  setPanel("settings");
}

// The way back is offered only while that same visit to the editor lasts.
interaction.subscribe(() => {
  if (!interaction.get().layout && layoutReturn.get() !== null) layoutReturn.set(null);
});
