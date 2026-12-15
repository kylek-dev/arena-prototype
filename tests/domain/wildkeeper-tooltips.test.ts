// The Wildkeeper's tooltips as players read them (Phase 3 Wildkeeper step
// f, ADR 0121): every ability of its kit, Break Free included, filled from
// the shipped data at the Wildkeeper's own pool, with its facts. A
// snapshot, so a retune or a template edit shows up in review as a diff of
// the words players see; after a deliberate change, update it with
// `npx vitest run tests/domain/wildkeeper-tooltips.test.ts -u` and read
// the diff. The filler's rules are tested on synthetic spells in
// tooltips.test.ts.
import { describe, expect, it } from "vitest";
import {
  contextFor,
  spellDescription,
  spellFacts,
} from "../../web/src/domain/abilities/tooltip-template";
import { CLASSES, SPELLS } from "../../web/src/generated/spells.js";

const wildkeeper = CLASSES.find((row) => row.id === "wildkeeper");

describe("the Wildkeeper's tooltips", () => {
  it("fill every ability of its kit from the data", () => {
    expect(wildkeeper).toBeDefined();
    const context = contextFor("wildkeeper");
    const kit = (wildkeeper?.kit ?? []).map((index) => SPELLS[index]);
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

  it("name the numbers slice 1 left as words: the relay's reach, Seedbloom's pulse gain, the Mantle's refund, the guard's share, Harry's slow", () => {
    const context = contextFor("wildkeeper");
    const text = (id: string) => {
      const spell = SPELLS.find((row) => row.id === id);
      expect(spell, id).toBeDefined();
      return spell ? spellDescription(spell, context) : "";
    };
    for (const id of ["seedbloom", "heartwood_mend", "lichen_mantle", "draw_out_the_venom"])
      expect(text(id), id).toContain("or one within 15 m of your hound that it sees");
    expect(text("seedbloom")).toContain("Each pulse that restores health gives 2 Life Essence");
    expect(text("lichen_mantle")).toContain("Drained in full, it gives you 5 Life Essence");
    expect(text("pack_oath")).toContain("healed 750 (Magic)");
    expect(text("send_the_hound")).toContain("takes 15% of every blow on them");
    expect(text("harry_bite")).toContain(
      "slows them by 50% for 3 seconds, at most once every 6 seconds",
    );
    // Every spell it pays for costs Life Essence.
    for (const spell of SPELLS.filter((row) => row.class === "wildkeeper" && row.cost > 0))
      expect(spellDescription(spell, context), spell.id).toContain(`${spell.cost} Life Essence`);
  });
});
