import { describe, expect, it } from "vitest";
import { isLowHealth, isLowResource } from "../../web/src/domain/units/alerts";
import { defaultConfig, validateConfig } from "../../web/src/domain/preferences/schema";

const unit = (more = {}) => ({
  health: 100,
  maxHealth: 100,
  resource: 100,
  maxResource: 100,
  ...more,
});
const on = (threshold: number) => ({ enabled: true, threshold });

describe("low alerts", () => {
  it("fires at or below the threshold for living, connected units", () => {
    expect(isLowHealth(unit({ health: 25 }), on(25))).toBe(true);
    expect(isLowHealth(unit({ health: 26 }), on(25))).toBe(false);
    expect(isLowHealth(unit({ health: 40 }), on(40))).toBe(true);
    expect(isLowHealth(unit({ health: 0 }), on(25))).toBe(false);
    expect(isLowHealth(unit({ health: 5, disconnected: true }), on(25))).toBe(false);
    expect(isLowHealth(null, on(25))).toBe(false);
  });

  it("never fires for a healing dummy, which stands at low health on purpose", () => {
    expect(isLowHealth(unit({ health: 1, maxHealth: 30_000, healingDummy: true }), on(25))).toBe(
      false,
    );
    expect(isLowHealth(unit({ health: 1, maxHealth: 30_000 }), on(25))).toBe(true);
  });

  it("never fires when turned off", () => {
    expect(isLowHealth(unit({ health: 1 }), { enabled: false, threshold: 50 })).toBe(false);
    expect(isLowResource(unit({ resource: 0 }), { enabled: false, threshold: 50 })).toBe(false);
  });

  it("alerts low resource only for units that have one, and not when dead", () => {
    expect(isLowResource(unit({ resource: 20 }), on(20))).toBe(true);
    expect(isLowResource(unit({ resource: 21 }), on(20))).toBe(false);
    expect(isLowResource(unit({ resource: 30, maxResource: 200 }), on(20))).toBe(true);
    expect(isLowResource({ health: 100, maxHealth: 100 }, on(50))).toBe(false);
    expect(isLowResource(unit({ resource: 0, health: 0 }), on(20))).toBe(false);
    // Without its maximum a resource never alerts (no 100 is assumed).
    expect(isLowResource({ health: 100, maxHealth: 100, resource: 1 }, on(50))).toBe(false);
  });

  it("judges health in the tens of thousands as a share of the pool", () => {
    const big = { health: 7_500, maxHealth: 30_000 };
    expect(isLowHealth(big, on(25))).toBe(true);
    expect(isLowHealth({ ...big, health: 7_501 }, on(25))).toBe(false);
  });

  it("defaults both on (25% and 20%) and cleans saved values", () => {
    expect(defaultConfig().alerts).toEqual({
      lowHealth: { enabled: true, threshold: 25 },
      lowResource: { enabled: true, threshold: 20 },
    });
    const { alerts: _, ...old } = defaultConfig();
    expect(validateConfig(old).alerts).toEqual(defaultConfig().alerts);
    expect(
      validateConfig({
        ...old,
        alerts: { lowHealth: { enabled: false, threshold: 999 }, lowResource: { threshold: 12 } },
      }).alerts,
    ).toEqual({
      lowHealth: { enabled: false, threshold: 50 },
      lowResource: { enabled: true, threshold: 10 },
    });
  });
});

it("only a pool the class spends down alerts when low: Energy does, an empty Momentum or Zeal does not", () => {
  const at = (classId: string, id: string, resource: number) => ({
    health: 100,
    maxHealth: 100,
    resource,
    maxResource: 100,
    classId,
    resources: [{ id }],
  });
  const on = { enabled: true, threshold: 20 };
  expect(isLowResource(at("nightblade", "Energy", 10), on)).toBe(true);
  expect(isLowResource(at("plaguedoctor", "Mana", 0), on)).toBe(true);
  for (const [classId, id] of [
    ["gladiator", "Momentum"],
    ["sunwarden", "Zeal"],
    ["riftcaller", "Flux"],
    ["necromancer", "Suffering"],
    ["bloodbinder", "Blood"],
    ["tidesinger", "Cadence"],
    ["wildkeeper", "LifeEssence"],
  ])
    expect([classId, isLowResource(at(classId, id, 0), on)]).toEqual([classId, false]);
  // A class or resource the tables do not know keeps the alert.
  expect(isLowResource(at("unknown", "Ire", 0), on)).toBe(true);
});
