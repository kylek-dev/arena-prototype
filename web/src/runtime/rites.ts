import { SPELLS as SPELL_ROWS } from "../generated/spells.js";
import type { SpellKey } from "../generated/spells";
import type { Snapshot } from "../bridge/snapshot";
import {
  availability,
  canActivate,
  isEngineReady,
  NOT_IN_KIT,
  readyButForTarget,
  SPELLS,
} from "../domain/abilities/catalog";
import { isWeaponAttackSlot, ownKit } from "../domain/classes";
import {
  chooseLine,
  currentStep,
  describeUnit,
  parseRite,
  recordPress,
  type SequenceProgress,
} from "../domain/rites/language";
import type { ParsedRite, RiteLine, RiteState, RiteStep, RiteUnit } from "../domain/rites/types";
import type { Entity } from "../domain/units/selection";
import { resolveUnit, type UnitTag } from "../domain/units/tags";
import { config } from "../state/config";
import { blocksGameplay, draggingSpell, engine, error, focus } from "../state/session";
import { drawWeapon } from "../state/sheath";
import { beginCast, rejectCast } from "./cast-feedback";
import { input, unitRoster } from "./commands";
import { targetEnemyFor } from "./tab-targeting";

/**
 * Pressing a rite (the game's macros; the rules are in
 * `domain/rites/types.ts`): the first line whose conditions hold is
 * pressed; if its spell cannot be cast now the press fails with the usual
 * error. No later line is tried, and a rite never uses the cast buffer.
 */

/** Parsed rites by their text (texts are short; the cache is bounded). */
const parsed = new Map<string, ParsedRite>();
const MAX_PARSED = 200;

/** A rite's text, parsed (cached). */
export function parsedRite(text: string): ParsedRite {
  let rite = parsed.get(text);
  if (!rite) {
    if (parsed.size >= MAX_PARSED) parsed.clear();
    rite = parseRite(text);
    parsed.set(text, rite);
  }
  return rite;
}

/** Each rite's sequence lines' progress, by line index, for the text it
 * was made with (a changed text starts over). */
const progress = new Map<string, { text: string; lines: Map<number, SequenceProgress> }>();

/** Every sequence back to its first step (a practice reset, a new round). */
export function resetRiteProgress() {
  progress.clear();
}

function progressOf(riteId: string, text: string, index: number): SequenceProgress | undefined {
  const entry = progress.get(riteId);
  return entry?.text === text ? entry.lines.get(index) : undefined;
}

function recordProgress(riteId: string, text: string, index: number, at: SequenceProgress) {
  let entry = progress.get(riteId);
  if (entry?.text !== text) {
    entry = { text, lines: new Map() };
    progress.set(riteId, entry);
  }
  entry.lines.set(index, at);
}

/** The page's unit tag for a rite's unit. */
const TAGS: Record<RiteUnit, UnitTag> = {
  target: "Target",
  focus: "Focus",
  self: "Player",
  arena1: "Opponent1",
  arena2: "Opponent2",
  arena3: "Opponent3",
  party1: "Team1",
  party2: "Team2",
};

/** The unit a rite's unit names now, or null: an arena or party unit only
 * while it lives. Party units are the player's teammates, never the
 * player (`unitRoster` leaves the player out of `team`). */
export function riteUnitEntity(s: Snapshot, unit: RiteUnit): Entity | null {
  const entity = resolveUnit(TAGS[unit], unitRoster(s, focus.get()));
  if (!entity) return null;
  if ((unit.startsWith("arena") || unit.startsWith("party")) && !(entity.health > 0)) return null;
  return entity;
}

/** What the rite language reads of the game's state. */
export function riteState(s: Snapshot): RiteState {
  return {
    inCombat: s.player.inCombat ?? false,
    exists: (unit) => riteUnitEntity(s, unit) !== null,
  };
}

/** The engine actor of `entity`, or null when the snapshot names none
 * (an older engine without a roster: only its player, actor 0). */
function actorOf(s: Snapshot, entity: Entity): number | null {
  const own = (entity as { actor?: unknown }).actor;
  if (typeof own === "number" && Number.isInteger(own)) return own;
  const listed = s.roster?.find((unit) => unit.id === entity.id)?.actor;
  if (listed !== undefined) return listed;
  return entity.id === s.player.id ? 0 : null;
}

const isGround = (spell: SpellKey) =>
  SPELL_ROWS.some((row) => row.id === spell && row.target === "Ground");

/** Statuses the engine gives judging a spell at the current target, which
 * say nothing of a cast at another unit. */
const TARGET_STATUSES = new Set([
  "Select a target",
  "Out of range",
  "Line of sight blocked",
  "Invalid target",
  "Cannot be targeted",
  "Too close",
]);

/** Whether `spell` may be pressed at engine actor `actor` ("Ready"), or
 * why not. The HUD's status is judged at the current target: for another
 * unit only what does not depend on the target is checked here (the
 * round, the kit, a lockout, its cooldown, its cost); the engine judges
 * the unit (range, sight, whether it may take the spell). */
export function readyAtUnit(state: Snapshot, spell: SpellKey, actor: number): string {
  const status = availability(state, spell);
  if (status === "Ready") return status;
  if (state.roster && actor === state.selectedActor) return status;
  if (!readyButForTarget(state, spell)) return status;
  const spec = state.spells?.[spell];
  if (spec && !TARGET_STATUSES.has(spec.status)) return spec.status;
  if (spec && state.player.resource !== undefined && spec.cost > state.player.resource)
    return "Not enough resource";
  return "Ready";
}

/** `spell` as the player's kit has it: a spell named as one of the kit's
 * (two classes may share a name, and the parser takes the first in data
 * order) is the kit's; else `spell` itself. */
export function kitSpell(state: { playerClass?: string } | null, spell: SpellKey): SpellKey {
  const kit = ownKit(state);
  if (kit.has(spell)) return spell;
  const name = SPELLS[spell]?.name.toLowerCase();
  for (const own of kit) if (SPELLS[own]?.name.toLowerCase() === name) return own;
  return spell;
}

const capitalized = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);

/** Presses one step of a rite. Says whether the cast was sent. */
function pressStep(state: Snapshot, step: RiteStep): boolean {
  const spell = kitSpell(state, step.spell);
  // The attack of a class with a weapon (ADR 0125), aimed as the slot aims it.
  if (step.unit === null && isWeaponAttackSlot(state, spell)) {
    const retargeted = !state.won && targetEnemyFor(state);
    if (!retargeted && state.attackStatus !== "Ready") {
      rejectCast(state.attackStatus);
      return false;
    }
    drawWeapon();
    input.requestAttack();
    return true;
  }
  if (!ownKit(state).has(spell)) {
    rejectCast(NOT_IN_KIT);
    return false;
  }
  let actor: number | null = null;
  if (step.unit !== null) {
    const entity = riteUnitEntity(state, step.unit);
    const current = !!entity && state.selected && !state.roster && entity.id === state.target.id;
    // A ground spell is placed as a plain press places it (ADR 0101).
    if (entity && !isGround(spell)) actor = actorOf(state, entity);
    if (!entity || (actor === null && !isGround(spell) && !current)) {
      rejectCast(`${capitalized(describeUnit(step.unit))} is not there`);
      return false;
    }
  }
  if (actor === null) {
    // As a plain slot: a harmful spell without an enemy targeted picks one
    // as Tab does (only when the rite names no unit).
    const retargeted =
      step.unit === null &&
      !SPELLS[spell]?.friendly &&
      readyButForTarget(state, spell) &&
      targetEnemyFor(state);
    if (!retargeted && !canActivate(state, spell)) {
      rejectCast(availability(state, spell), spell);
      return false;
    }
  } else {
    const ready = readyAtUnit(state, spell, actor);
    if (ready !== "Ready") {
      rejectCast(ready, spell);
      return false;
    }
  }
  drawWeapon();
  beginCast(state, spell);
  // Never buffered: nothing waits for a cooldown to end.
  input.setCastBuffer(0);
  input.setGroundAtCursor(config().groundCastAtCursor);
  if (actor === null) input.requestCast(spell);
  else input.requestCast(spell, actor);
  return true;
}

/** The chosen line's step a press would cast now, and its index. */
function stepOf(
  riteId: string,
  text: string,
  chosen: { line: RiteLine; index: number },
  now: number,
  inCombat: boolean,
): { step: RiteStep | undefined; at: number } {
  const { line, index } = chosen;
  if (line.kind === "cast") return { step: line.step, at: 0 };
  const at = currentStep(line, progressOf(riteId, text, index), now, inCombat);
  return { step: line.steps[at], at };
}

/** Presses saved rite `riteId` (an action bar slot holding it). */
export function pressRite(riteId: string, now = performance.now()) {
  if (draggingSpell.get() || error.get() || blocksGameplay()) return;
  const state = engine.get();
  if (!isEngineReady(state) || state.spectating) return;
  const saved = config().rites.find((rite) => rite.id === riteId);
  if (!saved) return;
  const rite = parsedRite(saved.text);
  if (rite.errors.length) {
    rejectCast("Fix this rite's problems first");
    return;
  }
  const facts = riteState(state);
  const chosen = chooseLine(rite, facts);
  if (!chosen) {
    rejectCast("No line applies now");
    return;
  }
  const { step, at } = stepOf(riteId, saved.text, chosen, now, facts.inCombat);
  if (!step) {
    rejectCast("No line applies now");
    return;
  }
  if (pressStep(state, step) && chosen.line.kind === "sequence")
    recordProgress(
      riteId,
      saved.text,
      chosen.index,
      recordPress(chosen.line, at, now, facts.inCombat),
    );
}

/** What a slot holding rite `riteId` shows: its name, the spell its next
 * press would cast (the chosen line's current step; the first spell it
 * names when no line applies or the game is not running; null with none)
 * and how many problems its text has. */
export function riteDisplay(
  riteId: string,
  state: Snapshot | null,
  now = performance.now(),
): { name: string; spell: SpellKey | null; errors: number } {
  const saved = config().rites.find((rite) => rite.id === riteId);
  if (!saved) return { name: "", spell: null, errors: 0 };
  const rite = parsedRite(saved.text);
  const first = rite.lines[0];
  const firstSpell = first ? (first.kind === "cast" ? first.step : first.steps[0])?.spell : null;
  let spell: SpellKey | null = firstSpell ? kitSpell(state, firstSpell) : null;
  if (isEngineReady(state) && !state.spectating && !rite.errors.length) {
    const facts = riteState(state);
    const chosen = chooseLine(rite, facts);
    const next = chosen && stepOf(riteId, saved.text, chosen, now, facts.inCombat).step;
    if (next) spell = kitSpell(state, next.spell);
  }
  return { name: saved.name, spell, errors: rite.errors.length };
}
