import type { SpellKey } from "../../generated/spells";

/**
 * Rites (the user's request of 2026-12-21): the game's macros. A rite is a
 * few lines of plain words a player writes and puts on an action bar slot;
 * pressing the slot casts one spell at a unit the rite names.
 *
 * Shared contract of the rites feature: the language (`language.ts`), the
 * runtime that presses a rite (`web/src/runtime/rites.ts`), the saved rites
 * and slots (`preferences/schema.ts`) and the Rites window all build on
 * these types.
 *
 * The rules a press follows (anti-automation, the user's requirement):
 * - Lines are read top to bottom; the first line whose `when` conditions
 *   all hold is the one pressed. Conditions read only the game's state
 *   (combat, which units exist), never whether a spell is ready.
 * - If that line's spell cannot be cast now (cooldown, resource, range,
 *   a missing unit), the press fails with the usual error: no later line
 *   is tried, and a rite press never uses the cast buffer (nothing is
 *   queued to fire when a cooldown ends).
 * - A `sequence` line casts its current step; the step moves on only when
 *   the press was sent to the engine.
 */

/** A unit a rite may cast at. `party1` and `party2` are the player's
 * teammates (not the player), `arena1`–`arena3` the enemy players in the
 * order the arena frames list them. */
export type RiteUnit =
  | "target"
  | "focus"
  | "self"
  | "arena1"
  | "arena2"
  | "arena3"
  | "party1"
  | "party2";

export const RITE_UNITS: readonly RiteUnit[] = [
  "target",
  "focus",
  "self",
  "arena1",
  "arena2",
  "arena3",
  "party1",
  "party2",
];

/** A condition a line may need (`when ... and ...`). */
export type RiteCondition =
  | { kind: "inCombat" }
  | { kind: "outOfCombat" }
  | { kind: "exists"; unit: RiteUnit }
  | { kind: "missing"; unit: RiteUnit };

/** One spell at one unit; `unit: null` aims it as the plain slot would
 * (the current target, or the player for a friendly spell). */
export type RiteStep = { spell: SpellKey; unit: RiteUnit | null };

export type RiteLine =
  | { kind: "cast"; step: RiteStep; when: RiteCondition[]; line: number }
  | {
      kind: "sequence";
      steps: RiteStep[];
      /** Back to the first step after this long without a press of it. */
      resetAfterMs: number | null;
      /** Back to the first step when the player leaves combat. */
      resetOutOfCombat: boolean;
      when: RiteCondition[];
      line: number;
    };

/** A problem on one line of a rite (1-based `line`). */
export type RiteError = { line: number; message: string };

export type ParsedRite = { lines: RiteLine[]; errors: RiteError[] };

/** A rite as saved in the player's settings. */
export type SavedRite = {
  /** Stable id, `rite-<something>`; a slot names it. */
  id: string;
  /** Shown on the slot's tooltip and in the Rites window, at most
   * `MAX_RITE_NAME` characters. */
  name: string;
  /** What the player wrote, at most `MAX_RITE_TEXT` characters. */
  text: string;
};

export const MAX_RITES = 60;
export const MAX_RITE_NAME = 24;
export const MAX_RITE_TEXT = 1000;
export const MAX_RITE_LINES = 12;
export const MAX_SEQUENCE_STEPS = 8;

/** What the language needs of the game's state to choose a line. */
export type RiteState = {
  inCombat: boolean;
  /** Whether `unit` names a unit now (a living one for `arena`/`party`). */
  exists: (unit: RiteUnit) => boolean;
};
