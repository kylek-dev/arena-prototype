import { expect, it } from "vitest";
import { spellFacts } from "../../web/src/domain/abilities/tooltip-template";
import { SPELLS } from "../../web/src/generated/spells.js";

it("shows the wait after a toggle ends, not a cooldown it never keeps (ADR 0146)", () => {
  const cooldown = spellFacts(SPELLS["draw-the-veil"]).find((fact) => fact.label === "Cooldown");
  expect(cooldown?.value).toBe("2 s once it ends");
});
