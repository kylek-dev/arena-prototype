import { beforeEach, describe, expect, it } from "vitest";
import { offerAbilities, place } from "../../web/src/domain/action-bars/model";
import {
  defaultConfig,
  initial,
  newRiteId,
  RITE_ID,
  switchClassBars,
  validateConfig,
} from "../../web/src/domain/preferences/schema";
import { MAX_RITE_NAME, MAX_RITE_TEXT, MAX_RITES } from "../../web/src/domain/rites/types";
import { config, persistence, preferences, updateConfig } from "../../web/src/state/config";
import { createRite, deleteRite, placeRite, updateRite } from "../../web/src/state/rites";

/** A saved configuration (as JSON would bring it back) with `rites` and the
 * first two slots of the first bar holding `slots`. */
function saved(rites: unknown, slots: Record<string, unknown>[]) {
  const c = JSON.parse(JSON.stringify(defaultConfig()));
  c.rites = rites;
  slots.forEach((slot, i) => Object.assign(c.bars[0].slots[i], slot));
  return c;
}

describe("saved rites", () => {
  it("default to none", () => {
    expect(defaultConfig().rites).toEqual([]);
    expect(validateConfig({}).rites).toEqual([]);
    expect(validateConfig({ rites: "nope" }).rites).toEqual([]);
  });

  it("keep well formed, unique ids; clean names and texts", () => {
    const c = validateConfig(
      saved(
        [
          { id: "rite-a", name: "  Hook  ", text: "cast Pulse" },
          { id: "rite-a", name: "Again", text: "" },
          { id: "Rite-B", name: "Bad id", text: "" },
          { id: "rite-", name: "Too short", text: "" },
          { id: `rite-${"x".repeat(41)}`, name: "Too long", text: "" },
          { id: "rite-b", name: "   ", text: 5 },
          { id: "rite-c", name: "n".repeat(40), text: "t".repeat(MAX_RITE_TEXT + 50) },
          "junk",
        ],
        [],
      ),
    );
    expect(c.rites.map((rite) => rite.id)).toEqual(["rite-a", "rite-b", "rite-c"]);
    expect(c.rites[0]).toEqual({ id: "rite-a", name: "Hook", text: "cast Pulse" });
    expect(c.rites[1]).toEqual({ id: "rite-b", name: "Rite", text: "" });
    expect(c.rites[2].name).toHaveLength(MAX_RITE_NAME);
    expect(c.rites[2].text).toHaveLength(MAX_RITE_TEXT);
  });

  it("keep at most MAX_RITES", () => {
    const many = Array.from({ length: MAX_RITES + 5 }, (_, i) => ({
      id: `rite-${i}`,
      name: `R${i}`,
      text: "",
    }));
    expect(validateConfig(saved(many, [])).rites).toHaveLength(MAX_RITES);
  });

  it("make fresh ids that match the id pattern", () => {
    const a = newRiteId([]);
    expect(a).toMatch(RITE_ID);
    expect(newRiteId([a])).not.toBe(a);
  });
});

describe("slots holding rites", () => {
  it("keep a known rite alone and empty an unknown one", () => {
    const c = validateConfig(
      saved(
        [{ id: "rite-a", name: "A", text: "" }],
        [
          { rite: "rite-a", ability: "pulse" },
          { rite: "rite-gone", ability: null },
        ],
      ),
    );
    expect(c.bars[0].slots[0]).toEqual({
      id: c.bars[0].slots[0].id,
      ability: null,
      rite: "rite-a",
    });
    expect(c.bars[0].slots[1].rite).toBeUndefined();
  });

  it("check other classes' bars against the rites too", () => {
    const raw = saved([{ id: "rite-a", name: "A", text: "" }], []);
    const other = JSON.parse(JSON.stringify(defaultConfig().bars));
    other[0].slots[0] = { ...other[0].slots[0], ability: null, rite: "rite-a" };
    other[0].slots[1] = { ...other[0].slots[1], ability: null, rite: "rite-gone" };
    raw.barsClass = "test";
    raw.classBars = { gladiator: { bars: other, slots: {} } };
    const c = validateConfig(raw);
    const slots = c.classBars.gladiator.bars[0].slots;
    expect(slots[0].rite).toBe("rite-a");
    expect(slots[1].rite).toBeUndefined();
  });

  it("count as taken when abilities are offered", () => {
    const bars = defaultConfig().bars.map((bar) => ({
      ...bar,
      slots: bar.slots.map((slot) => ({ ...slot, ability: null, rite: "rite-a" })),
    }));
    const out = offerAbilities(bars, []);
    expect(out[0].slots.every((slot) => slot.rite === "rite-a" && slot.ability === null)).toBe(
      true,
    );
  });

  it("give way to a spell dropped on them", () => {
    const bars = defaultConfig().bars;
    const slot = bars[0].slots[0];
    const withRite = bars.map((bar) => ({
      ...bar,
      slots: bar.slots.map((s) => (s.id === slot.id ? { ...s, ability: null, rite: "rite-a" } : s)),
    }));
    const out = place(withRite, slot.id, { ability: "mend" });
    expect(out[0].slots[0]).toEqual({ id: slot.id, ability: "mend" });
  });

  it("are not carried to a new class's first bars", () => {
    const c = defaultConfig();
    c.rites = [{ id: "rite-a", name: "A", text: "" }];
    c.bars[0].slots[0] = { ...c.bars[0].slots[0], ability: null, rite: "rite-a" };
    const next = switchClassBars(c, "gladiator");
    expect(next.bars.flatMap((bar) => bar.slots).some((slot) => slot.rite)).toBe(false);
  });
});

describe("the rites store", () => {
  beforeEach(() => {
    preferences.set(initial());
    clearTimeout(persistence.timer);
  });

  it("creates, updates, places and deletes a rite, emptying its slots", () => {
    const id = createRite("  Hook ", "cast Pulse")!;
    expect(id).toMatch(RITE_ID);
    expect(config().rites).toEqual([{ id, name: "Hook", text: "cast Pulse" }]);
    updateRite(id, { text: "cast Mend" });
    expect(config().rites[0]).toEqual({ id, name: "Hook", text: "cast Mend" });
    updateRite(id, { name: "" });
    expect(config().rites[0].name).toBe("Rite");

    const [first, second] = config().bars[0].slots;
    placeRite(first.id, id);
    placeRite(second.id, id);
    placeRite(first.id, "rite-unknown");
    expect(config().bars[0].slots[0]).toEqual({ id: first.id, ability: null, rite: id });
    // Another class's bars hold it too.
    updateConfig((c) => switchClassBars(c, "gladiator"));
    placeRite(config().bars[0].slots[0].id, id);

    deleteRite(id);
    expect(config().rites).toEqual([]);
    const everySlot = [
      ...config().bars,
      ...Object.values(config().classBars).flatMap((saved) => saved.bars),
    ].flatMap((bar) => bar.slots);
    expect(everySlot.some((slot) => slot.rite)).toBe(false);
    // The slot of the bars kept for the test class is empty again.
    const kept = config().classBars.test.bars.flatMap((bar) => bar.slots);
    expect(kept.find((slot) => slot.id === second.id)).toEqual({ id: second.id, ability: null });
  });

  it("refuses a rite past MAX_RITES", () => {
    for (let i = 0; i < MAX_RITES; i += 1) expect(createRite(`R${i}`, "")).not.toBeNull();
    expect(createRite("one more", "")).toBeNull();
    expect(config().rites).toHaveLength(MAX_RITES);
  });
});

describe("rites and the interface", () => {
  it("opens with Shift+P by default, beside the Spellbook's P", async () => {
    const { defaults } = await import("../../web/src/domain/bindings/model");
    const bindings = defaults([]);
    expect(bindings.rites[0]).toEqual({
      code: "KeyP",
      ctrl: false,
      alt: false,
      shift: true,
      meta: false,
    });
    expect(bindings.spellbook[0]?.shift).toBe(false);
  });
});

describe("clearing focus", () => {
  it("is bound to Shift+F by default, beside Set focus's F", async () => {
    const { defaults } = await import("../../web/src/domain/bindings/model");
    const bindings = defaults([]);
    expect(bindings.clearFocus[0]).toMatchObject({ code: "KeyF", shift: true });
    expect(bindings.setFocus[0]).toMatchObject({ code: "KeyF", shift: false });
  });
});
