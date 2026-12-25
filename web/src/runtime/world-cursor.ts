// The cursor over the world: the game's own, with an edge of light over what
// it can act on (base.css reads `data-cursor`; the art is cursor-art.css).
// Turning the camera hides it whatever this says (pointer.ts).

import type { Snapshot } from "../bridge/snapshot";
import { reactionTo } from "../domain/units/reaction";
import { resolveUnit } from "../domain/units/tags";
import { engine } from "../state/session";
import { atStation, stationWorks } from "./stations";
import { unitRoster } from "./commands";

export type WorldCursor = "attack" | "help" | "interact" | "interact-far";

/** What the cursor points at in `s`; null for nothing it acts on. */
export function cursorOver(s: Snapshot | null): WorldCursor | null {
  if (!s || s.spectating) return null;
  if (s.hoveredUnit) {
    const roster = unitRoster(s, null);
    const unit = resolveUnit(s.hoveredUnit, roster);
    const reaction = unit && unit.health > 0 ? reactionTo(unit, roster) : null;
    if (reaction === "hostile") return "attack";
    if (reaction === "friendly") return "help";
  }
  const station = s.station?.hovered;
  if (!station || !stationWorks(station)) return null;
  return atStation(station, s) ? "interact" : "interact-far";
}

export function installWorldCursor(canvas: HTMLCanvasElement) {
  const follow = () => {
    const over = cursorOver(engine.get());
    if (over) canvas.dataset.cursor = over;
    else delete canvas.dataset.cursor;
  };
  const stop = engine.subscribe(follow);
  return () => {
    stop();
    delete canvas.dataset.cursor;
  };
}
