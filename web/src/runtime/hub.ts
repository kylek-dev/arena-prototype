// Entering and leaving the hub (ADR 0057) from the page: the launcher page's
// Enter, the scoreboard's Leave after a match, and the Play and H windows.
// The door places the page in a world and hands over a ticket, which is
// joined like a match (`start.ts`).

import { closeOverlays, enterArena, returnToLauncher } from "../state/appearance";
import { matchQueue, networkLink } from "../state/network";
import { prematch } from "../state/session";
import { dispatch } from "./commands";

/** `?vfxlab=` opens the engine's effects lab (ADR 0130), which never joins
 * a world: asking the door for the hub would leave its cover up for good. */
export const vfxLabOpen = (search = location.search) => new URLSearchParams(search).has("vfxlab");

/** Asks the door for a place in a hub world; `false` without a queue
 * connection to ask on (no door) or in the VFX lab. */
export function enterHub(friend?: string) {
  if (vfxLabOpen()) return false;
  const queue = matchQueue.get();
  return !!queue && queue.joinHub(friend);
}

/** From the launcher page into the game: a fresh round, and the hub when
 * this server has one (ADR 0056). */
export function enterGame() {
  enterArena(() => dispatch("reset"));
  enterHub();
}

/** After a match: back to the hub, or to the launcher page without a door. */
export function returnToHub() {
  if (!matchQueue.get()) {
    returnToLauncher();
    return;
  }
  closeOverlays();
  prematch.set(false);
  enterHub();
}

/** Leaves the hub world (its connection closes) for practice in the arena. */
export function leaveHub() {
  matchQueue.get()?.leaveHub();
  const link = networkLink.get();
  if (link?.state.get().world) link.leave();
}
