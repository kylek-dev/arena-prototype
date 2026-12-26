import { CLASSES } from "../../generated/spells.js";
import {
  defaultConfig,
  MAX_PROFILES,
  type Preferences,
  type Profile,
  switchClassBars,
} from "./schema";

const text = (value: unknown) => JSON.stringify(value);

/** Whether a player ever changed this profile. The game itself switches a
 * new profile's bars to the class in play. */
function untouched(profile: Profile): boolean {
  const fresh = defaultConfig();
  const mine = text(profile.config);
  return (
    mine === text(fresh) || CLASSES.some((row) => mine === text(switchClassBars(fresh, row.id)))
  );
}

function freeName(base: string, taken: ReadonlySet<string>): string {
  for (let n = 1; ; n++) {
    const suffix = n === 1 ? " (older)" : ` (older ${n})`;
    const name = base.slice(0, 40 - suffix.length) + suffix;
    if (!taken.has(name)) return name;
  }
}

/** Two devices' profiles in one (ADR 0205). Of a profile both changed, the
 * newer device's stays in place and the older device's is kept beside it.
 * `null` when that is more profiles than fit: nothing is ever dropped. */
export function mergePreferences(
  newer: Preferences,
  older: Preferences,
  makeId: () => string,
): Preferences | null {
  const profiles = [...newer.profiles];
  const names = new Set(profiles.map((p) => p.name));
  for (const profile of older.profiles) {
    const same = newer.profiles.find((p) => p.id === profile.id);
    if (same && (text(same.config) === text(profile.config) || untouched(profile))) continue;
    const name = names.has(profile.name) ? freeName(profile.name, names) : profile.name;
    names.add(name);
    profiles.push({ ...profile, id: same ? makeId() : profile.id, name });
  }
  return profiles.length > MAX_PROFILES ? null : { ...newer, profiles };
}
