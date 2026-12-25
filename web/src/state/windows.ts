import { createStore } from "./store";
// The in-game windows the launcher opens (P Play, F Friends, U Character,
// I Inventory); S Spells uses the spellbook panel. All of them open in the
// window dock (`WindowDock`).
export const playWindowVisible = createStore(false);
export const friendsWindowVisible = createStore(false);
/** H: the hub's players around you (ADR 0056). */
export const hubWindowVisible = createStore(false);
/** I: level, currencies and items in tabs (ADRs 0090, 0153). */
export const inventoryWindowVisible = createStore(false);
export type InventoryTab = "bags" | "infusions" | "titles";
/** The Inventory window's tab, kept while it is closed. */
export const inventoryTab = createStore<InventoryTab>("bags");
/** The hub's forge (ADR 0193): opened at its station only. */
export const forgeWindowVisible = createStore(false);
/** U: the character: its class, stat points, class guide and level (ADRs
 * 0153, 0192). */
export const characterWindowVisible = createStore(false);
export type CharacterTab = "stats" | "guide";
/** The Character window's tab, kept while it is closed. */
export const characterTab = createStore<CharacterTab>("stats");
/** Another class whose guide the Character window shows (its data id); null
 * for the player's own. Forgotten when the window closes. */
export const guideClass = createStore<string | null>(null);
characterWindowVisible.subscribe(() => {
  if (!characterWindowVisible.get()) guideClass.set(null);
});
/** Asks the Character window to open its list of classes. */
export const classListAsked = createStore(false);
/** Opens the Character window at class selection, its list open. */
export function openClassChoice() {
  guideClass.set(null);
  characterTab.set("guide");
  characterWindowVisible.set(true);
  classListAsked.set(true);
}
/** Opens the Character window on class `id`'s guide (the spellbook, a unit's
 * menu, the death recap). The player's own class stays as it is. */
export function openClassGuide(id: string) {
  guideClass.set(id);
  characterTab.set("guide");
  characterWindowVisible.set(true);
}
export type PlayTab = "practice" | "queue" | "host";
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
/** The admin panel (ADR 0194): admins, and anyone authoring locally. */
export const adminWindowVisible = createStore(false);
export type AdminTab = "zone" | "player" | "units" | "overlays" | "combat";
/** Its tab, kept while it is closed. */
export const adminTab = createStore<AdminTab>("zone");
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
    adminWindowVisible.get();
  playWindowVisible.set(false);
  inventoryWindowVisible.set(false);
  forgeWindowVisible.set(false);
  characterWindowVisible.set(false);
  friendsWindowVisible.set(false);
  hubWindowVisible.set(false);
  ritesWindowVisible.set(false);
  adminWindowVisible.set(false);
  return open;
}
