import { barLayout, layout } from "../../web/src/domain/layout/model";
import { describe, expect, it } from "vitest";
import { kitOf } from "../../web/src/domain/classes";
import { chord } from "../../web/src/domain/bindings/model";
import {
  barsForClass,
  barsSetUpFor,
  initial,
  parsePreferences,
  switchClassBars,
  validateConfig,
  type Config,
} from "../../web/src/domain/preferences/schema";
import { installPerClassBars } from "../../web/src/runtime/class-bars";
import { config, preferences } from "../../web/src/state/config";
import { createStore } from "../../web/src/state/store";

const fresh = (): Config => structuredClone(initial().profiles[0].config);
const abilities = (c: Config) => c.bars.flatMap((bar) => bar.slots.map((slot) => slot.ability));

describe("per-class action bars (ADR 0128)", () => {
  it("migrates a layout saved before them to the class it was set up for", () => {
    const old = fresh() as Partial<Config>;
    delete old.barsClass;
    delete old.classBars;
    // The default layout carries the default (test) kit.
    expect(validateConfig(old).barsClass).toBe("test");
    expect(validateConfig(old).classBars).toEqual({});
    // A layout full of the Gladiator's abilities was the Gladiator's.
    const gladiator = fresh() as Partial<Config>;
    gladiator.bars = barsForClass(fresh().bars, "gladiator");
    delete gladiator.barsClass;
    expect(validateConfig(gladiator).barsClass).toBe("gladiator");
    expect(barsSetUpFor(gladiator.bars)).toBe("gladiator");
    // Nothing of any class: the default class.
    const empty = fresh();
    for (const bar of empty.bars) for (const slot of bar.slots) slot.ability = null;
    expect(barsSetUpFor(empty.bars)).toBe("test");
    // A saved class that is not in the data is worked out again.
    expect(validateConfig({ ...fresh(), barsClass: "nope" }).barsClass).toBe("test");
  });

  it("puts no passive on a bar, and takes one off a saved bar", () => {
    expect(kitOf("necromancer")).toContain("boneplate");
    const bars = barsForClass(fresh().bars, "necromancer");
    const placed = bars.flatMap((bar) => bar.slots.map((slot) => slot.ability));
    expect(placed).toContain("coldstare");
    for (const passive of ["boneplate", "dirge", "restless_soul"])
      expect(placed).not.toContain(passive);
    bars[0].slots[0].ability = "dirge";
    expect(validateConfig({ ...fresh(), bars }).bars[0].slots[0].ability).toBeNull();
  });

  it("gives a class its kit the first time, on the current layout", () => {
    const start = fresh();
    const next = switchClassBars(start, "gladiator");
    expect(next.barsClass).toBe("gladiator");
    const kit = kitOf("gladiator");
    expect(abilities(next).filter(Boolean)).toEqual(kit);
    // The first bar keeps its place, slots and keys.
    expect(next.bars[0].layout).toEqual(start.bars[0].layout);
    expect(next.bars[0].slots.map((slot) => slot.id)).toEqual(
      start.bars[0].slots.map((slot) => slot.id),
    );
    expect(next.bindings["slot:bar-1-s1"]).toEqual(start.bindings["slot:bar-1-s1"]);
    // A new profile's untouched default bars are not stored: switching
    // back brings them from the defaults.
    expect(next.classBars).toEqual({});
    expect(switchClassBars(next, "test").bars).toEqual(start.bars);
    // A layout set up for the class is kept for it.
    const custom = { ...start, bars: start.bars.map((bar) => ({ ...bar, rows: 2 })) };
    const kept = switchClassBars(custom, "gladiator");
    expect(kept.classBars.test.bars).toEqual(custom.bars);
    expect(kept.classBars.test.slots["slot:bar-1-s1"]).toEqual(start.bindings["slot:bar-1-s1"]);
    // Not a class, or the class in play: no change.
    expect(switchClassBars(next, "gladiator")).toBe(next);
    expect(switchClassBars(next, "nope")).toBe(next);
  });

  it("adds bars, stacked above the first, while a kit needs them", () => {
    const one = fresh();
    one.bars = [{ ...one.bars[0], slots: one.bars[0].slots.slice(0, 6) }];
    const bars = barsForClass(one.bars, "nightblade");
    const kit = kitOf("nightblade");
    expect(bars.flatMap((bar) => bar.slots.map((slot) => slot.ability)).filter(Boolean)).toEqual(
      kit,
    );
    expect(bars.length).toBeGreaterThan(1);
    expect(new Set(bars.map((bar) => bar.id)).size).toBe(bars.length);
    for (const [index, bar] of bars.entries()) expect(bar.layout).toEqual(barLayout(index));
    // Above a first bar the player placed, by a share of the screen.
    one.bars[0].layout = layout(0.5, 0.92, 0);
    const own = barsForClass(one.bars, "nightblade");
    for (const [index, bar] of own.entries())
      if (index > 0) expect(bar.layout.y).toBeLessThan(own[index - 1].layout.y);
  });

  it("keeps each class's own bars and slot keys, while the global keys stay shared", () => {
    let c = switchClassBars(fresh(), "gladiator");
    // Set up the Gladiator: its first slot empty, its second on Q.
    c = {
      ...c,
      bars: c.bars.map((bar, b) =>
        b === 0
          ? {
              ...bar,
              slots: bar.slots.map((slot, i) => (i === 0 ? { ...slot, ability: null } : slot)),
            }
          : bar,
      ),
      bindings: { ...c.bindings, "slot:bar-1-s2": [chord({ code: "KeyQ" }), null] },
    };
    const gladiatorBars = c.bars;
    c = switchClassBars(c, "test");
    expect(c.bars).toEqual(fresh().bars);
    expect(c.bindings["slot:bar-1-s2"]).toEqual(fresh().bindings["slot:bar-1-s2"]);
    // A global key changes while the Test kit plays: Q now jumps.
    c = { ...c, bindings: { ...c.bindings, jump: [chord({ code: "KeyQ" }), null] } };
    c = switchClassBars(c, "gladiator");
    expect(c.bars).toEqual(gladiatorBars);
    // The global key holds, and the slot key it took is left unbound.
    expect(c.bindings.jump[0]).toEqual(chord({ code: "KeyQ" }));
    expect(c.bindings["slot:bar-1-s2"]).toEqual([null, null]);
    expect(c.bindings["slot:bar-1-s1"]).toEqual([chord({ code: "Digit1" }), null]);
    // The Test kit's bars were never changed: nothing is stored for them.
    expect(Object.keys(c.classBars)).toEqual([]);
  });

  it("saves and loads every class's bars", () => {
    const prefs = initial();
    const custom = prefs.profiles[0].config;
    custom.bars = custom.bars.map((bar) => ({ ...bar, vertical: true }));
    prefs.profiles[0].config = switchClassBars(custom, "nightblade");
    const loaded = parsePreferences(JSON.stringify(prefs)).profiles[0].config;
    expect(loaded.barsClass).toBe("nightblade");
    expect(loaded.bars).toEqual(prefs.profiles[0].config.bars);
    expect(loaded.classBars.test.bars).toEqual(custom.bars);
    expect(loaded.classBars.test.slots["slot:bar-1-s1"]).toEqual([chord({ code: "Digit1" }), null]);
    // Saved bars of an unknown class, or of the class in play, are dropped.
    const odd = {
      ...prefs.profiles[0].config,
      classBars: { ...prefs.profiles[0].config.classBars, nope: { bars: [], slots: {} } },
    };
    expect(Object.keys(validateConfig(odd).classBars)).toEqual(["test"]);
  });

  it("follows the class the engine says the player plays, not while spectating", () => {
    preferences.set(initial());
    const engine = createStore<{ playerClass?: string; spectating?: boolean } | null>(null);
    const stop = installPerClassBars(engine);
    expect(config().barsClass).toBe("test");
    engine.set({ playerClass: "gladiator", spectating: true });
    expect(config().barsClass).toBe("test");
    engine.set({ playerClass: "gladiator" });
    expect(config().barsClass).toBe("gladiator");
    expect(abilities(config()).filter(Boolean)).toEqual(kitOf("gladiator"));
    // Another profile comes into use: its bars follow the class in play.
    preferences.set(initial());
    expect(config().barsClass).toBe("gladiator");
    stop();
    engine.set({ playerClass: "nightblade" });
    expect(config().barsClass).toBe("gladiator");
  });
});
