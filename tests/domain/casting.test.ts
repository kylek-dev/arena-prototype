import { describe, expect, it } from "vitest";
import {
  castFill,
  castProgress,
  channelOf,
  endingFill,
  isValidActiveCast,
  isValidSpellKey,
  pulseMarks,
  resourcePercent,
  spellLabel,
} from "../../web/src/domain/casting";

describe("casting and resource presentation domain helpers", () => {
  it("validates spell keys and active casts strictly", () => {
    for (const key of ["pulse", "rift_bolt", "quell", "mend"] as const) {
      expect(isValidSpellKey(key)).toBe(true);
      expect(spellLabel(key).length).toBeGreaterThan(0);
    }
    expect(isValidSpellKey("fireball")).toBe(false);
    expect(
      isValidActiveCast({
        spell: "rift_bolt",
        remainingTicks: 20,
        totalTicks: 45,
      }),
    ).toBe(true);
    for (const bad of [
      null,
      {},
      { spell: "unknown", remainingTicks: 10, totalTicks: 45 },
      { spell: "pulse", remainingTicks: 10, totalTicks: 45 },
      { spell: "quell", remainingTicks: 10, totalTicks: 45 },
      { spell: "rift_bolt", remainingTicks: 0, totalTicks: 45 },
      { spell: "rift_bolt", remainingTicks: 46, totalTicks: 45 },
      { spell: "rift_bolt", remainingTicks: 10, totalTicks: 0 },
      { spell: "rift_bolt", remainingTicks: 1.5, totalTicks: 45 },
      { spell: "rift_bolt", remainingTicks: 10, totalTicks: 1e30 },
    ]) {
      expect(isValidActiveCast(bad)).toBe(false);
    }
  });

  it("computes bounded cast progress, remaining seconds, and resource percentages", () => {
    expect(castProgress({ spell: "rift_bolt", remainingTicks: 45, totalTicks: 45 })).toBe(0);
    expect(castProgress({ spell: "rift_bolt", remainingTicks: 15, totalTicks: 45 })).toBeCloseTo(
      2 / 3,
    );
    expect(castProgress({ spell: "mend", remainingTicks: 1, totalTicks: 45 })).toBeCloseTo(44 / 45);
    expect(resourcePercent(65, 100)).toBe(65);
    expect(resourcePercent(120, 100)).toBe(100);
    expect(resourcePercent(-5, 100)).toBe(0);
    expect(resourcePercent(50, 0)).toBe(0);
  });
});

describe("channel bars (ADR 0115)", () => {
  it("drains a channel's bar and fills a cast's", () => {
    expect(channelOf("rift_bolt")).toBeNull();
    expect(castFill("rift_bolt", 0.25)).toBe(0.25);
    const channel = channelOf("test_millwheel");
    expect(channel?.pulses).toBeGreaterThan(1);
    expect(castFill("test_millwheel", 0)).toBe(1);
    expect(castFill("test_millwheel", 0.25)).toBe(0.75);
    expect(castFill("test_millwheel", 2)).toBe(0);
  });

  it("starts a channel's ending from its drained fill, a cast's from full", () => {
    for (const outcome of ["completed", "interrupted", "cancelled"]) {
      expect(endingFill("test_millwheel", outcome, 0.4)).toBe(0.4);
    }
    expect(endingFill("test_millwheel", "completed", 0)).toBe(0);
    expect(endingFill("rift_bolt", "completed", 0.4)).toBe(1);
    expect(endingFill("rift_bolt", "interrupted", 0.4)).toBe(1);
    expect(endingFill("rift_bolt", "cancelled", 0.4)).toBe(0.4);
  });

  it("marks the bar between a channel's pulses, from the data", () => {
    expect(pulseMarks("rift_bolt")).toEqual([]);
    const pulses = channelOf("test_floodtide")?.pulses ?? 0;
    const marks = pulseMarks("test_floodtide");
    expect(marks).toHaveLength(pulses - 1);
    expect(marks[0]).toBeCloseTo(1 / pulses);
    expect(marks.every((at) => at > 0 && at < 1)).toBe(true);
  });
});
