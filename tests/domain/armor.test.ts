import { describe, expect, it } from "vitest";
import {
  armorIcon,
  armorSlots,
  emptySlotIcon,
  parseHiddenArmor,
  wornArmor,
} from "../../web/src/domain/armor";
import rust from "../../crates/arena-client/src/worn_gear.rs?raw";
import { defaultAppearance, parseAppearance } from "../../web/src/domain/appearance";

const female = "meshy-human-female";

describe("armor slots", () => {
  it("are the engine's, and each piece of a set has its picture", () => {
    for (const slot of armorSlots) {
      expect(rust).toContain(`=> "${slot}"`);
      expect(emptySlotIcon(slot)).toBeTruthy();
    }
    const [, sets = ""] = /const SETS[^=]*= \[([\s\S]*?)\n\];/.exec(rust) ?? [];
    const ids = [...sets.matchAll(/\("([a-z]+)", &\[/g)].map(([, id = ""]) => id);
    expect(ids.length).toBeGreaterThan(0);
    for (const id of ids) {
      const worn = wornArmor(id, female);
      expect(Object.keys(worn)).toHaveLength(armorSlots.length);
      for (const piece of Object.values(worn)) expect(armorIcon(piece.icon)).toBeTruthy();
    }
  });

  it("are filled as the page asks, on the bodies a set is made for", () => {
    expect(Object.keys(wornArmor("gladiator-chest,-head,@1,none", female))).toEqual(["chest"]);
    expect(wornArmor("nightblade", "meshy-human-male")).toEqual({});
    expect(wornArmor("constructor", female)).toEqual({});
    expect(wornArmor(null, female)).toEqual({});
  });

  it("are hidden only by names that are slots", () => {
    expect(parseHiddenArmor(["waist", "weapon", 3, "head", "head"])).toEqual(["head", "waist"]);
    expect(parseHiddenArmor("head")).toEqual([]);
    expect(parseAppearance({ ...defaultAppearance, hiddenArmor: undefined })?.hiddenArmor).toEqual(
      [],
    );
  });
});
