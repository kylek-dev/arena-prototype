import { describe, expect, it } from "vitest";
import { stackPlates } from "../../web/src/domain/units/nameplate-style";
import { defaultConfig, validateConfig } from "../../web/src/domain/preferences/schema";

const box = (key: string, x: number, y: number, below = 0) => ({
  key,
  x,
  y,
  width: 92,
  above: 28,
  below,
});

describe("nameplate stacking", () => {
  it("leaves plates that do not overlap where they are", () => {
    const { offsets } = stackPlates([box("a", 100, 300), box("b", 300, 300), box("c", 100, 200)]);
    expect([...offsets.values()]).toEqual([0, 0, 0]);
  });

  it("pushes overlapping plates up above the lowest, never two on top of each other", () => {
    const plates = [box("near", 400, 300), box("mid", 420, 295), box("far", 380, 290)];
    const { offsets } = stackPlates(plates, 2);
    expect(offsets.get("near")).toBe(0);
    const tops = plates.map((p) => p.y + (offsets.get(p.key) ?? 0));
    for (let i = 0; i < tops.length; i += 1)
      for (let j = i + 1; j < tops.length; j += 1)
        expect(Math.abs(tops[i] - tops[j])).toBeGreaterThanOrEqual(30);
    for (const value of offsets.values()) expect(value).toBeLessThanOrEqual(0);
  });

  it("keeps a plate's cast bar clear of the plate below it", () => {
    // The upper plate casts: its cast bar (22 px) hangs under its bar.
    const { offsets } = stackPlates([box("low", 400, 300), box("high", 410, 290, 22)], 2);
    const high = 290 + (offsets.get("high") ?? 0);
    // Its cast bar's bottom stays above the lower plate's name.
    expect(high + 22).toBeLessThanOrEqual(300 - 28 - 2);
  });

  it("never pushes a plate past the top of the screen", () => {
    const { offsets } = stackPlates([box("a", 50, 40), box("b", 55, 38)]);
    expect(38 + (offsets.get("b") ?? 0) - 28).toBeGreaterThanOrEqual(0);
  });

  it("is stable: the same plates in another order stack the same", () => {
    const plates = [box("x", 10, 50), box("y", 12, 50), box("z", 14, 50)];
    expect(stackPlates(plates).offsets).toEqual(stackPlates([...plates].reverse()).offsets);
  });

  it("does not flip two plates at about the same depth from frame to frame", () => {
    let order: string[] = [];
    const lifted: string[] = [];
    // Two units crossing back and forth within a few pixels of each other.
    for (const [ya, yb] of [
      [300, 297],
      [297, 300],
      [301, 298],
      [298, 302],
    ]) {
      const result = stackPlates([box("a", 400, ya), box("b", 405, yb)], 2, order);
      order = result.order;
      lifted.push((result.offsets.get("a") ?? 0) < 0 ? "a" : "b");
    }
    expect(new Set(lifted).size).toBe(1);
    // A clear change in depth does reorder them.
    const result = stackPlates([box("a", 400, 360), box("b", 405, 300)], 2, order);
    expect(result.order[0]).toBe("a");
  });

  it("defaults and cleans saved styles", () => {
    expect(defaultConfig().nameplateStyle).toEqual({
      scale: 1,
      stacking: "stack",
      enemyColor: "red",
      friendlyColor: "green",
      target: "orbit",
      enlargeTarget: false,
      fadeOthers: false,
      ownAuras: true,
    });
    const { nameplateStyle: _, ...old } = defaultConfig();
    // A profile from before the setting overlaps, as it did (ADR 0202).
    expect(validateConfig(old).nameplateStyle).toEqual({
      ...defaultConfig().nameplateStyle,
      stacking: "overlap",
    });
    expect(
      validateConfig({
        ...old,
        nameplateStyle: {
          scale: 9,
          stacking: "pile",
          enemyColor: "purple",
          friendlyColor: "pink",
          target: "glow",
          enlargeTarget: true,
          fadeOthers: "yes",
          ownAuras: false,
        },
      }).nameplateStyle,
    ).toEqual({
      scale: 1.6,
      stacking: "overlap",
      enemyColor: "purple",
      friendlyColor: "green",
      target: "glow",
      enlargeTarget: true,
      fadeOthers: false,
      ownAuras: false,
    });
  });
});
