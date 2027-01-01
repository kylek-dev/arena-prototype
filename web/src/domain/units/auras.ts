// Buffs and debuffs on a unit (ADR 0064): the engine's auras as the page
// sees them, and the pure rules for showing them. No DOM, React or engine.
import {
  type DispelType,
  MAX_AMOUNT,
  SPELLS as SPELL_ROWS,
  type SpellEffectData,
} from "../../generated/spells.js";
import { isValidSpellKey, type SpellKey } from "../casting";

/** What an aura's effect is. A shield absorbs damage before health
 * (ADR 0103); an immunity or a parry stance keeps blows off (ADR 0104); a
 * stealth hides its bearer (ADR 0112); a link ties its bearer to its
 * caster (ADR 0113). */
export type AuraKind =
  | "damageOverTime"
  | "healOverTime"
  | "control"
  | "movement"
  | "modifier"
  | "shield"
  | "immunity"
  | "parry"
  /** Hidden from enemies beyond its detection radius (ADR 0112). */
  | "stealth"
  /** Linked to its caster: blows or heals move between them (ADR 0113). */
  | "link";
/** Crowd control. */
export type Control = "stun" | "incapacitate" | "fear" | "silence" | "root" | "disarm";

export type Aura = {
  spell: SpellKey;
  kind: AuraKind;
  /** The crowd control a `control` aura imposes (`null` for other kinds). */
  control: Control | null;
  /** A debuff harms its bearer; a buff helps. */
  debuff: boolean;
  /** Ticks the aura still acts after the current one (`0..=durationTicks`). */
  remainingTicks: number;
  durationTicks: number;
  /** What a shield still absorbs (`1..=MAX_AMOUNT`); 0 or absent for any
   * other aura. */
  amount?: number;
  /** The caster's unit tag, `null` when nobody holds that slot now. */
  caster: string | null;
  /** Its dispel type from the data (ADR 0105); `null` or absent when the
   * data names none (older engines). */
  dispel?: DispelType | null;
  /** It lasts until broken (a bond, ADR 0113): no clock is shown. */
  untimed?: true;
  /** The stage it stands at, from 1: each can have its own icon
   * (`SpellMeta.levelIcons`). Absent for an aura without stages. */
  level?: number;
  /** What it has gathered (cuts toward its next stage, charges held).
   * Absent for an aura that counts nothing. */
  count?: number;
};

/** The highest stage and count an aura may carry: what its icon's corner
 * can show. */
export const MAX_AURA_LEVEL = 9;
export const MAX_AURA_COUNT = 99;

/** Most auras one unit carries (the rules' `MAX_AURAS`). */
export const MAX_AURAS = 16;

const KINDS = new Set<AuraKind>([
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

/** Crowd control, most severe first: the order portraits and the alert
 * choose by. Losing control outranks losing spells, which outranks being
 * held in place. */
export const CONTROL_PRIORITY: readonly Control[] = [
  "stun",
  "incapacitate",
  "fear",
  "silence",
  "disarm",
  "root",
];

const CONTROL_LABELS: Record<Control, string> = {
  stun: "Stunned",
  incapacitate: "Incapacitated",
  fear: "Feared",
  silence: "Silenced",
  root: "Rooted",
  disarm: "Disarmed",
};

export function controlLabel(control: Control): string {
  return CONTROL_LABELS[control];
}

const DISPEL_TYPES = new Set<DispelType>(["Magic", "Poison", "Curse", "Bleed", "None"]);

/** An aura's dispel type as its tooltip names it (ADR 0105): the type, or
 * that nothing dispels it ("None" in the data). */
export function dispelLabel(type: DispelType): string {
  return type === "None" ? "Cannot be dispelled" : type;
}

/** Every effect of a spell's data, its conditional branches included. */
export function leaves(effects: readonly SpellEffectData[]): SpellEffectData[] {
  return effects.flatMap((effect) =>
    effect.type === "Conditional" ? [...leaves(effect.then), ...leaves(effect.else)] : [effect],
  );
}

/** The buff types the spells of `kit` can purge (ADR 0105), from the
 * generated tables: empty for a kit without a purge. */
export function purgeTypes(kit: Iterable<string>): ReadonlySet<DispelType> {
  const wanted = new Set(kit);
  const types = new Set<DispelType>();
  for (const row of SPELL_ROWS) {
    if (!wanted.has(row.id)) continue;
    for (const effect of leaves(row.effects)) {
      if (effect.type === "Purge") for (const kind of effect.types) types.add(kind);
    }
  }
  return types;
}

/** How a buff or debuff shows its dispel type (ADR 0105). */
export type DispelView = {
  /** The tooltip's words, if it names the type. */
  label?: string;
  /** The edge colour's type (`data-dispel`), lower case, if coloured. */
  edge?: Lowercase<DispelType>;
  /** The type whose colour the tooltip's words take. */
  type?: DispelType;
};

/**
 * What an aura shows of its dispel type: a debuff always names it, and
 * with `colours` (the option) its edge takes the type's colour. An enemy's
 * buff names it as what the player can do ("Magic: you can purge this",
 * "Magic", "Cannot be purged") and, with `colours`, takes the colour only
 * when the player's kit purges that type (`purges`). The player's and
 * allies' buffs show nothing.
 */
export function dispelView(
  aura: Pick<Aura, "debuff" | "dispel">,
  {
    colours,
    hostile,
    purges,
  }: { colours: boolean; hostile: boolean; purges: ReadonlySet<DispelType> },
): DispelView {
  const type = aura.dispel;
  if (!type) return {};
  const edge = type.toLowerCase() as Lowercase<DispelType>;
  if (aura.debuff) return { label: dispelLabel(type), type, ...(colours ? { edge } : {}) };
  if (!hostile) return {};
  if (type === "None") return { label: "Cannot be purged", type };
  const purgeable = purges.has(type);
  return {
    label: purgeable ? `${type}, purgeable` : type,
    type,
    ...(colours && purgeable ? { edge } : {}),
  };
}

/** Whether `control` takes the unit out of its player's hands. */
export function losesControl(control: Control): boolean {
  return control === "stun" || control === "incapacitate" || control === "fear";
}

/** Absent, or a whole number within `min..=max`. */
function optionalCount(value: unknown, min: number, max: number): boolean {
  return (
    value === undefined ||
    (Number.isSafeInteger(value) && (value as number) >= min && (value as number) <= max)
  );
}

function isControl(value: unknown): value is Control {
  return typeof value === "string" && (CONTROL_PRIORITY as readonly string[]).includes(value);
}

export function isValidAura(value: unknown): value is Aura {
  if (!value || typeof value !== "object") return false;
  const a = value as Aura;
  return (
    isValidSpellKey(a.spell) &&
    KINDS.has(a.kind) &&
    (a.kind === "control" ? isControl(a.control) : a.control === null) &&
    typeof a.debuff === "boolean" &&
    Number.isSafeInteger(a.durationTicks) &&
    a.durationTicks >= 1 &&
    Number.isSafeInteger(a.remainingTicks) &&
    a.remainingTicks >= 0 &&
    a.remainingTicks <= a.durationTicks &&
    (a.kind === "shield"
      ? Number.isSafeInteger(a.amount) &&
        (a.amount as number) >= 1 &&
        (a.amount as number) <= MAX_AMOUNT
      : a.amount === undefined || a.amount === 0) &&
    (a.caster === null || (typeof a.caster === "string" && a.caster.length <= 32)) &&
    (a.dispel === undefined || a.dispel === null || DISPEL_TYPES.has(a.dispel)) &&
    optionalCount(a.level, 1, MAX_AURA_LEVEL) &&
    optionalCount(a.count, 0, MAX_AURA_COUNT) &&
    (a.untimed === undefined ||
      (a.untimed === true && (a.kind === "link" || a.kind === "modifier"))) &&
    // A buff is Magic or None (ADR 0105).
    (a.debuff || !a.dispel || a.dispel === "Magic" || a.dispel === "None")
  );
}

/** A unit's auras from the engine, or a thrown error naming what is wrong. */
export function validateAuras(value: unknown): Aura[] {
  if (!Array.isArray(value) || value.length > MAX_AURAS || !value.every(isValidAura)) {
    throw new Error("Invalid unit auras");
  }
  return value.map((aura) => ({ ...aura }));
}

/** What a unit's shields absorb together (ADR 0103). */
export function absorbTotal(auras: readonly Aura[] | undefined): number {
  return (auras ?? []).reduce(
    (sum, aura) => sum + (aura.kind === "shield" ? (aura.amount ?? 0) : 0),
    0,
  );
}

/** Where a health bar draws its absorb, in percent of the bar: just past
 * the health it covers, or, when health and shields together exceed the
 * pool, against the bar's end over the health (never past the bar). Null
 * with nothing to draw. */
export function absorbSegment(
  health: number,
  maxHealth: number,
  absorb: number,
): { left: number; width: number } | null {
  if (!(maxHealth > 0) || !(absorb > 0)) return null;
  const fill = Math.min(100, Math.max(0, (health / maxHealth) * 100));
  const width = Math.min(100, (absorb / maxHealth) * 100);
  const left = Math.min(fill, 100 - width);
  return { left, width };
}

function severity(aura: Aura): number {
  return aura.control ? CONTROL_PRIORITY.indexOf(aura.control) : CONTROL_PRIORITY.length;
}

/** A unit's auras split into buffs (in the order they landed) and debuffs
 * (crowd control first, most severe first, then the rest as they landed). */
export function buffsAndDebuffs(auras: readonly Aura[] | undefined): {
  buffs: Aura[];
  debuffs: Aura[];
} {
  const list = auras ?? [];
  const debuffs = list
    .map((aura, index) => ({ aura, index }))
    .filter(({ aura }) => aura.debuff)
    .sort((a, b) => severity(a.aura) - severity(b.aura) || a.index - b.index)
    .map(({ aura }) => aura);
  return { buffs: list.filter((aura) => !aura.debuff), debuffs };
}

/** What one spell of one caster leaves on a unit, shown as one icon: the
 * part whose time it shows, and the spell's other parts. */
export type AuraGroup = { key: string; aura: Aura; also: Aura[] };

/** Whether `a` leads `b` in their icon: the more severe crowd control, then
 * what lasts until broken, then the one with the longest left. */
function leads(a: Aura, b: Aura): boolean {
  if (severity(a) !== severity(b)) return severity(a) < severity(b);
  if (!!a.untimed !== !!b.untimed) return !!a.untimed;
  return a.remainingTicks > b.remainingTicks;
}

/** One group a spell and caster, buffs apart from debuffs, each where its
 * first aura stood: a spell that does three things is one icon, never the
 * same icon three times. */
export function auraGroups(auras: readonly Aura[]): AuraGroup[] {
  const groups = new Map<string, AuraGroup>();
  for (const aura of auras) {
    const key = `${aura.spell}:${aura.caster ?? "-"}:${aura.debuff ? "debuff" : "buff"}`;
    const group = groups.get(key);
    if (!group) groups.set(key, { key, aura, also: [] });
    else if (leads(aura, group.aura)) {
      group.also.unshift(group.aura);
      group.aura = aura;
    } else group.also.push(aura);
  }
  return [...groups.values()];
}

/** The stage and count a spell's icon shows: its leading part's, else the
 * first of its other parts that has them. */
export function auraStage(
  aura: Aura,
  also: readonly Aura[] = [],
): { level?: number; count?: number } {
  const parts = [aura, ...also];
  return {
    level: parts.find((part) => part.level !== undefined)?.level,
    count: parts.find((part) => part.count !== undefined)?.count,
  };
}

/** The number in an icon's corner: what it has gathered, else its stage;
 * none for an empty count. */
export function stageNumber({ level, count }: { level?: number; count?: number }): number | null {
  if (count !== undefined) return count > 0 ? count : null;
  return level ?? null;
}

/** How near its end casting a spell again renews its auras, seconds: the
 * spells whose data gives `renew` (ADR 0231). */
const RENEW_SECONDS: ReadonlyMap<string, number> = new Map(
  SPELL_ROWS.flatMap((row) => (row.renew ? [[row.id, row.renew.withinMs / 1000] as const] : [])),
);
/** What a renewal extends; never the crowd control of the same spell. */
const RENEWED_KINDS: ReadonlySet<Aura["kind"]> = new Set([
  "damageOverTime",
  "healOverTime",
  "movement",
  "modifier",
]);

/** Whether casting an aura's spell again now would renew it. */
export function inRenewWindow(
  aura: Pick<Aura, "spell" | "kind" | "remainingTicks" | "untimed">,
  tickRate = 30,
): boolean {
  const within = RENEW_SECONDS.get(aura.spell);
  return (
    within !== undefined &&
    !aura.untimed &&
    RENEWED_KINDS.has(aura.kind) &&
    auraSeconds(aura, tickRate) <= within
  );
}

/** Every stance: the spells that take one, and the ones named for the stance
 * without it. */
const STANCES: ReadonlySet<string> = new Set(
  SPELL_ROWS.flatMap((row) =>
    leaves(row.effects).flatMap((effect) =>
      effect.type === "Stance" ? [row.id, ...(effect.rest ? [effect.rest] : [])] : [],
    ),
  ),
);

/** The stance a unit is in, or null: dead, or of a class without any. */
export function stanceOf(auras: readonly Aura[] | undefined): Aura["spell"] | null {
  return auras?.find((aura) => STANCES.has(aura.spell))?.spell ?? null;
}

/** Most icons over a nameplate. */
export const MAX_PLATE_AURAS = 4;

/** The spells that leave less healing received on their target. */
const HEALING_REDUCTIONS: ReadonlySet<string> = new Set(
  SPELL_ROWS.filter((row) =>
    leaves(row.effects).some((effect) => effect.type === "HealingTaken" && effect.percent < 0),
  ).map((row) => row.id),
);

/** How early an own effect stands over a nameplate: crowd control, then
 * damage over time and less healing received (an ally's healing over time),
 * then the rest. */
function plateRank({ aura, also }: AuraGroup): number {
  const parts = [aura, ...also];
  if (aura.control) return severity(aura);
  const kept = parts.some(
    (part) =>
      part.kind === "damageOverTime" ||
      part.kind === "healOverTime" ||
      (part.kind === "modifier" && part.debuff && HEALING_REDUCTIONS.has(part.spell)),
  );
  return CONTROL_PRIORITY.length + (kept ? 0 : 1);
}

const NO_GROUPS: readonly AuraGroup[] = [];

/** What the player's own effects show over a unit's nameplate, one icon a
 * spell: debuffs on an enemy, buffs on an ally, the most useful first and
 * otherwise as they landed, so icons keep their places as time runs. */
export function plateAuras(
  auras: readonly Aura[] | undefined,
  friendly: boolean,
): readonly AuraGroup[] {
  const own = auras?.filter((aura) => aura.caster === "Player" && aura.debuff !== friendly);
  if (!own?.length) return NO_GROUPS;
  return auraGroups(own)
    .map((group, index) => ({ group, index, rank: plateRank(group) }))
    .sort((a, b) => a.rank - b.rank || a.index - b.index)
    .slice(0, MAX_PLATE_AURAS)
    .map(({ group }) => group);
}

/** The crowd control to highlight on a unit's portrait and in the alert:
 * the most severe, and of those the one with the longest left. */
export function priorityControl(auras: readonly Aura[] | undefined): Aura | null {
  let best: Aura | null = null;
  for (const aura of auras ?? []) {
    if (!aura.control) continue;
    if (
      !best ||
      severity(aura) < severity(best) ||
      (severity(aura) === severity(best) && aura.remainingTicks > best.remainingTicks)
    ) {
      best = aura;
    }
  }
  return best;
}

/** Seconds an aura still lasts: the current tick and the ticks after it. */
export function auraSeconds(aura: Pick<Aura, "remainingTicks">, tickRate = 30): number {
  return (aura.remainingTicks + 1) / (tickRate > 0 ? tickRate : 30);
}

/** Time left as an aura icon writes it: minutes from a minute up, whole
 * seconds (rounded up) from 3 s, tenths below. */
export function formatAuraTime(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds <= 0) return "0";
  if (seconds >= 60) return `${Math.ceil(seconds / 60)}m`;
  if (seconds >= 3) return `${Math.ceil(seconds)}`;
  return (Math.ceil(seconds * 10) / 10).toFixed(1);
}

/** How much of an aura is left, `1` just landed to `0` expiring, for a sweep. */
export function auraFraction(aura: Pick<Aura, "remainingTicks" | "durationTicks">): number {
  if (aura.durationTicks <= 0) return 0;
  return Math.min(1, Math.max(0, (aura.remainingTicks + 1) / (aura.durationTicks + 1)));
}

/** How much of an aura is spent, in percent, for its icon's shade: in steps
 * of 2, under a pixel or so on an icon, so the shade is drawn again a few
 * times a second at most and needs nothing to smooth it (ADR 0204). */
export function auraSpent(
  aura: Pick<Aura, "remainingTicks" | "durationTicks" | "untimed">,
): number {
  if (aura.untimed) return 0;
  return Math.round((1 - auraFraction(aura)) * 50) * 2;
}

/** A stable key for an aura in a list (one caster's spell is one aura). */
export function auraKey(aura: Pick<Aura, "spell" | "caster" | "kind">): string {
  return `${aura.spell}:${aura.caster ?? "-"}:${aura.kind}`;
}

/** Whether `b` holds other auras than `a`, one was refreshed (its time
 * went up), a shield holds another amount (ADR 0103) or one's stage or
 * count changed; time running down alone is no difference. */
export function aurasDiffer(a: readonly Aura[] | undefined, b: readonly Aura[] | undefined) {
  const left = a ?? [];
  const right = b ?? [];
  return (
    left.length !== right.length ||
    left.some(
      (aura, index) =>
        auraKey(aura) !== auraKey(right[index]) ||
        right[index].remainingTicks > aura.remainingTicks ||
        (right[index].amount ?? 0) !== (aura.amount ?? 0) ||
        right[index].level !== aura.level ||
        right[index].count !== aura.count,
    )
  );
}

/** The crowd control alert on the player's HUD (Settings → Interface →
 * General → Alerts): on or off, and whether every crowd control raises it
 * or only losing control (stun, incapacitate, fear). */
export type ControlAlertPreferences = {
  enabled: boolean;
  scope: "all" | "lossOfControl";
};
export const DEFAULT_CONTROL_ALERT: ControlAlertPreferences = {
  enabled: true,
  scope: "all",
};

/** The crowd control the player's alert shows now, if any. */
export function alertControl(
  auras: readonly Aura[] | undefined,
  prefs: ControlAlertPreferences = DEFAULT_CONTROL_ALERT,
): Aura | null {
  if (!prefs.enabled) return null;
  return priorityControl(
    (auras ?? []).filter(
      (aura) => prefs.scope === "all" || (aura.control !== null && losesControl(aura.control)),
    ),
  );
}

/** Whether `auras` hold a stealth (ADR 0112): its bearer is hidden from
 * enemies beyond its detection radius. */
export function isStealthed(auras: readonly Aura[] | undefined): boolean {
  return !!auras?.some((aura) => aura.kind === "stealth");
}
