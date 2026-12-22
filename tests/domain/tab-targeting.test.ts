import { describe, expect, it } from "vitest";
import { adaptSnapshot } from "../../web/src/bridge/snapshot";
import { snapshot } from "../ui/fixtures";
import {
  centredTarget,
  inCone,
  stepTarget,
  TAB_RANGE_MM,
} from "../../web/src/domain/units/tab-targeting";

// The camera at the origin looking down −Z (yaw 0).
const view = { x: 0, z: 0, yaw: 0 };
const ahead = (id: string, metres: number, sideways = 0) => ({
  id,
  x: sideways * 1000,
  z: -metres * 1000,
});

describe("tab targeting cone", () => {
  it("keeps only enemies in front of the camera and in range, nearest first", () => {
    const units = [
      ahead("far", 20),
      ahead("near", 5),
      ahead("behind", -5),
      ahead("wide", 3, 10), // 73° off the middle
      ahead("edge", 10, 9.9), // just inside 45°
      { id: "beyond", x: 0, z: -(TAB_RANGE_MM + 1) },
    ];
    expect(inCone(view, units).map((u) => u.id)).toEqual(["near", "edge", "far"]);
  });

  it("follows the camera: turning picks the enemies the camera now faces", () => {
    const units = [ahead("north", 5), { id: "east", x: 5000, z: 0 }];
    // Yaw −90° looks down +X.
    expect(inCone({ ...view, yaw: -Math.PI / 2 }, units).map((u) => u.id)).toEqual(["east"]);
    expect(inCone(view, units).map((u) => u.id)).toEqual(["north"]);
  });

  it("measures from the player, wherever they stand", () => {
    const units = [{ id: "a", x: 10_000, z: 5_000 }];
    expect(inCone({ x: 10_000, z: 10_000, yaw: 0 }, units).map((u) => u.id)).toEqual(["a"]);
    expect(inCone({ x: 10_000, z: 0, yaw: 0 }, units)).toEqual([]);
  });

  it("Tab steps forward through the cone and Shift+Tab back, wrapping", () => {
    const units = [ahead("b", 10), ahead("a", 5), ahead("c", 15), ahead("behind", -3)];
    expect(stepTarget(view, units, null, 1)).toBe("a");
    expect(stepTarget(view, units, "a", 1)).toBe("b");
    expect(stepTarget(view, units, "c", 1)).toBe("a");
    expect(stepTarget(view, units, "a", -1)).toBe("c");
    expect(stepTarget(view, units, "b", -1)).toBe("a");
    // A target outside the cone starts again from the nearest (or farthest).
    expect(stepTarget(view, units, "behind", 1)).toBe("a");
    expect(stepTarget(view, units, "behind", -1)).toBe("c");
  });

  it("with nobody in front, steps through every enemy in range, nearest first", () => {
    const around = [ahead("behind", -8), { id: "beside", x: 5000, z: 0 }, ahead("ahead-far", 150)];
    expect(stepTarget(view, around, null, 1)).toBe("beside");
    expect(stepTarget(view, around, "beside", 1)).toBe("behind");
    expect(stepTarget(view, around, null, -1)).toBe("behind");
    // The only enemy, already targeted, stays the target.
    expect(stepTarget(view, [ahead("behind", -5)], "behind", 1)).toBe("behind");
  });

  it("selects nothing when no enemy is in range, so the target stays", () => {
    expect(stepTarget(view, [ahead("far-behind", -(TAB_RANGE_MM / 1000 + 1))], null, 1)).toBeNull();
    expect(stepTarget(view, [], null, -1)).toBeNull();
  });

  it("reaches across the arena floor, beyond the longest spell range", () => {
    // The colosseum's floor is 108 × 84 m; spells reach 40 m at most.
    expect(stepTarget(view, [ahead("across", 70)], null, 1)).toBe("across");
  });

  it("while held, picks the enemy nearest the middle, not the nearest", () => {
    const units = [ahead("near-side", 4, 3), ahead("far-middle", 20, 0.5)];
    expect(stepTarget(view, units, null, 1)).toBe("near-side");
    expect(centredTarget(view, units)).toBe("far-middle");
    expect(centredTarget(view, [ahead("behind", -5)])).toBeNull();
  });

  it("treats a unit standing on the player as straight ahead", () => {
    expect(inCone(view, [{ id: "on", x: 0, z: 0 }]).map((u) => u.id)).toEqual(["on"]);
  });
});

describe("roster positions from the engine", () => {
  const raw = (position: Record<string, unknown>) => ({
    ...snapshot(),
    maxHealth: 100,
    teamSize: 1,
    selectedActor: null,
    selected: false,
    selectedPlayer: false,
    roster: [
      { actor: 0, tag: "Player", health: 100, x: 0, z: 0 },
      { actor: 1, tag: "Opponent1", health: 100, ...position },
    ],
  });

  it("keeps integer positions and allows older clients without them", () => {
    expect(adaptSnapshot(raw({ x: 1500, z: -2000 })).roster?.[1]).toMatchObject({
      x: 1500,
      z: -2000,
    });
    expect(adaptSnapshot(raw({})).roster?.[1].x).toBeUndefined();
  });

  it.each([{ x: 1 }, { x: 1.5, z: 0 }, { x: "1", z: 0 }, { x: 0, z: Number.NaN }])(
    "rejects a malformed position %o",
    (position) => {
      expect(() => adaptSnapshot(raw(position))).toThrow("Invalid unit position");
    },
  );
});
