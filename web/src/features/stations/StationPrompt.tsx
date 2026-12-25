import { shortLabel } from "../../domain/bindings/model";
import { STATIONS } from "../../domain/stations";
import { atStation, stationWorks } from "../../runtime/stations";
import { useConfigSelector } from "../../state/config";
import { engine, interaction } from "../../state/session";
import { useStore } from "../../state/store";
import { forgeWindowVisible } from "../../state/windows";
import "./stations.css";

/** What is left to press when no key is bound: a mouse, its right button
 * lit. */
const RightMouse = () => (
  <svg className="station-mouse" viewBox="0 0 20 28" role="img" aria-label="Right click">
    <path d="M10 1.5h1.5a7 7 0 0 1 7 7V12H10Z" className="station-mouse-button" />
    <rect x="1.5" y="1.5" width="17" height="25" rx="8" />
    <path d="M10 1.5V12M1.5 12h17" />
  </svg>
);

/** The hub station before the player (ADR 0193): its key (a
 * right mouse button when none is bound) and name while it can be used, its name alone while the cursor is on one out of reach. */
export function StationPrompt() {
  const near = useStore(engine, (s) => s?.station?.near ?? null);
  const hovered = useStore(engine, (s) => s?.station?.hovered ?? null);
  const alive = useStore(engine, (s) => (s?.player.health ?? 0) > 0);
  const forging = useStore(forgeWindowVisible, (v) => v);
  const editing = useStore(interaction, (s) => s.layout || s.quick);
  const key = useConfigSelector((c) => c.bindings.interact?.find(Boolean) ?? null);
  const id = near ?? hovered;
  if (!id || !alive || editing || !stationWorks(id) || (id === "forge" && forging)) return null;
  const usable = atStation(id);
  return (
    <div className="station-prompt" data-usable={usable} role="status">
      {usable && (key ? <kbd className="station-key">{shortLabel(key)}</kbd> : <RightMouse />)}
      <span>{STATIONS[id].label}</span>
    </div>
  );
}
