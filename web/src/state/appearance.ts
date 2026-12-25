import {
  defaultAppearance,
  parseAppearance,
  parseNetworkAppearances,
  practiceAppearances,
  resolveRosterSpecs,
  type Appearance,
  type Kit,
} from "../domain/appearance";
import { createStore } from "./store";
import { inventory } from "./inventory";
import { remoteCosmetics } from "./network";
import { pendingBinding } from "./binding-capture";
import { customLobbyVisible, customizing, prematch, setPanel } from "./session";

export const APPEARANCE_KEY = "arena.appearance.v1";
/** Installed kits from assets/character.json; empty without Quaternius sources. */
export const characterKits = createStore<Kit[]>([]);
/** Relayed per-seat appearances during a network match (local actor order); `null` in practice. */
export const remoteAppearances = createStore<(Appearance | null)[] | null>(null);
/** Whether this player's own fighter shows their look as they change it:
 * true in a hub world they play in (ADR 0057 amended 2026-12-17), where it
 * is sent to the world too; a match shows the look locked on joining. */
export const ownLookLive = createStore(false);
export const customizerVisible = customizing;
export const beforeMatch = prematch;
/** The customizer's camera: turn, height angle (as the ordinary orbit's
 * pitch: positive looks down from above) and zoom. */
export const PREVIEW_LEVEL_PITCH = 0.08;
/** The ordinary orbit's pitch limit (`camera::PITCH_LIMIT`). */
export const PREVIEW_PITCH_LIMIT = 1.55;
export const initialPreview = () => ({
  yaw: 0,
  pitch: PREVIEW_LEVEL_PITCH,
  zoom: 0,
});
export const preview = createStore(initialPreview());
export const appearanceSaveError = createStore("");

export function onAppearances(raw: unknown) {
  remoteAppearances.set(parseNetworkAppearances(raw));
}

export function loadAppearance(storage: Pick<Storage, "getItem">): Appearance {
  try {
    return (
      parseAppearance(JSON.parse(storage.getItem(APPEARANCE_KEY) ?? "null")) ?? {
        ...defaultAppearance,
      }
    );
  } catch {
    return { ...defaultAppearance };
  }
}
function initial() {
  try {
    return loadAppearance(localStorage);
  } catch {
    return { ...defaultAppearance };
  }
}
export const appearance = createStore(initial());
/** Whether this device holds a character its player made (or changed): the
 * launcher page offers its first creation until then (ADR 0193). */
function savedCharacter() {
  try {
    return parseAppearance(JSON.parse(localStorage.getItem(APPEARANCE_KEY) ?? "null")) !== null;
  } catch {
    return false;
  }
}
export const characterMade = createStore(savedCharacter());
/** Ends the first creation: the look as it stands is this player's. */
export function finishCharacter() {
  updateAppearance(appearance.get());
  characterMade.set(true);
}

export function updateAppearance(next: Appearance) {
  appearance.set(next);
  try {
    localStorage.setItem(APPEARANCE_KEY, JSON.stringify(next));
    appearanceSaveError.set("");
  } catch {
    appearanceSaveError.set("Your look applies now but could not be saved on this device.");
  }
}

// The engine polls this every frame; the JSON is rebuilt only on change.
let practiceCache: { kits: Kit[]; looks: Appearance[] } | null = null;
let cache: {
  kits: Kit[];
  look: Appearance;
  remote: (Appearance | null)[] | null;
  live: boolean;
  glows: Record<string, string> | undefined;
  cosmetics: ReturnType<typeof remoteCosmetics.get>;
  revision: number;
  json: string;
} | null = null;
let revision = 0;
export function readAppearance(): unknown[] {
  const kits = characterKits.get();
  const look = appearance.get();
  const remote = remoteAppearances.get();
  const live = ownLookLive.get();
  // The weapon glows the account wears (ADR 0150), by `<class id>.<hand>`:
  // the engine picks its fighter's class. Only the player's own fighter.
  const glows = inventory.get().inventory?.glows;
  // Everyone else's, as the server relays them (ADR 0150 amended): ids
  // only; the engine hides a hidden unit's weapons, glows and all.
  const cosmetics = remoteCosmetics.get();
  if (
    !cache ||
    cache.kits !== kits ||
    cache.look !== look ||
    cache.remote !== remote ||
    cache.live !== live ||
    cache.glows !== glows ||
    cache.cosmetics !== cosmetics
  ) {
    if (!practiceCache || practiceCache.kits !== kits) {
      practiceCache = { kits, looks: practiceAppearances(kits) };
    }
    const specs: object[] = resolveRosterSpecs(kits, look, practiceCache.looks, remote, live);
    if (!specs.length) return [];
    if (remote !== null && cosmetics !== null && cosmetics.length === specs.length) {
      for (let actor = 1; actor < specs.length; actor += 1) {
        const worn = cosmetics[actor]?.glows;
        if (worn && Object.keys(worn).length) specs[actor] = { ...specs[actor], glows: worn };
      }
    }
    if (glows && Object.keys(glows).length) specs[0] = { ...specs[0], glows };
    // Keep top-level actor 0 fields alongside `specs` for backwards compatibility.
    cache = {
      kits,
      look,
      remote,
      live,
      glows,
      cosmetics,
      revision: ++revision,
      json: JSON.stringify({ ...specs[0], specs }),
    };
  }
  return [cache.revision, cache.json];
}
export function readPreview(): number[] {
  const view = preview.get();
  // The launcher page covers the arena; behind it the saved character waits
  // in its close-up, as it did on the old home screen, when there is one.
  const closeUp = customizerVisible.get() || (prematch.get() && characterKits.get().length > 0);
  return [closeUp ? 1 : 0, view.yaw, view.zoom, view.pitch];
}
/** Leaves the launcher page: a fresh round with the saved look. */
export function enterArena(reset: () => void) {
  customizing.set(false);
  prematch.set(false);
  preview.set(initialPreview());
  reset();
}
/** Closes the panels and overlays a return (to the launcher page or the
 * hub) leaves behind. */
export function closeOverlays() {
  setPanel(null);
  pendingBinding.set(null);
  customizing.set(false);
  customLobbyVisible.set(false);
  preview.set(initialPreview());
}
/** Returns to the launcher page (outside the game). */
export function returnToLauncher() {
  closeOverlays();
  prematch.set(true);
}
