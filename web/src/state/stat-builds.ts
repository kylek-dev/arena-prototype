// The stat point builds this player chose (ADR 0164), one per class, kept on
// this device like the class choice: the door, a hub world and practice are
// told the build of the class being played.

import {
  type StatBuild,
  type StatBuilds,
  buildFor,
  loadBuilds,
  parseBuild,
  sameBuild,
  saveBuilds,
} from "../domain/stats";
import { createStore } from "./store";

function storage(): Storage | null {
  try {
    return window.localStorage;
  } catch {
    return null;
  }
}

export const statBuilds = createStore<StatBuilds>(loadBuilds(storage()));
/** Why the last change could not be saved on this device (empty when saved). */
export const statSaveError = createStore("");

/** The build class `classId` plays. */
export function buildOf(classId: string): StatBuild {
  return buildFor(statBuilds.get(), classId);
}

/** Gives class `classId` the build, saved on this device; `false` (and no
 * change) for one the rules do not allow. */
export function setBuild(classId: string, build: StatBuild) {
  const checked = parseBuild(build);
  if (!checked) return false;
  if (sameBuild(buildOf(classId), checked)) return true;
  const builds = { ...statBuilds.get(), [classId]: checked };
  statBuilds.set(builds);
  statSaveError.set(
    saveBuilds(storage(), builds)
      ? ""
      : "Your stats apply now but could not be saved on this device.",
  );
  return true;
}
