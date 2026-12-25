import { Button } from "@radix-ui/themes";
import { type CSSProperties, useEffect, useRef } from "react";
import {
  DEFAULT_BUILD,
  STATS,
  type StatBuild,
  buildFor,
  effectText,
  movePoints,
  pointsLeft,
  sameBuild,
} from "../../domain/stats";
import { STAT_RULES } from "../../generated/spells.js";
import { classChoice, customClass } from "../../state/class-choice";
import { setBuild, statBuilds, statSaveError } from "../../state/stat-builds";
import { useStore } from "../../state/store";

/** The stat points of the class the player plays (ADR 0168): a slider for
 * each stat with what its points do, the points left and the way back
 * to the default build. A change is saved on this device and applies at once
 * in the hub and in practice; a match keeps the build it started with. */
export function StatPoints() {
  const chosen = useStore(classChoice, (c) => c);
  const forCustom = useStore(customClass, (c) => c);
  const builds = useStore(statBuilds, (b) => b);
  const saveError = useStore(statSaveError, (e) => e);
  const classId = forCustom ?? chosen;
  const build = buildFor(builds, classId);
  const left = pointsLeft(build);
  // The build as a drag began: each move is worked out from it, so dragging
  // back returns the points the other stats gave.
  const dragFrom = useRef<StatBuild | null>(null);
  const startDrag = (from: StatBuild) => {
    dragFrom.current = from;
  };
  useEffect(() => {
    const end = () => {
      dragFrom.current = null;
    };
    // On the window: the pointer may be let go anywhere.
    window.addEventListener("pointerup", end);
    window.addEventListener("pointercancel", end);
    return () => {
      window.removeEventListener("pointerup", end);
      window.removeEventListener("pointercancel", end);
    };
  }, []);
  return (
    <section className="character-stats" aria-label="Stats">
      {STATS.map(({ id, name }) => {
        const points = build[id];
        const effect = effectText(id, points);
        return (
          <div key={id} className="character-stat kit-well" role="group" aria-label={name}>
            <span className="character-stat-name">{name}</span>
            <output className="character-stat-value">{points}</output>
            <input
              type="range"
              className="character-stat-slider kit-slider"
              data-stat={id}
              aria-label={`${name} points`}
              aria-valuetext={`${points} points, ${effect}`}
              min={0}
              max={STAT_RULES.points}
              step={1}
              value={points}
              style={{ "--kit-share": points / STAT_RULES.points } as CSSProperties}
              onPointerDown={() => startDrag(build)}
              onChange={(event) =>
                setBuild(classId, movePoints(dragFrom.current ?? build, id, +event.target.value))
              }
            />
            <span className="character-stat-effect">{effect}</span>
          </div>
        );
      })}
      <div className="character-stats-foot">
        <span role="status">
          {left} of {STAT_RULES.points} points left
        </span>
        <Button
          size="1"
          variant="soft"
          color="gray"
          className="kit-button"
          disabled={sameBuild(build, DEFAULT_BUILD)}
          onClick={() => setBuild(classId, DEFAULT_BUILD)}
        >
          Reset to default
        </Button>
      </div>
      {saveError && (
        <p className="character-note" role="alert">
          {saveError}
        </p>
      )}
    </section>
  );
}
