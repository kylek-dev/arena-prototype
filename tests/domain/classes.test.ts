import { describe, expect, it } from "vitest";
import {
  CLASS_KEY,
  classGroups,
  guideClasses,
  guideNotice,
  hasGuide,
  stepGuideClass,
  actorGuideClass,
  attackOf,
  attackSpell,
  attacksWithWeapon,
  classIdOfIndex,
  isWeaponAttackSlot,
  weaponAttackIcon,
  classLabel,
  initialClass,
  isSelectable,
  kitOf,
  loadClassChoice,
  ownKit,
  roleLine,
  saveClassChoice,
} from "../../web/src/domain/classes";
import {
  CLASSES,
  DEFAULT_CLASS,
  PLAYER_DEFAULT_CLASS,
  SPELLS,
  type ClassRow,
} from "../../web/src/generated/spells.js";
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
    emblem: null,
    summary: `Who ${id} is.`,
    playable,
    fixture: false,
    customOnly: id === "test",
    healthPool: 30_000,
    resources: [{ id: "LifeEssence", max: 100, start: 0 }],
    includes: [],
    includeTags: [],
    kit,
    attack: null,
    hands: [],
    passives: [],
    guide: guideOf(id, playable),
  };
}

/** A synthetic guide: complete on a playable class, its role alone on one
 * in development (ADR 0124). */
function guideOf(id: string, playable: boolean): ClassRow["guide"] {
  return {
    role: `${id} fights here.`,
    resource: playable ? `${id} spends this.` : "",
    opener: playable ? "Open." : "",
    burst: playable ? "Burst." : "",
    defensive: playable ? "Defend." : "",
    reset: playable ? "Reset." : "",
    strengths: playable ? ["Strong"] : [],
    weaknesses: playable ? ["Weak"] : [],
    counterplay: playable ? ["Beat it"] : [],
    checked: false,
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
  it("groups the roster by role, melee then caster then healer, with the test kit last in a custom lobby", () => {
    const groups = classGroups(SYNTHETIC, true);
    expect(groups.map((group) => group.label)).toEqual(["Melee", "Caster", "Healer", "Testing"]);
    expect(groups.map((group) => group.classes.map((entry) => entry.id))).toEqual([
      ["melee_a", "melee_b"],
      ["caster_a"],
      ["healer_a"],
      ["test"],
    ]);
    // Empty roles are left out.
    expect(classGroups([row("test", "caster", true, 0)], true).map((group) => group.id)).toEqual([
      "test",
    ]);
  });

  it("offers the test kit in custom lobbies only (slice 4.1)", () => {
    const groups = classGroups(SYNTHETIC);
    expect(groups.map((group) => group.label)).toEqual(["Melee", "Caster", "Healer"]);
    expect(groups.flatMap((group) => group.classes.map((entry) => entry.id))).not.toContain("test");
    const test = SYNTHETIC[4];
    expect(isSelectable(test)).toBe(false);
    expect(isSelectable(test, true)).toBe(true);
    // A saved test kit (the old default) is not kept outside custom lobbies.
    expect(initialClass("test", SYNTHETIC)).toBe(PLAYER_DEFAULT_CLASS);
    // The shipped table: the test class is custom-only, the player default
    // an offered roster class.
    expect(CLASSES.filter((entry) => entry.customOnly).map((entry) => entry.id)).toEqual(["test"]);
    const player = CLASSES.find((entry) => entry.id === PLAYER_DEFAULT_CLASS);
    expect(player && isSelectable(player)).toBe(true);
    expect(PLAYER_DEFAULT_CLASS).not.toBe(DEFAULT_CLASS);
  });

  it("lists every class of the generated table once, but no test fixture", () => {
    const listed = classGroups(undefined, true).flatMap((group) =>
      group.classes.map((entry) => entry.id),
    );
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
    expect(isSelectable(melee, true)).toBe(false);
    expect(initialClass("melee_fixture", [...SYNTHETIC, melee])).toBe(PLAYER_DEFAULT_CLASS);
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
    expect(SYNTHETIC.filter((entry) => isSelectable(entry)).map((entry) => entry.id)).toEqual([
      "caster_a",
      "melee_b",
    ]);
    expect(SYNTHETIC.filter((entry) => isSelectable(entry, true)).map((entry) => entry.id)).toEqual(
      ["caster_a", "melee_b", "test"],
    );
  });

  it("starts from the saved choice while it can be played, else the player default", () => {
    expect(initialClass("caster_a", SYNTHETIC)).toBe("caster_a");
    // Saved, then marked in development, or never a class: the default.
    expect(initialClass("melee_a", SYNTHETIC)).toBe(PLAYER_DEFAULT_CLASS);
    expect(initialClass("nope", SYNTHETIC)).toBe(PLAYER_DEFAULT_CLASS);
    expect(initialClass(null, SYNTHETIC)).toBe(PLAYER_DEFAULT_CLASS);
    expect(initialClass(4, SYNTHETIC)).toBe(PLAYER_DEFAULT_CLASS);
    // The player default itself is always a choice.
    expect(initialClass(PLAYER_DEFAULT_CLASS)).toBe(PLAYER_DEFAULT_CLASS);
  });

  it("restores the choice saved on this device", () => {
    const values = new Map<string, string>();
    const storage = {
      getItem: (key: string) => values.get(key) ?? null,
      setItem: (key: string, value: string) => void values.set(key, value),
    };
    expect(loadClassChoice(storage, SYNTHETIC)).toBe(PLAYER_DEFAULT_CLASS);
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
    expect(loadClassChoice(broken, SYNTHETIC)).toBe(PLAYER_DEFAULT_CLASS);
    expect(saveClassChoice(broken, "caster_a")).toBe(false);
    expect(loadClassChoice(null, SYNTHETIC)).toBe(PLAYER_DEFAULT_CLASS);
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

describe("the class guide (ADR 0124)", () => {
  /** The synthetic roster plus a test fixture, which the guide never lists. */
  const WITH_FIXTURE: readonly ClassRow[] = [
    ...SYNTHETIC,
    { ...row("test_fixture", "melee", true, 5, [0]), fixture: true },
  ];

  it("lists the classes the picker shows, in its order, never a test fixture", () => {
    const listed = guideClasses(WITH_FIXTURE).map((entry) => entry.id);
    // A custom lobby's picker: the test kit too.
    expect(listed).toEqual(
      classGroups(WITH_FIXTURE, true).flatMap((group) => group.classes.map((entry) => entry.id)),
    );
    expect(listed).toEqual(["melee_a", "melee_b", "caster_a", "healer_a", "test"]);
    expect(hasGuide("test_fixture", WITH_FIXTURE)).toBe(false);
    expect(hasGuide("melee_a", WITH_FIXTURE)).toBe(true);
    expect(hasGuide(null, WITH_FIXTURE)).toBe(false);
    // The shipped table: every class but the fixtures.
    expect(guideClasses().map((entry) => entry.id)).toEqual(
      classGroups(undefined, true).flatMap((group) => group.classes.map((entry) => entry.id)),
    );
    expect(guideClasses().some((entry) => entry.fixture)).toBe(false);
    for (const entry of CLASSES.filter((c) => c.fixture)) expect(hasGuide(entry.id)).toBe(false);
  });

  it("steps to the next and previous class, wrapping round", () => {
    expect(stepGuideClass("melee_a", 1, WITH_FIXTURE)).toBe("melee_b");
    expect(stepGuideClass("melee_a", -1, WITH_FIXTURE)).toBe("test");
    expect(stepGuideClass("test", 1, WITH_FIXTURE)).toBe("melee_a");
    // From a class it does not list (a fixture), the first it lists.
    expect(stepGuideClass("test_fixture", 1, WITH_FIXTURE)).toBe("melee_a");
  });

  it("says when the text describes the planned kit, not the one in the data", () => {
    const [healer, , caster] = SYNTHETIC;
    expect(guideNotice(healer)).toBe("This guide describes the planned kit.");
    expect(guideNotice(caster)).toMatch(/planned kit; the abilities below/);
    expect(guideNotice({ ...caster, guide: { ...caster.guide, checked: true } })).toBeNull();
  });

  it("carries a complete guide for every class the picker can choose", () => {
    for (const entry of guideClasses().filter((c) => c.playable)) {
      const { guide } = entry;
      for (const text of [
        guide.role,
        guide.resource,
        guide.opener,
        guide.burst,
        guide.defensive,
        guide.reset,
      ])
        expect(text.trim(), entry.id).not.toBe("");
      for (const list of [guide.strengths, guide.weaknesses, guide.counterplay])
        expect(list.length, entry.id).toBeGreaterThan(0);
    }
  });
});

describe("the class guide of a unit (ADR 0124)", () => {
  const view = {
    roster: [
      { actor: 0, classId: "caster_a" },
      { actor: 1, classId: "melee_b" },
      { actor: 2, classId: "melee_b", hidden: true },
      { actor: 3, classId: "test_fixture" },
      { actor: 4 },
    ],
    summons: [{ actor: 6, owner: 1 }],
  };
  const classes: readonly ClassRow[] = [
    ...SYNTHETIC,
    { ...row("test_fixture", "melee", true, 5, [0]), fixture: true },
  ];
  it("names a unit's class, a summon's owner's, and none when hidden, a fixture or unknown", () => {
    expect(actorGuideClass(view, 1, classes)).toBe("melee_b");
    expect(actorGuideClass(view, 6, classes)).toBe("melee_b");
    expect(actorGuideClass(view, 2, classes)).toBeNull();
    expect(actorGuideClass(view, 3, classes)).toBeNull();
    expect(actorGuideClass(view, 4, classes)).toBeNull();
    expect(actorGuideClass(view, 9, classes)).toBeNull();
    expect(actorGuideClass(null, 1, classes)).toBeNull();
  });
});

describe("the attack input (ADR 0125)", () => {
  const classes: readonly ClassRow[] = [
    { ...row("test", "caster", true, 0, [0]), attack: { spell: "pulse" } },
    { ...row("blade", "melee", true, 1, [1]), attack: { weapon: true } },
    row("unbuilt", "melee", false, 2),
  ];

  it("reads each class's attack from the table", () => {
    expect(attackOf("test", classes)).toEqual({ spell: "pulse" });
    expect(attackOf("blade", classes)).toEqual({ weapon: true });
    expect(attackOf("unbuilt", classes)).toBeNull();
    expect(attackOf("nobody", classes)).toBeNull();
  });

  it("puts a weapon class's attack in the slot holding the default class's basic spell", () => {
    expect(attackSpell(classes)).toBe("pulse");
    expect(attacksWithWeapon({ playerClass: "blade" }, classes)).toBe(true);
    expect(attacksWithWeapon({ playerClass: "test" }, classes)).toBe(false);
    // The default class until the engine reports one.
    expect(attacksWithWeapon(null, classes)).toBe(false);
    expect(isWeaponAttackSlot({ playerClass: "blade" }, "pulse", classes)).toBe(true);
    expect(isWeaponAttackSlot({ playerClass: "blade" }, "mend", classes)).toBe(false);
    expect(isWeaponAttackSlot({ playerClass: "test" }, "pulse", classes)).toBe(false);
    expect(isWeaponAttackSlot({ playerClass: "blade" }, null, classes)).toBe(false);
  });

  it("names the weapon attack's painted icon when the class gives one", () => {
    const armed: readonly ClassRow[] = [
      ...classes,
      { ...row("axe", "melee", true, 3, [1]), attack: { weapon: true, icon: "axe-chop" } },
    ];
    expect(weaponAttackIcon({ playerClass: "axe" }, armed)).toBe("axe-chop");
    expect(weaponAttackIcon({ playerClass: "blade" }, armed)).toBeNull();
    expect(weaponAttackIcon({ playerClass: "test" }, armed)).toBeNull();
  });

  it("matches the shipped data: the default class casts Pulse, the Gladiator swings", () => {
    expect(attackOf(DEFAULT_CLASS)).toEqual({ spell: "pulse" });
    // Its painted icon is Two-Handed Arc's (Phase 3 step d).
    expect(attackOf("gladiator")).toEqual({ weapon: true, icon: "two-handed-arc" });
    // The PlagueDoctor's own kit (Phase 3 slice 1) casts Bile Needle.
    expect(attackOf("plaguedoctor")).toEqual({ spell: "bile_needle" });
  });
});
