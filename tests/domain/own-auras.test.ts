// The player's own effects over nameplates, the last seconds in which
// renewing them is rewarded, and the stages an aura's icon shows (ADR 0064,
// amended 2026-12-31).
import { describe, expect, it } from "vitest";
import { auraIconAt, stageIcons } from "../../web/src/domain/abilities/catalog";
import {
  type Aura,
  aurasDiffer,
  auraStage,
  inRenewWindow,
  isValidAura,
  MAX_AURA_COUNT,
  MAX_AURA_LEVEL,
  MAX_PLATE_AURAS,
  plateAuras,
  RENEW_MIN_DURATION_SECONDS,
  RENEW_WINDOW_SECONDS,
  stageNumber,
} from "../../web/src/domain/units/auras";
import { SPELLS } from "../../web/src/generated/spells.js";

const aura = (over: Partial<Aura> = {}): Aura => ({
  spell: "blight",
  kind: "damageOverTime",
  control: null,
  debuff: true,
  remainingTicks: 200,
  durationTicks: 360,
  caster: "Player",
  ...over,
});
const slow = aura({ spell: "hobble", kind: "movement" });
const stun = aura({ spell: "clout", kind: "control", control: "stun", remainingTicks: 40 });
const root = aura({ spell: "thornbind", kind: "control", control: "root" });
const wound = aura({ spell: "slagburn", kind: "modifier" });
const weaker = aura({ spell: "mark_of_ruin", kind: "modifier" });
const spells = (auras: Aura[], friendly = false) =>
  plateAuras(auras, friendly).map((group) => group.aura.spell);

describe("own effects over a nameplate", () => {
  it("shows crowd control, then damage over time and less healing, then the rest", () => {
    expect(spells([slow, aura(), root, stun])).toEqual(["clout", "thornbind", "blight", "hobble"]);
    expect(spells([weaker, slow, wound])).toEqual(["slagburn", "mark_of_ruin", "hobble"]);
  });

  it("shows only the player's, one icon a spell, four at most", () => {
    const theirs = aura({ caster: "Team1" });
    expect(spells([theirs, aura({ spell: "hollow_rend", caster: null })])).toEqual([]);
    const burn = aura({ spell: "slagburn" });
    const [group, ...others] = plateAuras([theirs, burn, wound], false);
    expect(others).toEqual([]);
    expect(group).toMatchObject({ aura: burn, also: [wound] });
    expect(spells([slow, weaker, wound, aura(), stun])).toHaveLength(MAX_PLATE_AURAS);
    expect(plateAuras(undefined, false)).toEqual([]);
  });

  it("shows debuffs on an enemy and buffs on an ally, healing over time first", () => {
    const shield = aura({ spell: "bulwark", kind: "shield", debuff: false, amount: 50 });
    const heal = aura({ spell: "wellspring", kind: "healOverTime", debuff: false });
    expect(spells([shield, heal, slow], true)).toEqual(["wellspring", "bulwark"]);
    expect(spells([shield, heal, slow])).toEqual(["hobble"]);
  });

  it("keeps the icons' places as time runs", () => {
    const first = aura({ remainingTicks: 20 });
    const second = aura({ spell: "hollow_rend", remainingTicks: 300 });
    expect(spells([first, second])).toEqual(["blight", "hollow_rend"]);
    expect(spells([{ ...first, remainingTicks: 359 }, second])).toEqual(["blight", "hollow_rend"]);
  });
});

describe("the last seconds of an effect", () => {
  const rate = 30;
  const last = RENEW_WINDOW_SECONDS * rate - 1;
  it("opens at exactly three seconds left", () => {
    expect(inRenewWindow(aura({ remainingTicks: last + 1 }), rate)).toBe(false);
    expect(inRenewWindow(aura({ remainingTicks: last }), rate)).toBe(true);
    expect(inRenewWindow(aura({ remainingTicks: 0 }), rate)).toBe(true);
    expect(inRenewWindow(aura({ remainingTicks: last, durationTicks: 720 }), 60)).toBe(true);
  });

  it("is only for effects of six seconds or more that run out", () => {
    const shortest = RENEW_MIN_DURATION_SECONDS * rate;
    expect(inRenewWindow(aura({ remainingTicks: 10, durationTicks: shortest }), rate)).toBe(true);
    expect(inRenewWindow(aura({ remainingTicks: 10, durationTicks: shortest - 1 }), rate)).toBe(
      false,
    );
    const bond = aura({ kind: "link", untimed: true, remainingTicks: 10 });
    expect(inRenewWindow(bond, rate)).toBe(false);
  });
});

describe("an aura's stages", () => {
  it("validates level and count strictly, and accepts their absence", () => {
    expect(isValidAura(aura())).toBe(true);
    for (const level of [1, MAX_AURA_LEVEL]) expect(isValidAura(aura({ level }))).toBe(true);
    for (const count of [0, MAX_AURA_COUNT]) expect(isValidAura(aura({ count }))).toBe(true);
    for (const wrong of [0, -1, 1.5, MAX_AURA_LEVEL + 1, Number.NaN, "2", null])
      expect(isValidAura({ ...aura(), level: wrong }), `level ${wrong}`).toBe(false);
    for (const wrong of [-1, 0.5, MAX_AURA_COUNT + 1, "3", null])
      expect(isValidAura({ ...aura(), count: wrong }), `count ${wrong}`).toBe(false);
  });

  it("delivers a new stage or count at once", () => {
    expect(aurasDiffer([aura({ level: 1 })], [aura({ level: 2 })])).toBe(true);
    expect(aurasDiffer([aura({ count: 1 })], [aura({ count: 2 })])).toBe(true);
    expect(aurasDiffer([aura({ level: 1, count: 1 })], [aura({ level: 1, count: 1 })])).toBe(false);
  });

  it("shows the count, else the stage, from whichever part has them", () => {
    expect(auraStage(aura(), [aura({ level: 2, count: 3 })])).toEqual({ level: 2, count: 3 });
    expect(stageNumber({ level: 2, count: 3 })).toBe(3);
    expect(stageNumber({ level: 2 })).toBe(2);
    expect(stageNumber({ level: 2, count: 0 })).toBeNull();
    expect(stageNumber({})).toBeNull();
  });

  it("gives each stage its own picture, the spell's own where there is none", () => {
    const files = Object.fromEntries(
      ["base", "one", "two"].flatMap((name) => [
        [`a/${name}-128.webp`, `${name}-1`],
        [`a/${name}-256.webp`, `${name}-2`],
      ]),
    );
    const icon = { x1: "base-1", x2: "base-2" };
    const levelIcons = stageIcons({ levelIcons: ["one", "two", "missing"] }, files);
    const at = (level?: number) => auraIconAt({ icon, levelIcons }, level)?.x1;
    expect([at(), at(1), at(2), at(3), at(4)]).toEqual([
      "base-1",
      "one-1",
      "two-1",
      "base-1",
      "base-1",
    ]);
    expect(stageIcons({}, files)).toBeUndefined();
  });

  it("finds every stage's picture in the data prepared and unlike the others", () => {
    for (const spell of SPELLS) {
      const icons = stageIcons(spell);
      if (!icons) continue;
      expect(icons.every(Boolean), spell.id).toBe(true);
      expect(new Set(icons.map((icon) => icon?.x1)).size, spell.id).toBe(icons.length);
    }
  });
});
