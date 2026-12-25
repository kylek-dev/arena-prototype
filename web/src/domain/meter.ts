// The admin panel's damage and healing meter (ADR 0194): totals from the
// combat log's events, added as they come so nothing is lost to the log's
// own limit.
import { eventSpellName, type LogEvent } from "./combat-log";

export type MeterKind = "damage" | "healing";
export type MeterRow = { name: string; amount: number; hits: number; crits: number };
type Tally = { first: number; last: number; rows: Record<string, MeterRow> };
export type Meter = {
  /** The latest event counted. */
  seen: number;
  /** By unit and kind (`0:damage`). */
  tallies: Record<string, Tally>;
};

export const EMPTY_METER: Meter = { seen: 0, tallies: {} };

/** An empty meter that starts after `events`. */
export function startMeter(events: readonly LogEvent[]): Meter {
  return { seen: events.at(-1)?.id ?? 0, tallies: {} };
}

/** `meter` with those of `events` it has not counted: a blow's damage
 * includes what a shield took. */
export function count(meter: Meter, events: readonly LogEvent[]): Meter {
  const fresh = events.filter((event) => event.id > meter.seen);
  if (!fresh.length) return meter;
  const tallies = { ...meter.tallies };
  for (const event of fresh) {
    if (event.kind !== "hit" && event.kind !== "heal" && event.kind !== "absorb") continue;
    const key = `${event.actor}:${event.kind === "heal" ? "healing" : "damage"}`;
    const tally = tallies[key] ?? { first: event.tick, last: event.tick, rows: {} };
    const name = eventSpellName(event);
    const row = tally.rows[name] ?? { name, amount: 0, hits: 0, crits: 0 };
    tallies[key] = {
      first: Math.min(tally.first, event.tick),
      last: Math.max(tally.last, event.tick),
      rows: {
        ...tally.rows,
        [name]: {
          name,
          amount: row.amount + event.amount,
          hits: row.hits + (event.kind === "absorb" ? 0 : 1),
          crits: row.crits + (event.kind !== "absorb" && event.critical ? 1 : 0),
        },
      },
    };
  }
  return { seen: fresh[fresh.length - 1].id, tallies };
}

/** One unit's total, its rate over the time from its first to its last
 * event (a second at least), and its spells, heaviest first. */
export function reading(meter: Meter, actor: number, kind: MeterKind, tickRate = 30) {
  const tally = meter.tallies[`${actor}:${kind}`];
  if (!tally) return { total: 0, seconds: 0, perSecond: 0, rows: [] as MeterRow[] };
  const rows = Object.values(tally.rows).sort((a, b) => b.amount - a.amount);
  const total = rows.reduce((sum, row) => sum + row.amount, 0);
  const seconds = Math.max(1, (tally.last - tally.first) / tickRate);
  return { total, seconds, perSecond: total / seconds, rows };
}
