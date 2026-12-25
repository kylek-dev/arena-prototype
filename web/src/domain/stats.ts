// Stat points (ADR 0168): how the player spreads one budget over cast
// speed, critical strikes, defense and damage (`ruin` in code and data, ADR 0165), one build per
// class. The numbers come
// from the generated rules (`STAT_RULES`); the server checks every build,
// this only edits, saves and sends it.

import { STAT_RULES } from "../generated/spells.js";
import { classById } from "./classes";

/** Points put in each stat. */
export type StatBuild = {
  readonly castSpeed: number;
  readonly crit: number;
  readonly defense: number;
  readonly ruin: number;
};
export type StatId = keyof StatBuild;
export type StatRules = typeof STAT_RULES;

/** Every stat as the Character window lists it, with its name in the Character window. */
export const STATS: readonly { id: StatId; name: string }[] = [
  { id: "castSpeed", name: "Cast speed" },
  { id: "crit", name: "Critical strike" },
  { id: "ruin", name: "Damage" },
  { id: "defense", name: "Defense" },
];

/** The build of a player who chose none. */
export const DEFAULT_BUILD: StatBuild = STAT_RULES.defaultBuild;

export function totalPoints(build: StatBuild) {
  return build.castSpeed + build.crit + build.defense + build.ruin;
}

/** Points still to spend. */
export function pointsLeft(build: StatBuild, rules: StatRules = STAT_RULES) {
  return rules.points - totalPoints(build);
}

export function sameBuild(a: StatBuild, b: StatBuild) {
  return STATS.every(({ id }) => a[id] === b[id]);
}

/** `value` as a build within the budget: whole points, none negative.
 * Anything else is `null`, never trimmed. */
export function parseBuild(value: unknown, rules: StatRules = STAT_RULES): StatBuild | null {
  if (!value || typeof value !== "object") return null;
  const { castSpeed, crit, defense, ruin } = value as Record<string, unknown>;
  const points = (n: unknown): n is number => Number.isInteger(n) && (n as number) >= 0;
  if (!points(castSpeed) || !points(crit) || !points(defense) || !points(ruin)) return null;
  const build = { castSpeed, crit, defense, ruin };
  return totalPoints(build) <= rules.points ? build : null;
}

/** `build` with `value` points in `stat` (kept within the budget). Points
 * left are spent first; past them the other stats give theirs, always the
 * one that has the most, so one slider can go all the way up. Lowering a stat
 * leaves its points to spend. The same object when nothing changes. */
export function movePoints(
  build: StatBuild,
  stat: StatId,
  value: number,
  rules: StatRules = STAT_RULES,
): StatBuild {
  const next: Record<StatId, number> = {
    ...build,
    [stat]: Math.max(0, Math.min(rules.points, Math.round(value))),
  };
  const others = STATS.map(({ id }) => id).filter((id) => id !== stat);
  while (totalPoints(next) > rules.points) {
    next[others.reduce((most, id) => (next[id] > next[most] ? id : most))] -= 1;
  }
  return sameBuild(next, build) ? build : next;
}

/** Permille as a percentage: `50` is `5%`, `5` is `0.5%`. */
const percent = (permille: number) => `${permille / 10}%`;

/** What `points` in `stat` do, in plain words. */
export function effectText(stat: StatId, points: number, rules: StatRules = STAT_RULES) {
  switch (stat) {
    case "castSpeed":
      return `+${percent(points * rules.castSpeedPermille)} cast speed`;
    case "crit":
      return `${percent(points * rules.critPermille)} chance to hit or heal for ${rules.critDamagePercent}%`;
    case "defense":
      return `${percent(points * rules.defensePermille)} less damage taken`;
    case "ruin":
      return `${percent(points * rules.ruinPermille)} more damage dealt`;
  }
}

/** A build as the door's JSON writes it. */
export function doorStats(build: StatBuild) {
  return {
    cast_speed: build.castSpeed,
    crit: build.crit,
    defense: build.defense,
    ruin: build.ruin,
  };
}

/** The builds chosen on this device, by class id; a class without one plays
 * the default build. */
export type StatBuilds = Readonly<Record<string, StatBuild>>;

export function buildFor(builds: StatBuilds, classId: string): StatBuild {
  return Object.hasOwn(builds, classId) ? builds[classId] : DEFAULT_BUILD;
}

/** Where the builds are kept on this device, like the class choice. */
export const STATS_KEY = "arena.stats.v1";

/** The saved builds, each checked: one that is corrupt, over the budget or
 * for an unknown class is left out, so that class plays the default. */
export function loadBuilds(storage: Pick<Storage, "getItem"> | null): StatBuilds {
  try {
    const saved: unknown = JSON.parse(storage?.getItem(STATS_KEY) ?? "null");
    if (!saved || typeof saved !== "object" || Array.isArray(saved)) return {};
    const builds: Record<string, StatBuild> = {};
    for (const [id, value] of Object.entries(saved)) {
      // One saved before Ruin (ADR 0165) has no points in it.
      const build =
        classById(id) && value && typeof value === "object"
          ? parseBuild({ ruin: 0, ...value })
          : null;
      if (build) builds[id] = build;
    }
    return builds;
  } catch {
    // Not JSON, or storage is unavailable (private modes).
    return {};
  }
}

/** Keeps the builds; `false` when they could not be saved. */
export function saveBuilds(storage: Pick<Storage, "setItem"> | null, builds: StatBuilds) {
  try {
    if (!storage) return false;
    storage.setItem(STATS_KEY, JSON.stringify(builds));
    return true;
  } catch {
    return false;
  }
}
