// Using the hub's stations (ADR 0193): the interact key and a right click
// open them, and leaving closes them. Being near is a rule of the interface, not
// a security boundary: the door checks what a forging costs, not where the
// player stands.

import { isStation, type StationId } from "../domain/stations";
import { rejectCast } from "./cast-feedback";
import type { Snapshot } from "../bridge/snapshot";
import { characterKits, initialPreview, preview } from "../state/appearance";
import {
  blocksGameplay,
  customizing,
  draggingSpell,
  engine,
  error,
  prematch,
  setPanel,
} from "../state/session";
import { forgeWindowVisible } from "../state/windows";

export const TOO_FAR = "Too far away";

/** Whether a living player stands in reach of `id` in a hub world. */
export function atStation(id: StationId, s: Snapshot | null = engine.get()) {
  return !!s?.hub && s.player.health > 0 && !!s.station?.within.includes(id);
}

/** Whether `id` can be used at all: the mirror needs characters to show. */
export const stationWorks = (id: StationId) => id !== "mirror" || characterKits.get().length > 0;

/** Opens the station `id` if the player is at it; the forge's window closes
 * on a second use. Says whether it did anything. */
export function useStation(id: StationId): boolean {
  if (draggingSpell.get() || error.get() || blocksGameplay()) return false;
  if (!atStation(id) || !stationWorks(id)) return false;
  if (id === "forge") {
    forgeWindowVisible.set(!forgeWindowVisible.get());
    return true;
  }
  setPanel(null);
  preview.set(initialPreview());
  customizing.set(true);
  return true;
}

/** The interact key: the station the player faces, if any. */
export function useNearStation() {
  const near = engine.get()?.station?.near;
  return near ? useStation(near) : false;
}

/** The engine's right click on a station, in reach or not. */
export function interactStation(id: string) {
  if (!isStation(id) || blocksGameplay() || !stationWorks(id)) return;
  if (engine.get()?.player.health && !atStation(id)) rejectCast(TOO_FAR);
  else useStation(id);
}

/** Closes what a station opened once the player is no longer at it (walked
 * away, fell, entered a match, left the hub), and gives the canvas a hand
 * over a station in reach. */
export function installStations(canvas: HTMLCanvasElement) {
  const follow = () => {
    const s = engine.get();
    if (forgeWindowVisible.get() && !atStation("forge", s)) forgeWindowVisible.set(false);
    // The launcher page's first creation has no station.
    if (customizing.get() && !prematch.get() && !atStation("mirror", s)) customizing.set(false);
    const hovered = s?.station?.hovered;
    canvas.toggleAttribute(
      "data-usable",
      !!hovered && stationWorks(hovered) && atStation(hovered, s),
    );
  };
  const stop = engine.subscribe(follow);
  return () => {
    stop();
    canvas.removeAttribute("data-usable");
  };
}
