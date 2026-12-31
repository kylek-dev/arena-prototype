import { describe, expect, it } from "vitest";
import { adaptSnapshot } from "../../web/src/bridge/snapshot";
import { inCone } from "../../web/src/domain/units/tab-targeting";
import { focusableUnits, resolveUnit } from "../../web/src/domain/units/tags";
import { reconcileFocus } from "../../web/src/domain/units/selection";
import { visibleNameplates } from "../../web/src/domain/units/nameplates";
import { ownSummons, petStatus } from "../../web/src/features/unit-frames/PetFrames";
import { unitRoster } from "../../web/src/runtime/commands";
import { UNITS } from "../../web/src/generated/spells.js";
import { teamSnapshot } from "../ui/fixtures";

const hound = UNITS.find((unit) => unit.id === "test_hound")!;
const shade = UNITS.find((unit) => unit.id === "test_shade")!;

/** A 1v1 practice snapshot with the player's hound (actor 2) and the
 * enemy's shade (actor 3), as the engine writes them (ADR 0111). */
function withSummons(patch: Record<string, unknown> = {}, shadePatch = {}) {
  return {
    ...teamSnapshot(1),
    summons: [
      {
        actor: 2,
        tag: "Summon2",
        kind: "test_hound",
        name: hound.name,
        owner: 0,
        x: 0,
        z: 1_000,
        health: hound.maxHealth,
        maxHealth: hound.maxHealth,
        order: "Heel",
        companion: true,
        regrowMs: 0,
        untargetable: false,
        auras: [],
        ...patch,
      },
      {
        actor: 3,
        tag: "Summon3",
        kind: "test_shade",
        name: shade.name,
        owner: 1,
        x: 0,
        z: -1_000,
        health: shade.maxHealth,
        maxHealth: shade.maxHealth,
        order: "Attack",
        companion: false,
        regrowMs: 0,
        untargetable: true,
        auras: [],
        ...shadePatch,
      },
    ],
  };
}

describe("summons and companions on the page (ADR 0111)", () => {
  it("lists each by its actor, side and order, and refuses what the engine cannot send", () => {
    const state = adaptSnapshot(withSummons());
    expect(state.summons?.map((unit) => [unit.tag, unit.friendly, unit.order])).toEqual([
      ["Summon2", true, "Heel"],
      ["Summon3", false, "Attack"],
    ]);
    for (const invalid of [
      withSummons({ actor: 1, tag: "Summon1" }),
      withSummons({ tag: "Summon3" }),
      withSummons({ owner: 1 }),
      withSummons({ kind: "nothing" }),
      withSummons({ order: "Free" }),
      withSummons({ health: hound.maxHealth + 1 }),
      withSummons({ companion: false }),
      withSummons({ regrowMs: 5_000 }),
      withSummons({}, { untargetable: false }),
      withSummons({}, { regrowMs: 1_000, health: 0 }),
    ])
      expect(() => adaptSnapshot(invalid)).toThrow();
    // A killed companion waits with no health and its time left.
    expect(adaptSnapshot(withSummons({ health: 0, regrowMs: 24_000 })).summons?.[0].regrowMs).toBe(
      24_000,
    );
  });

  it("may be selected and resolved by tag, but not while waiting to regrow", () => {
    const state = adaptSnapshot({ ...withSummons(), selectedActor: 2, selected: true });
    const roster = unitRoster(state, null);
    expect(roster.target?.id).toBe("summon-2");
    expect(resolveUnit("Summon3", roster)?.name).toBe(shade.name);
    expect(() =>
      adaptSnapshot({
        ...withSummons({ health: 0, regrowMs: 24_000 }),
        selectedActor: 2,
        selected: true,
      }),
    ).toThrow();
  });

  it("keeps a focus on a summon while it is listed", () => {
    const state = adaptSnapshot(withSummons());
    expect(reconcileFocus("summon-3", focusableUnits(state))).toBe("summon-3");
    const gone = adaptSnapshot({ ...withSummons(), summons: [withSummons().summons[0]] });
    expect(reconcileFocus("summon-3", focusableUnits(gone))).toBeNull();
  });

  it("plates a summon in its own side's colour and ranks it after players for Tab", () => {
    const state = adaptSnapshot(withSummons());
    const roster = unitRoster(state, null);
    // Tab steps through these.
    expect(roster.opponents.map((unit) => unit.id)).not.toContain("summon-3");
    const plates = visibleNameplates(
      [
        { tag: "Summon2", x: 0.5, y: 0.5 },
        { tag: "Summon3", x: 0.4, y: 0.5 },
      ],
      roster,
      { enemy: true, friendly: true },
    );
    expect(plates.map((plate) => [plate.tag, plate.friendly, plate.summon])).toEqual([
      ["Summon2", true, true],
      ["Summon3", false, true],
    ]);
    const ordered = inCone({ x: 0, z: 0, yaw: 0 }, [
      { id: "near-summon", x: 0, z: -1_000, rank: 1 },
      { id: "far-player", x: 0, z: -9_000 },
    ]);
    expect(ordered.map((unit) => unit.id)).toEqual(["far-player", "near-summon"]);
  });

  it("frames the player's own summons, its companion first, with its order or regrowth", () => {
    const state = adaptSnapshot(withSummons({ health: 0, regrowMs: 24_500 }));
    const own = ownSummons(state.summons);
    expect(own.map((unit) => unit.tag)).toEqual(["Summon2"]);
    expect(petStatus(own[0])).toBe("Regrows in 25 s");
    expect(petStatus(adaptSnapshot(withSummons()).summons![0])).toBe("Heel");
  });
});
