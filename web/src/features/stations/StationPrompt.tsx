import { type ReactNode, useLayoutEffect, useRef } from "react";
import { shortLabel } from "../../domain/bindings/model";
import { placeLabel, STATIONS } from "../../domain/stations";
import { atStation, stationWorks, TOO_FAR } from "../../runtime/stations";
import { worldCursor } from "../../runtime/unit-hover";
import { useConfigSelector } from "../../state/config";
import { engine, interaction, nameplateScene } from "../../state/session";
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

/** The hub station the player can use or points at (ADR 0193): its key (a
 * right mouse button when none is bound or only a click means it) and name,
 * beside the cursor while that points at it, else beside the station; "Too
 * far away" out of reach. */
export function StationPrompt() {
  const near = useStore(engine, (s) => s?.station?.near ?? null);
  const hovered = useStore(engine, (s) => s?.station?.hovered ?? null);
  const pointing = useStore(worldCursor, (at) => at !== null);
  const alive = useStore(engine, (s) => (s?.player.health ?? 0) > 0);
  const forging = useStore(forgeWindowVisible, (v) => v);
  const editing = useStore(interaction, (s) => s.layout || s.quick);
  const key = useConfigSelector((c) => c.bindings.interact?.find(Boolean) ?? null);
  const pointed = pointing ? hovered : null;
  const id = pointed ?? near;
  if (!id || !alive || editing || !stationWorks(id) || (id === "forge" && forging)) return null;
  const usable = atStation(id);
  return (
    <Beside key={`${id} ${pointed !== null}`} cursor={pointed !== null}>
      {usable &&
        (key && id === near ? (
          <kbd className="station-key">{shortLabel(key)}</kbd>
        ) : (
          <RightMouse />
        ))}
      <span className="station-name">
        {STATIONS[id].label}
        {!usable && <small>{TOO_FAR}</small>}
      </span>
    </Beside>
  );
}

/** Keeps a label beside the cursor, or beside the near station as the
 * camera moves. */
function Beside({ cursor, children }: { cursor: boolean; children: ReactNode }) {
  const label = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const place = () => {
      const element = label.current;
      if (!element) return;
      const at = cursor
        ? worldCursor.get()
        : ((nameplateScene.get() ?? engine.get())?.station?.screen ?? null);
      element.hidden = !at;
      if (!at) return;
      const [x, y] = placeLabel(
        at,
        [element.offsetWidth, element.offsetHeight],
        [window.innerWidth, window.innerHeight],
        cursor ? "cursor" : "object",
      );
      element.style.left = `${x}px`;
      element.style.top = `${y}px`;
    };
    place();
    return (cursor ? worldCursor : nameplateScene).subscribe(place);
  });
  return (
    <div className="kit-tooltip station-prompt" ref={label} role="status">
      {children}
    </div>
  );
}
