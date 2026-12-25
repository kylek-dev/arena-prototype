// Ranked (ADR 0089): what the front door says about an account's ratings
// (`GET /api/ranked` and the queue's `rated` message) and how the interface
// words tiers, placements and rating changes. Pure, so it is unit tested
// without a server.

import type { QueueMode } from "./matchmaking";

export type Tier = "rookie" | "sentinel" | "vanguard" | "apex" | "alpha" | "prime";
const TIERS: readonly Tier[] = ["rookie", "sentinel", "vanguard", "apex", "alpha", "prime"];
const TIER_NAMES: Record<Tier, string> = {
  rookie: "Rookie",
  sentinel: "Sentinel",
  vanguard: "Vanguard",
  apex: "Apex",
  alpha: "Alpha",
  prime: "Prime",
};
/** Placement matches per bracket each season. */
export const PLACEMENTS = 5;

/** An account's standing in one bracket this season. */
export type RankStanding = {
  mode: QueueMode;
  /** Shown points; `null` until placed. */
  points: number | null;
  tier: Tier | null;
  /** 3 (lowest) to 1 below Prime. */
  division: 1 | 2 | 3 | null;
  played: number;
  placementsLeft: number;
  wins: number;
  losses: number;
  draws: number;
};
export type RankedSeason = { name: string; preseason: boolean };
export type RankedStandings = { season: RankedSeason; brackets: RankStanding[] };

const MODES: readonly string[] = ["1v1", "2v2", "3v3"];
const count = (value: unknown): value is number =>
  Number.isInteger(value) && (value as number) >= 0 && (value as number) < 1_000_000;

/** One bracket's standing as the door sends it; `null` when not understood. */
export function parseStanding(raw: unknown): RankStanding | null {
  if (!raw || typeof raw !== "object") return null;
  const v = raw as Record<string, unknown>;
  if (typeof v.mode !== "string" || !MODES.includes(v.mode)) return null;
  const placed = v.points !== null;
  if (placed && !count(v.points)) return null;
  if (placed !== (typeof v.tier === "string" && TIERS.includes(v.tier as Tier))) return null;
  if (!placed && v.tier !== null) return null;
  const division = v.division ?? null;
  if (division !== null && division !== 1 && division !== 2 && division !== 3) return null;
  if (![v.played, v.placements_left, v.wins, v.losses, v.draws].every(count)) return null;
  if ((v.placements_left as number) > PLACEMENTS) return null;
  return {
    mode: v.mode as QueueMode,
    points: placed ? (v.points as number) : null,
    tier: placed ? (v.tier as Tier) : null,
    division: division as RankStanding["division"],
    played: v.played as number,
    placementsLeft: v.placements_left as number,
    wins: v.wins as number,
    losses: v.losses as number,
    draws: v.draws as number,
  };
}

/** Parses `GET /api/ranked`; `null` when it is not understood. */
export function parseRanked(raw: unknown): RankedStandings | null {
  if (!raw || typeof raw !== "object") return null;
  const v = raw as Record<string, unknown>;
  const season = v.season as Record<string, unknown> | null | undefined;
  if (!season || typeof season.name !== "string" || season.name.length > 64) return null;
  if (typeof season.preseason !== "boolean" || !Array.isArray(v.brackets)) return null;
  if (v.brackets.length > MODES.length) return null;
  const brackets = v.brackets.map(parseStanding);
  if (brackets.some((bracket) => bracket === null)) return null;
  return {
    season: { name: season.name, preseason: season.preseason },
    brackets: brackets as RankStanding[],
  };
}

const ROMAN = { 1: "I", 2: "II", 3: "III" } as const;

/** "Vanguard II", "Prime", or `null` before placement. */
export function tierText(standing: Pick<RankStanding, "tier" | "division">) {
  if (!standing.tier) return null;
  const name = TIER_NAMES[standing.tier];
  return standing.division ? `${name} ${ROMAN[standing.division]}` : name;
}

/** A bracket's standing in a few words, for the queue panel. */
export function standingText(standing: RankStanding) {
  const tier = tierText(standing);
  if (tier !== null && standing.points !== null) return `${tier} · ${standing.points}`;
  if (standing.played === 0) return `Unrated · ${PLACEMENTS} placement matches`;
  const done = PLACEMENTS - standing.placementsLeft;
  return `Placements · ${done} of ${PLACEMENTS} played`;
}

/** The standing in bracket `mode`; unrated where nothing is recorded. */
export function standingIn(standings: RankedStandings, mode: QueueMode): RankStanding {
  return (
    standings.brackets.find((bracket) => bracket.mode === mode) ?? {
      mode,
      points: null,
      tier: null,
      division: null,
      played: 0,
      placementsLeft: PLACEMENTS,
      wins: 0,
      losses: 0,
      draws: 0,
    }
  );
}

/** A bracket's matches this season: `9 won · 5 lost`, with any drawn. */
export function recordText(standing: Pick<RankStanding, "wins" | "losses" | "draws">) {
  const drawn = standing.draws ? ` · ${standing.draws} drawn` : "";
  return `${standing.wins} won · ${standing.losses} lost${drawn}`;
}

/** A bracket's standing laid out for the queue panel's bracket rows. */
export type BracketStanding =
  | { kind: "placed"; tier: string; points: number }
  | { kind: "placing"; done: number; total: number };

export function bracketStanding(standing: RankStanding): BracketStanding {
  const tier = tierText(standing);
  if (tier !== null && standing.points !== null)
    return { kind: "placed", tier, points: standing.points };
  return { kind: "placing", done: PLACEMENTS - standing.placementsLeft, total: PLACEMENTS };
}

/** What a ranked match did, for the scoreboard. */
export function ratingChangeText(before: RankStanding, after: RankStanding) {
  const tier = tierText(after);
  if (after.points === null || tier === null) {
    const done = PLACEMENTS - after.placementsLeft;
    return `Placement match ${done} of ${PLACEMENTS} played.`;
  }
  if (before.points === null) return `Placed in ${tier} with ${after.points} points.`;
  const change = after.points - before.points;
  const sign = change > 0 ? "+" : change < 0 ? "−" : "±";
  const step = rankStep(after) - rankStep(before);
  const moved = step > 0 ? `Up to ${tier}` : step < 0 ? `Down to ${tier}` : tier;
  return `${sign}${Math.abs(change)} points · ${moved} (${after.points}).`;
}

/** Tiers and divisions in one order, lowest first. */
function rankStep(standing: Pick<RankStanding, "tier" | "division">) {
  return TIERS.indexOf(standing.tier ?? "rookie") * 3 + (3 - (standing.division ?? 1));
}
