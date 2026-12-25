import { createStore } from "./store";
// The in-game windows the launcher opens (P Play, F Friends, U Character,
// I Inventory); S Spells uses
// the spellbook panel; the class guide opens from the class picker, the
// spellbook and a unit's menu. All of them open in the window dock
// (`WindowDock`).
export const playWindowVisible = createStore(false);
export const friendsWindowVisible = createStore(false);
/** H: the hub's players around you (ADR 0056). */
export const hubWindowVisible = createStore(false);
/** I: level, currencies and items in tabs (ADRs 0090, 0153). */
export const inventoryWindowVisible = createStore(false);
export type InventoryTab = "bags" | "infusions" | "forge" | "titles" | "collection";
/** The Inventory window's tab, kept while it is closed. */
export const inventoryTab = createStore<InventoryTab>("bags");
/** The hub's forge (ADR 0193): opened at its station only. */
export const forgeWindowVisible = createStore(false);
/** U: the character, its level and ranked standings (ADRs 0089, 0153). */
export const characterWindowVisible = createStore(false);
export type PlayTab = "practice" | "queue" | "host" | "class";
/** The Play window's tab, kept while it is closed. */
export const playTab = createStore<PlayTab>("queue");
/** Opens the Play window on `tab`. */
export function openPlay(tab: PlayTab = playTab.get()) {
  playTab.set(tab);
  playWindowVisible.set(true);
}
/** Rites (the user's request of 2026-12-21): the player's own casting
 * orders, written and put on the action bars. */
export const ritesWindowVisible = createStore(false);
/** The class guide (ADR 0124): the data id of the class it shows; null
 * while closed. */
export const classGuide = createStore<string | null>(null);
/** Opens the class guide on class `id` (the picker, the spellbook and a
 * unit's menu open it). */
export function openClassGuide(id: string) {
  classGuide.set(id);
}
export function closeClassGuide() {
  classGuide.set(null);
}
/** Closes them all; `true` when one was open (Escape closes them first). */
export function closeLauncherWindows() {
  const open =
    playWindowVisible.get() ||
    friendsWindowVisible.get() ||
    hubWindowVisible.get() ||
    inventoryWindowVisible.get() ||
    forgeWindowVisible.get() ||
    characterWindowVisible.get() ||
    ritesWindowVisible.get() ||
    classGuide.get() !== null;
  classGuide.set(null);
  playWindowVisible.set(false);
  inventoryWindowVisible.set(false);
  forgeWindowVisible.set(false);
  characterWindowVisible.set(false);
  friendsWindowVisible.set(false);
  hubWindowVisible.set(false);
  ritesWindowVisible.set(false);
  return open;
}
