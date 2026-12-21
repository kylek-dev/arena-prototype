import { expect, it } from "vitest";
import { reactionTo } from "../../web/src/domain/units/reaction";
import type { Entity } from "../../web/src/domain/units/selection";
import type { SummonUnit, UnitRoster } from "../../web/src/domain/units/tags";

const unit = (id: string): Entity => ({ id, name: id, health: 10, maxHealth: 10 });
const summon = (id: string, friendly: boolean) =>
  ({ ...unit(id), tag: "Summon6", actor: 6, friendly }) as unknown as SummonUnit;

it("reads a unit's reaction to the player from the roster (ADR 0146)", () => {
  const roster: UnitRoster = {
    player: unit("me"),
    target: null,
    focus: null,
    opponents: [unit("foe")],
    team: [unit("friend")],
    summons: [summon("hound", true), summon("ghoul", false)],
  };
  expect(reactionTo(unit("me"), roster)).toBe("self");
  expect(reactionTo(unit("foe"), roster)).toBe("hostile");
  expect(reactionTo(unit("friend"), roster)).toBe("friendly");
  expect(reactionTo(unit("hound"), roster)).toBe("friendly");
  expect(reactionTo(unit("ghoul"), roster)).toBe("hostile");
  expect(reactionTo(unit("stranger"), roster)).toBeNull();
});
