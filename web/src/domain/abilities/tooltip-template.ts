// Tooltip text with its numbers filled in from the combat data (ADR 0093):
// templates name values with placeholders, so retuning a spell's data changes
// its tooltip without touching the text. Pure; no DOM or engine.
import { type SpellRow, spellRow } from "../casting";
import { formatAmount } from "../numbers";

const seconds = (ms: number) => {
  const s = ms / 1000;
  return `${s} ${s === 1 ? "second" : "seconds"}`;
};

/** Every placeholder a template may use, and how it reads from the spell. */
const PLACEHOLDERS: Record<string, (spell: SpellRow) => string | undefined> = {
  /** Range in metres, with its unit ("5 m"); from the minimum range with
   * one ("8–25 m", ADR 0106). */
  range: (spell) =>
    spell.minRangeMm > 0
      ? `${spell.minRangeMm / 1000}–${spell.rangeMm / 1000} m`
      : `${spell.rangeMm / 1000} m`,
  /** Cast time in seconds, with its unit ("1.5 s"). */
  cast: (spell) => `${spell.castMs / 1000} s`,
  /** Cooldown ("6 seconds"). */
  cooldown: (spell) => seconds(spell.cooldownMs),
  /** Resource cost. */
  cost: (spell) => formatAmount(spell.cost),
  /** Instant damage. */
  damage: (spell) => sum(spell, (e) => (e.type === "Damage" ? e.amount : undefined)),
  /** Instant healing. */
  heal: (spell) => sum(spell, (e) => (e.type === "Heal" ? e.amount : undefined)),
  /** Damage or healing over time, in all. */
  total: (spell) =>
    sum(spell, (e) =>
      e.type === "DamageOverTime" || e.type === "HealOverTime"
        ? e.amount * Math.floor(e.durationMs / e.tickIntervalMs)
        : undefined,
    ),
  /** Damage or healing per pulse of an over-time effect. */
  per_tick: (spell) =>
    first(spell, (e) =>
      e.type === "DamageOverTime" || e.type === "HealOverTime" ? formatAmount(e.amount) : undefined,
    ),
  /** How often an over-time effect pulses ("each second", "every 2 seconds"). */
  each: (spell) =>
    first(spell, (e) =>
      e.type === "DamageOverTime" || e.type === "HealOverTime"
        ? e.tickIntervalMs === 1000
          ? "each second"
          : `every ${seconds(e.tickIntervalMs)}`
        : undefined,
    ),
  /** How long the first lasting effect lasts ("6 seconds"); with none, a
   * move paced by a duration (ADR 0106), whose fraction of a second is
   * not what a root after it lasts. */
  duration: (spell) =>
    first(spell, (e) =>
      !isMove(e) && "durationMs" in e && e.durationMs !== undefined
        ? seconds(e.durationMs)
        : undefined,
    ) ??
    first(spell, (e) =>
      isMove(e) && "durationMs" in e && e.durationMs !== undefined
        ? seconds(e.durationMs)
        : undefined,
    ),
  /** The first percentage modifier, without its sign ("50%"). */
  percent: (spell) => first(spell, (e) => ("percent" in e ? `${Math.abs(e.percent)}%` : undefined)),
  /** A ground spell's area radius in metres, with its unit ("5 m"). */
  radius: (spell) =>
    spell.groundRadiusMm !== null ? `${spell.groundRadiusMm / 1000} m` : undefined,
  /** When damage breaks the first control, from its data (ADR 0118):
   * "damage does not break it", "any damage breaks it", or "it breaks after
   * 0.5 s once damage reaches 15% of their maximum health". */
  breaks: (spell) =>
    first(spell, (e) => {
      if (e.type !== "ApplyCC") return undefined;
      switch (e.breaks.type) {
        case "Never":
          return "damage does not break it";
        case "AnyDamage":
          return "any damage breaks it";
        case "Threshold":
          return e.breaks.graceMs > 0
            ? `it breaks after ${e.breaks.graceMs / 1000} s once damage reaches ${e.breaks.percent}% of their maximum health`
            : `it breaks once damage reaches ${e.breaks.percent}% of their maximum health`;
      }
    }),
  /** An interrupt's lockout ("2 seconds"). */
  lockout: (spell) =>
    first(spell, (e) => (e.type === "Interrupt" ? seconds(e.lockoutMs) : undefined)),
};

type Effect = SpellRow["effects"][number];

/** A knockback, pull, charge, leap or dash (ADR 0106): timed, not lasting. */
const isMove = (effect: Effect) =>
  ["Knockback", "Pull", "Charge", "Leap", "Dash"].includes(effect.type);

/** How a ground spell is aimed, from the data (ADR 0101): "Ground target,
 * radius 5 m"; undefined for a spell cast at a unit or itself. */
export function groundTargetText(spell: SpellRow): string | undefined {
  return spell.target === "Ground" && spell.groundRadiusMm !== null
    ? `Ground target, radius ${spell.groundRadiusMm / 1000} m`
    : undefined;
}

/** Who a two-sided spell is cast at (ADR 0106): "Enemy or friendly
 * target"; undefined for a spell of one side. */
export function sidesText(spell: SpellRow): string | undefined {
  if (spell.target === "EnemyOrFriendly") return "Enemy or friendly target";
  if (spell.target === "EnemyOrFriendlyNotSelf") return "Enemy or friendly target, not yourself";
  return undefined;
}

/** A spell's charges and cooldown rules from the data (ADR 0114): "2
 * charges. Leaves Test Quickdraw on cooldown for at least 3 s. Its cost
 * comes back if its target dies within 1 s. Ignores its cooldown once at a
 * target under your Test Challenge."; undefined for a spell with none. */
export function cooldownRulesText(spell: SpellRow): string | undefined {
  const parts: string[] = [];
  if (spell.charges !== undefined) parts.push(`${spell.charges} charges`);
  if (spell.sharedCooldown) {
    const names = spell.sharedCooldown.abilities.map((key) => spellRow(key).name).join(", ");
    parts.push(`Leaves ${names} on cooldown for at least ${spell.sharedCooldown.ms / 1000} s`);
  }
  if (spell.refundOnKill) {
    parts.push(
      `Its cost comes back if its target dies within ${spell.refundOnKill.withinMs / 1000} s`,
    );
  }
  if (spell.freeAtAura) {
    parts.push(
      `Ignores its cooldown once at a target under your ${spellRow(spell.freeAtAura).name}`,
    );
  }
  return parts.length ? `${parts.join(". ")}.` : undefined;
}

function first(spell: SpellRow, read: (effect: Effect) => string | undefined) {
  for (const effect of spell.effects) {
    const value = read(effect);
    if (value !== undefined) return value;
  }
  return undefined;
}

function sum(spell: SpellRow, read: (effect: Effect) => number | undefined) {
  const amounts = spell.effects.map(read).filter((n): n is number => n !== undefined);
  return amounts.length ? formatAmount(amounts.reduce((a, b) => a + b, 0)) : undefined;
}

/** `template` with each `{name}` replaced by the spell's value. Throws on an
 * unknown placeholder or one the spell has no value for, so a template that
 * no longer fits its data fails the tests rather than showing a blank. */
export function fillTooltip(template: string, spell: SpellRow): string {
  return template.replace(/\{([a-z_]+)\}/g, (_, name: string) => {
    const read = PLACEHOLDERS[name];
    if (!read) throw new Error(`${spell.id}: unknown tooltip placeholder {${name}}`);
    const value = read(spell);
    if (value === undefined) throw new Error(`${spell.id}: no value for {${name}}`);
    return value;
  });
}
