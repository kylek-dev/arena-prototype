// The Tidesinger's tooltips as players read them (Phase 3 Tidesinger step
// f, ADR 0121): every ability of its kit, Break Free included, filled from
// the shipped data at the Tidesinger's own pool, with its facts. A
// snapshot, so a retune or a template edit shows up in review as a diff of
// the words players see; after a deliberate change, update it with
// `npx vitest run tests/domain/tidesinger-tooltips.test.ts -u` and read
// the diff. The filler's rules are tested on synthetic spells in
// tooltips.test.ts.
import { describe, expect, it } from "vitest";
import {
  contextFor,
  spellDescription,
  spellFacts,
} from "../../web/src/domain/abilities/tooltip-template";
import { CLASSES, SPELLS } from "../../web/src/generated/spells.js";

const tidesinger = CLASSES.find((row) => row.id === "tidesinger");

describe("the Tidesinger's tooltips", () => {
  it("fill every ability of its kit from the data", () => {
    expect(tidesinger).toBeDefined();
    const context = contextFor("tidesinger");
    const kit = (tidesinger?.kit ?? []).map((index) => SPELLS[index]);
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

  it("name the numbers slice 1 left as words: the Veil's speed, the Eddy's slow, pull and dispel, the Rinse's rewards", () => {
    const context = contextFor("tidesinger");
    const text = (id: string) => {
      const spell = SPELLS.find((row) => row.id === id);
      expect(spell, id).toBeDefined();
      return spell ? spellDescription(spell, context) : "";
    };
    expect(text("breakwater_veil")).toContain("the ally moves 30% faster for 3 seconds");
    expect(text("dragging_eddy")).toContain("for 1 second more after leaving (Magic)");
    expect(text("dragging_eddy")).toContain("dragged 3 m toward its centre");
    expect(text("clearwater_rinse")).toContain("heals them 900 and builds 5 Cadence");
    expect(text("floodtide_canticle")).toContain("standing: 8 pulses heal up to 3 allies");
    // Every spell it pays for costs Cadence.
    for (const spell of SPELLS.filter((row) => row.class === "tidesinger" && row.cost > 0))
      expect(spellDescription(spell, context), spell.id).toContain(`${spell.cost} Cadence`);
  });
});
