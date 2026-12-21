import { useRef } from "react";
import type { Snapshot } from "../../bridge/snapshot";
import {
  type CombatTextProjection,
  assignLanes,
  combatTextLabel,
  laneOffset,
  ownOutgoingText,
} from "../../domain/units/combat-text";
import { useConfigSelector } from "../../state/config";
import { error, nameplateScene } from "../../state/session";
import { useStore } from "../../state/store";

const EMPTY: CombatTextProjection[] = [];

// Returning a stable empty array avoids re-rendering on every render-rate
// engine frame while no floating combat numbers are active.
function selectCombatText(scene: Snapshot | null): CombatTextProjection[] | null {
  if (!scene) return null;
  const entries = scene.combatText;
  return entries && entries.length > 0 ? entries : EMPTY;
}

export function CombatText() {
  const entries = useStore(nameplateScene, selectCombatText);
  const failure = useStore(error, (s) => s);
  const scale = useConfigSelector((c) => c.uiScale);
  // Each number's lane, kept for its life (`assignLanes`).
  const lanes = useRef<Map<number, number>>(new Map());
  if (!entries || failure) {
    // A new round or session numbers its texts afresh.
    lanes.current = new Map();
    return null;
  }
  const shown = ownOutgoingText(entries);
  lanes.current = assignLanes(shown, lanes.current, {
    width: window.innerWidth,
    height: window.innerHeight,
    scale: scale ?? 1,
  });
  return (
    <div className="floating-combat-text" aria-hidden="true">
      {shown.map((entry) => {
        const offset = laneOffset(lanes.current.get(entry.id) ?? 0);
        return (
          <span
            key={entry.id}
            className={
              entry.avoided
                ? entry.avoided
                : entry.delta > 0
                  ? "healing"
                  : (entry.absorbed ?? 0) > 0
                    ? "absorbed"
                    : "damage"
            }
            data-spell={entry.spell ?? undefined}
            data-periodic={entry.periodic ? "" : undefined}
            data-critical={entry.critical ? "" : undefined}
            style={{
              left: `${entry.x * 100}%`,
              top: `${entry.y * 100}%`,
              opacity: Math.min(1, (1 - entry.progress) * 3),
              ["--lane-x" as string]: `${offset.x}px`,
              ["--lane-y" as string]: `${offset.y}px`,
            }}
          >
            {combatTextLabel(entry.delta, entry.absorbed, entry.avoided, entry.critical)}
          </span>
        );
      })}
    </div>
  );
}
