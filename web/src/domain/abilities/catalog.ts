import type { Snapshot } from "../../bridge/snapshot";
import type { AbilityId } from "../action-bars/model";
import { SPELLS as GENERATED_SPELLS } from "../../generated/spells.js";
import { contextFor, spellDescription } from "./tooltip-template";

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

/** The icons already looked up, by their files: the unit frames and slots
 * ask at every update, and a search through every file was the interface's
 * largest cost in script and garbage (ADR 0204). */
const foundIcons = new WeakMap<Record<string, string>, Map<string, SpellIconImage | undefined>>();

/** The painted icon the data names (`icon_id`, the table's `icon`), when
 * both its sizes are prepared; otherwise none, and the spell shows its
 * symbol. */
export function iconImage(
  icon: string | null,
  files: Record<string, string> = ICON_FILES,
): SpellIconImage | undefined {
  if (!icon) return undefined;
  let found = foundIcons.get(files);
  if (!found) foundIcons.set(files, (found = new Map()));
  if (!found.has(icon)) {
    const url = (size: number) =>
      Object.entries(files).find(([path]) => path.endsWith(`/${icon}-${size}.webp`))?.[1];
    const x1 = url(128);
    const x2 = url(256);
    found.set(icon, x1 && x2 ? { x1, x2 } : undefined);
  }
  return found.get(icon);
}
/** The pictures of an aura's stages, first stage first, from the names the
 * data gives (`levelIcons`, not in the generated table yet). A stage whose
 * picture is not prepared has none, and shows the spell's own icon. */
export function stageIcons(
  row: object,
  files: Record<string, string> = ICON_FILES,
): (SpellIconImage | undefined)[] | undefined {
  const names = (row as { levelIcons?: readonly string[] }).levelIcons;
  return names?.length ? names.map((name) => iconImage(name, files)) : undefined;
}

/** The icon an aura of `spell` shows at `level`. */
export function auraIconAt(
  spell: Pick<SpellMeta, "icon" | "levelIcons">,
  level?: number,
): SpellIconImage | undefined {
  return (level !== undefined && spell.levelIcons?.[level - 1]) || spell.icon;
}

export type SpellMeta = {
  id: AbilityId;
  name: string;
  symbol: string;
  icon?: SpellIconImage;
  /** Its aura's own icon at each stage, where the data names them. */
  levelIcons?: (SpellIconImage | undefined)[];
  description: string;
  friendly?: boolean;
  /** Its bearer may never cancel its buffs (ADR 0146). */
  noCancel?: true;
  /** Pressed again in its own stealth it leaves it (ADR 0146): while the
   * player bears it, its slot shows `icon` (an icon another ability
   * paints), or its own icon marked active when the data names none. */
  toggle?: { icon?: SpellIconImage };
};

/** Shown for a spell without its own symbol or icon. */
export const FALLBACK_SYMBOL = "✧\uFE0E";

/** How a spell reads without a painted icon (ADR 0120): a text symbol.
 * Names, targets, icons, tooltip text (ADR 0121) and every number come
 * from the generated spell table (ADR 0093); a spell without an entry
 * shows `FALLBACK_SYMBOL`. The test spells' symbols end in U+FE0E so they
 * draw as text, never colour emoji. */
export const SPELL_SYMBOLS: Partial<Record<AbilityId, string>> = {
  pulse: "ϟ",
  rift_bolt: "✦",
  quell: "⊘",
  mend: "✚",
  // Shared by every playable class (ADR 0104).
  break_free: "⛓\uFE0E",
  haft_strike: "⚔\uFE0E",
  blight: "☣\uFE0E",
  wellspring: "❀\uFE0E",
  hobble: "⇊\uFE0E",
  quicken: "⇈\uFE0E",
  fervor: "✪\uFE0E",
  mark_of_ruin: "◎\uFE0E",
  bulwark: "▣\uFE0E",
  clout: "✹\uFE0E",
  slumber: "☾\uFE0E",
  dread: "☠\uFE0E",
  hush: "∅\uFE0E",
  thornbind: "♣\uFE0E",
  wrench: "⚒\uFE0E",
  test_ground_blast: "✺\uFE0E",
  test_ground_mend: "❉\uFE0E",
  test_ground_snare: "⌗\uFE0E",
};

/** Every spell of the generated table with its look and its description
 * from the data, read at its own class's pool (ADR 0121): the caster's, as
 * where an aura's tooltip shows another unit's spell. The player's own
 * spell tooltips (`SpellDetails`) fill it again at the player's class's
 * pool. Its template
 * filled in, or a description from its effects, opened by how it is aimed
 * (ADR 0101) and closed by its cooldown rules (ADR 0114). */
export const SPELLS: Record<AbilityId, SpellMeta> = Object.fromEntries(
  GENERATED_SPELLS.map((spell) => {
    const meta: SpellMeta = {
      id: spell.id,
      name: spell.name,
      symbol: SPELL_SYMBOLS[spell.id] ?? FALLBACK_SYMBOL,
      description: spellDescription(spell, contextFor(spell.class)),
    };
    const icon = iconImage(spell.icon);
    if (icon) meta.icon = icon;
    const stages = stageIcons(spell);
    if (stages) meta.levelIcons = stages;
    if (spell.target !== "Enemy") meta.friendly = true;
    if ("noCancel" in spell && spell.noCancel) meta.noCancel = true;
    if ("toggle" in spell && spell.toggle) {
      const toggleIcon = iconImage(spell.toggle.icon);
      meta.toggle = toggleIcon ? { icon: toggleIcon } : {};
    }
    return [spell.id, meta];
  }),
) as Record<AbilityId, SpellMeta>;

export const PULSE = SPELLS.pulse;

const WALL_SPELLS: ReadonlySet<AbilityId> = new Set(
  GENERATED_SPELLS.filter((spell) =>
    spell.effects.some((effect) => effect.type === "RaiseWall"),
  ).map((spell) => spell.id),
);
/** Whether `ability` raises a wall (ADR 0232): the wheel turns it while it
 * is aimed. */
export const raisesWall = (ability: AbilityId) => WALL_SPELLS.has(ability);

export function isEngineReady(state: Snapshot | null): state is Snapshot {
  return (
    !!state &&
    state.frames > 10 &&
    ["ready", "failed", "placeholder"].includes(state.character.status)
  );
}

/** Whether the player bears its own stealth of `ability`, a toggle (ADR
 * 0146): a press of it now leaves that stealth, so its slot shows the
 * "leave" look. Read from the snapshot's auras, as the server sent them. */
export function toggledOn(state: Snapshot | null, ability: AbilityId): boolean {
  if (!SPELLS[ability]?.toggle || !state || state.spectating) return false;
  return (
    state.player.auras?.some(
      (aura) => aura.spell === ability && aura.kind === "stealth" && aura.caster === "Player",
    ) ?? false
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

/** Seconds until a charge of `ability` comes back while another is held
 * (the user's request of 2026-12-21), and one charge's cooldown; null when
 * none is coming back or its cooldown already shows. */
export function spellRecharge(
  state: Snapshot | null,
  ability: AbilityId,
): { remaining: number; duration: number } | null {
  const spec = state?.spells?.[ability];
  if (!spec || spec.recharge === undefined || spec.recharge <= 0 || spec.cooldown > 0) return null;
  return {
    remaining: spec.recharge,
    duration: Math.max(spec.maxRecharge ?? 0, spec.recharge, 0.1),
  };
}

export function spellMaxCooldown(state: Snapshot | null, ability: AbilityId = "pulse"): number {
  if (!state) return 1;
  const spec = state.spells?.[ability];
  if (spec) return Math.max(spec.maxCooldown, spec.cooldown, 0.1);
  return state.pulse.cooldown;
}

/** The status the engine gives a spell the player's kit lacks; the engine
 * publishes its kit only (ADR 0109), so a missing spell reads so. */
export const NOT_IN_KIT = "Not your class's spell";

/** The engine's status for `ability`: its kit entry's, "Not your class's spell"
 * for a spell the published kit lacks, `undefined` from an older engine
 * that publishes no spells. */
export function engineStatus(state: Snapshot, ability: AbilityId): string | undefined {
  if (!state.spells) return undefined;
  return state.spells[ability]?.status ?? NOT_IN_KIT;
}

export function availability(state: Snapshot | null, ability: AbilityId = "pulse"): string {
  if (!isEngineReady(state)) return "Loading";
  if (state.won) return "Round complete";
  const spec = state.spells?.[ability];
  if (state.spells && !spec) return NOT_IN_KIT;
  if (spec) {
    // Its school locked by an interrupt (ADR 0107): which, and how long.
    if (spec.lockout > 0) {
      return `${spellSchool(ability)} locked out · ${spec.lockout.toFixed(1)} s`;
    }
    if (spec.cooldown > 0) return `Cooldown · ${spec.cooldown.toFixed(1)} s`;
    return spec.status;
  }
  if (!state.selected) return SPELLS[ability].friendly ? "Ready" : "Select a target";
  if (state.selectedPlayer && !SPELLS[ability].friendly) return "Invalid target";
  const cd = spellCooldown(state, ability);
  if (cd > 0) return `Cooldown · ${cd.toFixed(1)} s`;
  return state.attackStatus;
}

export function canActivate(state: Snapshot | null, ability: AbilityId = "pulse") {
  return availability(state, ability) === "Ready";
}

/** Whether `ability` may be pressed at a target just picked for it, which
 * the engine has not judged yet: everything the HUD knows apart from the
 * target (the round, the kit, a lockout, its cooldown). The rules check
 * the rest when the cast arrives. */
export function readyButForTarget(state: Snapshot | null, ability: AbilityId) {
  if (!isEngineReady(state) || state.won) return false;
  const spec = state.spells?.[ability];
  if (state.spells && !spec) return false;
  if (!spec) return spellCooldown(state, ability) <= 0;
  return spec.lockout <= 0 && spec.cooldown <= 0;
}

/** Whether only the global cooldown or the player's own cast keeps
 * `ability` from being pressed: it is next in line, so a proc on it must
 * stay in sight (the user's request of 2027-01-01). */
export function onlyWaits(state: Snapshot | null, ability: AbilityId): boolean {
  const spec = state?.spells?.[ability];
  if (!state || !spec || spec.lockout > 0) return false;
  if (spec.cooldown <= 0) return spec.status === "Casting";
  // Its own cooldown, if it has one left, is over no later than the GCD.
  const tick = 1 / (state.tickRate ?? 30);
  return spec.cooldown <= (state.player.gcdRemaining ?? 0) * tick + tick / 2;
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
  const status = engineStatus(state, ability) ?? state.attackStatus;
  if (
    state.won ||
    (!meta.friendly &&
      ((state.roster?.find((unit) => unit.actor === state.selectedActor) ?? state.target).health ===
        0 ||
        state.distance > (spec?.range ?? state.range))) ||
    [
      "Invalid target",
      "Out of range",
      "Too close",
      "Line of sight blocked",
      "You are facing the wrong way",
    ].includes(status)
  )
    return "target";
  return canActivate(state, ability) ? undefined : "unavailable";
}
