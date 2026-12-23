import type { Snapshot } from "../bridge/snapshot";
import type { AbilityId } from "../domain/action-bars/model";
import { createStore } from "./store";
export const engine = createStore<Snapshot | null>(null);
/** The engine's download while it arrives (`loader.ts`), for the loading bar. */
export const engineDownload = createStore<{ loaded: number; total: number } | null>(null);
// Render-rate presentation, separate from the throttled ordinary HUD snapshot.
export const nameplateScene = createStore<Snapshot | null>(null);
export const focus = createStore<string | null>(null);
export const draggingSpell = createStore(false);
export const pressingSpell = createStore(false);
/** The spell pointed at or focused in the Spellbook: its action slots light up. */
export const spellInBook = createStore<AbilityId | null>(null);
// Input feedback only; independent of spell assignments and combat availability.
export const heldSlots = createStore<ReadonlySet<string>>(new Set());
// Synchronous reset intent lets input adapters release browser capture before
// the one-shot engine reset is queued, regardless of its UI/key entry point.
export const inputReset = createStore(0);
export const spellDragPreview = createStore<{
  /** How wide the action slots are on screen, in CSS pixels, if any shows. */
  size: number | null;
  x: number;
  y: number;
  target: string | null;
  ability: AbilityId;
} | null>(null);
export type Panel = "menu" | "settings" | "spellbook" | null;
export const selectedLayout = createStore<string | null>(null);
export const interaction = createStore({
  panel: null as Panel,
  quick: false,
  layout: false,
  hovered: null as string | null,
  capture: null as { action: string; entry: 0 | 1 } | null,
});
export const error = createStore("");
// Set by the character customizer; kept here so input does not import UI state.
export const customizing = createStore(false);
// The launcher page before entering the game (features/launcher-page).
// Gameplay waits until the player enters.
export const prematch = createStore(false);
// Post-match scoreboard retained locally after the match ends.
export const scoreboardVisible = createStore(false);
// Private custom match lobby window.
export const customLobbyVisible = createStore(false);
/** Whether the game takes no input: outside the arena, or while a mode needs
 * the keys itself (a key capture, quick binding, the layout editor). Windows,
 * menus and prompts never do: the player walks, looks and casts with them
 * open (the user's request of 2026-12-21, ADR 0166). */
export function blocksGameplay() {
  const mode = interaction.get();
  return customizing.get() || prematch.get() || !!mode.capture || mode.quick || mode.layout;
}
export function setPanel(panel: Panel) {
  interaction.set({
    ...interaction.get(),
    panel,
    quick: false,
    layout: false,
    capture: null,
    hovered: null,
  });
}
export function setMode(mode: "quick" | "layout") {
  const s = interaction.get();
  interaction.set({
    panel: null,
    quick: mode === "quick" ? !s.quick : false,
    layout: mode === "layout" ? !s.layout : false,
    hovered: null,
    capture: null,
  });
}
