import { createStore } from "./store";
// The in-game windows the launcher opens (P Play, F Friends); S Spells uses
// the spellbook panel. All of them open in the window dock (`WindowDock`).
export const playWindowVisible = createStore(false);
export const friendsWindowVisible = createStore(false);
/** H: the hub's players around you (ADR 0056). */
export const hubWindowVisible = createStore(false);
/** I: ranked standings, level, currencies and items (ADRs 0089, 0090). */
export const inventoryWindowVisible = createStore(false);
export type PlayTab = "practice" | "queue" | "host" | "class";
/** The Play window's tab, kept while it is closed. */
export const playTab = createStore<PlayTab>("queue");
/** Opens the Play window on `tab`. */
export function openPlay(tab: PlayTab = playTab.get()) {
  playTab.set(tab);
  playWindowVisible.set(true);
}
/** Closes them all; `true` when one was open (Escape closes them first). */
export function closeLauncherWindows() {
  const open =
    playWindowVisible.get() ||
    friendsWindowVisible.get() ||
    hubWindowVisible.get() ||
    inventoryWindowVisible.get();
  playWindowVisible.set(false);
  inventoryWindowVisible.set(false);
  friendsWindowVisible.set(false);
  hubWindowVisible.set(false);
  return open;
}
