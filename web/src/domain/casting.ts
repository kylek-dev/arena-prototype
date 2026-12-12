// Pure casting & resource presentation helpers (ADR 0048).
// No DOM, React, or engine dependencies.

import { SPELLS, type SpellKey, type SpellRow } from "../generated/spells.js";

export type { SpellKey, SpellRow };

/** Every spell in spell index order, generated from the combat data
 * (`web/src/generated/spells.js`, ADR 0093). Cast codes count from 1 in this
 * order (`CAST_CODES` in web/input.js). */
export const SPELL_KEY_LIST: readonly SpellKey[] = SPELLS.map((spell) => spell.id);

export type ActiveCast = {
  spell: SpellKey;
  remainingTicks: number;
  totalTicks: number;
};

const SPELL_ROWS = new Map<SpellKey, SpellRow>(SPELLS.map((spell) => [spell.id, spell]));
const SPELL_KEYS = new Set<SpellKey>(SPELL_KEY_LIST);
/** Spells with a cast time: only these show a cast bar. */
const TIMED_SPELL_KEYS = new Set<SpellKey>(
  SPELLS.filter((spell) => spell.castMs > 0).map((spell) => spell.id),
);

/** A spell's row in the generated table. */
export function spellRow(spell: SpellKey): SpellRow {
  const row = SPELL_ROWS.get(spell);
  if (!row) throw new Error(`Unknown spell ${spell}`);
  return row;
}

export function isValidSpellKey(value: unknown): value is SpellKey {
  return typeof value === "string" && SPELL_KEYS.has(value as SpellKey);
}

export function isValidActiveCast(value: unknown): value is ActiveCast {
  if (!value || typeof value !== "object") return false;
  const c = value as ActiveCast;
  return (
    isValidSpellKey(c.spell) &&
    TIMED_SPELL_KEYS.has(c.spell) &&
    Number.isSafeInteger(c.totalTicks) &&
    c.totalTicks >= 1 &&
    Number.isSafeInteger(c.remainingTicks) &&
    c.remainingTicks >= 1 &&
    c.remainingTicks <= c.totalTicks
  );
}

export function spellLabel(spell: SpellKey): string {
  return spellRow(spell).name;
}

/** Completion ratio in `[0, 1]` for a cast bar (`0` at start, approaching `1` at completion). */
export function castProgress(cast: ActiveCast): number {
  if (cast.totalTicks <= 0) return 0;
  const elapsed = cast.totalTicks - cast.remainingTicks;
  return Math.min(1, Math.max(0, elapsed / cast.totalTicks));
}

/** Resource fill percentage in `[0, 100]` for a unit frame meter. */
export function resourcePercent(resource: number, maxResource: number): number {
  if (!Number.isFinite(resource) || !Number.isFinite(maxResource) || maxResource <= 0) return 0;
  return Math.min(100, Math.max(0, (resource / maxResource) * 100));
}
