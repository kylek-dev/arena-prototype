// Ranked on the page (ADR 0089): whether the Play window queues ranked,
// and the logged-in account's standing in each bracket, read from the door
// when ranked is shown and after each ranked match.

import { parseRanked, type RankedStandings } from "../domain/ranked";
import { createStore } from "./store";

/** The Play window's Ranked/Unranked switch. */
export const rankedChosen = createStore(false);

export type RankedState = {
  status: "idle" | "loading" | "ready" | "unavailable";
  standings: RankedStandings | null;
};
export const ranked = createStore<RankedState>({ status: "idle", standings: null });

/** Reads the standings; a failed read keeps those already shown. */
export async function loadRanked() {
  const shown = ranked.get();
  if (shown.status === "loading") return;
  ranked.set({ ...shown, status: "loading" });
  const keep = (): RankedState => ({
    status: shown.standings ? "ready" : "unavailable",
    standings: shown.standings,
  });
  try {
    const answer = await fetch(new URL("/api/ranked", window.location.origin), {
      credentials: "same-origin",
      cache: "no-store",
    });
    const standings = answer.ok ? parseRanked(await answer.json()) : null;
    ranked.set(standings ? { status: "ready", standings } : keep());
  } catch {
    ranked.set(keep());
  }
}
