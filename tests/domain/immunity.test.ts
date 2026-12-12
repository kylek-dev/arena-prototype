import { describe, expect, it } from "vitest";
import { type Aura, validateAuras } from "../../web/src/domain/units/auras";
import {
  combatTextLabel,
  ownOutgoingText,
  validCombatText,
  type CombatTextProjection,
} from "../../web/src/domain/units/combat-text";

// Immunity and parry on the HUD (ADR 0104): their auras, and the "Immune"
// and "Parry" a blow they took whole shows.

const aura = (spell: Aura["spell"], kind: Aura["kind"]): Aura => ({
  spell,
  kind,
  control: null,
  debuff: false,
  remainingTicks: 100,
  durationTicks: 120,
  amount: 0,
  caster: "Player",
});

const entry = (over: Partial<CombatTextProjection>): CombatTextProjection => ({
  id: 1,
  source: "Player",
  target: "Opponent1",
  delta: 0,
  absorbed: 0,
  avoided: "immune",
  spell: "pulse",
  x: 0.5,
  y: 0.5,
  progress: 0,
  ...over,
});

describe("immunity and parry (ADR 0104)", () => {
  it("validate immunity and parry auras", () => {
    expect(
      validateAuras([aura("test_seal", "immunity"), aura("test_guard", "parry")]),
    ).toHaveLength(2);
  });

  it("say Immune or Parry for a blow they took whole", () => {
    expect(combatTextLabel(0, 0, "immune")).toBe("Immune");
    expect(combatTextLabel(0, 0, "parry")).toBe("Parry");
    expect(combatTextLabel(-900, 0, null)).toBe("900");
    expect(validCombatText(entry({}))).toBe(true);
    expect(validCombatText(entry({ avoided: "parry", spell: null }))).toBe(true);
    expect(ownOutgoingText([entry({})])).toHaveLength(1);
    // Only a blow that did nothing at all, and only the two words.
    expect(validCombatText(entry({ delta: -50 }))).toBe(false);
    expect(validCombatText(entry({ absorbed: 900 }))).toBe(false);
    expect(validCombatText(entry({ avoided: "dodge" as never }))).toBe(false);
    // Without one, an empty entry is still refused.
    expect(validCombatText(entry({ avoided: null }))).toBe(false);
  });
});
