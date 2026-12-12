import { describe, expect, it } from "vitest";
import {
  type Aura,
  absorbSegment,
  absorbTotal,
  aurasDiffer,
  validateAuras,
} from "../../web/src/domain/units/auras";
import {
  combatTextLabel,
  ownOutgoingText,
  validCombatText,
  type CombatTextProjection,
} from "../../web/src/domain/units/combat-text";
import { MAX_AMOUNT } from "../../web/src/generated/spells.js";

// Shields on the HUD (ADR 0103): what they hold, where a health bar draws
// it, and the "Absorbed" a blow they took whole shows.

const ward = (amount: number, caster = "Player"): Aura => ({
  spell: "test_ward",
  kind: "shield",
  control: null,
  debuff: false,
  remainingTicks: 200,
  durationTicks: 240,
  amount,
  caster,
});
const blight: Aura = {
  spell: "blight",
  kind: "damageOverTime",
  control: null,
  debuff: true,
  remainingTicks: 90,
  durationTicks: 180,
  amount: 0,
  caster: "Opponent1",
};

describe("shields (ADR 0103)", () => {
  it("validate what a shield holds, and nothing on other auras", () => {
    expect(validateAuras([ward(1), ward(MAX_AMOUNT, "Team2"), blight])).toHaveLength(3);
    for (const bad of [ward(0), ward(-5), ward(MAX_AMOUNT + 1), ward(1.5)]) {
      expect(() => validateAuras([bad])).toThrow("Invalid unit auras");
    }
    expect(() => validateAuras([{ ...ward(5), amount: undefined }])).toThrow();
    expect(() => validateAuras([{ ...blight, amount: 5 }])).toThrow();
    // An older engine without the field still validates other auras.
    expect(validateAuras([{ ...blight, amount: undefined }])).toHaveLength(1);
  });

  it("add up every shield on a unit", () => {
    expect(absorbTotal([ward(4_500), blight, ward(1_500, "Team2")])).toBe(6_000);
    expect(absorbTotal([blight])).toBe(0);
    expect(absorbTotal(undefined)).toBe(0);
  });

  it("draw past the health they guard, against the end when overfull", () => {
    // 60% health and a 10% shield: from 60% to 70%.
    expect(absorbSegment(18_000, 30_000, 3_000)).toEqual({ left: 60, width: 10 });
    // Full health: the band lies over the bar's end.
    expect(absorbSegment(30_000, 30_000, 3_000)).toEqual({ left: 90, width: 10 });
    // 95% health and 10%: pushed back to end at the bar's end.
    expect(absorbSegment(28_500, 30_000, 3_000)).toEqual({ left: 90, width: 10 });
    // Never wider than the bar.
    expect(absorbSegment(0, 30_000, 90_000)).toEqual({ left: 0, width: 100 });
    expect(absorbSegment(10, 30_000, 0)).toBeNull();
    expect(absorbSegment(10, 0, 50)).toBeNull();
  });

  it("show at once when a shield drains", () => {
    expect(aurasDiffer([ward(4_500)], [ward(4_000)])).toBe(true);
    expect(aurasDiffer([ward(4_500)], [{ ...ward(4_500), remainingTicks: 199 }])).toBe(false);
  });

  it("say Absorbed for a blow they took whole, and only then", () => {
    expect(combatTextLabel(0, 900)).toBe("Absorbed");
    expect(combatTextLabel(-900, 0)).toBe("900");
    const entry = (over: Partial<CombatTextProjection>): CombatTextProjection => ({
      id: 1,
      source: "Player",
      target: "Opponent1",
      delta: 0,
      absorbed: 900,
      spell: "pulse",
      x: 0.5,
      y: 0.5,
      progress: 0,
      ...over,
    });
    expect(validCombatText(entry({}))).toBe(true);
    expect(ownOutgoingText([entry({})])).toHaveLength(1);
    // An absorb beside health damage, nothing at all, or past the limit.
    expect(validCombatText(entry({ delta: -50 }))).toBe(false);
    expect(validCombatText(entry({ absorbed: 0 }))).toBe(false);
    expect(validCombatText(entry({ absorbed: MAX_AMOUNT + 1 }))).toBe(false);
    expect(validCombatText(entry({ delta: -50, absorbed: 0 }))).toBe(true);
  });
});
