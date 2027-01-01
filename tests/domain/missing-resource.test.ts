import { expect, test } from "vitest";
import { missingResource } from "../../web/src/domain/abilities/missing-resource";

test("a refused cast names what it lacks: its cost, what it spends or must hold", () => {
  for (const spell of ["sundown", "anvilfall", "searbrand"]) {
    expect(missingResource(spell)).toBe("Not enough Heat");
  }
  expect(missingResource("coldstare")).toBe("Not enough Souls");
  expect(missingResource("no_such_spell")).toBe("Not enough resource");
});
