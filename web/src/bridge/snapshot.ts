import { sameStationView, type StationView, validStationView } from "../domain/stations";
import {
  isValidActiveCast,
  isValidSpellKey,
  SPELL_KEY_LIST,
  type ActiveCast,
  type SpellKey,
} from "../domain/casting";
import { preparationSecondsLeft, snapshotRemainingSeconds } from "../domain/round-clock";
import { aurasDiffer, type Aura, validateAuras } from "../domain/units/auras";
import {
  expectedActorTag,
  isNonNegativeSafeInt,
  isValidScoreboardEntry,
  type ScoreboardEntry,
} from "../domain/scoreboard";
import type { Entity, UnitResource } from "../domain/units/selection";
import type { SummonUnit, UnitTag } from "../domain/units/tags";
import {
  CLASSES,
  SCHOOLS as SCHOOL_ROWS,
  SPELLS as SPELL_ROWS,
  UNITS,
  type ClassRow,
} from "../generated/spells.js";
/** `x`/`z`: the unit's ground position in millimetres (the engine's rule
 * units), for tab targeting; absent from older clients. */
export type RosterEntry = Entity & {
  actor: number;
  tag: UnitTag;
  x?: number;
  z?: number;
  /** Its diminished crowd control kinds (ADR 0098), for the arena frames;
   * absent from older engines. */
  dr?: DiminishingEntry[];
  /** The actor its cast is aimed at, absent with no cast, no unit target
   * or an older engine. */
  castTarget?: number;
};
/** The diminishing-returns kinds the engine names (ADR 0098). */
export const DR_CATEGORIES = [
  "stun",
  "incapacitate",
  "fear",
  "silence",
  "root",
  "disarm",
  "displacement",
] as const;
export type DrCategory = (typeof DR_CATEGORIES)[number];
/** One diminished kind on a unit: `next`, the percentage of its full
 * duration the next one would last (0: immune); `ms`, the time until the
 * kind resets. */
export type DiminishingEntry = {
  category: DrCategory;
  next: number;
  ms: number;
  /** The whole window (ms), for the sweep; absent from older engines. */
  windowMs?: number;
};
import type { NameplateProjection } from "../domain/units/nameplates";
import { validCombatText, type CombatTextProjection } from "../domain/units/combat-text";
import { type LogEvent, validateCombatLog } from "../domain/combat-log";
export type RoundResult = "won" | "lost" | "draw" | "time_limit_draw";
export type CastOutcome = "completed" | "cancelled" | "interrupted";
/** How a unit's timed cast just ended (from the authoritative events); each
 * stays in snapshots for about a second, so play it once per `id`. `unit`
 * is the unit's entity id. */
export type CastEnd = { id: number; unit: string; spell: SpellKey; outcome: CastOutcome };
export type SpellSnapshot = {
  cooldown: number;
  maxCooldown: number;
  /** Seconds left on the lock of the spell's school that stops it (an
   * interrupt's, ADR 0107); 0 when none does. */
  lockout: number;
  status: string;
  cost: number;
  range: number;
  castTime: number;
  power: number;
  /** Uses held now and at most (ADR 0114), for a spell with charges. */
  charges?: number;
  maxCharges?: number;
  /** Seconds until its next charge is back and one charge's cooldown,
   * while one is coming back and another is held (the user's request of
   * 2026-12-21): the slot sweeps while it is still usable. */
  recharge?: number;
  maxRecharge?: number;
  /** A buff of the player's changes it now (ADR 0114): its cost, cast
   * time or cooldown above already count it. */
  modified?: true;
  /** A proc is ready on it: a buff its next cast spends (the user's
   * request of 2026-12-21), so its slot glows. */
  proc?: true;
};
export type Snapshot = {
  tick: number;
  frames: number;
  /** `buffered`: the spell the cast buffer holds until the GCD or the
   * current cast ends (ADR 0058); `null` when none. Its `inCombat` also
   * answers rites' `combat` conditions. */
  player: Entity & { x: number; z: number; buffered?: SpellKey | null };
  target: Entity & { x: number; z: number };
  selected: boolean;
  selectedPlayer?: boolean;
  hoveredUnit?: UnitTag | null;
  teamSize?: 1 | 2 | 3;
  /** In a hub world (ADR 0057): no rounds, players friendly to each other,
   * training enemies as the opponents, and a roster that changes. */
  hub?: boolean;
  /** The hub's stations about the player (ADR 0193); absent elsewhere. */
  station?: StationView;
  /** In the Proving Ground (ADR 0194): a practice world laid out like a hub
   * world, of this browser alone. */
  proving?: boolean;
  selectedActor?: number | null;
  roster?: RosterEntry[];
  /** A match's standing summons and companions after the players, and each
   * companion waiting to regrow (ADR 0111); absent from older engines. */
  summons?: SummonUnit[];
  /** A network match: the roster reports which players are attached. */
  networked?: boolean;
  /** True when watching a network match as a read-only spectator. */
  spectating?: boolean;
  /** Followed actor index when spectating in follow-cam, or null in free-cam. */
  spectatorFollow?: number | null;
  /** The ground spell being aimed (ADR 0101) and whether the cursor's point
   * may take it (`null` with the cursor off the floor); `null` when not
   * aiming. Escape ends aiming before it opens anything. */
  aiming?: { spell: SpellKey; placeable: boolean | null } | null;
  nameplates?: NameplateProjection[];
  /** Where the player's own plate would stand, for their own name over
   * their head (ADR 0151); `null` when off screen or spectating. */
  ownPlate?: { x: number; y: number; metre?: number } | null;
  combatText?: CombatTextProjection[];
  /** Recent cast endings; absent from older clients. */
  castEnds?: CastEnd[];
  /** The combat log's recent events (ADR 0123), each repeated for about a
   * second (record each id once); absent from older clients. */
  combatLog?: LogEvent[];
  /** The engine's entity and asset counts, for the debug overlay. */
  counts?: {
    entities: number;
    meshes: number;
    materials: number;
    images: number;
    /** Last frame's meshes and draw calls per render pass; absent from
     * older engines. */
    draws?: Record<"opaque" | "prepass" | "shadow" | "transparent", PassCount>;
  };
  distance: number;
  range: number;
  cooldown: number;
  attackStatus: string;
  /** The weapon is ready and its enemy in reach, but behind the player
   * (ADR 0167). */
  facingAway?: boolean;
  feedback: string;
  won: boolean;
  /** Authoritative outcome from this player's side; absent from older clients. */
  roundResult?: RoundResult | null;
  /** Authoritative end-of-match per-seat totals in local actor order; null while running or in local practice. */
  scoreboard?: ScoreboardEntry[] | null;
  /** Total authoritative ticks in the round before a time-limit draw. */
  maxRoundTicks?: number;
  /** The match's preparation phase (ADR 0119): its first ticks, behind
   * closed gates with friendly spells only, before the round clock runs;
   * 0 for none. Absent from older clients. */
  preparationTicks?: number;
  /** Server ticks per real second, to a tenth: the rules rate, or in a
   * network session the rate measured on this clock (a drifting server
   * clock hands out fewer), so every timer shows real seconds. */
  tickRate?: number;
  /** Maximum primary resource pool; absent from older clients. */
  maxResource?: number;
  /** The arena class's resources in a unit's order: each one's data id and
   * maximum (ADR 0094); absent from older clients. */
  resourceKinds?: ResourceKind[];
  character: { status: string };
  /** Render warmup behind the loading screen; absent from older clients. */
  startup?: StartupState;
  camera: { yaw: number; pitch: number; distance: number };
  pulse: { damage: number; cooldown: number; range: number };
  /** The player's own kit (ADR 0109): each spell's cooldown, cost, range
   * and readiness as the engine predicts them for display; the server
   * judges every real cast. A spell left out is not in the kit. Absent
   * from older clients. */
  spells?: SpellSnapshots;
  /** The data id of the player's class (ADR 0095), whose kit the action
   * bars and spellbook show (ADR 0097); absent from older engines. */
  playerClass?: string;
};

/** One render pass's count (debug overlay): the views it drew (a camera, a
 * shadow cascade), the meshes queued and the draw calls they took. */
export type PassCount = { views: number; meshes: number; draws: number };

/** One resource of the class every unit plays: its data id and maximum. */
export type ResourceKind = { id: string; max: number };

/** Health, damage, healing and resources are 32-bit in the rules and on the
 * wire (ADR 0094): nothing the engine reports may exceed this. */
export const MAX_U32 = 0xffff_ffff;
/** Most resources one class (and so one unit) has (`MAX_RESOURCES`). */
export const MAX_RESOURCES = 4;
const RESOURCE_ID_RE = /^[A-Za-z]{1,32}$/;

/** What a unit is checked and sized against: its health pool, its primary
 * resource's maximum and its resource kinds. */
type UnitLimits = {
  maxHealth: number;
  maxResource: number | undefined;
  kinds: ResourceKind[] | undefined;
  /** The unit's class data id, when the engine names it (ADR 0124: the
   * class guide opens on it). */
  classId?: string;
};

/** The limits of a unit of class index `raw` (ADR 0095), from the generated
 * class table: its pool, resources and the maximum of its primary resource,
 * the first its class file lists (ADR 0121: no resource is assumed by
 * name). A unit that names no class (older engines)
 * keeps `fallback`, the player's class. A class the table does not have or
 * no seat may play is corrupt. */
function unitLimits(raw: unknown, fallback: UnitLimits, classes: readonly ClassRow[]): UnitLimits {
  if (raw === undefined) return fallback;
  const row = Number.isInteger(raw) ? classes.find((entry) => entry.index === raw) : undefined;
  if (!row || !row.playable || row.resources.length < 1 || row.resources.length > MAX_RESOURCES)
    throw new Error("Invalid unit class");
  const kinds = row.resources.map(({ id, max }) => ({ id, max }));
  return {
    maxHealth: row.healthPool,
    maxResource: kinds[0].max,
    kinds,
    classId: row.id,
  };
}

/** A whole, non-negative amount that fits 32 bits. */
export function isAmount(value: unknown): value is number {
  return Number.isSafeInteger(value) && (value as number) >= 0 && (value as number) <= MAX_U32;
}

/** The engine's resource kinds: 1 to `MAX_RESOURCES`, distinct ids, each
 * with a maximum of at least 1. */
function validateResourceKinds(raw: unknown): ResourceKind[] {
  if (!Array.isArray(raw) || raw.length < 1 || raw.length > MAX_RESOURCES)
    throw new Error("Invalid resource kinds");
  const kinds: ResourceKind[] = [];
  for (const value of raw as Record<string, unknown>[]) {
    const id = value?.id;
    const max = value?.max;
    if (
      typeof id !== "string" ||
      !RESOURCE_ID_RE.test(id) ||
      kinds.some((kind) => kind.id === id) ||
      !isAmount(max) ||
      max < 1
    )
      throw new Error("Invalid resource kind");
    kinds.push({ id, max });
  }
  return kinds;
}

/** A unit's resources: one value per kind, each within its maximum. */
function validateResources(raw: unknown, kinds: ResourceKind[] | undefined): UnitResource[] {
  if (!kinds || !Array.isArray(raw) || raw.length !== kinds.length)
    throw new Error("Invalid unit resources");
  return kinds.map((kind, index) => {
    const value: unknown = raw[index];
    if (!isAmount(value) || value > kind.max) throw new Error("Invalid unit resources");
    return { id: kind.id, value, max: kind.max };
  });
}

/** A unit's health: a 32-bit amount within the pool. */
function isHealth(value: unknown, maxHealth: number): value is number {
  return isAmount(value) && value <= maxHealth;
}

/** Highest `tickRate` accepted: the rules run at 30 and the engine keeps a
 * measured rate within 15% of that; anything near this is corrupt. */
const MAX_TICK_RATE = 1000;

export type StartupState = {
  phase: "assets" | "render" | "warming" | "ready";
  ready: boolean;
  pending: number;
  timedOut: boolean;
  /** For the loading bar: characters, textures and sky loaded of all, then
   * how far the sweep has got (0 to 1). Absent from older clients. */
  loaded?: number;
  total?: number;
  warm?: number;
  /** The hub world's own warmup: its town's models loaded of all, how far
   * its sweep has got, and whether it is done (true outside a hub world).
   * Absent from older clients. */
  hub?: { ready: boolean; loaded: number; total: number; warm?: number };
  /** The arena map in front (ADR 0201): whether one is wanted, and stands
   * loaded and warmed; its name, its files loaded of all and how far its
   * sweep has got. Absent from older clients. */
  map?: {
    wanted: boolean;
    ready: boolean;
    name: string | null;
    loaded: number;
    total: number;
    warm?: number;
  };
  /** What loading sent to the GPU while a loading screen was up: the most
   * bytes of textures and meshes in one frame, all of them, and the most
   * render pipelines created in one frame (the user's audio crackled while
   * bursts of them kept the GPU driver busy, 2026-12-17). For `?debug`;
   * absent from older clients. */
  gpu?: GpuLoad;
};

export type GpuLoad = {
  maxFrameBytes: number;
  totalBytes: number;
  maxFramePipelines: number;
  /** Pipelines Bevy had when the arena's loading screen finished, and how
   * many more when the hub's first did; the new mesh and material variants
   * loading let appear, and the most in one frame (pipeline pacing, the
   * user's report of 2026-12-17). Absent from older clients. */
  arenaPipelines?: number;
  hubPipelines?: number;
  variants?: number;
  maxFrameVariants?: number;
};

const isGpuLoad = (gpu: unknown) => {
  const g = gpu as GpuLoad;
  const count = (n: unknown) => Number.isSafeInteger(n) && (n as number) >= 0;
  return (
    !!g &&
    [g.maxFrameBytes, g.totalBytes, g.maxFramePipelines].every(count) &&
    [g.arenaPipelines, g.hubPipelines, g.variants, g.maxFrameVariants].every(
      (n) => n === undefined || count(n),
    ) &&
    g.maxFrameBytes <= g.totalBytes &&
    (g.maxFrameVariants ?? 0) <= (g.variants ?? Number.MAX_SAFE_INTEGER)
  );
};

const isWarm = (warm: unknown) =>
  warm === undefined || (typeof warm === "number" && warm >= 0 && warm <= 1);
const isCount = (done: unknown, total: unknown) =>
  Number.isInteger(done) &&
  Number.isInteger(total) &&
  (done as number) >= 0 &&
  (done as number) <= (total as number);

const STARTUP_PHASES = new Set(["assets", "render", "warming", "ready"]);
const CAST_OUTCOMES = new Set<CastOutcome>(["completed", "cancelled", "interrupted"]);
const ROUND_RESULTS = new Set<RoundResult>(["won", "lost", "draw", "time_limit_draw"]);
const CHARACTER_STATUSES = new Set(["ready", "failed", "placeholder", "loading"]);
const HOVERED_UNIT_RE = /^(Player|Opponent[1-3]|Team[1-2]|Summon([2-9]|[1-3]\d|4[0-3]))$/;
const NAMEPLATE_TAG_RE = /^((Opponent|Team)[1-3]|Summon([2-9]|[1-3]\d|4[0-3]))$/;
const SPECTATOR_NAMEPLATE_TAG_RE = /^(Player|(Opponent|Team)[1-3]|Summon([2-9]|[1-3]\d|4[0-3]))$/;
/** A match holds its players and their summons within the roster (ADR
 * 0110): the engine's `MAX_ROSTER`. */
const MAX_MATCH_FIGHTERS = 44;
const SUMMON_ORDERS = new Set(["Heel", "Harry", "Free", "Attack", "Guard", "Hold"]);
const UNIT_BY_ID = new Map(UNITS.map((unit) => [unit.id, unit]));

/** A match's summons (ADR 0111): after the `players` seats, each on its
 * owner's side (actor parity), owned by a player, of a unit the data
 * defines, its health within its kind's pool; a companion's order is Heel
 * or Harry rather than Free or Attack, and only a companion waits to
 * regrow (no health, time left). A hub world's pets (ADR 0110 amended,
 * 2026-12-15; `world` holds its roster's actors) take any slot outside
 * the roster, owned by an actor of it, all friendly. */
function validateSummons(raw: unknown, players: number, world?: ReadonlySet<number>): SummonUnit[] {
  const most = world ? MAX_WORLD_FIGHTERS : MAX_MATCH_FIGHTERS;
  if (!Array.isArray(raw) || raw.length > most - players) throw new Error("Invalid summons");
  const seen = new Set<number>();
  return raw.map((value) => {
    const unit = value as Record<string, unknown>;
    const actor = unit?.actor;
    const owner = unit?.owner;
    const row = typeof unit?.kind === "string" ? UNIT_BY_ID.get(unit.kind) : undefined;
    const companion = unit?.companion;
    const regrowMs = unit?.regrowMs;
    const placed = world
      ? !world.has(actor as number) && world.has(owner as number)
      : (actor as number) >= players &&
        (owner as number) >= 0 &&
        (owner as number) < players &&
        (owner as number) % 2 === (actor as number) % 2;
    if (
      !row ||
      !Number.isInteger(actor) ||
      (actor as number) < 1 ||
      (actor as number) >= most ||
      seen.has(actor as number) ||
      unit.tag !== `Summon${actor}` ||
      !Number.isInteger(owner) ||
      !placed ||
      typeof companion !== "boolean" ||
      companion !== (row.regrowMs !== undefined) ||
      typeof unit.order !== "string" ||
      !SUMMON_ORDERS.has(unit.order) ||
      (companion
        ? unit.order === "Free" || unit.order === "Attack"
        : unit.order === "Heel" || unit.order === "Harry") ||
      unit.maxHealth !== row.maxHealth ||
      !isHealth(unit.health, row.maxHealth) ||
      !isNonNegativeSafeInt(regrowMs) ||
      regrowMs > 0 !== (unit.health === 0) ||
      // At most a tick past its regrowth time.
      (regrowMs > 0 && (!companion || regrowMs > (row.regrowMs ?? 0) + 1000)) ||
      unit.untargetable !== (row.untargetable === true) ||
      !Number.isSafeInteger(unit.x) ||
      !Number.isSafeInteger(unit.z)
    )
      throw new Error("Invalid summon");
    seen.add(actor as number);
    return {
      id: `summon-${actor}`,
      name: row.name,
      actor: actor as number,
      tag: `Summon${actor as number}` as const,
      kind: row.id,
      owner: owner as number,
      // The player's side is even (local actor 0's); a world's pets are
      // all friendly.
      friendly: world !== undefined || (actor as number) % 2 === 0,
      order: unit.order,
      companion,
      regrowMs,
      untargetable: unit.untargetable === true,
      health: unit.health as number,
      maxHealth: row.maxHealth,
      x: unit.x as number,
      z: unit.z as number,
      ...(unit.auras !== undefined ? { auras: validateAuras(unit.auras) } : {}),
    };
  });
}
/** A hub world (ADR 0057) holds up to 64 fighters (ADR 0110 amended,
 * 2026-12-15): 20 players, 4 training enemies, 4 healing dummies and their
 * pets, tagged by team in the engine's order, pets by actor. */
const MAX_WORLD_FIGHTERS = 64;
const WORLD_TAG_RE = /^(Opponent|Team)([1-9]|[1-5]\d|6[0-3])$/;
const WORLD_SUMMON_TAG_RE = /^Summon([1-9]|[1-5]\d|6[0-3])$/;
const worldTag = (tag: string) => WORLD_TAG_RE.test(tag) || WORLD_SUMMON_TAG_RE.test(tag);

function isNonNegativeFinite(value: unknown): value is number {
  return typeof value === "number" && Number.isFinite(value) && value >= 0;
}

function validStartup(value: unknown): value is StartupState {
  const s = value as StartupState;
  return (
    !!s &&
    STARTUP_PHASES.has(s.phase) &&
    typeof s.ready === "boolean" &&
    s.ready === (s.phase === "ready") &&
    Number.isInteger(s.pending) &&
    s.pending >= 0 &&
    typeof s.timedOut === "boolean" &&
    ((s.loaded === undefined && s.total === undefined) || isCount(s.loaded, s.total)) &&
    isWarm(s.warm) &&
    (s.hub === undefined ||
      (!!s.hub &&
        typeof s.hub.ready === "boolean" &&
        isCount(s.hub.loaded, s.hub.total) &&
        isWarm(s.hub.warm))) &&
    (s.map === undefined ||
      (!!s.map &&
        typeof s.map.wanted === "boolean" &&
        typeof s.map.ready === "boolean" &&
        (s.map.name === null || typeof s.map.name === "string") &&
        isCount(s.map.loaded, s.map.total) &&
        isWarm(s.map.warm))) &&
    (s.gpu === undefined || isGpuLoad(s.gpu))
  );
}

/** A roster unit's diminished kinds and its cast's target (the arena
 * frames, the user's request of 2026-12-21), both optional. A kind the
 * page does not know is left out; `castTarget` -1 (no unit target) is
 * dropped. */
function validateArenaFields(unit: { dr?: unknown; castTarget?: unknown }): {
  dr?: DiminishingEntry[];
  castTarget?: number;
} {
  const out: { dr?: DiminishingEntry[]; castTarget?: number } = {};
  if (unit.dr !== undefined) {
    if (!Array.isArray(unit.dr) || unit.dr.length > 16)
      throw new Error("Invalid diminishing returns");
    const seen = new Set<string>();
    out.dr = [];
    for (const entry of unit.dr as {
      category?: unknown;
      next?: unknown;
      ms?: unknown;
      windowMs?: unknown;
    }[]) {
      if (
        !entry ||
        typeof entry !== "object" ||
        typeof entry.category !== "string" ||
        seen.has(entry.category) ||
        !Number.isSafeInteger(entry.next) ||
        (entry.next as number) < 0 ||
        (entry.next as number) > 100 ||
        !isNonNegativeSafeInt(entry.ms) ||
        (entry.windowMs !== undefined && !isNonNegativeSafeInt(entry.windowMs))
      )
        throw new Error("Invalid diminishing returns");
      seen.add(entry.category);
      if (!(DR_CATEGORIES as readonly string[]).includes(entry.category)) continue;
      out.dr.push({
        category: entry.category as DrCategory,
        next: entry.next as number,
        ms: entry.ms as number,
        ...(entry.windowMs ? { windowMs: entry.windowMs as number } : {}),
      });
    }
  }
  if (unit.castTarget !== undefined) {
    if (!Number.isSafeInteger(unit.castTarget) || (unit.castTarget as number) < -1)
      throw new Error("Invalid cast target");
    if ((unit.castTarget as number) >= 0) out.castTarget = unit.castTarget as number;
  }
  return out;
}

/** A roster unit's optional ground position: both integers or neither. */
function validatePosition(unit: { x?: unknown; z?: unknown }): { x?: number; z?: number } {
  if (unit.x === undefined && unit.z === undefined) return {};
  if (!Number.isSafeInteger(unit.x) || !Number.isSafeInteger(unit.z))
    throw new Error("Invalid unit position");
  return { x: unit.x as number, z: unit.z as number };
}

function validateCombatFields(
  unit: {
    resource?: unknown;
    resources?: unknown;
    gcdRemaining?: unknown;
    lockoutRemaining?: unknown;
    lockoutSchool?: unknown;
    cast?: unknown;
    auras?: unknown;
    inCombat?: unknown;
  },
  maxResource: number | undefined,
  kinds: ResourceKind[] | undefined,
): {
  resource?: number;
  maxResource?: number;
  resources?: UnitResource[];
  gcdRemaining?: number;
  lockoutRemaining?: number;
  lockoutSchool?: string | null;
  cast?: ActiveCast | null;
  auras?: Aura[];
  inCombat?: boolean;
} {
  const out: {
    resource?: number;
    maxResource?: number;
    resources?: UnitResource[];
    gcdRemaining?: number;
    lockoutRemaining?: number;
    lockoutSchool?: string | null;
    cast?: ActiveCast | null;
    auras?: Aura[];
    inCombat?: boolean;
  } = {};
  // In combat or not (ADR 0202): `null` where the player may not know it,
  // absent from older engines.
  if (unit.inCombat !== undefined && unit.inCombat !== null) {
    if (typeof unit.inCombat !== "boolean") throw new Error("Invalid unit combat state");
    out.inCombat = unit.inCombat;
  }
  // Buffs and debuffs (ADR 0064); absent from older engines.
  if (unit.auras !== undefined) out.auras = validateAuras(unit.auras);
  if (unit.resource !== undefined) {
    if (!isAmount(unit.resource) || (maxResource !== undefined && unit.resource > maxResource)) {
      throw new Error("Invalid unit resource");
    }
    out.resource = unit.resource;
    if (maxResource !== undefined) out.maxResource = maxResource;
  }
  // Every resource of the class (ADR 0094); absent from older engines.
  if (unit.resources !== undefined) out.resources = validateResources(unit.resources, kinds);
  if (unit.gcdRemaining !== undefined) {
    if (!isNonNegativeSafeInt(unit.gcdRemaining)) throw new Error("Invalid unit GCD");
    out.gcdRemaining = unit.gcdRemaining;
  }
  if (unit.lockoutRemaining !== undefined) {
    if (!isNonNegativeSafeInt(unit.lockoutRemaining)) throw new Error("Invalid unit lockout");
    out.lockoutRemaining = unit.lockoutRemaining;
  }
  // The longest lock's school (ADR 0107), a school of the data or null;
  // absent from older engines.
  if (unit.lockoutSchool !== undefined) {
    if (
      unit.lockoutSchool !== null &&
      !SCHOOL_ROWS.some((school) => school.id === unit.lockoutSchool)
    ) {
      throw new Error("Invalid unit lockout school");
    }
    out.lockoutSchool = unit.lockoutSchool as string | null;
  }
  if (unit.cast !== undefined) {
    if (unit.cast !== null && !isValidActiveCast(unit.cast)) {
      throw new Error("Invalid unit active cast");
    }
    out.cast = unit.cast;
  }
  return out;
}

/** The spells of the player's kit by data id; a spell not in the kit has
 * no entry. */
export type SpellSnapshots = Partial<Record<SpellKey, SpellSnapshot>>;

const SPELL_KEYS: ReadonlySet<string> = new Set(SPELL_KEY_LIST);

/** The engine publishes the player's kit only (ADR 0109): each entry it
 * sends must be whole and valid; a spell it leaves out is not in the kit,
 * and a key the page does not know is ignored. */
function validateSpells(value: unknown): SpellSnapshots {
  if (!value || typeof value !== "object") throw new Error("Invalid spell metadata");
  const raw = value as Record<string, unknown>;
  const out: SpellSnapshots = {};
  for (const [name, value] of Object.entries(raw)) {
    if (!SPELL_KEYS.has(name)) continue;
    const key = name as SpellKey;
    const entry = value as SpellSnapshot | undefined;
    if (
      !entry ||
      typeof entry !== "object" ||
      !isNonNegativeFinite(entry.cooldown) ||
      !isNonNegativeFinite(entry.maxCooldown) ||
      !isNonNegativeFinite(entry.lockout) ||
      typeof entry.status !== "string" ||
      !isNonNegativeSafeInt(entry.cost) ||
      !isNonNegativeFinite(entry.range) ||
      !isNonNegativeFinite(entry.castTime) ||
      !isNonNegativeSafeInt(entry.power) ||
      (entry.maxCharges !== undefined &&
        (!isNonNegativeSafeInt(entry.maxCharges) ||
          !isNonNegativeSafeInt(entry.charges) ||
          (entry.charges ?? 0) > entry.maxCharges)) ||
      (entry.maxCharges === undefined && entry.charges !== undefined) ||
      (entry.recharge !== undefined &&
        (entry.maxCharges === undefined ||
          !isNonNegativeFinite(entry.recharge) ||
          !isNonNegativeFinite(entry.maxRecharge))) ||
      (entry.recharge === undefined && entry.maxRecharge !== undefined) ||
      (entry.modified !== undefined && entry.modified !== true) ||
      (entry.proc !== undefined && entry.proc !== true)
    ) {
      throw new Error("Invalid spell metadata");
    }
    out[key] = {
      cooldown: entry.cooldown,
      maxCooldown: entry.maxCooldown,
      lockout: entry.lockout,
      status: entry.status,
      cost: entry.cost,
      range: entry.range,
      castTime: entry.castTime,
      power: entry.power,
      ...(entry.maxCharges !== undefined
        ? { charges: entry.charges, maxCharges: entry.maxCharges }
        : {}),
      ...(entry.recharge !== undefined
        ? { recharge: entry.recharge, maxRecharge: entry.maxRecharge }
        : {}),
      ...(entry.modified ? { modified: true as const } : {}),
      ...(entry.proc ? { proc: true as const } : {}),
    };
  }
  return out;
}

function spellCooldownEdgesDiffer(
  previous: SpellSnapshots | undefined,
  next: SpellSnapshots | undefined,
) {
  if (!previous || !next) return Boolean(previous) !== Boolean(next);
  for (const key in next) {
    const a = previous[key as SpellKey];
    const b = next[key as SpellKey];
    if (!b) continue;
    // A spell joining the kit (a new class) shows at once.
    if (!a) return true;
    if (b.cooldown > a.cooldown || (b.cooldown === 0) !== (a.cooldown === 0)) return true;
    // A school locked, locked longer or freed shows at once (ADR 0107).
    if (b.lockout > a.lockout || (b.lockout === 0) !== (a.lockout === 0)) return true;
    // So do a charge spent or back and a modifier on or off (ADR 0114).
    if (a.charges !== b.charges || a.modified !== b.modified || a.proc !== b.proc) return true;
    // And a recharge starting or ending.
    if ((a.recharge === undefined) !== (b.recharge === undefined)) return true;
  }
  // So does one leaving it.
  for (const key in previous) if (!(key in next)) return true;
  return false;
}

type CombatEdges = {
  cast?: ActiveCast | null;
  lockoutRemaining?: number;
  lockoutSchool?: string | null;
  auras?: Aura[];
  inCombat?: boolean;
};

function combatEdgesDiffer(previous: CombatEdges | undefined, next: CombatEdges | undefined) {
  return (
    Boolean(next?.cast) !== Boolean(previous?.cast) ||
    next?.cast?.spell !== previous?.cast?.spell ||
    (next?.lockoutRemaining ?? 0) > 0 !== (previous?.lockoutRemaining ?? 0) > 0 ||
    (next?.lockoutSchool ?? null) !== (previous?.lockoutSchool ?? null) ||
    // Entering or leaving combat: the frames' mark, and for the player
    // which rite line a press takes.
    next?.inCombat !== previous?.inCombat ||
    // A buff or debuff landing or ending shows at once (ADR 0064).
    aurasDiffer(previous?.auras, next?.auras)
  );
}

/** A ground aim from the engine (ADR 0101): a ground spell of the data and
 * whether the cursor's point may take it, or null off the floor. */
function validAiming(aiming: unknown): boolean {
  if (typeof aiming !== "object" || aiming === null) return false;
  const { spell, placeable } = aiming as { spell?: unknown; placeable?: unknown };
  return (
    isValidSpellKey(spell) &&
    SPELL_ROWS.some((row) => row.id === spell && row.target === "Ground") &&
    (placeable === null || typeof placeable === "boolean")
  );
}

export function needsImmediateDelivery(previous: Snapshot | null, next: Snapshot) {
  if (
    !previous ||
    next.tick < previous.tick ||
    next.teamSize !== previous.teamSize ||
    next.selectedActor !== previous.selectedActor ||
    next.spectating !== previous.spectating ||
    next.spectatorFollow !== previous.spectatorFollow ||
    next.aiming?.spell !== previous.aiming?.spell ||
    next.won !== previous.won ||
    next.roundResult !== previous.roundResult ||
    Boolean(next.scoreboard) !== Boolean(previous.scoreboard) ||
    next.maxRoundTicks !== previous.maxRoundTicks ||
    next.preparationTicks !== previous.preparationTicks ||
    next.tickRate !== previous.tickRate ||
    snapshotRemainingSeconds(next) !== snapshotRemainingSeconds(previous) ||
    preparationSecondsLeft(next) !== preparationSecondsLeft(previous) ||
    next.startup?.ready !== previous.startup?.ready ||
    next.startup?.hub?.ready !== previous.startup?.hub?.ready ||
    next.startup?.hub?.loaded !== previous.startup?.hub?.loaded ||
    next.startup?.hub?.warm !== previous.startup?.hub?.warm ||
    next.startup?.map?.wanted !== previous.startup?.map?.wanted ||
    next.startup?.map?.ready !== previous.startup?.map?.ready ||
    next.startup?.map?.loaded !== previous.startup?.map?.loaded ||
    next.startup?.map?.warm !== previous.startup?.map?.warm ||
    next.startup?.phase !== previous.startup?.phase ||
    next.startup?.loaded !== previous.startup?.loaded ||
    next.startup?.warm !== previous.startup?.warm ||
    next.hoveredUnit !== previous.hoveredUnit ||
    !sameStationView(next.station, previous.station) ||
    (next.summons?.length ?? 0) !== (previous.summons?.length ?? 0) ||
    next.cooldown > previous.cooldown ||
    (next.cooldown === 0) !== (previous.cooldown === 0) ||
    spellCooldownEdgesDiffer(previous.spells, next.spells) ||
    combatEdgesDiffer(previous.player, next.player) ||
    combatEdgesDiffer(previous.target, next.target)
  ) {
    return true;
  }
  if (previous.roster && next.roster && previous.roster.length === next.roster.length) {
    for (let i = 0; i < next.roster.length; i += 1) {
      if (combatEdgesDiffer(previous.roster[i], next.roster[i])) return true;
    }
  }
  return false;
}
// Local practice snapshots optionally append a team roster; not a network protocol.
const UNIT_LABEL = /^[\w .]{1,32}$/;
/** A hub world's roster (ADR 0057): the engine's actors in order, vacant
 * slots left out, so `actor` is the engine's number (for targeting and the
 * per-actor relays) and not the place in the list. The player is actor 0,
 * the others are `Team1`… and the training enemies `Opponent1`…, each
 * tag once. */
function worldRoster(
  raw: unknown,
  fallback: UnitLimits,
  classes: readonly ClassRow[],
): RosterEntry[] {
  if (!Array.isArray(raw) || raw.length < 1 || raw.length > MAX_WORLD_FIGHTERS)
    throw new Error("Invalid world roster");
  const roster: RosterEntry[] = [];
  const tags = new Set<string>();
  let previous = -1;
  for (const unit of raw as Record<string, unknown>[]) {
    const actor = unit?.actor;
    const tag = unit?.tag;
    const { maxHealth, maxResource, kinds, classId } = unitLimits(unit?.class, fallback, classes);
    if (
      !Number.isInteger(actor) ||
      (actor as number) <= previous ||
      (actor as number) >= MAX_WORLD_FIGHTERS ||
      typeof tag !== "string" ||
      (actor === 0 ? tag !== "Player" : !WORLD_TAG_RE.test(tag)) ||
      tags.has(tag) ||
      !isHealth(unit.health, maxHealth) ||
      (unit.connected !== undefined && typeof unit.connected !== "boolean") ||
      (unit.healingDummy !== undefined &&
        (unit.healingDummy !== true || !tag.startsWith("Team"))) ||
      (unit.tankDummy !== undefined && (unit.tankDummy !== true || !tag.startsWith("Opponent")))
    )
      throw new Error("Invalid world unit");
    if (roster.length === 0 && actor !== 0) throw new Error("Invalid world roster");
    previous = actor as number;
    tags.add(tag);
    const number = Number(tag.replace(/^\D+/, ""));
    roster.push({
      actor: actor as number,
      tag: tag as UnitTag,
      health: unit.health as number,
      maxHealth,
      ...validateCombatFields(unit, maxResource, kinds),
      ...validateArenaFields(unit),
      ...validatePosition(unit),
      ...(classId ? { classId } : {}),
      id: actor === 0 ? "practice-player" : `world-actor-${actor}`,
      // Players are named by the relayed handles (`withHandles`). The
      // practice posts (ADR 0075 amended) share one name each, no numbers
      // (the user's request of 2026-12-16); their ids stay apart.
      name:
        actor === 0
          ? "Player"
          : // The Proving Ground names its own units (ADR 0194).
            typeof unit.label === "string" && UNIT_LABEL.test(unit.label)
            ? unit.label
            : unit.tankDummy === true
              ? "Tank Dummy"
              : tag.startsWith("Opponent")
                ? "Training Dummy"
                : unit.healingDummy === true
                  ? "Healing Dummy"
                  : `Player ${number}`,
      ...(unit.healingDummy === true ? { healingDummy: true } : {}),
      ...(unit.quiet === true ? { quiet: true } : {}),
      // Only a player is ever disconnected: a healing dummy is a post with
      // no socket (the user's report of 2026-12-16), as are the training
      // dummies (Opponent tags) and pets (their own list).
      ...(unit.connected === false && tag.startsWith("Team") && unit.healingDummy !== true
        ? { disconnected: true }
        : {}),
    });
  }
  return roster;
}

/** The engine's cast endings, by entity id: each a spell of a unit on the
 * roster (actor 0 and 1 without one), ids unique. Instant spells have no
 * cast bar to end (an instant interrupt reports completing), so their
 * endings are dropped, never an error. */
function validateCastEnds(raw: unknown, roster: RosterEntry[] | undefined): CastEnd[] {
  if (!Array.isArray(raw) || raw.length > 32) throw new Error("Invalid cast endings");
  const ends: CastEnd[] = [];
  for (const value of raw as Record<string, unknown>[]) {
    const { id, actor, spell, outcome } = value ?? {};
    const unit = roster
      ? roster.find((entry) => entry.actor === actor)?.id
      : actor === 0
        ? "practice-player"
        : actor === 1
          ? "practice-opponent"
          : undefined;
    if (
      !Number.isSafeInteger(id) ||
      (id as number) < 1 ||
      ends.some((end) => end.id === id) ||
      !unit ||
      !isValidSpellKey(spell) ||
      !CAST_OUTCOMES.has(outcome as CastOutcome)
    )
      throw new Error("Invalid cast ending");
    if (!isValidActiveCast({ spell, remainingTicks: 1, totalTicks: 1 })) continue;
    ends.push({
      id: id as number,
      unit,
      spell: spell as SpellKey,
      outcome: outcome as CastOutcome,
    });
  }
  return ends;
}

/** The engine's snapshot, checked. Each unit is checked and sized by its own
 * class from `classes` (the generated table; tests pass their own). */
export function adaptSnapshot(raw: unknown, classes: readonly ClassRow[] = CLASSES): Snapshot {
  if (!raw || typeof raw !== "object") throw new Error("Invalid engine snapshot");
  const r = raw as Snapshot;
  if (
    !isNonNegativeFinite(r.tick) ||
    !isNonNegativeFinite(r.frames) ||
    !isNonNegativeFinite(r.player?.health) ||
    !isNonNegativeFinite(r.target?.health) ||
    !isNonNegativeFinite(r.cooldown) ||
    !isNonNegativeFinite(r.distance) ||
    !isNonNegativeFinite(r.range) ||
    !isNonNegativeFinite(r.pulse?.damage) ||
    !isNonNegativeFinite(r.pulse?.cooldown) ||
    !isNonNegativeFinite(r.pulse?.range)
  ) {
    throw new Error("Invalid engine snapshot values");
  }
  if (
    !Number.isFinite(r.player?.x) ||
    !Number.isFinite(r.player?.z) ||
    !Number.isFinite(r.target?.x) ||
    !Number.isFinite(r.target?.z) ||
    !Number.isFinite(r.camera?.yaw) ||
    !Number.isFinite(r.camera?.pitch) ||
    !Number.isFinite(r.camera?.distance)
  ) {
    throw new Error("Invalid engine coordinates");
  }
  if (!CHARACTER_STATUSES.has(r.character?.status)) {
    throw new Error("Invalid character loading status");
  }
  if (r.startup !== undefined && !validStartup(r.startup)) throw new Error("Invalid startup state");
  if (
    typeof r.selected !== "boolean" ||
    (r.selectedPlayer !== undefined && typeof r.selectedPlayer !== "boolean") ||
    (r.spectating !== undefined && typeof r.spectating !== "boolean") ||
    (r.spectatorFollow !== undefined &&
      r.spectatorFollow !== null &&
      (!Number.isInteger(r.spectatorFollow) || r.spectatorFollow < 0 || r.spectatorFollow >= 6)) ||
    (r.hoveredUnit !== undefined &&
      r.hoveredUnit !== null &&
      !(r.hub === true
        ? r.hoveredUnit === "Player" || worldTag(r.hoveredUnit)
        : HOVERED_UNIT_RE.test(r.hoveredUnit))) ||
    typeof r.won !== "boolean" ||
    (r.roundResult !== undefined && r.roundResult !== null && !ROUND_RESULTS.has(r.roundResult)) ||
    (r.roundResult !== undefined && r.won !== (r.roundResult !== null)) ||
    (r.maxRoundTicks !== undefined &&
      (!Number.isSafeInteger(r.maxRoundTicks) || r.maxRoundTicks < 1)) ||
    (r.preparationTicks !== undefined &&
      (!Number.isSafeInteger(r.preparationTicks) || r.preparationTicks < 0)) ||
    (r.tickRate !== undefined &&
      (typeof r.tickRate !== "number" ||
        !Number.isFinite(r.tickRate) ||
        r.tickRate < 1 ||
        r.tickRate > MAX_TICK_RATE)) ||
    typeof r.feedback !== "string" ||
    typeof r.attackStatus !== "string" ||
    (r.facingAway !== undefined && typeof r.facingAway !== "boolean") ||
    (r.aiming !== undefined && r.aiming !== null && !validAiming(r.aiming))
  )
    throw new Error("Invalid engine snapshot flags");
  const maxHealth = (raw as { maxHealth?: number }).maxHealth;
  const maxResource = (raw as { maxResource?: unknown }).maxResource;
  if (maxResource !== undefined && (!isAmount(maxResource) || maxResource < 1)) {
    throw new Error("Invalid maximum resource");
  }
  const rawKinds = (raw as { resourceKinds?: unknown }).resourceKinds;
  const resourceKinds = rawKinds !== undefined ? validateResourceKinds(rawKinds) : undefined;
  if (r.combatText !== undefined) {
    if (!Array.isArray(r.combatText) || r.combatText.length > 32)
      throw new Error("Invalid combat text projections");
    const len = r.combatText.length;
    if (len > 0) {
      for (let i = 0; i < len; i += 1) {
        const entry = r.combatText[i];
        if (!validCombatText(entry)) throw new Error("Invalid combat text projections");
        for (let j = 0; j < i; j += 1) {
          if (r.combatText[j].id === entry.id) throw new Error("Invalid combat text projections");
        }
      }
    }
  }
  const hub = r.hub === true;
  if (r.hub !== undefined && typeof r.hub !== "boolean") throw new Error("Invalid hub flag");
  if (r.station !== undefined && !(hub && validStationView(r.station)))
    throw new Error("Invalid station state");
  if (hub && r.spectating === true) throw new Error("Hub worlds have no spectators");
  if (r.nameplates !== undefined) {
    if (
      !Array.isArray(r.nameplates) ||
      r.nameplates.length > (hub ? MAX_WORLD_FIGHTERS - 1 : MAX_MATCH_FIGHTERS)
    )
      throw new Error("Invalid nameplate projections");
    const tagOk = hub
      ? worldTag
      : (tag: string) =>
          (r.spectating === true ? SPECTATOR_NAMEPLATE_TAG_RE : NAMEPLATE_TAG_RE).test(tag);
    const len = r.nameplates.length;
    for (let i = 0; i < len; i += 1) {
      const plate = r.nameplates[i];
      if (
        !plate ||
        typeof plate.tag !== "string" ||
        !tagOk(plate.tag) ||
        !Number.isFinite(plate.x) ||
        !Number.isFinite(plate.y) ||
        plate.x < 0 ||
        plate.x > 1 ||
        plate.y < 0 ||
        plate.y > 1 ||
        (plate.metre !== undefined && !(Number.isFinite(plate.metre) && plate.metre >= 0))
      )
        throw new Error("Invalid nameplate projection");
      for (let j = 0; j < i; j += 1) {
        if (r.nameplates[j].tag === plate.tag) throw new Error("Invalid nameplate projection");
      }
    }
  }
  if (r.ownPlate !== undefined && r.ownPlate !== null) {
    const own = r.ownPlate as { x?: unknown; y?: unknown; metre?: unknown };
    const inside = (v: unknown) => typeof v === "number" && Number.isFinite(v) && v >= 0 && v <= 1;
    const metre =
      own.metre === undefined ||
      (typeof own.metre === "number" && Number.isFinite(own.metre) && own.metre >= 0);
    if (
      typeof own !== "object" ||
      !inside(own.x) ||
      !inside(own.y) ||
      !metre ||
      r.spectating === true
    )
      throw new Error("Invalid own plate projection");
  }
  if (!isAmount(maxHealth) || maxHealth < 1) throw new Error("Invalid maximum health");
  // The page-level limits are the player's class's (older engines send no
  // class and size every unit by them).
  const fallback: UnitLimits = { maxHealth, maxResource, kinds: resourceKinds };
  const playerLimits = unitLimits((r.player as { class?: unknown }).class, fallback, classes);
  if (playerLimits.maxHealth !== maxHealth) throw new Error("Invalid player class");
  const targetLimits = unitLimits((r.target as { class?: unknown }).class, fallback, classes);
  let roster: RosterEntry[] | undefined;
  let summons: SummonUnit[] | undefined;
  let networked = false;
  if (r.roster !== undefined && hub) {
    roster = worldRoster(r.roster, fallback, classes);
    networked = true;
    // A world's pets (ADR 0110 amended, 2026-12-15).
    const actors = new Set(roster.map((unit) => unit.actor));
    summons =
      (raw as { summons?: unknown }).summons !== undefined
        ? validateSummons((raw as { summons?: unknown }).summons, roster.length, actors)
        : undefined;
    if (
      r.selectedActor !== null &&
      (!Number.isInteger(r.selectedActor) ||
        !(
          actors.has(r.selectedActor as number) ||
          summons?.some((unit) => unit.actor === r.selectedActor && unit.health > 0)
        ))
    )
      throw new Error("Invalid selected actor");
    if (r.selected !== (r.selectedActor !== null) || r.selectedPlayer !== (r.selectedActor === 0))
      throw new Error("Inconsistent selection");
  } else if (r.roster !== undefined) {
    const teamSize = r.teamSize;
    if (
      (teamSize !== 1 && teamSize !== 2 && teamSize !== 3) ||
      !Array.isArray(r.roster) ||
      r.roster.length !== teamSize * 2
    )
      throw new Error("Invalid practice roster");
    let anyConnected = false;
    let allBoolean = true;
    for (let i = 0; i < r.roster.length; i += 1) {
      const value = (r.roster[i] as { connected?: unknown }).connected;
      if (value !== undefined) anyConnected = true;
      if (typeof value !== "boolean") allBoolean = false;
    }
    networked = anyConnected;
    if (networked && !allBoolean) throw new Error("Invalid connection flags");
    roster = new Array<RosterEntry>(r.roster.length);
    for (let actor = 0; actor < r.roster.length; actor += 1) {
      const unit = r.roster[actor];
      const tag = expectedActorTag(actor);
      const limits = unitLimits((unit as { class?: unknown }).class, fallback, classes);
      if (unit.actor !== actor || unit.tag !== tag || !isHealth(unit.health, limits.maxHealth))
        throw new Error("Invalid practice unit");
      const hidden = (unit as { hidden?: unknown }).hidden;
      const stealthed = (unit as { stealthed?: unknown }).stealthed;
      // Stealth (ADR 0112): a unit is hidden or seen stealthed, never both,
      // and a player is never hidden from itself. Which other units may be
      // hidden is the server's to say (its enemies, by the rules' teams).
      if (
        (hidden !== undefined && (hidden !== true || (actor === 0 && r.spectating !== true))) ||
        (stealthed !== undefined && (stealthed !== true || hidden !== undefined))
      )
        throw new Error("Invalid practice unit");
      const conn = (unit as { connected?: boolean }).connected;
      const combat = validateCombatFields(unit, limits.maxResource, limits.kinds);
      // Whether an unseen enemy fights is not the player's to know.
      if (hidden === true) delete combat.inCombat;
      roster[actor] = {
        actor,
        tag: tag as UnitTag,
        health: unit.health,
        maxHealth: limits.maxHealth,
        ...combat,
        ...validateArenaFields(unit as { dr?: unknown; castTarget?: unknown }),
        ...validatePosition(unit as { x?: unknown; z?: unknown }),
        ...(limits.classId ? { classId: limits.classId } : {}),
        id:
          actor === 0
            ? "practice-player"
            : actor === 1
              ? "practice-opponent"
              : `practice-actor-${actor}`,
        name:
          r.spectating === true
            ? actor % 2 === 0
              ? `Team A ${actor / 2 + 1}`
              : `Team B ${Math.floor(actor / 2) + 1}`
            : actor === 0
              ? "Player"
              : actor % 2 === 0
                ? `Teammate ${actor / 2}`
                : networked
                  ? `Opponent ${Math.floor(actor / 2) + 1}`
                  : `Enemy Bot${actor === 1 ? "" : ` ${Math.floor(actor / 2) + 1}`}`,
        ...(conn === false ? { disconnected: true } : {}),
        ...(hidden === true ? { hidden: true } : {}),
        ...(stealthed === true ? { stealthed: true } : {}),
      };
    }
    // A standing summon may be selected too (ADR 0111).
    summons =
      (raw as { summons?: unknown }).summons !== undefined
        ? validateSummons((raw as { summons?: unknown }).summons, roster.length)
        : undefined;
    if (
      r.selectedActor !== null &&
      (!Number.isInteger(r.selectedActor) ||
        (r.selectedActor as number) < 0 ||
        ((r.selectedActor as number) >= roster.length &&
          !summons?.some((unit) => unit.actor === r.selectedActor && unit.health > 0)))
    )
      throw new Error("Invalid selected actor");
    if (r.selected !== (r.selectedActor !== null) || r.selectedPlayer !== (r.selectedActor === 0))
      throw new Error("Inconsistent selection");
  }
  if (
    !isHealth(r.player.health, playerLimits.maxHealth) ||
    !isHealth(r.target.health, targetLimits.maxHealth) ||
    !isAmount(r.pulse.damage) ||
    r.pulse.damage <= 0 ||
    r.pulse.cooldown <= 0
  ) {
    throw new Error("Invalid engine rule metadata");
  }
  let scoreboard: ScoreboardEntry[] | null | undefined;
  if (r.scoreboard !== undefined) {
    if (r.scoreboard === null) {
      scoreboard = null;
    } else {
      if (
        !r.won ||
        !Array.isArray(r.scoreboard) ||
        (r.scoreboard.length !== 2 && r.scoreboard.length !== 4 && r.scoreboard.length !== 6) ||
        (roster !== undefined && r.scoreboard.length !== roster.length)
      ) {
        throw new Error("Invalid scoreboard");
      }
      scoreboard = new Array<ScoreboardEntry>(r.scoreboard.length);
      for (let actor = 0; actor < r.scoreboard.length; actor += 1) {
        const entry = r.scoreboard[actor];
        const tag = expectedActorTag(actor);
        if (!isValidScoreboardEntry(entry, actor, tag)) {
          throw new Error("Invalid scoreboard entry");
        }
        scoreboard[actor] = {
          actor,
          tag,
          damageDone: entry.damageDone,
          damageTaken: entry.damageTaken,
          healingDone: entry.healingDone,
          healingReceived: entry.healingReceived,
          killingBlows: entry.killingBlows,
        };
      }
    }
  }
  const inCombat: unknown = (r.player as { inCombat?: unknown }).inCombat;
  if (inCombat !== undefined && typeof inCombat !== "boolean")
    throw new Error("Invalid player combat state");
  const playerCombat = validateCombatFields(r.player, playerLimits.maxResource, playerLimits.kinds);
  const buffered: unknown = (r.player as { buffered?: unknown }).buffered;
  if (buffered !== undefined && buffered !== null && !isValidSpellKey(buffered))
    throw new Error("Invalid buffered spell");
  const targetCombat = validateCombatFields(r.target, targetLimits.maxResource, targetLimits.kinds);
  const spells = r.spells !== undefined ? validateSpells(r.spells) : undefined;
  const opponent = roster?.find((unit) => unit.actor === 1);
  const castEnds = r.castEnds !== undefined ? validateCastEnds(r.castEnds, roster) : undefined;
  const combatLog = r.combatLog !== undefined ? validateCombatLog(r.combatLog) : undefined;
  const playerClass = classes.find(
    (row) => row.index === (r.player as { class?: unknown }).class,
  )?.id;
  return {
    ...r,
    ...(playerClass !== undefined ? { playerClass } : {}),
    ...(maxResource !== undefined ? { maxResource } : {}),
    ...(resourceKinds !== undefined ? { resourceKinds } : {}),
    ...(spells !== undefined ? { spells } : {}),
    ...(scoreboard !== undefined ? { scoreboard } : {}),
    ...(castEnds !== undefined ? { castEnds } : {}),
    ...(combatLog !== undefined ? { combatLog } : {}),
    roster,
    summons,
    networked,
    player: {
      ...r.player,
      ...playerCombat,
      maxHealth,
      ...(playerLimits.classId ? { classId: playerLimits.classId } : {}),
      id: "practice-player",
      name: roster?.[0]?.name ?? "Player",
    },
    target: {
      ...r.target,
      ...targetCombat,
      maxHealth: targetLimits.maxHealth,
      ...(targetLimits.classId ? { classId: targetLimits.classId } : {}),
      id: "practice-opponent",
      name: opponent?.name ?? "Enemy Bot",
      ...(opponent?.disconnected ? { disconnected: true } : {}),
    },
  };
}
declare global {
  interface Window {
    arenaShell: {
      characterModel?: string;
      /** The engine build the loader chose (ADR 0067). */
      renderer?: "webgpu" | "webgl2";
      readInput: () => number[];
      readHover?: () => number[];
      readGraphics?: () => number[];
      /** Whether the player's weapon rests on the back. */
      readSheathed?: () => boolean;
      readLighting?: () => number[];
      readMap?: () => unknown[];
      /** Whether the page shows an arena without a match (ADR 0201). */
      wantsArena?: () => boolean;
      readAppearance?: () => unknown[];
      readPreview?: () => number[];
      /** What the admin panel asks of the engine (ADR 0194): a JSON list of
       * commands, once each; nothing almost always. */
      readAdmin?: () => string | undefined;
      onAdmin?: (state: unknown) => void;
      onMapStatus?: (status: unknown) => void;
      /** A right-click on a unit's body in the world (ADR 0146). */
      onInteractUnit?: (tag: UnitTag) => void;
      /** A right click on a station of the hub (ADR 0193). */
      onInteractStation?: (id: string) => void;
      /** Network match feed: `[generation, ...frames]`, or empty without a match. */
      readNetwork?: () => unknown[];
      sendNetwork?: (frame: Uint8Array) => void;
      onNetwork?: (status: unknown) => void;
      onAppearances?: (looks: unknown) => void;
      /** Relayed `Name#number` handle per local actor, or `null` outside a match. */
      onHandles?: (handles: unknown) => void;
      /** Relayed `{admin}` tags per local actor, or `null`. */
      onTags?: (tags: unknown) => void;
      /** Relayed display names, titles and weapon glows per local actor
       * (ADR 0151), or `null`. */
      onCosmetics?: (cosmetics: unknown) => void;
      onState: (state: unknown) => void;
      /** The sounds the engine plays and how, once as it starts (ADR 0135). */
      onAudioSetup?: (setup: unknown) => void;
      /** A frame's sound commands, in the engine's memory: read at once. */
      onAudio?: (commands: Float32Array) => void;
      /** The same two for the hub's ambience (ADR 0199). */
      onAmbienceSetup?: (setup: unknown) => void;
      onAmbience?: (commands: Float32Array) => void;
    };
    arenaDebug?: { readonly state: Snapshot | null; readonly metrics: unknown };
  }
}
