// The logged-in account's match history (ADR 0087), read from the door
// when the panel opens.

import { parseHistory, type HistoryMatch } from "../domain/match-history";
import { createStore } from "./store";

export type HistoryState = {
  status: "idle" | "loading" | "ready" | "unavailable";
  matches: HistoryMatch[];
};
export const matchHistory = createStore<HistoryState>({ status: "idle", matches: [] });

/** Reads the history; a failed read keeps what is already shown. */
export async function loadHistory() {
  const shown = matchHistory.get();
  if (shown.status === "loading") return;
  matchHistory.set({ ...shown, status: "loading" });
  try {
    const answer = await fetch(new URL("/api/matches/history", window.location.origin), {
      credentials: "same-origin",
      cache: "no-store",
    });
    const matches = answer.ok ? parseHistory(await answer.json()) : null;
    matchHistory.set(
      matches
        ? { status: "ready", matches }
        : { status: shown.matches.length ? "ready" : "unavailable", matches: shown.matches },
    );
  } catch {
    matchHistory.set({
      status: shown.matches.length ? "ready" : "unavailable",
      matches: shown.matches,
    });
  }
}
