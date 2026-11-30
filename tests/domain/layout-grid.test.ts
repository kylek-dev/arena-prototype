import { describe, expect, it } from "vitest";
import { snapPoint } from "../../web/src/domain/layout/model";
import { defaultConfig, validateConfig } from "../../web/src/domain/preferences/schema";

describe("layout grid snapping", () => {
  const screen = { width: 1920, height: 1080 };
  const bar = { width: 200, height: 40 };
  it("puts a frame's corner on the nearest grid lines, which start 12 px in", () => {
    expect(snapPoint(47, 81, bar, 32, screen)).toEqual({ left: 44, top: 76 });
    expect(snapPoint(61, 93, bar, 32, screen)).toEqual({ left: 76, top: 108 });
    // A frame against the screen's edge (12 px in) is on a line.
    expect(snapPoint(12, 12, bar, 16, screen)).toEqual({ left: 12, top: 12 });
  });

  it("centres a frame whose centre comes near the screen's middle, on either axis", () => {
    // A 300 px bar whose centre is 10 px off the middle of a 1920 px screen.
    expect(snapPoint(820, 900, { width: 300, height: 40 }, 32, screen).left).toBe(810);
    // Further than half a step away: the grid wins.
    expect(snapPoint(780, 900, { width: 300, height: 40 }, 32, screen).left).toBe(780);
    // Vertically too: a 40 px frame whose centre is 6 px off the middle.
    expect(snapPoint(100, 526, bar, 32, screen).top).toBe(520);
  });

  it("defaults to a shown, snapping 32 px grid and cleans saved settings", () => {
    expect(defaultConfig().layoutGrid).toEqual({ show: true, snap: true, size: 32 });
    const { layoutGrid: _, ...old } = defaultConfig();
    expect(validateConfig(old).layoutGrid).toEqual({ show: true, snap: true, size: 32 });
    expect(
      validateConfig({ ...old, layoutGrid: { show: false, snap: false, size: 30 } }).layoutGrid,
    ).toEqual({ show: false, snap: false, size: 32 });
    expect(validateConfig({ ...old, layoutGrid: { size: 1000, snap: 1 } }).layoutGrid).toEqual({
      show: true,
      snap: true,
      size: 64,
    });
  });
});
