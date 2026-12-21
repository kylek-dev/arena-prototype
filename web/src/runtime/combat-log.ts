// The combat log's page state (ADR 0123): the events the engine feeds in,
// kept in a bounded ring with their lines, the panel's settings, and the
// death recap shown. Only the player opens the log or a recap (its key,
// the scoreboard's deaths): nothing pops up when they fall or a match ends.
import type { Snapshot } from "../bridge/snapshot";
import {
  appendLog,
  DEFAULT_FILTER,
  type DeathRecap,
  deathRecap,
  deathsIn,
  EMPTY_LOG,
  type LogCategory,
  type LogFilter,
  type LogScope,
  type LogState,
  type LogUnits,
} from "../domain/combat-log";
import { createStore } from "../state/store";

/** The panel's height presets, shortest first. */
export const LOG_HEIGHTS = ["short", "medium", "tall"] as const;
export type LogHeight = (typeof LOG_HEIGHTS)[number];
export type LogPanel = { open: boolean; height: LogHeight; filter: LogFilter };

export const combatLog = createStore<LogState>(EMPTY_LOG);
export const combatLogPanel = createStore<LogPanel>({
  open: false,
  height: "medium",
  filter: DEFAULT_FILTER,
});
/** The death recap shown: its death's event id; null when closed. */
export const recapShown = createStore<number | null>(null);
/** The recap shown, worked out once as it opens (a death's window is
 * already whole when it arrives). */
export const shownRecap = createStore<DeathRecap | null>(null);
/** The names the log has seen, by engine actor: a unit that left or fell
 * keeps its name in later lines. */
export const logNames = createStore<ReadonlyMap<number, string>>(new Map());

let seen = new Set<number>();
let lastTick = Number.NEGATIVE_INFINITY;
let lastSession: string | null = null;
let lastRate = 30;
let lastPlayer: number | null = 0;

/** Who the log names in `snapshot`: every player in its roster, every
 * summon with its owner ("Wolf (Riven)"), and the reader as actor 0 (none
 * for a spectator). Without a roster, the player and the unit it has
 * selected. */
export function logUnits(
  snapshot: Pick<
    Snapshot,
    "roster" | "summons" | "spectating" | "player" | "target" | "selected" | "selectedActor"
  >,
  known: ReadonlyMap<number, string> = new Map(),
): LogUnits {
  const names = new Map(known);
  if (snapshot.roster) for (const unit of snapshot.roster) names.set(unit.actor, unit.name);
  else {
    names.set(0, snapshot.player.name);
    if (snapshot.selected && typeof snapshot.selectedActor === "number")
      names.set(snapshot.selectedActor, snapshot.target.name);
  }
  for (const unit of snapshot.summons ?? []) {
    const owner = names.get(unit.owner);
    names.set(unit.actor, owner ? `${unit.name} (${owner})` : unit.name);
  }
  return { names, player: snapshot.spectating ? null : 0 };
}

/** What a log belongs to: a new one (practice, a match, a hub world, a
 * spectated match) starts empty. */
function sessionOf(next: Snapshot) {
  return `${Boolean(next.networked)}:${Boolean(next.hub)}:${Boolean(next.spectating)}:${next.teamSize ?? 1}`;
}

/** Adds the feed's new entries to the log. A new session, or a round or
 * match starting over (the tick going back), clears it first. The
 * player's own death no longer opens its recap: it popped up at the end
 * of every lost match (2v2 playtest, 2026-12-21). */
export function observeCombatLog(next: Snapshot) {
  const session = sessionOf(next);
  if (next.tick < lastTick || (lastSession !== null && session !== lastSession)) resetLog();
  lastSession = session;
  lastTick = next.tick;
  const feed = next.combatLog ?? [];
  const fresh = feed.filter((event) => !seen.has(event.id));
  seen = new Set(feed.map((event) => event.id));
  const units = logUnits(next, logNames.get());
  if (
    units.names.size !== logNames.get().size ||
    [...units.names].some(([a, n]) => logNames.get().get(a) !== n)
  )
    logNames.set(units.names);
  lastRate = next.tickRate ?? 30;
  lastPlayer = units.player;
  if (!fresh.length) return;
  combatLog.set(appendLog(combatLog.get(), fresh, units, lastRate));
}

/** Shows the recap of the death with event id `deathId` (none if the log
 * no longer holds it), or closes it with `null`. */
function showRecap(deathId: number | null) {
  const recap =
    deathId === null
      ? null
      : deathRecap(
          combatLog.get(),
          deathId,
          { names: logNames.get(), player: lastPlayer },
          lastRate,
        );
  shownRecap.set(recap);
  recapShown.set(recap ? deathId : null);
}

function resetLog() {
  combatLog.set(EMPTY_LOG);
  showRecap(null);
  logNames.set(new Map());
}

/** Forget the log (a new session). */
export function clearCombatLog() {
  resetLog();
  seen = new Set();
  lastTick = Number.NEGATIVE_INFINITY;
  lastSession = null;
  lastRate = 30;
  lastPlayer = 0;
}

export function toggleCombatLog() {
  const panel = combatLogPanel.get();
  combatLogPanel.set({ ...panel, open: !panel.open });
}

/** The next height preset, after the tallest the shortest. */
export function cycleLogHeight() {
  const panel = combatLogPanel.get();
  const next = LOG_HEIGHTS[(LOG_HEIGHTS.indexOf(panel.height) + 1) % LOG_HEIGHTS.length];
  combatLogPanel.set({ ...panel, height: next });
}

export function toggleLogCategory(category: Exclude<LogCategory, "deaths">) {
  const panel = combatLogPanel.get();
  const categories = new Set(panel.filter.categories);
  if (categories.has(category)) categories.delete(category);
  else categories.add(category);
  combatLogPanel.set({ ...panel, filter: { ...panel.filter, categories } });
}

export function setLogScope(scope: LogScope) {
  const panel = combatLogPanel.get();
  combatLogPanel.set({ ...panel, filter: { ...panel.filter, scope } });
}

export function openRecap(deathId: number) {
  showRecap(deathId);
}

export function closeRecap() {
  showRecap(null);
}

/** The recap key: closes the recap shown, or reopens the player's latest
 * death's (else the latest death the log holds). */
export function toggleRecap(player: number | null = 0) {
  if (recapShown.get() !== null) {
    showRecap(null);
    return;
  }
  const deaths = deathsIn(combatLog.get());
  const own = deaths.filter((death) => death.actor === player);
  const last = own[own.length - 1] ?? deaths[deaths.length - 1];
  if (last) showRecap(last.id);
}
