import type { Snapshot } from "../../bridge/snapshot";
import type { AbilityId } from "../action-bars/model";
import { SPELLS as GENERATED_SPELLS } from "../../generated/spells.js";
import { cooldownRulesText, fillTooltip, groundTargetText, sidesText } from "./tooltip-template";

/** A painted icon at 1x and 2x for the 64 px slot. Spells without one fall back to `symbol`
 * (the test spells' symbols end in U+FE0E so they draw as text, never colour emoji). */
export type SpellIconImage = { x1: string; x2: string };

/** The prepared icons (`scripts/prepare_icons.py`, ADR 0120), by path; Vite
 * fingerprints the URLs. */
const ICON_FILES = import.meta.glob("../../../../assets/icons/spells/*.webp", {
  eager: true,
  query: "?url",
  import: "default",
}) as Record<string, string>;

/** The painted icon the data names (`icon_id`, the table's `icon`), when
 * both its sizes are prepared; otherwise none, and the spell shows its
 * symbol. */
export function iconImage(
  icon: string | null,
  files: Record<string, string> = ICON_FILES,
): SpellIconImage | undefined {
  if (!icon) return undefined;
  const url = (size: number) =>
    Object.entries(files).find(([path]) => path.endsWith(`/${icon}-${size}.webp`))?.[1];
  const x1 = url(128);
  const x2 = url(256);
  return x1 && x2 ? { x1, x2 } : undefined;
}

export type SpellMeta = {
  id: AbilityId;
  name: string;
  symbol: string;
  icon?: SpellIconImage;
  description: string;
  friendly?: boolean;
};

/** How a spell reads without a painted icon, and its tooltip template,
 * whose `{placeholders}` are filled from the combat data (`fillTooltip`).
 * Names, targets, icons (ADR 0120) and every number come from the
 * generated spell table (ADR 0093); templates move into the data with
 * slice 2.2. A spell without an entry shows `FALLBACK_SYMBOL` and no text. */
type SpellArt = { symbol: string; tooltip: string };

/** Shown for a spell without its own symbol or icon. */
export const FALLBACK_SYMBOL = "✧\uFE0E";

export const SPELL_ART: Partial<Record<AbilityId, SpellArt>> = {
  pulse: {
    symbol: "ϟ",
    tooltip:
      "Release a focused burst at your selected opponent. Instant, usable while moving, requires range and line of sight.",
  },
  rift_bolt: {
    symbol: "✦",
    tooltip:
      "Channel a heavy arcane bolt at your selected opponent. Stand still while casting; moving cancels the cast.",
  },
  quell: {
    symbol: "⊘",
    tooltip:
      "Off-GCD interrupt against a casting opponent. Cancels their cast and locks out that spell's school for {lockout}.",
  },
  mend: {
    symbol: "✚",
    tooltip:
      "Channel a restorative heal on your friendly target, or yourself when no ally is targeted. Stand still while casting.",
  },
  // Shared by every playable class (ADR 0104). Proposed text and symbol,
  // pending human review (docs/UI-REVIEW.md).
  break_free: {
    symbol: "⛓\uFE0E",
    tooltip:
      "Break out of a stun, incapacitate or fear. Instant, off the global cooldown, usable while controlled; roots, slows and silences stay. {cooldown} cooldown.",
  },
  haft_strike: {
    symbol: "⚔\uFE0E",
    tooltip:
      "Test spell · weapon blow. Strike an opponent within {range} for {damage} Physical damage. Instant. A disarm stops it; a silence does not.",
  },
  blight: {
    symbol: "☣\uFE0E",
    tooltip:
      "Test spell · damage over time (debuff). Poison an opponent for {total} damage over {duration}, {per_tick} {each}. Instant.",
  },
  wellspring: {
    symbol: "❀\uFE0E",
    tooltip:
      "Test spell · healing over time (buff). Heal your friendly target, or yourself, for {total} over {duration}, {per_tick} {each}. Instant.",
  },
  hobble: {
    symbol: "⇊\uFE0E",
    tooltip:
      "Test spell · movement (debuff). Slow an opponent's movement by {percent} for {duration}. Instant.",
  },
  quicken: {
    symbol: "⇈\uFE0E",
    tooltip:
      "Test spell · movement (buff). Quicken your own movement by {percent} for {duration}. Instant.",
  },
  fervor: {
    symbol: "✪\uFE0E",
    tooltip:
      "Test spell · modifier (buff). Raise the damage you deal by {percent} for {duration}. Instant.",
  },
  mark_of_ruin: {
    symbol: "◎\uFE0E",
    tooltip:
      "Test spell · modifier (debuff). An opponent takes {percent} more damage for {duration}. Instant.",
  },
  bulwark: {
    symbol: "▣\uFE0E",
    tooltip:
      "Test spell · modifier (buff). Your friendly target, or you, take {percent} less damage for {duration}. Instant.",
  },
  clout: {
    symbol: "✹\uFE0E",
    tooltip:
      "Test spell · stun (debuff). Stun an opponent within {range} for {duration}: no moving, turning, jumping or casting; {breaks}. Instant.",
  },
  slumber: {
    symbol: "☾\uFE0E",
    tooltip:
      "Test spell · incapacitate (debuff). Put an opponent to sleep for {duration}; {breaks}. {cast} cast.",
  },
  dread: {
    symbol: "☠\uFE0E",
    tooltip:
      "Test spell · fear (debuff). An opponent flees from you for {duration}, unable to act; {breaks}. {cast} cast.",
  },
  hush: {
    symbol: "∅\uFE0E",
    tooltip:
      "Test spell · silence (debuff). An opponent cannot cast spells for {duration}; weapon blows still work. Instant.",
  },
  thornbind: {
    symbol: "♣\uFE0E",
    tooltip:
      "Test spell · root (debuff). Root an opponent in place for {duration}. They can still turn and cast; {breaks}. Instant.",
  },
  wrench: {
    symbol: "⚒\uFE0E",
    tooltip:
      "Test spell · disarm (debuff). Disarm an opponent within {range} for {duration}: no weapon blows. Instant.",
  },
  test_ground_blast: {
    symbol: "✺\uFE0E",
    tooltip:
      "Test spell · ground area. Blast the ground up to {range} away: up to 3 opponents within {radius} of the point take {damage} Shadow damage. Instant.",
  },
  test_ground_mend: {
    symbol: "❉\uFE0E",
    tooltip:
      "Test spell · ground area. Heal up to 3 allies within {radius} of a point up to {range} away for {heal}. {cast} cast; stand still.",
  },
  test_ground_snare: {
    symbol: "⌗\uFE0E",
    tooltip:
      "Test spell · ground area. Slow opponents you have branded within {radius} of a point up to {range} away by {percent} for {duration}. Instant.",
  },
};

/** Every spell of the generated table with its look and filled-in tooltip.
 * A ground spell's tooltip opens with how it is aimed and its radius, from
 * the data (ADR 0101); charges and cooldown rules close it (ADR 0114). */
export const SPELLS: Record<AbilityId, SpellMeta> = Object.fromEntries(
  GENERATED_SPELLS.map((spell) => {
    const art = SPELL_ART[spell.id];
    // How it is aimed: at the ground, or at either side (ADR 0101, 0106).
    const ground = groundTargetText(spell) ?? sidesText(spell);
    const text = art ? fillTooltip(art.tooltip, spell) : "";
    const opened = ground ? (text ? `${ground}. ${text}` : `${ground}.`) : text;
    const rules = cooldownRulesText(spell);
    const meta: SpellMeta = {
      id: spell.id,
      name: spell.name,
      symbol: art?.symbol ?? FALLBACK_SYMBOL,
      description: rules ? (opened ? `${opened} ${rules}` : rules) : opened,
    };
    const icon = iconImage(spell.icon);
    if (icon) meta.icon = icon;
    if (spell.target !== "Enemy") meta.friendly = true;
    return [spell.id, meta];
  }),
) as Record<AbilityId, SpellMeta>;

export const PULSE = SPELLS.pulse;

export function isEngineReady(state: Snapshot | null): state is Snapshot {
  return (
    !!state &&
    state.frames > 10 &&
    ["ready", "failed", "placeholder"].includes(state.character.status)
  );
}

/** A spell's school from the data (ADR 0107), "None" for a schoolless one. */
export function spellSchool(ability: AbilityId): string {
  return GENERATED_SPELLS.find((spell) => spell.id === ability)?.school ?? "None";
}

/** Seconds left on the lock of `ability`'s school that stops it (ADR 0107). */
export function spellLockout(state: Snapshot | null, ability: AbilityId): number {
  return state?.spells?.[ability]?.lockout ?? 0;
}

export function spellCooldown(state: Snapshot | null, ability: AbilityId = "pulse"): number {
  if (!state) return 0;
  const spec = state.spells?.[ability];
  if (spec) return spec.cooldown;
  return ability === "pulse" ? state.cooldown : 0;
}

export function spellMaxCooldown(state: Snapshot | null, ability: AbilityId = "pulse"): number {
  if (!state) return 1;
  const spec = state.spells?.[ability];
  if (spec) return Math.max(spec.maxCooldown, spec.cooldown, 0.1);
  return state.pulse.cooldown;
}

export function availability(state: Snapshot | null, ability: AbilityId = "pulse"): string {
  if (!isEngineReady(state)) return "Loading arena";
  if (state.won) return "Round complete";
  const spec = state.spells?.[ability];
  if (spec) {
    // Its school locked by an interrupt (ADR 0107): which, and how long.
    if (spec.lockout > 0) {
      return `${spellSchool(ability)} locked out · ${spec.lockout.toFixed(1)} s`;
    }
    if (spec.cooldown > 0) return `Recharging · ${spec.cooldown.toFixed(1)} s`;
    return spec.status;
  }
  if (!state.selected) return SPELLS[ability].friendly ? "Ready" : "Select a target";
  if (state.selectedPlayer && !SPELLS[ability].friendly) return "Invalid target";
  const cd = spellCooldown(state, ability);
  if (cd > 0) return `Recharging · ${cd.toFixed(1)} s`;
  return state.attackStatus;
}

export function canActivate(state: Snapshot | null, ability: AbilityId = "pulse") {
  return availability(state, ability) === "Ready";
}

/** How far behind the server the HUD's timers may be (snapshot age and
 * interpolation), so presses near the window's edge still reach it. */
export const CAST_BUFFER_SLACK_MS = 500;

/** Whether a press the HUD cannot cast now should still go to the server for
 * its cast buffer (ADR 0058): the buffer is on, and the player's cast, the
 * GCD or the spell's own cooldown is running and looks close enough to its
 * end. The server judges the window against its own, newer timers and
 * validates the spell when it fires. */
export function canBuffer(state: Snapshot | null, ability: AbilityId, bufferMs: number) {
  if (bufferMs <= 0 || !isEngineReady(state) || state.won) return false;
  const tps = state.tickRate ?? 30;
  const waitSeconds = Math.max(
    (state.player.cast?.remainingTicks ?? 0) / tps,
    (state.player.gcdRemaining ?? 0) / tps,
    spellCooldown(state, ability),
  );
  return waitSeconds > 0 && waitSeconds * 1000 <= bufferMs + CAST_BUFFER_SLACK_MS;
}

export function actionTint(
  state: Snapshot | null,
  ability: AbilityId = "pulse",
): "target" | "unavailable" | undefined {
  if (!isEngineReady(state)) return "unavailable";
  const meta = SPELLS[ability];
  const spec = state.spells?.[ability];
  if (!meta.friendly && !state.selected) return undefined;
  if (!meta.friendly && state.selectedPlayer) return "target";
  const status = spec?.status ?? state.attackStatus;
  if (
    state.won ||
    (!meta.friendly &&
      ((state.roster?.find((unit) => unit.actor === state.selectedActor) ?? state.target).health ===
        0 ||
        state.distance > (spec?.range ?? state.range))) ||
    ["Invalid target", "Out of range", "Too close", "Line of sight blocked"].includes(status)
  )
    return "target";
  return canActivate(state, ability) ? undefined : "unavailable";
}
