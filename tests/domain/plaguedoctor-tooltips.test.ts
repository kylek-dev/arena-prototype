// The PlagueDoctor's tooltips as players read them (Phase 3 PlagueDoctor step f,
// ADR 0121): every ability of its kit, Break Free included, filled from the
// shipped data at the PlagueDoctor's own pool, with its facts. A snapshot, so a
// retune or a template edit shows up in review as a diff of the words
// players see; after a deliberate change, update it with
// `npx vitest run tests/domain/plaguedoctor-tooltips.test.ts -u` and read the
// diff. The filler's rules are tested on synthetic spells in
// tooltips.test.ts.
import { describe, expect, it } from "vitest";
import {
  contextFor,
  spellDescription,
  spellFacts,
} from "../../web/src/domain/abilities/tooltip-template";
import { CLASSES, SPELLS } from "../../web/src/generated/spells.js";

const plaguedoctor = CLASSES.find((row) => row.id === "plaguedoctor");

describe("the PlagueDoctor's tooltips", () => {
  it("fill every ability of its kit from the data", () => {
    expect(plaguedoctor).toBeDefined();
    const context = contextFor("plaguedoctor");
    const kit = (plaguedoctor?.kit ?? []).map((index) => SPELLS[index]);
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
});
