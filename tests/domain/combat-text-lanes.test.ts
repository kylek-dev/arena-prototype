import { expect, it } from "vitest";
import {
  LANE_STEP_X,
  LANE_STEP_Y,
  MAX_LANES,
  assignLanes,
  combatTextLabel,
  laneOffset,
  validCombatText,
  type CombatTextProjection,
} from "../../web/src/domain/units/combat-text";
import { MAX_AMOUNT } from "../../web/src/generated/spells.js";

// Floating numbers never cover each other (the user's request, 2026-11-28),
// judged on screen, so camera distance does not matter.

const VIEW = { width: 1000, height: 1000, scale: 1 };
/** A two-digit hit drawn `px` pixels above the 500 px anchor line. */
const hit = (id: number, px = 0, target = "Opponent1"): CombatTextProjection => ({
  id,
  source: "Player",
  target,
  delta: -10,
  x: 0.5,
  y: (500 - px) / 1000,
  progress: 0,
});

it("stacks numbers landing together into their own lanes", () => {
  const lanes = assignLanes([hit(1), hit(2), hit(3)], new Map(), VIEW);
  expect([lanes.get(1), lanes.get(2), lanes.get(3)]).toEqual([0, 1, 2]);
});

it("clears numbers already risen, however far the camera is", () => {
  // Far away, an earlier hit has risen only 9 px: the next must clear it
  // (lane 1, a line up, would still touch it; lane 2 does not).
  expect(assignLanes([hit(1, 9), hit(2)], new Map([[1, 0]]), VIEW).get(2)).toBe(2);
  // Close up it has risen a full line: lane 0 is free again.
  expect(assignLanes([hit(1, 40), hit(2)], new Map([[1, 0]]), VIEW).get(2)).toBe(0);
  // An earlier hit 27 px up, then two together: the second must clear both
  // the first of the pair and the earlier hit, not only the pair.
  const lanes = assignLanes([hit(1, 27), hit(2), hit(3)], new Map([[1, 0]]), VIEW);
  expect(lanes.get(2)).toBe(0);
  expect(lanes.get(3)).toBe(3);
  // A number elsewhere on screen does not crowd them.
  const apart = { ...hit(4), x: 0.1, target: "Opponent2" };
  expect(assignLanes([hit(1), apart], new Map([[1, 0]]), VIEW).get(4)).toBe(0);
});

it("keeps each number's lane for its life, and never climbs past the cap", () => {
  let lanes = assignLanes([hit(1), hit(2)], new Map(), VIEW);
  // Number 1 is gone; 2 keeps lane 1 as it rises, and a newcomer takes lane 0.
  lanes = assignLanes([hit(2, 30), hit(3)], lanes, VIEW);
  expect(lanes.get(2)).toBe(1);
  expect(lanes.get(3)).toBe(0);
  expect(lanes.has(1)).toBe(false);
  const many = Array.from({ length: 20 }, (_, index) => hit(index + 10));
  const crowded = assignLanes(many, new Map(), VIEW);
  expect(Math.max(...crowded.values())).toBeLessThan(MAX_LANES);
});

it("draws lanes a line apart, alternately right and left", () => {
  expect(laneOffset(0)).toEqual({ x: 0, y: 0 });
  expect(laneOffset(1)).toEqual({ x: LANE_STEP_X, y: -LANE_STEP_Y });
  expect(laneOffset(2)).toEqual({ x: -LANE_STEP_X, y: -2 * LANE_STEP_Y });
});

it("labels numbers short, healing with a plus (ADR 0094)", () => {
  expect(combatTextLabel(-25)).toBe("25");
  expect(combatTextLabel(-7_500)).toBe("7,500");
  expect(combatTextLabel(-12_500)).toBe("12.5k");
  expect(combatTextLabel(9_000)).toBe("+9,000");
  expect(combatTextLabel(30_000)).toBe("+30k");
});

it("accepts amounts up to the data's limit and refuses larger ones (ADR 0094)", () => {
  const entry = {
    id: 1,
    source: "Player",
    target: "Opponent1",
    delta: -7_500,
    x: 0,
    y: 0,
    progress: 0,
  };
  expect(MAX_AMOUNT).toBe(4_000_000);
  for (const delta of [-7_500, 30_000, MAX_AMOUNT, -MAX_AMOUNT])
    expect(validCombatText({ ...entry, delta })).toBe(true);
  for (const delta of [MAX_AMOUNT + 1, -MAX_AMOUNT - 1, 0xffff_ffff, 0, 1.5])
    expect(validCombatText({ ...entry, delta })).toBe(false);
});
