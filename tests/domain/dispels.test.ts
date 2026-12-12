import { describe, expect, it } from "vitest";
import { kitOf } from "../../web/src/domain/classes";
import {
  type Aura,
  dispelLabel,
  dispelView,
  isValidAura,
  purgeTypes,
} from "../../web/src/domain/units/auras";

// Dispel types on the HUD (ADR 0105): each aura's type from the engine, the
// words its tooltip says, the colour its edge takes with the option on, and
// which enemy buffs the player's kit can purge.

const aura = (over: Partial<Aura>): Aura => ({
  spell: "blight",
  kind: "damageOverTime",
  control: null,
  debuff: true,
  remainingTicks: 100,
  durationTicks: 120,
  caster: "Opponent1",
  dispel: "Poison",
  ...over,
});
const NONE = new Set<never>();
const MAGIC = new Set(["Magic" as const]);

describe("dispel types (ADR 0105)", () => {
  it("are validated: a buff is Magic or None", () => {
    expect(isValidAura(aura({}))).toBe(true);
    expect(isValidAura(aura({ dispel: null }))).toBe(true);
    expect(isValidAura(aura({ dispel: undefined }))).toBe(true);
    expect(isValidAura(aura({ dispel: "Disease" as never }))).toBe(false);
    expect(isValidAura(aura({ debuff: false, dispel: "Magic" }))).toBe(true);
    expect(isValidAura(aura({ debuff: false, dispel: "Poison" }))).toBe(false);
  });

  it("read as the type, or that nothing dispels it", () => {
    expect(dispelLabel("Magic")).toBe("Magic");
    expect(dispelLabel("Bleed")).toBe("Bleed");
    expect(dispelLabel("None")).toBe("Cannot be dispelled");
  });

  it("name every debuff's type, coloured only with the option", () => {
    for (const type of ["Magic", "Poison", "Curse", "Bleed", "None"] as const) {
      const debuff = aura({ dispel: type });
      const off = dispelView(debuff, {
        colours: false,
        hostile: false,
        purges: NONE,
      });
      expect(off).toEqual({ label: dispelLabel(type), type });
      const on = dispelView(debuff, {
        colours: true,
        hostile: true,
        purges: NONE,
      });
      expect(on).toEqual({
        label: dispelLabel(type),
        type,
        edge: type.toLowerCase(),
      });
    }
  });

  it("mark an enemy's buff only when the player can purge it", () => {
    const magic = aura({
      debuff: false,
      dispel: "Magic",
      kind: "shield",
      amount: 5,
    });
    const none = aura({ debuff: false, dispel: "None", kind: "immunity" });
    const can = { colours: true, hostile: true, purges: MAGIC };
    expect(dispelView(magic, can)).toEqual({
      label: "Magic: you can purge this",
      type: "Magic",
      edge: "magic",
    });
    // Without a purge in the kit: named, never edged.
    expect(dispelView(magic, { ...can, purges: NONE })).toEqual({
      label: "Magic",
      type: "Magic",
    });
    expect(dispelView(none, can)).toEqual({
      label: "Cannot be purged",
      type: "None",
    });
    // The option off: the words stay, the edge goes.
    expect(dispelView(magic, { ...can, colours: false })).toEqual({
      label: "Magic: you can purge this",
      type: "Magic",
    });
    // The player's and allies' buffs show nothing.
    expect(dispelView(magic, { ...can, hostile: false })).toEqual({});
  });

  it("know the purges of a kit from the generated tables", () => {
    expect([...purgeTypes(kitOf("test"))]).toEqual([]);
    expect([...purgeTypes(kitOf("test_melee"))]).toEqual(["Magic"]);
    expect([...purgeTypes(["test_lye"])]).toEqual(["Magic"]);
  });
});
