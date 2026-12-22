import { SPELLS, type SpellRow } from "../../generated/spells.js";
import {
  MAX_RITE_LINES,
  MAX_RITE_TEXT,
  MAX_SEQUENCE_STEPS,
  type ParsedRite,
  type RiteCondition,
  type RiteError,
  type RiteLine,
  type RiteState,
  type RiteStep,
  type RiteUnit,
} from "./types";

/**
 * The rite language (see `types.ts`): a few lines of plain words, one
 * command per line, read into `RiteLine`s. Pure: no DOM, no engine, no
 * clock. Keywords are case-insensitive; blank lines and lines starting
 * with `#` are notes.
 *
 *   cast <Spell> [at <unit>] [when <condition> [and <condition>]...]
 *   sequence <Spell> [at <unit>], <Spell> [at <unit>], ...
 *     [reset after <N> seconds | <N>s] [reset out of combat] [when ...]
 */

/** The longest a sequence may wait before going back to its first step. */
export const MAX_RESET_SECONDS = 60;

/** A spell name as the parser compares it: lower case, apostrophes gone,
 * a hyphen between letters as a space, single spaces. */
function normalize(text: string): string {
  return text
    .toLowerCase()
    .replace(/['\u2018\u2019`]/g, "")
    .replace(/(?<=\p{L})-(?=\p{L})/gu, " ")
    .replace(/\s+/g, " ")
    .trim();
}

/** Words and commas of one line, normalized. */
function tokenize(text: string): string[] {
  return normalize(text.replace(/,/g, " , "))
    .split(" ")
    .filter((word) => word.length > 0);
}

type SpellName = { words: string[]; flat: string; row: SpellRow };

/** Known names, longest first, so the longest name that fits wins. Two
 * spells with one name resolve to the first in the data's order. */
function spellNames(spells: readonly SpellRow[]): SpellName[] {
  const seen = new Set<string>();
  const names: SpellName[] = [];
  for (const row of spells) {
    const flat = normalize(row.name);
    if (flat.length === 0 || seen.has(flat)) continue;
    seen.add(flat);
    names.push({ words: flat.split(" "), flat, row });
  }
  return names.sort((a, b) => b.words.length - a.words.length);
}

let defaultNames: SpellName[] | null = null;

function namesFor(spells: readonly SpellRow[] | undefined): SpellName[] {
  if (spells === undefined || spells === SPELLS) {
    defaultNames ??= spellNames(SPELLS);
    return defaultNames;
  }
  return spellNames(spells);
}

function editDistance(a: string, b: string): number {
  let previous = Array.from({ length: b.length + 1 }, (_, i) => i);
  for (let i = 1; i <= a.length; i++) {
    const current = [i];
    for (let j = 1; j <= b.length; j++) {
      const cost = a[i - 1] === b[j - 1] ? 0 : 1;
      current[j] = Math.min(previous[j] + 1, current[j - 1] + 1, previous[j - 1] + cost);
    }
    previous = current;
  }
  return previous[b.length];
}

/** The known name closest to `text`, if it is close enough to be a typo. */
function closestSpell(text: string, names: SpellName[]): SpellRow | null {
  let best: SpellName | null = null;
  let bestDistance = Number.POSITIVE_INFINITY;
  for (const name of names) {
    const distance = editDistance(text, name.flat);
    if (distance < bestDistance) {
      best = name;
      bestDistance = distance;
    }
  }
  if (best === null) return null;
  const allowed = Math.max(2, Math.floor(best.flat.length / 3));
  return bestDistance <= allowed ? best.row : null;
}

const SELF_WORDS = new Set(["me", "myself", "self", "player"]);

/** The unit at `tokens[i]`, and how many words it took. */
function readUnit(tokens: string[], i: number): { unit: RiteUnit; used: number } | null {
  const word = tokens[i];
  if (word === undefined) return null;
  if (word === "target") return { unit: "target", used: 1 };
  if (word === "focus") return { unit: "focus", used: 1 };
  if (SELF_WORDS.has(word)) return { unit: "self", used: 1 };
  const joined = /^(arena|party)([1-3])$/.exec(word);
  if (joined) {
    const unit = `${joined[1]}${joined[2]}`;
    return isUnit(unit) ? { unit, used: 1 } : null;
  }
  if ((word === "arena" || word === "party") && tokens[i + 1] !== undefined) {
    const unit = `${word}${tokens[i + 1]}`;
    return isUnit(unit) ? { unit, used: 2 } : null;
  }
  return null;
}

function isUnit(text: string): text is RiteUnit {
  return (
    text === "arena1" ||
    text === "arena2" ||
    text === "arena3" ||
    text === "party1" ||
    text === "party2"
  );
}

const UNIT_LIST = "target, focus, me, arena1, arena2, arena3, party1 or party2";
const CONDITION_LIST = "in combat, out of combat, <unit> exists, no <unit> or <unit> is missing";

/** Words that end a spell name the parser does not know. */
const STOP_WORDS = new Set([",", "at", "when", "if", "reset"]);

const SECOND_WORDS = new Set(["seconds", "second", "secs", "sec", "s"]);

class LineError extends Error {}

function fail(message: string): never {
  throw new LineError(message);
}

/** Reads one line's words left to right. */
class Reader {
  i = 0;
  constructor(
    readonly tokens: string[],
    readonly names: SpellName[],
  ) {}

  peek(offset = 0): string | undefined {
    return this.tokens[this.i + offset];
  }

  done(): boolean {
    return this.i >= this.tokens.length;
  }

  /** Whether the next words are `words`; takes them if so. */
  take(...words: string[]): boolean {
    for (let k = 0; k < words.length; k++) {
      if (this.tokens[this.i + k] !== words[k]) return false;
    }
    this.i += words.length;
    return true;
  }

  rest(): string {
    return this.tokens.slice(this.i).join(" ").replace(/ ,/g, ",");
  }

  spell(): SpellRow {
    for (const name of this.names) {
      const fits = name.words.every((word, k) => this.tokens[this.i + k] === word);
      if (fits) {
        this.i += name.words.length;
        return name.row;
      }
    }
    const start = this.i;
    while (!this.done() && !STOP_WORDS.has(this.tokens[this.i])) this.i++;
    const typed = this.tokens.slice(start, this.i).join(" ");
    if (typed.length === 0) fail("Name a spell here.");
    const guess = closestSpell(typed, this.names);
    fail(
      guess
        ? `No spell is called "${typed}". Did you mean ${guess.name}?`
        : `No spell is called "${typed}".`,
    );
  }

  unit(): RiteUnit {
    const found = readUnit(this.tokens, this.i);
    if (found === null) {
      const typed = this.peek();
      fail(
        typed === undefined || STOP_WORDS.has(typed)
          ? `Name a unit after "at": ${UNIT_LIST}.`
          : `"${typed}" is not a unit. Use ${UNIT_LIST}.`,
      );
    }
    this.i += found.used;
    return found.unit;
  }

  step(): RiteStep {
    const spell = this.spell().id;
    const unit = this.take("at") ? this.unit() : null;
    return { spell, unit };
  }

  condition(): RiteCondition {
    if (this.take("in", "combat")) return { kind: "inCombat" };
    if (this.take("out", "of", "combat")) return { kind: "outOfCombat" };
    if (this.peek() === "no") {
      const found = readUnit(this.tokens, this.i + 1);
      if (found) {
        this.i += 1 + found.used;
        return { kind: "missing", unit: found.unit };
      }
      this.i += 1;
      const typed = this.peek();
      fail(
        typed === undefined
          ? `Name a unit after "no": ${UNIT_LIST}.`
          : `"${typed}" is not a unit. Use ${UNIT_LIST}.`,
      );
    }
    const found = readUnit(this.tokens, this.i);
    if (found) {
      this.i += found.used;
      if (this.take("exists") || this.take("exist")) return { kind: "exists", unit: found.unit };
      if (this.take("is", "missing") || this.take("missing"))
        return { kind: "missing", unit: found.unit };
      fail(`After a unit, write "exists" or "is missing" (for example "focus exists").`);
    }
    const typed = this.rest();
    fail(
      typed.length === 0
        ? `Write a condition after "when": ${CONDITION_LIST}.`
        : `I don't know the condition "${typed}". Use ${CONDITION_LIST}.`,
    );
  }

  /** `when|if <condition> [and <condition>]...`, or nothing. */
  conditions(): RiteCondition[] {
    if (this.done()) return [];
    if (!this.take("when") && !this.take("if")) {
      fail(`I don't understand "${this.rest()}" here.`);
    }
    const when = [this.condition()];
    while (this.take("and")) when.push(this.condition());
    if (!this.done()) {
      fail(`I don't understand "${this.rest()}". Join conditions with "and".`);
    }
    return when;
  }

  /** `after <N> seconds | <N>s` (after the word "reset"); milliseconds. */
  resetAfter(): number {
    const word = this.peek();
    let seconds = Number.NaN;
    const suffixed = word === undefined ? null : /^(.+)s$/.exec(word);
    if (suffixed && Number.isFinite(Number(suffixed[1]))) {
      seconds = Number(suffixed[1]);
      this.i++;
    } else if (word !== undefined && word !== "" && Number.isFinite(Number(word))) {
      seconds = Number(word);
      this.i++;
      const unitWord = this.peek();
      if (unitWord === undefined || !SECOND_WORDS.has(unitWord)) {
        fail(`Write the time in seconds, like "reset after 5 seconds".`);
      }
      this.i++;
    } else {
      fail(`Write the time in seconds, like "reset after 5 seconds".`);
    }
    if (!(seconds > 0) || seconds > MAX_RESET_SECONDS) {
      fail(`The reset time must be more than 0 and at most ${MAX_RESET_SECONDS} seconds.`);
    }
    return Math.round(seconds * 1000);
  }
}

function parseCast(reader: Reader, line: number): RiteLine {
  if (reader.done()) fail('Name a spell to cast, like "cast Vein Hook".');
  const step = reader.step();
  const when = reader.conditions();
  return { kind: "cast", step, when, line };
}

function parseSequence(reader: Reader, line: number): RiteLine {
  if (reader.done() || reader.peek() === ",") {
    fail(`A sequence needs at least one spell, like "sequence Vein Hook, Shoulder the Wound".`);
  }
  const steps: RiteStep[] = [];
  for (;;) {
    const word = reader.peek();
    if (word === "reset" || word === "when" || word === "if") break;
    steps.push(reader.step());
    if (!reader.take(",")) break;
  }
  if (steps.length === 0) {
    fail(`A sequence needs at least one spell, like "sequence Vein Hook, Shoulder the Wound".`);
  }
  if (steps.length > MAX_SEQUENCE_STEPS) {
    fail(`A sequence can have at most ${MAX_SEQUENCE_STEPS} spells.`);
  }
  let resetAfterMs: number | null = null;
  let resetOutOfCombat = false;
  while (reader.take("reset")) {
    if (reader.take("after")) {
      resetAfterMs = reader.resetAfter();
    } else if (reader.take("out", "of", "combat")) {
      resetOutOfCombat = true;
    } else {
      fail(`Write "reset after 5 seconds" or "reset out of combat".`);
    }
    reader.take(",");
  }
  const when = reader.conditions();
  return { kind: "sequence", steps, resetAfterMs, resetOutOfCombat, when, line };
}

/** Reads a rite's text. Every line is read even when another has a
 * problem; a line with a problem is left out of `lines`. Spells are matched
 * by name against `spells` (all of the game's by default): whether the
 * player's kit has one is the runtime's question. */
export function parseRite(text: string, spells?: readonly SpellRow[]): ParsedRite {
  const names = namesFor(spells);
  const lines: RiteLine[] = [];
  const errors: RiteError[] = [];
  const rows = text.split(/\r?\n/);
  if (text.length > MAX_RITE_TEXT) {
    const before = text.slice(0, MAX_RITE_TEXT).split(/\r?\n/).length;
    errors.push({
      line: before,
      message: `A rite can be at most ${MAX_RITE_TEXT} characters long.`,
    });
  }
  let commands = 0;
  for (let index = 0; index < rows.length; index++) {
    const line = index + 1;
    const raw = rows[index].trim();
    if (raw.length === 0 || raw.startsWith("#")) continue;
    commands++;
    if (commands > MAX_RITE_LINES) {
      errors.push({
        line,
        message: `A rite can have at most ${MAX_RITE_LINES} lines of commands.`,
      });
      break;
    }
    const reader = new Reader(tokenize(raw), names);
    try {
      if (reader.take("cast")) {
        lines.push(parseCast(reader, line));
      } else if (reader.take("sequence")) {
        lines.push(parseSequence(reader, line));
      } else {
        errors.push({ line, message: unknownCommand(reader, names) });
      }
    } catch (error) {
      if (!(error instanceof LineError)) throw error;
      errors.push({ line, message: error.message });
    }
  }
  return { lines, errors };
}

function unknownCommand(reader: Reader, names: SpellName[]): string {
  const word = reader.peek() ?? "";
  const start = `Start each line with "cast" or "sequence".`;
  // A bare spell name: the player forgot the command.
  const whole = reader.tokens.join(" ");
  const named = names.find((name) => whole === name.flat || whole.startsWith(`${name.flat} `));
  if (named) return `${start} Did you mean "cast ${named.row.name}"?`;
  if (editDistance(word, "cast") <= 2) return `${start} Did you mean "cast"?`;
  if (editDistance(word, "sequence") <= 3) {
    return `${start} Did you mean "sequence"?`;
  }
  return `"${word}" is not a command. ${start}`;
}

function holds(condition: RiteCondition, state: RiteState): boolean {
  switch (condition.kind) {
    case "inCombat":
      return state.inCombat;
    case "outOfCombat":
      return !state.inCombat;
    case "exists":
      return state.exists(condition.unit);
    case "missing":
      return !state.exists(condition.unit);
  }
}

/** The first line whose conditions all hold, or null. Reads only the
 * game's state (combat, which units exist), never whether a spell is
 * ready: a line that cannot be cast is still the chosen one. */
export function chooseLine(
  rite: ParsedRite,
  state: RiteState,
): { line: RiteLine; index: number } | null {
  for (let index = 0; index < rite.lines.length; index++) {
    const line = rite.lines[index];
    if (line.when.every((condition) => holds(condition, state))) {
      return { line, index };
    }
  }
  return null;
}

/** Where a sequence line stands. `inCombat` (optional) records whether the
 * player was in combat at the last press, so `reset out of combat` resets
 * only after leaving combat; without it, any press out of combat starts
 * from the first step. */
export type SequenceProgress = {
  step: number;
  lastPressAt: number;
  inCombat?: boolean;
};

/** The step a press of `line` casts now (0 for a `cast` line). */
export function currentStep(
  line: RiteLine,
  progress: SequenceProgress | undefined,
  now: number,
  inCombat: boolean,
): number {
  if (line.kind !== "sequence" || progress === undefined) return 0;
  if (progress.step < 0 || progress.step >= line.steps.length) return 0;
  if (line.resetAfterMs !== null && now - progress.lastPressAt >= line.resetAfterMs) {
    return 0;
  }
  if (line.resetOutOfCombat && !inCombat && progress.inCombat !== false) {
    return 0;
  }
  return progress.step;
}

/** The step after `step`, back to the first after the last. */
export function advance(line: RiteLine, step: number): number {
  if (line.kind !== "sequence" || line.steps.length === 0) return 0;
  return (step + 1) % line.steps.length;
}

/** The progress after a press of `step` was sent to the engine. */
export function recordPress(
  line: RiteLine,
  step: number,
  now: number,
  inCombat: boolean,
): SequenceProgress {
  return { step: advance(line, step), lastPressAt: now, inCombat };
}

/** A unit in plain words: "your target", "you", "arena 2". */
export function describeUnit(unit: RiteUnit): string {
  switch (unit) {
    case "target":
      return "your target";
    case "focus":
      return "your focus";
    case "self":
      return "you";
    case "arena1":
      return "arena 1";
    case "arena2":
      return "arena 2";
    case "arena3":
      return "arena 3";
    case "party1":
      return "party 1";
    case "party2":
      return "party 2";
  }
}

/** The instructions the Rites window shows. */
export const RITE_GUIDE = `A rite is a few lines of plain words you put on an action bar slot. Each press of the slot casts one spell.

COMMANDS
One command per line. Blank lines and lines starting with # are notes.
  cast <spell> [at <unit>] [when <condition> and <condition> ...]
  sequence <spell> [at <unit>], <spell> [at <unit>], ... [reset after <N> seconds] [reset out of combat] [when ...]
Spell names are the ones on your spells, in any case. "if" works the same as "when".

HOW A PRESS WORKS
Lines are read from the top. The first line whose conditions all hold is the one used; a line with no "when" always holds.
If the chosen line's spell can't be cast right now, the press fails — later lines are not tried and nothing is queued.
A sequence casts its next spell each press and starts over after the last. "reset after 5 seconds" (or "5s", at most ${MAX_RESET_SECONDS}) starts it over when you have not pressed it for that long; "reset out of combat" starts it over when you leave combat.

UNITS
  target - your target
  focus - your focus
  me - you (also myself, self or player)
  arena1, arena2, arena3 - the enemies in the arena frames (also "arena 1")
  party1, party2 - your teammates (also "party 1")
Without "at", the spell goes where the plain slot would send it.

CONDITIONS
  in combat
  out of combat
  <unit> exists - for example "focus exists"
  no <unit> - for example "no focus"
  <unit> is missing - the same as "no <unit>"

EXAMPLES
  # Hook my focus if I have one, else my target
  cast Vein Hook at focus when focus exists
  cast Vein Hook

  cast Shoulder the Wound at party1 when in combat and party1 exists

  sequence Vein Hook, Shoulder the Wound at me reset after 8 seconds reset out of combat

Limits: ${MAX_RITE_LINES} command lines, ${MAX_SEQUENCE_STEPS} spells in a sequence, ${MAX_RITE_TEXT} characters.`;
