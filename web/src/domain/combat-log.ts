// The combat log and the death recap (ADR 0123): the engine's feed of
// authoritative events (`Snapshot.combatLog`) checked, turned into readable
// lines with spell names, schools and amounts from the data, filtered, kept
// in a bounded ring, and summed into a recap of the seconds before a death.
// The feed holds only what the server sent this player (ADR 0109, ADR
// 0112), so nothing here can show what the viewer could not see. Pure; no
// DOM, React or engine.
import { type SpellKey, type SpellRow, SPELLS as SPELL_ROWS } from "../generated/spells.js";
import { isValidSpellKey } from "./casting";
import { formatAmount } from "./numbers";
import type { AuraKind, Control } from "./units/auras";

// ---- Settings (presentation, not balance) ------------------------------

/** Most events the page keeps; the oldest go first. Enough for a recap
 * window in a busy 3v3. */
export const LOG_CAPACITY = 1_000;
/** The seconds before a death the recap covers. */
export const RECAP_WINDOW_SECONDS = 10;
/** How many of the heaviest damage sources the recap names. */
export const RECAP_TOP_SOURCES = 3;
/** Most entries one engine frame may carry (the client's `CAPACITY`). */
export const MAX_FEED = 128;
/** The rules' tick rate, for a snapshot that names none. */
const DEFAULT_TICK_RATE = 30;

// ---- The feed ------------------------------------------------------------

export type LogSource = "spell" | "periodic" | "auto" | "world";
export type LogAura = { kind: AuraKind; control: Control | null; debuff: boolean };
export type AuraRemovalReason =
  | "expired"
  | "dispelled"
  | "broken"
  | "replaced"
  | "cancelled"
  | "consumed";
export type ResistReason = "diminished" | "immune" | "rooted";
export type Move = "knockback" | "pull" | "teleport" | "charge" | "leap" | "dash";
export type TransferKind = "redirected" | "shared" | "echoed" | "overhealed" | "swapped";

type Base = { id: number; tick: number };
type Blow = Base & {
  actor: number;
  target: number;
  source: LogSource;
  spell: SpellKey | null;
};
/** One authoritative event of the feed, its units by engine actor. */
export type LogEvent =
  | (Blow & {
      kind: "hit" | "heal";
      amount: number /** It struck critically (ADR 0168). */;
      critical?: boolean;
    })
  | (Blow & { kind: "absorb"; amount: number; shield: SpellKey; shieldCaster: number })
  | (Blow & { kind: "immune" | "parry" })
  | (Base & {
      kind: "auraApplied" | "auraRefreshed" | "auraCleared";
      actor: number;
      target: number;
      spell: SpellKey;
      aura: LogAura | null;
      /** Its duration, or for `auraCleared` its time left, in ticks. */
      ticks: number;
    })
  | (Base & {
      kind: "auraRemoved";
      actor: number;
      target: number;
      spell: SpellKey;
      aura: LogAura | null;
      reason: AuraRemovalReason;
    })
  | (Base & {
      kind: "control";
      actor: number;
      target: number;
      spell: SpellKey;
      control: Control;
      ticks: number;
      /** The step of its diminishing returns it landed at, of `of`. */
      dr: { step: number; of: number };
    })
  | (Base & {
      kind: "controlBroken";
      actor: number;
      target: number;
      spell: SpellKey;
      control: Control;
      by: number | null;
    })
  | (Base & {
      kind: "controlResisted";
      actor: number;
      target: number;
      spell: SpellKey;
      control: Control;
      reason: ResistReason;
    })
  | (Base & {
      /** `actor`'s `spell` stopped `target`'s `stopped`, locking its school. */
      kind: "interrupt";
      actor: number;
      target: number;
      spell: SpellKey;
      stopped: SpellKey;
      ticks: number;
    })
  | (Base & {
      kind: "dispel";
      actor: number;
      target: number;
      spell: SpellKey;
      stripped: SpellKey;
      auraCaster: number;
    })
  | (Base & { kind: "displaced"; actor: number; target: number; spell: SpellKey; move: Move })
  | (Base & {
      kind: "displaceResisted";
      actor: number;
      target: number;
      spell: SpellKey;
      reason: ResistReason;
    })
  | (Base & { kind: "summoned"; actor: number; target: number; spell: SpellKey })
  | (Base & {
      kind: "transfer";
      actor: number;
      from: number;
      to: number;
      amount: number;
      transfer: TransferKind;
      spell: SpellKey | null;
    })
  | (Base & { kind: "spread"; actor: number; from: number; to: number; spell: SpellKey })
  | (Base & {
      kind: "died";
      actor: number;
      killer: number | null;
      source: LogSource | null;
      spell: SpellKey | null;
      /** The fallen's health as its tick began, when the engine knew it. */
      health: number | null;
    });
export type LogKind = LogEvent["kind"];

const SOURCES = new Set<LogSource>(["spell", "periodic", "auto", "world"]);
const AURA_KINDS = new Set<AuraKind>([
  "damageOverTime",
  "healOverTime",
  "control",
  "movement",
  "modifier",
  "shield",
  "immunity",
  "parry",
  "stealth",
  "link",
]);
const CONTROLS = new Set<Control>(["stun", "incapacitate", "fear", "silence", "root", "disarm"]);
const REMOVALS = new Set<AuraRemovalReason>([
  "expired",
  "dispelled",
  "broken",
  "replaced",
  "cancelled",
  "consumed",
]);
const RESISTS = new Set<ResistReason>(["diminished", "immune", "rooted"]);
const MOVES = new Set<Move>(["knockback", "pull", "teleport", "charge", "leap", "dash"]);
const TRANSFERS = new Set<TransferKind>([
  "redirected",
  "shared",
  "echoed",
  "overhealed",
  "swapped",
]);
/** Engine actors: a hub world's 64 at most. */
const MAX_ACTORS = 64;
const MAX_U32 = 0xffff_ffff;

const isActor = (value: unknown): value is number =>
  Number.isInteger(value) && (value as number) >= 0 && (value as number) < MAX_ACTORS;
const isCount = (value: unknown): value is number =>
  Number.isSafeInteger(value) && (value as number) >= 0 && (value as number) <= MAX_U32;
const isSpell = (value: unknown): value is SpellKey => isValidSpellKey(value);
const isSpellOrNull = (value: unknown) => value === null || isSpell(value);
const isActorOrNull = (value: unknown) => value === null || isActor(value);

function isAura(value: unknown): boolean {
  if (value === null) return true;
  const aura = value as Record<string, unknown>;
  return (
    !!aura &&
    typeof aura === "object" &&
    AURA_KINDS.has(aura.kind as AuraKind) &&
    (aura.control === null || CONTROLS.has(aura.control as Control)) &&
    (aura.kind === "control") === (aura.control !== null) &&
    typeof aura.debuff === "boolean"
  );
}

/** Whether a source and its spell agree: a spell or a pulse names one, an
 * auto attack or the world none. */
function isSource(source: unknown, spell: unknown) {
  return (
    SOURCES.has(source as LogSource) &&
    (source === "spell" || source === "periodic" ? isSpell(spell) : spell === null)
  );
}

/** One entry of the feed, checked field by field. */
export function isValidLogEvent(value: unknown): value is LogEvent {
  if (!value || typeof value !== "object") return false;
  const e = value as Record<string, unknown>;
  if (!Number.isSafeInteger(e.id) || (e.id as number) < 1 || !isCount(e.tick)) return false;
  const pair = isActor(e.actor) && isActor(e.target);
  switch (e.kind) {
    case "hit":
    case "heal":
      return (
        pair &&
        isCount(e.amount) &&
        isSource(e.source, e.spell) &&
        (e.critical === undefined || typeof e.critical === "boolean")
      );
    case "absorb":
      return (
        pair &&
        isCount(e.amount) &&
        (e.amount as number) > 0 &&
        isSource(e.source, e.spell) &&
        isSpell(e.shield) &&
        isActor(e.shieldCaster)
      );
    case "immune":
    case "parry":
      return pair && isSource(e.source, e.spell);
    case "auraApplied":
    case "auraRefreshed":
    case "auraCleared":
      return pair && isSpell(e.spell) && isAura(e.aura) && isCount(e.ticks);
    case "auraRemoved":
      return pair && isSpell(e.spell) && isAura(e.aura) && REMOVALS.has(e.reason as never);
    case "control": {
      const dr = e.dr as Record<string, unknown> | null;
      return (
        pair &&
        isSpell(e.spell) &&
        CONTROLS.has(e.control as Control) &&
        isCount(e.ticks) &&
        !!dr &&
        typeof dr === "object" &&
        Number.isInteger(dr.step) &&
        Number.isInteger(dr.of) &&
        (dr.step as number) >= 0 &&
        (dr.of as number) >= 0 &&
        (dr.of as number) <= 16
      );
    }
    case "controlBroken":
      return pair && isSpell(e.spell) && CONTROLS.has(e.control as Control) && isActorOrNull(e.by);
    case "controlResisted":
      return (
        pair &&
        isSpell(e.spell) &&
        CONTROLS.has(e.control as Control) &&
        RESISTS.has(e.reason as never)
      );
    case "interrupt":
      return pair && isSpell(e.spell) && isSpell(e.stopped) && isCount(e.ticks);
    case "dispel":
      return pair && isSpell(e.spell) && isSpell(e.stripped) && isActor(e.auraCaster);
    case "displaced":
      return pair && isSpell(e.spell) && MOVES.has(e.move as Move);
    case "displaceResisted":
      return pair && isSpell(e.spell) && RESISTS.has(e.reason as never);
    case "summoned":
      return pair && isSpell(e.spell);
    case "transfer":
      return (
        isActor(e.actor) &&
        isActor(e.from) &&
        isActor(e.to) &&
        isCount(e.amount) &&
        TRANSFERS.has(e.transfer as TransferKind) &&
        isSpellOrNull(e.spell)
      );
    case "spread":
      return isActor(e.actor) && isActor(e.from) && isActor(e.to) && isSpell(e.spell);
    case "died":
      return (
        isActor(e.actor) &&
        isActorOrNull(e.killer) &&
        (e.killer === null ? e.source === null && e.spell === null : isSource(e.source, e.spell)) &&
        (e.health === null || isCount(e.health))
      );
    default:
      return false;
  }
}

/** The engine's feed, checked: at most `MAX_FEED` entries with distinct
 * ids, each well formed, else it is corrupt. */
export function validateCombatLog(raw: unknown): LogEvent[] {
  if (!Array.isArray(raw) || raw.length > MAX_FEED) throw new Error("Invalid combat log");
  const ids = new Set<number>();
  for (const entry of raw) {
    if (!isValidLogEvent(entry) || ids.has(entry.id)) throw new Error("Invalid combat log entry");
    ids.add(entry.id);
  }
  return raw as LogEvent[];
}

// ---- Units and words -----------------------------------------------------

/** The units a line may name, by engine actor, and the reader's own actor
 * (`null` for a spectator, who is nobody in the log). */
export type LogUnits = { names: ReadonlyMap<number, string>; player: number | null };

const SPELL_BY_KEY: ReadonlyMap<string, SpellRow> = new Map(SPELL_ROWS.map((row) => [row.id, row]));

function spellName(spell: SpellKey | null): string {
  return (spell && SPELL_BY_KEY.get(spell)?.name) || "Unknown spell";
}

/** What dealt a blow, by itself: its spell, or "Auto attack". */
export function eventSpellName(event: { source: LogSource; spell: SpellKey | null }): string {
  if (event.source === "auto") return "Auto attack";
  return event.source === "world" ? "The arena" : spellName(event.spell);
}

/** A unit's name; an actor the page never saw named reads "Someone". */
function nameOf(actor: number, units: LogUnits) {
  return units.names.get(actor) ?? "Someone";
}
/** The unit as a sentence's object: "you" for the reader. */
function object(actor: number, units: LogUnits) {
  return actor === units.player ? "you" : nameOf(actor, units);
}
/** The unit as a sentence's subject: "You" for the reader. */
function subject(actor: number, units: LogUnits) {
  return actor === units.player ? "You" : nameOf(actor, units);
}
/** Whose: "your" for the reader, else "Name's". */
function possessive(actor: number, units: LogUnits) {
  return actor === units.player ? "your" : `${nameOf(actor, units)}'s`;
}
/** A spell and who used it: "your Rift Bolt", or "Rift Bolt (Riven)". */
function spellBy(spell: SpellKey | null, actor: number, units: LogUnits) {
  return actor === units.player
    ? `your ${spellName(spell)}`
    : `${spellName(spell)} (${nameOf(actor, units)})`;
}
/** A blow's source and who dealt it: a spell, "Auto attack (Riven)" or "The
 * arena". */
function sourceBy(source: LogSource, spell: SpellKey | null, actor: number, units: LogUnits) {
  if (source === "auto")
    return actor === units.player ? "your auto attack" : `Auto attack (${nameOf(actor, units)})`;
  if (source === "world") return "the arena";
  return spellBy(spell, actor, units);
}
const capital = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);

/** A move of one's own, as the reader and as anyone else does it. */
const SELF_MOVES: Record<Move, [string, string]> = {
  knockback: ["are knocked back", "is knocked back"],
  pull: ["are pulled", "is pulled"],
  teleport: ["teleport", "teleports"],
  charge: ["charge", "charges"],
  leap: ["leap", "leaps"],
  dash: ["dash", "dashes"],
};

const CONTROL_NAMES: Record<Control, string> = {
  stun: "Stun",
  incapacitate: "Incapacitate",
  fear: "Fear",
  silence: "Silence",
  root: "Root",
  disarm: "Disarm",
};
const CONTROL_VERBS: Record<Control, string> = {
  stun: "stuns",
  incapacitate: "incapacitates",
  fear: "fears",
  silence: "silences",
  root: "roots",
  disarm: "disarms",
};

/** Seconds from ticks at `rate`, at most one decimal: `2.5 s`. */
export function formatTicks(ticks: number, rate = DEFAULT_TICK_RATE): string {
  return `${Math.round((ticks / rate) * 10) / 10} s`;
}

/** What a blow's tag says: its spell's school (the data's, `Weapon` for an
 * auto attack), and that it was a pulse over time. */
function blowTag(source: LogSource, spell: SpellKey | null): string {
  const parts: string[] = [];
  if (source === "auto") parts.push("Weapon");
  else if (spell) {
    const school = SPELL_BY_KEY.get(spell)?.school;
    if (school) parts.push(school);
  }
  if (source === "periodic") parts.push("over time");
  return parts.length ? ` (${parts.join(", ")})` : "";
}

// ---- Lines ---------------------------------------------------------------

/** The filters a line belongs to; deaths pass every category filter. */
export type LogCategory = "damage" | "healing" | "control" | "auras" | "deaths";
export const LOG_CATEGORIES: readonly Exclude<LogCategory, "deaths">[] = [
  "damage",
  "healing",
  "control",
  "auras",
];
/** One readable line: its text, the spell whose icon leads it, the units
 * it involves (for the "me" and "target" filters), and its tone from the
 * reader's side: what the reader did (`out`), suffered (`in`), or neither. */
export type LogLine = {
  id: number;
  tick: number;
  category: LogCategory;
  text: string;
  spell: SpellKey | null;
  actors: readonly number[];
  tone: "out" | "in" | "neutral";
};

function categoryOf(event: LogEvent): LogCategory {
  switch (event.kind) {
    case "hit":
    case "absorb":
    case "immune":
    case "parry":
      return "damage";
    case "heal":
      return "healing";
    case "transfer":
      return event.transfer === "echoed" || event.transfer === "overhealed" ? "healing" : "damage";
    case "control":
    case "controlBroken":
    case "controlResisted":
    case "interrupt":
    case "displaced":
    case "displaceResisted":
      return "control";
    case "died":
      return "deaths";
    default:
      return "auras";
  }
}

function actorsOf(event: LogEvent): number[] {
  switch (event.kind) {
    case "transfer":
    case "spread":
      return [event.actor, event.from, event.to];
    case "died":
      return event.killer === null ? [event.actor] : [event.actor, event.killer];
    default:
      return [event.actor, event.target];
  }
}

/** Whether a line repeats another the same tick: a control's aura landing,
 * refreshing, breaking or being dispelled says no more than its control,
 * break or dispel event, so only those get lines. */
function redundant(event: LogEvent): boolean {
  switch (event.kind) {
    case "auraApplied":
    case "auraRefreshed":
      return event.aura?.kind === "control";
    case "auraRemoved":
      return (
        event.reason === "dispelled" ||
        (event.reason === "broken" && event.aura?.kind === "control")
      );
    default:
      return false;
  }
}

/** Extra facts a line takes from its neighbours in the same tick: what
 * shields took of a blow, and the auras a death cleared. */
export type LineContext = { absorbed?: number; cleared?: readonly LogEvent[] };

/** The text of one event as the reader reads it, or null for an event
 * another line already says (see `redundant`). `rate`: ticks a second. */
export function lineText(
  event: LogEvent,
  units: LogUnits,
  context: LineContext = {},
  rate = DEFAULT_TICK_RATE,
): string | null {
  if (redundant(event)) return null;
  switch (event.kind) {
    case "hit": {
      const absorbed = context.absorbed ? ` — ${formatAmount(context.absorbed)} absorbed` : "";
      return `${capital(sourceBy(event.source, event.spell, event.actor, units))} ${event.critical ? "critically hits" : "hits"} ${object(event.target, units)} for ${formatAmount(event.amount)}${blowTag(event.source, event.spell)}${absorbed}`;
    }
    case "heal":
      return `${capital(sourceBy(event.source, event.spell, event.actor, units))} ${event.critical ? "critically heals" : "heals"} ${object(event.target, units)} for ${formatAmount(event.amount)}${event.source === "periodic" ? " (over time)" : ""}`;
    case "absorb":
      // A blow its shields took whole: no hit follows it.
      return `${capital(spellBy(event.shield, event.shieldCaster, units))} absorbs ${formatAmount(event.amount)} of ${sourceBy(event.source, event.spell, event.actor, units)} on ${object(event.target, units)}`;
    case "immune":
      return `${subject(event.target, units)} ${event.target === units.player ? "are" : "is"} immune to ${sourceBy(event.source, event.spell, event.actor, units)}`;
    case "parry":
      return `${subject(event.target, units)} ${event.target === units.player ? "parry" : "parries"} ${sourceBy(event.source, event.spell, event.actor, units)}`;
    case "auraApplied":
    case "auraRefreshed": {
      const time = ` — ${formatTicks(event.ticks, rate)}`;
      if (event.kind === "auraRefreshed")
        return `${capital(spellBy(event.spell, event.actor, units))} is renewed on ${object(event.target, units)}${time}`;
      const verb = event.aura?.debuff
        ? event.target === units.player
          ? "suffer"
          : "suffers"
        : event.target === units.player
          ? "gain"
          : "gains";
      return `${subject(event.target, units)} ${verb} ${spellBy(event.spell, event.actor, units)}${time}`;
    }
    case "auraRemoved": {
      const what = `${capital(spellBy(event.spell, event.actor, units))}`;
      const on = object(event.target, units);
      switch (event.reason) {
        case "expired":
          return `${what} fades from ${on}`;
        case "broken":
          return `${what} on ${on} breaks`;
        case "replaced":
          return `${what} on ${on} is pushed off by a newer aura`;
        case "consumed":
          return `${what} on ${on} is consumed`;
        default:
          return `${what} on ${on} ends`;
      }
    }
    case "auraCleared":
      return `${capital(spellBy(event.spell, event.actor, units))} is cleared from ${object(event.target, units)} by death (${formatTicks(event.ticks, rate)} left)`;
    case "control":
      return `${capital(spellBy(event.spell, event.actor, units))} ${CONTROL_VERBS[event.control]} ${object(event.target, units)} for ${formatTicks(event.ticks, rate)} — ${CONTROL_NAMES[event.control]} DR ${event.dr.step}/${event.dr.of}`;
    case "controlBroken":
      return `${event.by === null ? "Damage" : `Damage from ${object(event.by, units)}`} breaks ${spellBy(event.spell, event.actor, units)} on ${object(event.target, units)}`;
    case "controlResisted":
      return `${subject(event.target, units)} ${event.target === units.player ? "are" : "is"} immune to ${spellBy(event.spell, event.actor, units)} — ${event.reason === "diminished" ? `${CONTROL_NAMES[event.control]} DR` : "immune"}`;
    case "interrupt": {
      const school = SPELL_BY_KEY.get(event.stopped)?.school;
      const lock =
        school && event.ticks > 0 ? ` — ${school} locked ${formatTicks(event.ticks, rate)}` : "";
      return `${capital(spellBy(event.spell, event.actor, units))} interrupts ${possessive(event.target, units)} ${spellName(event.stopped)}${lock}`;
    }
    case "dispel":
      return `${capital(spellBy(event.spell, event.actor, units))} removes ${spellBy(event.stripped, event.auraCaster, units)} from ${object(event.target, units)}`;
    case "displaced": {
      if (event.actor === event.target) {
        const [mine, theirs] = SELF_MOVES[event.move];
        return `${subject(event.actor, units)} ${event.actor === units.player ? mine : theirs} with ${spellName(event.spell)}`;
      }
      const target = object(event.target, units);
      const moved = {
        knockback: `knocks ${target} back`,
        pull: `pulls ${target}`,
        teleport: `teleports ${target}`,
        charge: `charges ${target}`,
        leap: `leaps at ${target}`,
        dash: `dashes at ${target}`,
      }[event.move];
      return `${capital(spellBy(event.spell, event.actor, units))} ${moved}`;
    }
    case "displaceResisted":
      return `${subject(event.target, units)} ${event.target === units.player ? "hold" : "holds"} against ${spellBy(event.spell, event.actor, units)} — ${event.reason === "rooted" ? "rooted" : event.reason === "diminished" ? "Displacement DR" : "immune"}`;
    case "summoned":
      return `${capital(spellBy(event.spell, event.actor, units))} raises ${nameOf(event.target, units)}`;
    case "transfer": {
      const amount = formatAmount(event.amount);
      if (event.transfer === "swapped")
        return `${capital(spellBy(event.spell, event.actor, units))} moved ${amount} health from ${object(event.from, units)} to ${object(event.to, units)}`;
      const what =
        event.transfer === "echoed" || event.transfer === "overhealed" ? "healing" : "damage";
      if (event.spell === null)
        return `${subject(event.to, units)} ${event.to === units.player ? "guard" : "guards"} ${amount} ${what} for ${object(event.from, units)}`;
      // A link of the reader's own: its bond names them, as their kit does.
      const link =
        event.from === units.player || event.to === units.player
          ? `Your ${spellName(event.spell)}`
          : spellName(event.spell);
      const from = event.from === units.player ? "" : ` from ${nameOf(event.from, units)}`;
      return `${link} moved ${amount} ${what}${from} to ${object(event.to, units)}`;
    }
    case "spread":
      return `${spellName(event.spell)} spread from ${object(event.from, units)} to ${object(event.to, units)}`;
    case "died": {
      const blow =
        event.killer === null || event.source === null
          ? ""
          : ` — killing blow: ${sourceBy(event.source, event.spell, event.killer, units)}`;
      const cleared = context.cleared?.length
        ? `; cleared ${context.cleared.map((aura) => spellName((aura as { spell: SpellKey }).spell)).join(", ")}`
        : "";
      return `${subject(event.actor, units)} ${event.actor === units.player ? "die" : "dies"}${blow}${cleared}`;
    }
  }
}

function toneOf(event: LogEvent, player: number | null): LogLine["tone"] {
  if (player === null) return "neutral";
  const actors = actorsOf(event);
  if (event.kind === "died")
    return event.actor === player ? "in" : event.killer === player ? "out" : "neutral";
  if (actors[0] === player && actors[1] !== player) return "out";
  if (actors.slice(1).includes(player)) return "in";
  return "neutral";
}

/** The lines of one batch of events (the feed's new entries, in id order,
 * which is the rules' order within a tick): a blow's absorbs fold into its
 * hit's line, a death's cleared auras into its death's line, and events
 * another line already says are left out. Deterministic: the same events
 * give the same lines in the same order. */
export function linesOf(
  events: readonly LogEvent[],
  units: LogUnits,
  rate = DEFAULT_TICK_RATE,
): LogLine[] {
  const sorted = [...events].sort((a, b) => a.tick - b.tick || a.id - b.id);
  const folded = new Set<number>();
  const lines: LogLine[] = [];
  for (const [index, event] of sorted.entries()) {
    if (folded.has(event.id)) continue;
    const context: LineContext = {};
    if (event.kind === "absorb") {
      // The hit it shields comes later in the same tick, from the same
      // blow; its line carries the absorb.
      const hit = sorted
        .slice(index + 1)
        .find(
          (next) =>
            next.tick === event.tick &&
            next.kind === "hit" &&
            next.actor === event.actor &&
            next.target === event.target &&
            next.source === event.source &&
            next.spell === event.spell &&
            !folded.has(next.id),
        );
      if (hit) continue;
    }
    if (event.kind === "hit") {
      const absorbs = sorted
        .slice(0, index)
        .filter(
          (prev) =>
            prev.tick === event.tick &&
            prev.kind === "absorb" &&
            prev.actor === event.actor &&
            prev.target === event.target &&
            prev.source === event.source &&
            prev.spell === event.spell &&
            !folded.has(prev.id),
        );
      if (absorbs.length) {
        context.absorbed = absorbs.reduce(
          (sum, prev) => sum + (prev as { amount: number }).amount,
          0,
        );
        for (const prev of absorbs) folded.add(prev.id);
      }
    }
    if (event.kind === "died") {
      const cleared: LogEvent[] = [];
      for (const next of sorted.slice(index + 1)) {
        if (next.kind !== "auraCleared" || next.tick !== event.tick || next.target !== event.actor)
          break;
        cleared.push(next);
        folded.add(next.id);
      }
      if (cleared.length) context.cleared = cleared;
    }
    const text = lineText(event, units, context, rate);
    if (text === null) continue;
    lines.push({
      id: event.id,
      tick: event.tick,
      category: categoryOf(event),
      text,
      spell: "spell" in event ? event.spell : null,
      actors: actorsOf(event),
      tone: toneOf(event, units.player),
    });
  }
  return lines;
}

// ---- Filters -------------------------------------------------------------

export type LogScope = "all" | "me" | "target";
export type LogFilter = {
  categories: ReadonlySet<Exclude<LogCategory, "deaths">>;
  scope: LogScope;
};
export const DEFAULT_FILTER: LogFilter = { categories: new Set(LOG_CATEGORIES), scope: "all" };

/** Whether `line` passes `filter`: its category is on (deaths always
 * are), and it involves the reader (`me`) or the reader's target
 * (`target`; nothing passes without a target). */
export function passes(
  line: LogLine,
  filter: LogFilter,
  view: { player: number | null; target: number | null },
): boolean {
  if (line.category !== "deaths" && !filter.categories.has(line.category)) return false;
  if (filter.scope === "me") return view.player !== null && line.actors.includes(view.player);
  if (filter.scope === "target") return view.target !== null && line.actors.includes(view.target);
  return true;
}

// ---- The ring ------------------------------------------------------------

/** Every event the page keeps and their lines, oldest first, and the
 * deaths among them for the recap. */
export type LogState = {
  events: readonly LogEvent[];
  lines: readonly LogLine[];
};
export const EMPTY_LOG: LogState = { events: [], lines: [] };

/** `state` with `fresh` events added (ids it holds already are skipped),
 * their lines made with `units`, both kept to `capacity`, oldest dropped. */
export function appendLog(
  state: LogState,
  fresh: readonly LogEvent[],
  units: LogUnits,
  rate = DEFAULT_TICK_RATE,
  capacity = LOG_CAPACITY,
): LogState {
  const known = new Set(state.events.map((event) => event.id));
  const added = fresh.filter((event) => !known.has(event.id));
  if (!added.length) return state;
  const events = [...state.events, ...added].sort((a, b) => a.id - b.id);
  const lines = [...state.lines, ...linesOf(added, units, rate)];
  const drop = Math.max(0, events.length - capacity);
  const kept = events.slice(drop);
  const oldest = kept[0]?.id ?? 0;
  return {
    events: kept,
    lines: lines.filter((line) => line.id >= oldest).slice(-capacity),
  };
}

// ---- The death recap -----------------------------------------------------

export type RecapSource = {
  actor: number;
  name: string;
  spell: SpellKey | null;
  label: string;
  amount: number;
  hits: number;
  /** Its share of all the damage taken in the window, whole percent. */
  percent: number;
};
export type RecapAura = { spell: SpellKey; caster: string; debuff: boolean; seconds: number };
export type DeathRecap = {
  /** The death's event id. */
  id: number;
  fallen: number;
  name: string;
  tick: number;
  /** The window covered, in seconds (shorter when the log starts later). */
  seconds: number;
  /** `actor`: the dealer's engine actor (its class guide opens from the
   * recap, ADR 0124). */
  killingBlow: {
    actor: number;
    by: string;
    label: string;
    spell: SpellKey | null;
    amount: number | null;
  } | null;
  damageTaken: number;
  absorbed: number;
  healingTaken: number;
  topSources: RecapSource[];
  /** Crowd control and interrupts on the fallen, oldest first. */
  controls: LogLine[];
  /** Every line of the window about the fallen, oldest first, with its
   * time before the death. */
  timeline: { line: LogLine; secondsBefore: number }[];
  aurasCleared: RecapAura[];
};

// Hits share their shape with heals.
type HitEvent = Extract<LogEvent, { kind: "hit" | "heal" }>;
type DiedEvent = Extract<LogEvent, { kind: "died" }>;

/** The hit the rules credit with `death` (as `arena_sim`'s
 * `killing_blow`): walking the death tick's hits on the fallen in order
 * from its health as the tick began, the first that brought it to 0. If
 * that health is unknown, or the walk names another dealer (a hit the
 * reader was not sent), the last hit of the death's own dealer and source
 * in that tick. */
function killingHit(window: LogEvent[], death: DiedEvent): HitEvent | undefined {
  const hits = window.filter(
    (event): event is HitEvent =>
      event.kind === "hit" &&
      event.tick === death.tick &&
      event.target === death.actor &&
      event.amount > 0,
  );
  const matches = (hit: HitEvent) =>
    hit.actor === death.killer && hit.source === death.source && hit.spell === death.spell;
  if (death.health !== null) {
    let remaining = death.health;
    for (const hit of hits) {
      remaining -= hit.amount;
      if (remaining <= 0) {
        if (matches(hit)) return hit;
        break;
      }
    }
  }
  return [...hits].reverse().find(matches);
}

/** Every death the log holds, oldest first. */
export function deathsIn(state: LogState) {
  return state.events.filter((event): event is DiedEvent => event.kind === "died");
}

/** The recap of the death with event id `deathId`: the `windowSeconds`
 * before it (at `rate` ticks a second) of damage and healing the fallen
 * took, crowd control on it, its heaviest damage sources, the killing
 * blow and the auras the death cleared. Null if the log no longer holds
 * it. */
export function deathRecap(
  state: LogState,
  deathId: number,
  units: LogUnits,
  rate = DEFAULT_TICK_RATE,
  windowSeconds = RECAP_WINDOW_SECONDS,
): DeathRecap | null {
  const death = state.events.find((event) => event.id === deathId);
  if (!death || death.kind !== "died") return null;
  const fallen = death.actor;
  const from = death.tick - Math.round(windowSeconds * rate);
  const window = state.events.filter(
    (event) => event.id < death.id && event.tick >= from && event.tick <= death.tick,
  );
  const onFallen = window.filter(
    (event) =>
      actorsOf(event).slice(1).includes(fallen) ||
      (event.kind === "transfer" && event.from === fallen),
  );
  let damageTaken = 0;
  let absorbed = 0;
  let healingTaken = 0;
  const sources = new Map<string, RecapSource & { first: number }>();
  for (const event of window) {
    if (event.kind === "hit" && event.target === fallen) {
      damageTaken += event.amount;
      const key = `${event.actor}:${event.source}:${event.spell ?? ""}`;
      const entry = sources.get(key) ?? {
        actor: event.actor,
        name: nameOf(event.actor, units),
        spell: event.spell,
        label:
          event.source === "auto"
            ? "Auto attack"
            : event.source === "world"
              ? "The arena"
              : spellName(event.spell),
        amount: 0,
        hits: 0,
        percent: 0,
        first: event.id,
      };
      entry.amount += event.amount;
      entry.hits += 1;
      sources.set(key, entry);
    } else if (event.kind === "absorb" && event.target === fallen) absorbed += event.amount;
    else if (event.kind === "heal" && event.target === fallen) healingTaken += event.amount;
  }
  const topSources = [...sources.values()]
    .sort((a, b) => b.amount - a.amount || a.first - b.first)
    .slice(0, RECAP_TOP_SOURCES)
    .map(({ first: _, ...source }) => ({
      ...source,
      percent: damageTaken > 0 ? Math.round((source.amount / damageTaken) * 100) : 0,
    }));
  const lines = linesOf(onFallen, units, rate);
  const controls = lines.filter((line) => {
    const event = onFallen.find((e) => e.id === line.id);
    return (
      !!event && (event.kind === "control" || event.kind === "interrupt") && event.target === fallen
    );
  });
  let killingBlow: DeathRecap["killingBlow"] = null;
  if (death.killer !== null && death.source !== null) {
    const blow = killingHit(window, death);
    killingBlow = {
      actor: death.killer,
      by: nameOf(death.killer, units),
      label:
        death.source === "auto"
          ? "Auto attack"
          : death.source === "world"
            ? "The arena"
            : spellName(death.spell),
      spell: death.spell,
      amount: blow?.amount ?? null,
    };
  }
  const aurasCleared: RecapAura[] = [];
  for (const event of state.events.filter((e) => e.id > death.id)) {
    if (event.kind !== "auraCleared" || event.tick !== death.tick || event.target !== fallen) break;
    aurasCleared.push({
      spell: event.spell,
      caster: nameOf(event.actor, units),
      debuff: event.aura?.debuff ?? false,
      seconds: Math.round((event.ticks / rate) * 10) / 10,
    });
  }
  // A log that starts inside the window (the match began later) covers
  // less of it.
  const start = Math.max(from, state.events[0]?.tick ?? death.tick);
  return {
    id: death.id,
    fallen,
    name: nameOf(fallen, units),
    tick: death.tick,
    seconds: Math.round(((death.tick - start) / rate) * 10) / 10,
    killingBlow,
    damageTaken,
    absorbed,
    healingTaken,
    topSources,
    controls,
    timeline: lines.map((line) => ({
      line,
      secondsBefore: Math.round(((death.tick - line.tick) / rate) * 10) / 10,
    })),
    aurasCleared,
  };
}
