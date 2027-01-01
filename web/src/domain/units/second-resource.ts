// A unit frame's second resource bar (ADR 0094): the second resource its
// class file lists (Dread, Toxicity, Souls...), and the mark at the least a
// finisher of that class spends of it, both read from the generated class
// and spell tables; the mark on either bar where a threshold passive of
// the class turns on (ADR 0108: Brimming at 80 Flux); and, for a class
// paying some spells in health, where its resource spells open (the
// Bloodbinder's 10 Blood); and, for a class keeping a beat on a resource,
// where its spenders open (the Tidesinger's 10 Cadence). Nothing here
// names a resource.

import { CLASSES, SPELLS, type ClassRow } from "../../generated/spells.js";
import type { UnitResource } from "./selection";

/** The resource a unit frame's second bar shows: the second its class
 * lists, or none for a unit with one resource (or an older engine), and
 * none when its class does nothing with it: no ability of its kit costs,
 * spends, gains or reads it, no passive keys on it and no aura or cast
 * builds it (the Test kit carries Toxicity unused, and the hub's training
 * dummies play it: the user's report of 2026-12-15). A unit whose class is
 * not known (a layout sample) keeps the bar. */
export function secondResource(
  unit: { resources?: UnitResource[]; classId?: string } | null,
  classes: readonly ClassRow[] = CLASSES,
  spells: typeof SPELLS = SPELLS,
) {
  if (!unit?.resources || unit.resources.length < 2) return null;
  const second = unit.resources[1];
  if (!unit.classId) return second;
  return classUses(unit.classId, second.id, classes, spells) ? second : null;
}

/** Whether any value in `value` (a spell or passive row, however deep)
 * names `resource` as its `resource`. */
function names(value: unknown, resource: string): boolean {
  if (Array.isArray(value)) return value.some((item) => names(item, resource));
  if (!value || typeof value !== "object") return false;
  for (const [key, inner] of Object.entries(value))
    if ((key === "resource" && inner === resource) || names(inner, resource)) return true;
  return false;
}

/** The shipped tables' answers, by class and resource. */
const USES = new Map<string, boolean>();

/** Whether the class does anything with `resource` (see
 * [`secondResource`]); true for a class the tables do not know. */
export function classUses(
  classId: string,
  resource: string,
  classes: readonly ClassRow[] = CLASSES,
  spells: typeof SPELLS = SPELLS,
): boolean {
  const shipped = classes === CLASSES && spells === SPELLS;
  const key = `${classId}|${resource}`;
  if (shipped && USES.has(key)) return USES.get(key) as boolean;
  const row = classes.find((candidate) => candidate.id === classId);
  let uses = true;
  if (row) {
    const kind = row.resources.find((candidate) => candidate.id === resource);
    const kit = new Set(row.kit);
    uses =
      !!kind &&
      ((kind.auraGains?.length ?? 0) > 0 ||
        (kind.castGains?.length ?? 0) > 0 ||
        (kind.tickGains?.length ?? 0) > 0 ||
        names(row.passives, resource) ||
        spells.some((spell) => kit.has(spell.index) && names(spell, resource)));
  }
  if (shipped) USES.set(key, uses);
  return uses;
}

/** The class a resource belongs to: the unit's own when the engine names
 * it, else the one class whose file lists the resource (none when several
 * do, so no other class's mark is shown). */
function classOf(classId: string | undefined, resource: string, classes: readonly ClassRow[]) {
  if (classId) return classes.find((row) => row.id === classId) ?? null;
  const owners = classes.filter((row) => row.resources.some((r) => r.id === resource));
  return owners.length === 1 ? owners[0] : null;
}

/** The shipped tables' marks, by class, resource and maximum: frames ask
 * on every snapshot, and the tables never change. */
const MARKS = new Map<string, { min: number; percent: number } | null>();

/** Where a bar marks `resource` (0–100 % of `max`): the least any finisher
 * of the class's kit must spend of it (`spendAll.min`, ADR 0108), so the
 * mark is where the finishers open (40 Dread for the Nightblade). `null`
 * when no finisher spends it, or the least is 0 or the whole pool. */
export function finisherMark(
  classId: string | undefined,
  resource: string,
  max: number,
  classes: readonly ClassRow[] = CLASSES,
  spells: typeof SPELLS = SPELLS,
): { min: number; percent: number } | null {
  const shipped = classes === CLASSES && spells === SPELLS;
  const key = `${classId ?? ""}|${resource}|${max}`;
  if (shipped && MARKS.has(key)) return MARKS.get(key) ?? null;
  const mark = computeMark(classId, resource, max, classes, spells);
  if (shipped) MARKS.set(key, mark);
  return mark;
}

function computeMark(
  classId: string | undefined,
  resource: string,
  max: number,
  classes: readonly ClassRow[],
  spells: typeof SPELLS,
): { min: number; percent: number } | null {
  const row = classOf(classId, resource, classes);
  if (!row || max <= 0) return null;
  const kit = new Set(row.kit);
  let min = Infinity;
  for (const spell of spells)
    if (kit.has(spell.index) && spell.spendAll?.resource === resource)
      min = Math.min(min, spell.spendAll.min);
  if (!Number.isFinite(min) || min <= 0 || min >= max) return null;
  return { min, percent: (min / max) * 100 };
}

/** Where a bar marks `resource` (0–100 % of `max`) for a threshold
 * passive of the class (ADR 0108): the least of it that turns the
 * passive's auras on (Brimming at 80 Flux), so the bar shows when the
 * class's state changes. One that reads "above 80" in the class's words is
 * `atLeast` 81 in the data: its mark stands on the 80 the player reads,
 * and the bar lights at 81 (the Sunwarden's burn). `null` when no passive of the
 * class keys on it, or the threshold is 0 or above the whole pool. */
export function thresholdMark(
  classId: string | undefined,
  resource: string,
  max: number,
  classes: readonly ClassRow[] = CLASSES,
): { min: number; percent: number } | null {
  const row = classOf(classId, resource, classes);
  if (!row || max <= 0) return null;
  let min = Infinity;
  for (const passive of row.passives)
    if (passive.threshold?.resource === resource) min = Math.min(min, passive.threshold.atLeast);
  if (!Number.isFinite(min) || min <= 0 || min > max) return null;
  const mark = min > 10 && min % 10 === 1 ? min - 1 : min;
  return { min, percent: (mark / max) * 100 };
}

/** The shipped tables' cost marks, by class, resource and maximum. */
const COST_MARKS = new Map<string, { min: number; percent: number } | null>();

/** Where a bar marks `resource` (0–100 % of `max`) for a class whose kit
 * pays some spells in health (ADR 0108: the Bloodbinder): the least any
 * ability of its kit costs of the resource, where its resource spells
 * open (10 Blood), so the bar tells the spells it can cast in Blood from
 * those it pays in health. `null` for a class without a health cost, or
 * when no ability costs the resource or the least is the whole pool. */
export function costMark(
  classId: string | undefined,
  resource: string,
  max: number,
  classes: readonly ClassRow[] = CLASSES,
  spells: typeof SPELLS = SPELLS,
): { min: number; percent: number } | null {
  const shipped = classes === CLASSES && spells === SPELLS;
  const key = `${classId ?? ""}|${resource}|${max}`;
  if (shipped && COST_MARKS.has(key)) return COST_MARKS.get(key) ?? null;
  const mark = computeCostMark(classId, resource, max, classes, spells);
  if (shipped) COST_MARKS.set(key, mark);
  return mark;
}

function computeCostMark(
  classId: string | undefined,
  resource: string,
  max: number,
  classes: readonly ClassRow[],
  spells: typeof SPELLS,
): { min: number; percent: number } | null {
  const row = classOf(classId, resource, classes);
  if (!row || max <= 0) return null;
  const kit = new Set(row.kit);
  const own = spells.filter((spell) => kit.has(spell.index));
  if (!own.some((spell) => (spell.healthCost ?? 0) > 0)) return null;
  let min = Infinity;
  for (const spell of own)
    if (spell.resource === resource && spell.cost > 0) min = Math.min(min, spell.cost);
  if (!Number.isFinite(min) || min >= max) return null;
  return { min, percent: (min / max) * 100 };
}

/** The shipped tables' spend marks, by class, resource and maximum. */
const SPEND_MARKS = new Map<string, { min: number; percent: number } | null>();

/** Where a bar marks `resource` (0–100 % of `max`) for a class whose
 * passive keeps a beat on it (ADR 0108: the Tidesinger's Call and
 * Response): the least any ability of its kit costs of it, where its
 * spenders open (Saltmouth's 10 Cadence), so the bar tells whether the
 * rhythm has built enough to spend while it decays. `null` for a class
 * without a beat on the resource, or when no ability costs it or the
 * least is the whole pool. */
export function spendMark(
  classId: string | undefined,
  resource: string,
  max: number,
  classes: readonly ClassRow[] = CLASSES,
  spells: typeof SPELLS = SPELLS,
): { min: number; percent: number } | null {
  const shipped = classes === CLASSES && spells === SPELLS;
  const key = `${classId ?? ""}|${resource}|${max}`;
  if (shipped && SPEND_MARKS.has(key)) return SPEND_MARKS.get(key) ?? null;
  const mark = computeSpendMark(classId, resource, max, classes, spells);
  if (shipped) SPEND_MARKS.set(key, mark);
  return mark;
}

function computeSpendMark(
  classId: string | undefined,
  resource: string,
  max: number,
  classes: readonly ClassRow[],
  spells: typeof SPELLS,
): { min: number; percent: number } | null {
  const row = classOf(classId, resource, classes);
  if (!row || max <= 0) return null;
  if (!row.passives.some((passive) => passive.beat?.resource === resource)) return null;
  const kit = new Set(row.kit);
  let min = Infinity;
  for (const spell of spells)
    if (kit.has(spell.index) && spell.resource === resource && spell.cost > 0)
      min = Math.min(min, spell.cost);
  if (!Number.isFinite(min) || min >= max) return null;
  return { min, percent: (min / max) * 100 };
}
