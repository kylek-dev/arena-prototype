import { MAX_AMOUNT, SPELLS, type SpellKey, type SpellRow } from "../../generated/spells.js";
import { formatShort } from "../numbers";

/** How a blow did nothing (ADR 0104): an immunity or a parry took it. */
export type Avoided = "immune" | "parry";

/** A floating number's text: healing with a `+`, damage bare, both short
 * (`7,500`, `12.5k`; ADR 0094); a blow shields took whole says so
 * (ADR 0103), and one an immunity or a parry took names it (ADR 0104). A
 * critical strike or heal says CRIT before its number (ADR 0164). */
export function combatTextLabel(
  delta: number,
  absorbed = 0,
  avoided?: Avoided | null,
  critical = false,
): string {
  if (avoided === "immune") return "Immune";
  if (avoided === "parry") return "Parry";
  if (delta === 0 && absorbed > 0) return "Absorbed";
  return `${critical ? "CRIT " : ""}${delta > 0 ? "+" : ""}${formatShort(Math.abs(delta))}`;
}

export type CombatTextProjection = {
  id: number;
  source: string;
  target: string;
  delta: number;
  /** What shields took of a blow that never reached health (`delta` 0);
   * 0 or absent otherwise (ADR 0103). */
  absorbed?: number;
  /** A blow or harmful effect an immunity or a parry took whole (`delta`
   * and `absorbed` 0); null or absent otherwise (ADR 0104). */
  avoided?: Avoided | null;
  /** The spell that dealt it, by data id, or null for a source without one
   * (an auto attack, the world; ADR 0096). */
  spell?: SpellKey | null;
  /** A pulse of the spell's damage or healing over time. */
  periodic?: boolean;
  /** It struck critically (ADR 0164). */
  critical?: boolean;
  x: number;
  y: number;
  progress: number;
};

const SPELL_BY_KEY: ReadonlyMap<string, SpellRow> = new Map(SPELLS.map((row) => [row.id, row]));

/** The spell a floating number names, from the generated tables (its name,
 * for a tooltip or a combat log), or null. */
export function combatTextSpell(entry: CombatTextProjection): SpellRow | null {
  return (entry.spell && SPELL_BY_KEY.get(entry.spell)) || null;
}

export function validCombatText(value: CombatTextProjection): boolean {
  return (
    !!value &&
    Number.isSafeInteger(value.id) &&
    value.id > 0 &&
    typeof value.source === "string" &&
    typeof value.target === "string" &&
    Number.isSafeInteger(value.delta) &&
    (value.absorbed === undefined ||
      value.absorbed === 0 ||
      // Only a blow that never reached health shows its absorb.
      (Number.isSafeInteger(value.absorbed) &&
        value.absorbed > 0 &&
        value.absorbed <= MAX_AMOUNT &&
        value.delta === 0)) &&
    (value.avoided === undefined ||
      value.avoided === null ||
      // Only a blow that did nothing at all is avoided.
      ((value.avoided === "immune" || value.avoided === "parry") &&
        value.delta === 0 &&
        (value.absorbed ?? 0) === 0)) &&
    (value.delta !== 0 || (value.absorbed ?? 0) > 0 || !!value.avoided) &&
    (value.spell === undefined ||
      value.spell === null ||
      (typeof value.spell === "string" && SPELL_BY_KEY.has(value.spell))) &&
    (value.periodic === undefined ||
      value.periodic === false ||
      // A pulse over time always names its spell.
      (value.periodic === true && typeof value.spell === "string")) &&
    (value.critical === undefined ||
      value.critical === false ||
      // Only a number is critical.
      (value.critical === true && value.delta !== 0)) &&
    // One hit or heal changes health by at most a whole pool, and no pool
    // exceeds the data's limit (ADR 0094).
    Math.abs(value.delta) <= MAX_AMOUNT &&
    [value.x, value.y, value.progress].every((n) => Number.isFinite(n) && n >= 0 && n <= 1)
  );
}

export function ownOutgoingText(entries: CombatTextProjection[]) {
  return entries.filter(
    (entry) =>
      validCombatText(entry) &&
      entry.source === "Player" &&
      /^(Opponent|Team)([1-9]|[1-3]\d|4[0-3])$/.test(entry.target),
  );
}

/** How far apart lanes are drawn, in CSS pixels at 100% interface scale:
 * up by one line, and alternately right and left. */
export const LANE_STEP_Y = 26;
export const LANE_STEP_X = 14;
/** Lanes a number may take; past them the least crowded is reused. */
export const MAX_LANES = 6;
/** A number's drawn size at 100% interface scale (24 px bold digits). */
const TEXT_HEIGHT = 26;
const DIGIT_WIDTH = 15;
/** How much larger a critical strike is drawn (combat-text.css: 38 px). */
const CRIT_SIZE = 38 / 24;

/** The screen, in CSS pixels, and the interface scale, for placing numbers. */
export type TextView = { width: number; height: number; scale: number };

/** A lane's offset from the number's anchor, in CSS pixels at 100% scale:
 * lane 0 sits on it, then each lane a line higher, alternately right and
 * left. */
export function laneOffset(lane: number): { x: number; y: number } {
  if (lane === 0) return { x: 0, y: 0 };
  return { x: (lane % 2 === 1 ? 1 : -1) * LANE_STEP_X, y: -lane * LANE_STEP_Y };
}

/** Where a number in `lane` is drawn now: its box's centre and size. */
function box(entry: CombatTextProjection, lane: number, view: TextView) {
  const offset = laneOffset(lane);
  const chars = combatTextLabel(entry.delta, entry.absorbed, entry.avoided, entry.critical).length;
  const scale = view.scale * (entry.critical ? CRIT_SIZE : 1);
  return {
    x: entry.x * view.width + offset.x * view.scale,
    // Drawn above its anchor (translate -100%): the box's centre.
    y: entry.y * view.height + offset.y * view.scale - (TEXT_HEIGHT / 2) * scale,
    width: chars * DIGIT_WIDTH * scale,
    height: TEXT_HEIGHT * scale,
  };
}

function overlap(a: ReturnType<typeof box>, b: ReturnType<typeof box>) {
  const x = (a.width + b.width) / 2 - Math.abs(a.x - b.x);
  const y = (a.height + b.height) / 2 - Math.abs(a.y - b.y);
  return x > 0 && y > 0 ? x * y : 0;
}

/** Keeps floating numbers from covering each other (the user's request of
 * 2026-11-28): each new number takes the lowest lane whose box, where it
 * appears, clears every number already on screen, judged in screen pixels
 * so camera distance does not matter; past `MAX_LANES` the least covered
 * lane. A number keeps its lane for its life, so nothing jumps; numbers on
 * one unit then rise together. `lanes` is the previous call's result (ids
 * of numbers gone are dropped). */
export function assignLanes(
  entries: readonly CombatTextProjection[],
  lanes: ReadonlyMap<number, number>,
  view: TextView,
): Map<number, number> {
  const next = new Map<number, number>();
  for (const entry of entries) {
    const lane = lanes.get(entry.id);
    if (lane !== undefined) next.set(entry.id, lane);
  }
  for (const entry of [...entries].sort((a, b) => a.id - b.id)) {
    if (next.has(entry.id)) continue;
    const placed = entries
      .filter((other) => next.has(other.id))
      .map((other) => box(other, next.get(other.id) as number, view));
    let best = 0;
    let least = Number.POSITIVE_INFINITY;
    for (let lane = 0; lane < MAX_LANES; lane += 1) {
      const mine = box(entry, lane, view);
      const covered = placed.reduce((sum, other) => sum + overlap(mine, other), 0);
      if (covered === 0) {
        best = lane;
        break;
      }
      if (covered < least) {
        least = covered;
        best = lane;
      }
    }
    next.set(entry.id, best);
  }
  return next;
}
