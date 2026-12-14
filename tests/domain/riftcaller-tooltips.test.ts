// The Riftcaller's tooltips as players read them (Phase 3 Riftcaller step f,
// ADR 0121): every ability of its kit, Break Free included, and Brimming's
// hidden passive ability (the spellbook shows it), filled from the shipped
// data at the Riftcaller's own pool, with its facts. A snapshot, so a retune
// or a template edit shows up in review as a diff of the words players see;
// after a deliberate change, update it with
// `npx vitest run tests/domain/riftcaller-tooltips.test.ts -u` and read the
// diff. The filler's rules are tested on synthetic spells in
// tooltips.test.ts.
import { describe, expect, it } from "vitest";
import {
  contextFor,
  opensAnchorOnly,
  spellDescription,
  spellFacts,
} from "../../web/src/domain/abilities/tooltip-template";
import { CLASSES, SPELLS } from "../../web/src/generated/spells.js";

const riftcaller = CLASSES.find((row) => row.id === "riftcaller");

describe("the Riftcaller's tooltips", () => {
  it("fill every ability of its kit and Brimming from the data", () => {
    expect(riftcaller).toBeDefined();
    const context = contextFor("riftcaller");
    const kit = (riftcaller?.kit ?? []).map((index) => SPELLS[index]);
    expect(kit.length).toBeGreaterThan(0);
    const passive = SPELLS.filter((spell) => spell.class === "riftcaller" && spell.passive);
    expect(passive.map((spell) => spell.id)).toEqual(["brimming"]);
    const filled = Object.fromEntries(
      [...kit, ...passive].map((spell) => [
        spell.name,
        {
          text: spellDescription(spell, context),
          facts: spellFacts(spell).map((fact) => `${fact.label}: ${fact.value}`),
        },
      ]),
    );
    // Every ability has a template of its own (the shared Break Free too);
    // none is described from its effects alone, and none leaves a typed
    // digit unfilled but the ones its placeholders wrote.
    for (const spell of [...kit, ...passive]) expect(spell.tooltip, spell.id).toBeTruthy();
    expect(filled).toMatchSnapshot();
  });

  it("say only what Pare Away's purge does, and show no area for Score the Air", () => {
    // Pare Away's tooltip names its purge in words ("a Magic shield first;
    // otherwise one random Magic buff"): its data must still be that one.
    const pare = SPELLS.find((spell) => spell.id === "pare_away");
    expect(pare?.effects).toEqual([
      { type: "Purge", types: ["Magic"], priority: ["Shields", "Buffs"], max: 1 },
    ]);
    // Score the Air only opens a Tear: no radius in its opener, no Area fact.
    const score = SPELLS.find((spell) => spell.id === "score_the_air");
    expect(score && opensAnchorOnly(score)).toBe(true);
    if (!score) return;
    expect(spellDescription(score, contextFor("riftcaller"))).toMatch(/^Ground target\. /);
    expect(spellFacts(score).map((fact) => fact.label)).not.toContain("Area");
    // A ground spell with a real area keeps both.
    const ashfall = SPELLS.find((spell) => spell.id === "ashfall_breach");
    expect(ashfall && opensAnchorOnly(ashfall)).toBe(false);
    if (!ashfall) return;
    expect(spellDescription(ashfall, contextFor("riftcaller"))).toMatch(/^Ground target, radius /);
    expect(spellFacts(ashfall).map((fact) => fact.label)).toContain("Area");
  });
});
