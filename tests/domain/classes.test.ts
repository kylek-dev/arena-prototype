import { describe, expect, it } from "vitest";
import {
  CLASS_KEY,
  classGroups,
  classIdOfIndex,
  classLabel,
  initialClass,
  isSelectable,
  kitOf,
  loadClassChoice,
  ownKit,
  roleLine,
  saveClassChoice,
} from "../../web/src/domain/classes";
import { CLASSES, DEFAULT_CLASS, SPELLS, type ClassRow } from "../../web/src/generated/spells.js";
import { requests } from "../../web/src/domain/matchmaking";

/** A synthetic class row: tests never depend on which classes are built. */
function row(
  id: string,
  role: ClassRow["role"],
  playable: boolean,
  index: number,
  kit: number[] = [],
): ClassRow {
  return {
    id,
    index,
    name: id.toUpperCase(),
    role,
    colour: "arcane-5",
    summary: `Who ${id} is.`,
    playable,
    fixture: false,
    healthPool: 30_000,
    resources: [{ id: "LifeEssence", max: 100, start: 0 }],
    includes: [],
    kit,
  };
}

const SYNTHETIC: readonly ClassRow[] = [
  row("healer_a", "healer", false, 0),
  row("melee_a", "melee", false, 1),
  row("caster_a", "caster", true, 2, [0, 1]),
  row("melee_b", "melee", true, 3),
  row("test", "caster", true, 4, [0, 1, 2]),
];

describe("the class picker (ADR 0097)", () => {
  it("groups the roster by role, melee then caster then healer, with the test kit last", () => {
    const groups = classGroups(SYNTHETIC);
    expect(groups.map((group) => group.label)).toEqual(["Melee", "Caster", "Healer", "Testing"]);
    expect(groups.map((group) => group.classes.map((entry) => entry.id))).toEqual([
      ["melee_a", "melee_b"],
      ["caster_a"],
      ["healer_a"],
      ["test"],
    ]);
    // Empty roles are left out.
    expect(classGroups([row("test", "caster", true, 0)]).map((group) => group.id)).toEqual([
      "test",
    ]);
  });

  it("lists every class of the generated table once, but no test fixture", () => {
    const listed = classGroups().flatMap((group) => group.classes.map((entry) => entry.id));
    expect([...listed].sort()).toEqual(
      CLASSES.filter((entry) => !entry.fixture)
        .map((entry) => entry.id)
        .sort(),
    );
    // The melee test fixture (ADR 0099) is in the table, playable, unlisted.
    const fixture = CLASSES.find((entry) => entry.fixture);
    expect(fixture?.playable).toBe(true);
    expect(listed).not.toContain(fixture?.id);
  });

  it("leaves test fixtures out of the picker and its choices (ADR 0099)", () => {
    const melee = { ...row("melee_fixture", "melee", true, 5), fixture: true };
    const groups = classGroups([...SYNTHETIC, melee]);
    expect(groups.flatMap((group) => group.classes.map((entry) => entry.id))).not.toContain(
      "melee_fixture",
    );
    expect(isSelectable(melee)).toBe(false);
    expect(initialClass("melee_fixture", [...SYNTHETIC, melee])).toBe(DEFAULT_CLASS);
  });

  it("names the test class the Test kit and writes the role and resources", () => {
    expect(classLabel({ id: "test", name: "Test" })).toBe("Test kit");
    expect(classLabel({ id: "melee_a", name: "MELEE_A" })).toBe("MELEE_A");
    expect(roleLine(SYNTHETIC[0])).toBe("Healer · Life Essence");
    expect(
      roleLine({
        role: "caster",
        resources: [
          { id: "Mana", max: 100, start: 100 },
          { id: "Toxicity", max: 100, start: 0 },
        ],
      }),
    ).toBe("Caster · Mana and Toxicity");
    expect(
      roleLine({
        role: "melee",
        resources: ["Energy", "Dread", "Souls"].map((id) => ({ id, max: 100, start: 0 })),
      }),
    ).toBe("Melee · Energy, Dread and Souls");
  });

  it("lets a player choose only a class a seat may play", () => {
    expect(SYNTHETIC.filter(isSelectable).map((entry) => entry.id)).toEqual([
      "caster_a",
      "melee_b",
      "test",
    ]);
  });

  it("starts from the saved choice while it can be played, else the default class", () => {
    expect(initialClass("caster_a", SYNTHETIC)).toBe("caster_a");
    // Saved, then marked in development, or never a class: the default.
    expect(initialClass("melee_a", SYNTHETIC)).toBe(DEFAULT_CLASS);
    expect(initialClass("nope", SYNTHETIC)).toBe(DEFAULT_CLASS);
    expect(initialClass(null, SYNTHETIC)).toBe(DEFAULT_CLASS);
    expect(initialClass(4, SYNTHETIC)).toBe(DEFAULT_CLASS);
    // The default class itself is always a choice.
    expect(initialClass(DEFAULT_CLASS)).toBe(DEFAULT_CLASS);
  });

  it("restores the choice saved on this device", () => {
    const values = new Map<string, string>();
    const storage = {
      getItem: (key: string) => values.get(key) ?? null,
      setItem: (key: string, value: string) => void values.set(key, value),
    };
    expect(loadClassChoice(storage, SYNTHETIC)).toBe(DEFAULT_CLASS);
    expect(saveClassChoice(storage, "caster_a")).toBe(true);
    expect(values.get(CLASS_KEY)).toBe("caster_a");
    expect(loadClassChoice(storage, SYNTHETIC)).toBe("caster_a");
    // Storage that throws or is missing: the default, and not saved.
    const broken = {
      getItem: () => {
        throw new Error("blocked");
      },
      setItem: () => {
        throw new Error("blocked");
      },
    };
    expect(loadClassChoice(broken, SYNTHETIC)).toBe(DEFAULT_CLASS);
    expect(saveClassChoice(broken, "caster_a")).toBe(false);
    expect(loadClassChoice(null, SYNTHETIC)).toBe(DEFAULT_CLASS);
    expect(saveClassChoice(null, "caster_a")).toBe(false);
  });

  it("finds each class's kit, and the player's own from the class the engine reports", () => {
    const spell = (index: number) => SPELLS.find((entry) => entry.index === index)?.id;
    expect(kitOf("caster_a", SYNTHETIC)).toEqual([spell(0), spell(1)]);
    expect(kitOf("melee_b", SYNTHETIC)).toEqual([]);
    expect(kitOf("nope", SYNTHETIC)).toEqual([]);
    // The shipped table: each kit is the class's spell indices.
    for (const entry of CLASSES) {
      expect(kitOf(entry.id).map((id) => SPELLS.find((s) => s.id === id)?.index)).toEqual(
        entry.kit,
      );
    }
    // Until the engine names a class, the default class's kit.
    expect([...ownKit(null)]).toEqual(kitOf(DEFAULT_CLASS));
    expect([...ownKit({})]).toEqual(kitOf(DEFAULT_CLASS));
    const other = CLASSES.find((entry) => entry.playable && entry.id !== DEFAULT_CLASS);
    if (other) expect([...ownKit({ playerClass: other.id })]).toEqual(kitOf(other.id));
    expect(classIdOfIndex(CLASSES[0].index)).toBe(CLASSES[0].id);
    expect(classIdOfIndex(999)).toBeUndefined();
    expect(classIdOfIndex("0")).toBeUndefined();
  });

  it("sends the class with entry requests, and only when one is chosen", () => {
    expect(JSON.parse(requests.queue("2v2", "caster_a"))).toEqual({
      type: "queue",
      mode: "2v2",
      class: "caster_a",
    });
    expect(JSON.parse(requests.queue("2v2"))).toEqual({ type: "queue", mode: "2v2" });
    expect(JSON.parse(requests.createLobby("1v1", "test"))).toEqual({
      type: "create_lobby",
      mode: "1v1",
      class: "test",
    });
    expect(JSON.parse(requests.joinLobby("K7P2QX", "test"))).toEqual({
      type: "join_lobby",
      code: "K7P2QX",
      class: "test",
    });
    expect(JSON.parse(requests.challenge("Rook#42", "test"))).toEqual({
      type: "challenge",
      handle: "Rook#42",
      class: "test",
    });
    expect(JSON.parse(requests.answerChallenge("Rook#42", true, "test"))).toEqual({
      type: "answer_challenge",
      from: "Rook#42",
      accept: true,
      class: "test",
    });
    expect(JSON.parse(requests.setClass("test"))).toEqual({ type: "set_class", class: "test" });
  });
});
