import { Button } from "@radix-ui/themes";
import type { CSSProperties } from "react";
import { classById, classLabel } from "../../domain/classes";
import { type LinkState, inMatch } from "../../domain/network";
import {
  DEFAULT_BUILD,
  STATS,
  addPoints,
  buildFor,
  effectText,
  pointsLeft,
  removePoints,
  sameBuild,
} from "../../domain/stats";
import { STAT_RULES } from "../../generated/spells.js";
import { classChoice, customClass } from "../../state/class-choice";
import { networkLink } from "../../state/network";
import { setBuild, statBuilds, statSaveError } from "../../state/stat-builds";
import { createStore, useStore } from "../../state/store";

const NO_LINK = createStore<LinkState>({ phase: "idle", attempt: 0, ended: null, status: null });
/** Points a shift-click moves. */
const SHIFT_POINTS = 5;

/** The stat points of the class the player plays (ADR 0164): a row for each
 * stat with its points and what they do, the points left and the way back
 * to the default build. A change is saved on this device and applies at once
 * in the hub and in practice; a match keeps the build it started with. */
export function StatPoints() {
  const chosen = useStore(classChoice, (c) => c);
  const forCustom = useStore(customClass, (c) => c);
  const builds = useStore(statBuilds, (b) => b);
  const saveError = useStore(statSaveError, (e) => e);
  const link = useStore(networkLink, (l) => l);
  const playing = useStore(link?.state ?? NO_LINK, inMatch);
  const classId = forCustom ?? chosen;
  const row = classById(classId);
  const build = buildFor(builds, classId);
  const left = pointsLeft(build);
  return (
    <section className="character-stats" aria-label="Stats">
      <h3 className="inventory-section-title">Stats{row ? ` · ${classLabel(row)}` : ""}</h3>
      {STATS.map(({ id, name }) => {
        const points = build[id];
        const effect = effectText(id, points);
        return (
          <div key={id} className="character-stat" role="group" aria-label={name}>
            <span className="character-stat-name">{name}</span>
            <span className="character-stat-points">
              <button
                type="button"
                className="character-stat-button"
                aria-label={`Remove a point from ${name}`}
                disabled={points === 0}
                onClick={(event) =>
                  setBuild(classId, removePoints(build, id, event.shiftKey ? SHIFT_POINTS : 1))
                }
              >
                −
              </button>
              <output className="character-stat-value" aria-label={`${name} points`}>
                {points}
              </output>
              <button
                type="button"
                className="character-stat-button"
                aria-label={`Add a point to ${name}`}
                disabled={left === 0}
                onClick={(event) =>
                  setBuild(classId, addPoints(build, id, event.shiftKey ? SHIFT_POINTS : 1))
                }
              >
                +
              </button>
            </span>
            <span className="character-stat-bar" data-stat={id} aria-hidden="true">
              <span style={{ "--stat-share": points / STAT_RULES.points } as CSSProperties} />
            </span>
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
          disabled={sameBuild(build, DEFAULT_BUILD)}
          onClick={() => setBuild(classId, DEFAULT_BUILD)}
        >
          Reset to default
        </Button>
      </div>
      <p className="character-stats-note">
        {playing
          ? "This match keeps the stats it started with. Changes apply from your next match."
          : "Each class keeps its own stats. Shift-click moves 5 points."}
      </p>
      {saveError && (
        <p className="character-stats-note" role="alert">
          {saveError}
        </p>
      )}
    </section>
  );
}
