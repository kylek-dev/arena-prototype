import { expect, test } from "vitest";
import type { LogEvent } from "../../web/src/domain/combat-log";
import { count, EMPTY_METER, reading, startMeter } from "../../web/src/domain/meter";

const hit = (id: number, tick: number, amount: number, more = {}): LogEvent =>
  ({
    id,
    tick,
    kind: "hit",
    actor: 0,
    target: 2,
    source: "auto",
    spell: null,
    amount,
    ...more,
  }) as LogEvent;

test("a rate runs from the first to the last event, and events count once", () => {
  const events = [hit(1, 30, 600), hit(2, 90, 400, { critical: true })];
  let meter = count(EMPTY_METER, events);
  meter = count(meter, events);
  const read = reading(meter, 0, "damage");
  expect(read).toMatchObject({ total: 1000, seconds: 2, perSecond: 500 });
  expect(read.rows).toEqual([{ name: "Auto attack", amount: 1000, hits: 2, crits: 1 }]);
});

test("what a shield took is damage but not another hit; healing is apart", () => {
  const meter = count(EMPTY_METER, [
    hit(1, 30, 100),
    { ...hit(2, 30, 50), kind: "absorb", shield: null, shieldCaster: 2 } as unknown as LogEvent,
    { ...hit(3, 40, 70), kind: "heal" } as LogEvent,
    hit(4, 30, 900, { actor: 5 }),
  ]);
  expect(reading(meter, 0, "damage").rows[0]).toMatchObject({ amount: 150, hits: 1 });
  expect(reading(meter, 0, "healing").total).toBe(70);
  expect(reading(meter, 5, "damage").total).toBe(900);
});

test("a reset meter starts after what the log already holds", () => {
  const before = [hit(7, 30, 100)];
  const meter = count(startMeter(before), [...before, hit(8, 60, 20)]);
  expect(reading(meter, 0, "damage").total).toBe(20);
  expect(reading(startMeter([]), 0, "damage").perSecond).toBe(0);
});
