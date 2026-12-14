import { describe, expect, it } from "vitest";
import { validateAuras } from "../../web/src/domain/units/auras";
import fixture from "./fixtures/aura-contract.json";

// The engine writes this fixture exactly (arena-client's
// `auras_publish_within_the_page_contract`): auras whose rules keep an
// `amount` (a scaled damage over time, a leashed link, a threshold control)
// or more time than their data duration (a stepped or held control).
describe("aura bridge contract", () => {
  it("accepts every aura the engine writes", () => {
    const auras = validateAuras(fixture);
    expect(auras).toHaveLength(fixture.length);
    // Only a shield carries an amount.
    for (const aura of auras) {
      expect(aura.amount).toBe(aura.kind === "shield" ? 4500 : 0);
      expect(aura.remainingTicks).toBeLessThanOrEqual(aura.durationTicks);
    }
  });

  it("still refuses an amount on any aura but a shield", () => {
    const dot = fixture.find((aura) => aura.spell === "hollow_rend");
    expect(dot).toBeDefined();
    expect(() => validateAuras([{ ...dot, amount: 3000 }])).toThrow("Invalid unit auras");
  });
});
