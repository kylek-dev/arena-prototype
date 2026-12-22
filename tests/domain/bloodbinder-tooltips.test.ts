// The Bloodbinder's tooltips as players read them (Phase 3 Bloodbinder step
// f, ADR 0121): every ability of its kit, Break Free included, filled from
// the shipped data at the Bloodbinder's own pool, with its facts. A
// snapshot, so a retune or a template edit shows up in review as a diff of
// the words players see; after a deliberate change, update it with
// `npx vitest run tests/domain/bloodbinder-tooltips.test.ts -u` and read
// the diff. The filler's rules are tested on synthetic spells in
// tooltips.test.ts.
import { describe, expect, it } from "vitest";
import { formatAmount } from "../../web/src/domain/numbers";
import {
  contextFor,
  spellDescription,
  spellFacts,
} from "../../web/src/domain/abilities/tooltip-template";
import { CLASSES, SPELLS } from "../../web/src/generated/spells.js";

const bloodbinder = CLASSES.find((row) => row.id === "bloodbinder");

describe("the Bloodbinder's tooltips", () => {
  it("fill every ability of its kit from the data", () => {
    expect(bloodbinder).toBeDefined();
    const context = contextFor("bloodbinder");
    const kit = (bloodbinder?.kit ?? []).map((index) => SPELLS[index]);
    expect(kit.length).toBeGreaterThan(0);
    const filled = Object.fromEntries(
      kit.map((spell) => [
        spell.name,
        {
          text: spellDescription(spell, context),
          facts: spellFacts(spell).map((fact) => `${fact.label}: ${fact.value}`),
        },
      ]),
    );
    // Every class ability has a template of its own (the shared Break Free
    // too); none is described from its effects alone.
    for (const spell of kit) expect(spell.tooltip, spell.id).toBeTruthy();
    expect(filled).toMatchSnapshot();
  });

  it("say every health cost in the text and the facts, never as Blood", () => {
    const context = contextFor("bloodbinder");
    const paid = SPELLS.filter((spell) => spell.class === "bloodbinder" && spell.healthCost);
    // 8 since 2026-12-21: Vertigo Bloom and Leaden Veins cost Blood, and
    // Curdle (an interrupt) nothing.
    expect(paid.length).toBe(8);
    for (const spell of paid) {
      const cost = `${formatAmount(spell.healthCost ?? 0)} health`;
      // Never both: a health-cost spell costs no Blood.
      expect(spell.cost, spell.id).toBe(0);
      expect(spellDescription(spell, context), spell.id).toContain(`Costs ${cost}`);
      expect(spellFacts(spell)[0], spell.id).toEqual({ label: "Cost", value: capital(cost) });
    }
  });
});

const capital = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);
