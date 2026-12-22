// Match history (ADR 0087): what the front door's `/api/matches/history`
// answers and how the interface words it. Pure, so it is unit tested
// without a server.

import { isHandle } from "./handles";

export type Standing = "won" | "lost" | "draw";
export type MatchKind = "queue" | "challenge" | "custom";
export type MatchMode = "1v1" | "2v2" | "3v3";
export type Outcome = "team_a" | "team_b" | "draw" | "time_limit";

export type HistoryPlayer = {
  /** `null` when the door kept no handle for the seat. */
  handle: string | null;
  team: number;
  me: boolean;
  standing: Standing;
  /** Never joined, or gone before the end. */
  left: boolean;
  damageDone: number;
  damageTaken: number;
  healingDone: number;
  healingReceived: number;
  killingBlows: number;
};

export type HistoryMatch = {
  id: string;
  kind: MatchKind;
  mode: MatchMode;
  outcome: Outcome;
  /** This account's result, and its team. */
  standing: Standing;
  team: number;
  seconds: number;
  /** Unix seconds. */
  ended: number;
  /** From a ranked queue (ADR 0089). */
  ranked: boolean;
  /** What it did to this account's shown points, when it rated it. */
  rating: RatingChange | null;
  players: HistoryPlayer[];
};

export type RatingChange = {
  /** Shown points before and after; 0 while placing. */
  before: number;
  after: number;
  /** Ranked matches played in the bracket this season, this one included. */
  played: number;
  placed: boolean;
};

const STANDINGS = new Set<Standing>(["won", "lost", "draw"]);
const KINDS = new Set<MatchKind>(["queue", "challenge", "custom"]);
const MODES = new Set<MatchMode>(["1v1", "2v2", "3v3"]);
const OUTCOMES = new Set<Outcome>(["team_a", "team_b", "draw", "time_limit"]);
/** The door returns at most 50 matches of at most 6 players. */
const MAX_MATCHES = 50;
const MAX_PLAYERS = 6;

const count = (value: unknown): value is number =>
  typeof value === "number" && Number.isInteger(value) && value >= 0;

function parsePlayer(raw: unknown): HistoryPlayer | null {
  if (!raw || typeof raw !== "object") return null;
  const p = raw as Record<string, unknown>;
  if (p.handle !== null && !isHandle(p.handle)) return null;
  if (!(p.team === 0 || p.team === 1)) return null;
  if (typeof p.me !== "boolean" || typeof p.left !== "boolean") return null;
  if (!STANDINGS.has(p.standing as Standing)) return null;
  const numbers = [
    p.damage_done,
    p.damage_taken,
    p.healing_done,
    p.healing_received,
    p.killing_blows,
  ];
  if (!numbers.every(count)) return null;
  return {
    handle: p.handle as string | null,
    team: p.team,
    me: p.me,
    standing: p.standing as Standing,
    left: p.left,
    damageDone: p.damage_done as number,
    damageTaken: p.damage_taken as number,
    healingDone: p.healing_done as number,
    healingReceived: p.healing_received as number,
    killingBlows: p.killing_blows as number,
  };
}

/** Parses `GET /api/matches/history`; `null` when it is not understood. */
export function parseHistory(raw: unknown): HistoryMatch[] | null {
  if (!raw || typeof raw !== "object") return null;
  const list = (raw as Record<string, unknown>).matches;
  if (!Array.isArray(list) || list.length > MAX_MATCHES) return null;
  const matches: HistoryMatch[] = [];
  for (const entry of list) {
    if (!entry || typeof entry !== "object") return null;
    const m = entry as Record<string, unknown>;
    if (typeof m.id !== "string" || !/^[0-9a-f]{16}$/.test(m.id)) return null;
    if (!KINDS.has(m.kind as MatchKind) || !MODES.has(m.mode as MatchMode)) return null;
    if (!OUTCOMES.has(m.outcome as Outcome) || !STANDINGS.has(m.standing as Standing)) return null;
    if (!(m.team === 0 || m.team === 1) || !count(m.seconds) || !count(m.ended)) return null;
    if (!Array.isArray(m.players) || m.players.length > MAX_PLAYERS) return null;
    const players = m.players.map(parsePlayer);
    if (players.some((p) => p === null)) return null;
    const ranked = m.ranked ?? false;
    if (typeof ranked !== "boolean") return null;
    const rating = parseRating(m.rating ?? null);
    if (rating === undefined) return null;
    matches.push({
      id: m.id,
      kind: m.kind as MatchKind,
      mode: m.mode as MatchMode,
      outcome: m.outcome as Outcome,
      standing: m.standing as Standing,
      team: m.team,
      seconds: m.seconds,
      ended: m.ended,
      ranked,
      rating,
      players: players as HistoryPlayer[],
    });
  }
  return matches;
}

/** A rating change; `null` for none, `undefined` when not understood. */
function parseRating(raw: unknown): RatingChange | null | undefined {
  if (raw === null) return null;
  if (!raw || typeof raw !== "object") return undefined;
  const r = raw as Record<string, unknown>;
  if (![r.before, r.after, r.played].every(count) || typeof r.placed !== "boolean")
    return undefined;
  return {
    before: r.before as number,
    after: r.after as number,
    played: r.played as number,
    placed: r.placed,
  };
}

/** A ranked match's rating change in a few words: "+18", "−20", or the
 * placement it was. */
export function ratingText(rating: RatingChange) {
  if (!rating.placed) return `Placement ${rating.played} of 5`;
  if (rating.played === 5) return `Placed: ${rating.after}`;
  const change = rating.after - rating.before;
  return change > 0 ? `+${change}` : change < 0 ? `−${-change}` : "±0";
}

/** "Victory", "Defeat" or "Draw". */
export function standingText(standing: Standing) {
  return { won: "Victory", lost: "Defeat", draw: "Draw" }[standing];
}

/** How the match was made, as a label beside its size. */
export function kindText(kind: MatchKind) {
  return { queue: "Queue", challenge: "Challenge", custom: "Custom" }[kind];
}

/** `m:ss` for a match's length. */
export function durationText(seconds: number) {
  const minutes = Math.floor(seconds / 60);
  return `${minutes}:${String(seconds % 60).padStart(2, "0")}`;
}

/** When the match ended, relative for the last week, else the date. */
export function endedText(ended: number, now: number, locale?: string) {
  const ago = Math.max(0, now - ended);
  if (ago < 60) return "Just now";
  if (ago < 3600) {
    const minutes = Math.floor(ago / 60);
    return `${minutes} minute${minutes === 1 ? "" : "s"} ago`;
  }
  if (ago < 86_400) {
    const hours = Math.floor(ago / 3600);
    return `${hours} hour${hours === 1 ? "" : "s"} ago`;
  }
  if (ago < 7 * 86_400) {
    const days = Math.floor(ago / 86_400);
    return `${days} day${days === 1 ? "" : "s"} ago`;
  }
  return new Date(ended * 1000).toLocaleDateString(locale, {
    year: "numeric",
    month: "short",
    day: "numeric",
  });
}

/** The match's sides: this account's team first. */
export function sides(match: HistoryMatch) {
  const byTeam = (team: number) => match.players.filter((p) => p.team === team);
  return { mine: byTeam(match.team), theirs: byTeam(1 - match.team) };
}

/** Wins, losses and draws over the matches shown. */
export function record(matches: HistoryMatch[]) {
  const tally = { won: 0, lost: 0, draw: 0 };
  for (const match of matches) tally[match.standing] += 1;
  return tally;
}
