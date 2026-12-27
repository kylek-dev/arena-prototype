import { barLayout } from "../../web/src/domain/layout/model";
import { describe, expect, it } from "vitest";
import {
  ABILITY_IDS,
  CROWD_CONTROL_TEST_ABILITIES,
  MAX_BARS,
  newBar,
  offerAbilities,
  place,
  removeAssignment,
} from "../../web/src/domain/action-bars/model";
import {
  bind,
  BindingResolver,
  chord,
  conflicts,
  defaults,
  unsupported,
  label,
  shortLabel,
  mouseButtonCode,
  wheelCode,
} from "../../web/src/domain/bindings/model";
import { layout, move, position } from "../../web/src/domain/layout/model";
import { initial, parsePreferences, validateConfig } from "../../web/src/domain/preferences/schema";
import { importProfiles, profileTransition } from "../../web/src/domain/preferences/profiles";
import { Persistence } from "../../web/src/domain/preferences/persistence";
import { nextTarget, reconcileFocus } from "../../web/src/domain/units/selection";

describe("bindings", () => {
  it("adds Space jump to old profiles without taking existing custom bindings", () => {
    const old = initial().profiles[0].config;
    delete old.bindings.jump;
    expect(validateConfig(old).bindings.jump[0]).toEqual(chord({ code: "Space" }));
    old.bindings["slot:bar-1-s1"] = [chord({ code: "Space" }), null];
    const migrated = validateConfig(old);
    expect(migrated.bindings.jump).toEqual([null, null]);
    expect(migrated.bindings["slot:bar-1-s1"][0]).toEqual(chord({ code: "Space" }));
    migrated.bindings.jump = [null, null];
    expect(validateConfig(migrated).bindings.jump).toEqual([null, null]);
  });
  it("adds autorun defaults to old profiles without taking existing custom bindings", () => {
    const old = initial().profiles[0].config;
    delete old.bindings.autorun;
    expect(validateConfig(old).bindings.autorun).toEqual([
      chord({ code: "NumLock" }),
      chord({ code: "Backquote" }),
    ]);
    old.bindings["slot:bar-1-s1"] = [chord({ code: "Backquote" }), null];
    const migrated = validateConfig(old);
    expect(migrated.bindings.autorun).toEqual([chord({ code: "NumLock" }), null]);
    expect(migrated.bindings["slot:bar-1-s1"][0]).toEqual(chord({ code: "Backquote" }));
    migrated.bindings.autorun = [null, null];
    expect(validateConfig(migrated).bindings.autorun).toEqual([null, null]);
    expect(unsupported(chord({ code: "NumLock" }))).toBeNull();
  });
  it("binds the middle and side mouse buttons and the wheel, never left or right", () => {
    expect([0, 1, 2, 3, 4].map(mouseButtonCode)).toEqual([
      null,
      "MouseMiddle",
      null,
      "Mouse4",
      "Mouse5",
    ]);
    expect(wheelCode({ deltaX: 0, deltaY: -100 })).toBe("WheelUp");
    expect(wheelCode({ deltaX: 0, deltaY: 100 })).toBe("WheelDown");
    // Shift turns the wheel sideways in some browsers.
    expect(wheelCode({ deltaX: -100, deltaY: 0 })).toBe("WheelUp");
    expect(wheelCode({ deltaX: 0, deltaY: 0 })).toBeNull();
    for (const code of ["MouseMiddle", "Mouse4", "Mouse5", "WheelUp", "WheelDown"])
      expect(unsupported(chord({ code }))).toBeNull();
    expect(unsupported(chord({ code: "WheelUp", ctrlKey: true }))).toContain("Reserved");
    const config = initial().profiles[0].config;
    config.bindings["slot:bar-1-s2"] = [chord({ code: "WheelUp", shiftKey: true }), null];
    expect(validateConfig(config).bindings["slot:bar-1-s2"][0]).toEqual(
      chord({ code: "WheelUp", shiftKey: true }),
    );
    expect(label(chord({ code: "MouseMiddle" }))).toBe("Middle mouse");
    expect(label(chord({ code: "WheelDown", shiftKey: true }))).toBe("Shift+Wheel down");
  });
  it("shortens a slot's key to a few characters", () => {
    expect(
      [
        chord({ code: "Digit1" }),
        chord({ code: "KeyE", shiftKey: true }),
        chord({ code: "Numpad5" }),
        chord({ code: "Backquote" }),
        chord({ code: "MouseMiddle" }),
        chord({ code: "Mouse4" }),
        chord({ code: "WheelUp" }),
        chord({ code: "WheelDown", shiftKey: true }),
        chord({ code: "Space" }),
        null,
      ].map(shortLabel),
    ).toEqual(["1", "SE", "N5", "`", "M3", "M4", "WU", "SWD", "Spc", ""]);
  });
  it("requires explicit conflict replacement and preserves the original", () => {
    const bindings = defaults([newBar("one")]);
    const value = chord({ code: "KeyW" });
    expect(conflicts(bindings, value, "back", 1)).toEqual([{ action: "forward", entry: 0 }]);
    expect(bind(bindings, "back", 1, value)).toBe(bindings);
    const changed = bind(bindings, "back", 1, value, true);
    expect(changed.forward[0]).toBeNull();
    expect(changed.back[1]).toEqual(value);
    expect(bindings.forward[0]).not.toBeNull();
  });

  it("keeps a movement action held through alternate and unrelated release", () => {
    let bindings = defaults([newBar("one")]);
    bindings = bind(bindings, "forward", 1, chord({ code: "ArrowUp" }));
    const resolver = new BindingResolver();
    resolver.down(chord({ code: "KeyW" }), bindings);
    resolver.down(chord({ code: "ArrowUp" }), bindings);
    resolver.up("KeyW");
    resolver.up("KeyD");
    expect(resolver.active("forward")).toBe(true);
    resolver.up("ArrowUp");
    expect(resolver.active("forward")).toBe(false);
  });

  it("normalizes modifiers, ignores repeats and releases shifted holds", () => {
    const bindings = bind(
      defaults([newBar("one")]),
      "forward",
      1,
      chord({ code: "KeyE", shiftKey: true }),
    );
    const resolver = new BindingResolver();
    const key = chord({ code: "KeyE", shiftKey: true });
    expect(resolver.down(key, bindings)).toBe("forward");
    expect(resolver.down({ ...key, repeat: true }, bindings)).toBeNull();
    resolver.up("ShiftLeft");
    expect(resolver.active("forward")).toBe(false);
    resolver.down(key, bindings);
    resolver.clear();
    expect(resolver.active("forward")).toBe(false);
  });

  it.each(["F1", "ShiftLeft", "Unidentified"])("rejects unsupported key %s", (code) => {
    expect(unsupported(chord({ code }))).toBeTruthy();
  });

  it("preserves browser shortcuts", () => {
    expect(unsupported(chord({ code: "KeyR", ctrlKey: true }))).toContain("Reserved");
  });

  it("binds Shift+Tab to the previous target by default (it is no longer reserved)", () => {
    expect(unsupported(chord({ code: "Tab", shiftKey: true }))).toBeNull();
    expect(defaults([newBar("one")]).previousTarget[0]).toEqual(
      chord({ code: "Tab", shiftKey: true }),
    );
  });
});

describe("offering new spells (ADR 0064)", () => {
  const abilities = (bar: { slots: { ability: string | null }[] }) =>
    bar.slots.map((slot) => slot.ability);

  it("places the effect test spells after the kit and crowd control on a bar of its own", () => {
    const config = initial().profiles[0].config;
    expect(config.offeredSpells).toEqual([...ABILITY_IDS]);
    expect(abilities(config.bars[0])).toEqual(ABILITY_IDS.slice(0, 12));
    expect(config.bars[1].id).toBe("bar-crowd-control");
    // A bar holds 12: the fixture's crowd control past that (ADR 0111's
    // Test Bowl) stays in the spellbook.
    expect(abilities(config.bars[1])).toEqual(CROWD_CONTROL_TEST_ABILITIES.slice(0, 12));
    // A row above the first (ADR 0202).
    expect(config.bars[1].rows).toBe(1);
    expect(config.bars[1].layout).toEqual(barLayout(1));
    // A saved profile from before the list gets them once, keys included.
    const saved = initial().profiles[0].config;
    saved.bars = [newBar("bar-1")];
    Reflect.deleteProperty(saved, "offeredSpells");
    const migrated = validateConfig(JSON.parse(JSON.stringify(saved)));
    expect(migrated.bars.map(abilities)).toEqual(config.bars.map(abilities));
    expect(migrated.bindings["slot:bar-crowd-control-s1"]).toEqual([null, null]);
    expect(migrated.bindings["slot:bar-1-s1"]?.[0]?.code).toBe("Digit1");
  });

  it("places Break Free once on a profile from before it: slot 5 if empty, else the first empty slot (ADR 0104)", () => {
    const count = (bars: { slots: { ability: string | null }[] }[]) =>
      bars.flatMap((bar) => bar.slots).filter((slot) => slot.ability === "break_free").length;
    const before = () => {
      const saved = initial().profiles[0].config;
      saved.bars = saved.bars.slice(0, 1);
      expect(saved.bars[0].slots[4].ability).toBe("break_free");
      saved.bars[0].slots[4].ability = null;
      return saved;
    };
    // No list of offered spells: slot 5 is empty, so there.
    const old = before();
    Reflect.deleteProperty(old, "offeredSpells");
    const migrated = validateConfig(JSON.parse(JSON.stringify(old)));
    expect(migrated.bars[0].slots[4].ability).toBe("break_free");
    expect(count(migrated.bars)).toBe(1);
    // Slot 5 taken: the first empty slot instead, nothing overwritten. A
    // profile whose list predates Break Free gets the same.
    for (const listed of [false, true]) {
      const busy = before();
      const sixth = busy.bars[0].slots[5].ability;
      busy.bars[0].slots[4].ability = sixth;
      busy.bars[0].slots[5].ability = null;
      if (listed) busy.offeredSpells = busy.offeredSpells.filter((id) => id !== "break_free");
      else Reflect.deleteProperty(busy, "offeredSpells");
      const moved = validateConfig(JSON.parse(JSON.stringify(busy)));
      expect(moved.bars[0].slots[4].ability).toBe(sixth);
      expect(moved.bars[0].slots[5].ability).toBe("break_free");
      expect(count(moved.bars)).toBe(1);
    }
    // Once: taken off the bar afterwards, it stays in the spellbook.
    migrated.bars[0].slots[4].ability = null;
    const again = validateConfig(JSON.parse(JSON.stringify(migrated)));
    expect(count(again.bars)).toBe(0);
  });

  it("never offers a spell twice, and leaves what finds no slot in the spellbook", () => {
    const config = initial().profiles[0].config;
    config.bars[0].slots[5].ability = null;
    config.bars = config.bars.slice(0, 1);
    const again = validateConfig(JSON.parse(JSON.stringify(config)));
    expect(again.bars).toHaveLength(1);
    expect(again.bars[0].slots[5].ability).toBeNull();
    // Nor does a current profile cut down to Pulse get the kit back.
    config.bars[0].slots = config.bars[0].slots.map((slot, index) =>
      index === 0 ? slot : { ...slot, ability: null },
    );
    const cut = validateConfig(JSON.parse(JSON.stringify(config)));
    expect(cut.bars[0].slots.filter((slot) => slot.ability !== null)).toHaveLength(1);
    // A new bar's ids never clash with any existing slot.
    const squatter = newBar("bar-1");
    squatter.slots[4].id = "bar-crowd-control-s5";
    expect(offerAbilities([squatter], ["pulse"])[1].id).toBe("bar-crowd-control-2");

    const full = Array.from({ length: MAX_BARS }, (_, index) => {
      const bar = newBar(`full-${index}`);
      bar.slots = bar.slots.map((slot) => ({ ...slot, ability: "pulse" as const }));
      return bar;
    });
    full[0].slots[11].ability = null;
    const offered = offerAbilities(full, ["pulse"]);
    expect(offered).toHaveLength(MAX_BARS);
    expect(offered[0].slots[11].ability).toBe("rift_bolt");
    expect(full[0].slots[11].ability, "the input is not changed").toBeNull();
  });
});

describe("slot transactions", () => {
  it("removes only a matching source assignment and preserves slot bindings/identity", () => {
    const bars = [newBar("one")];
    const removed = removeAssignment(bars, "one-s1", "pulse");
    expect(removed[0].slots[0]).toEqual({ id: "one-s1", ability: null });
    expect(bars[0].slots[0].ability).toBe("pulse");
    expect(removeAssignment(bars, "missing", "pulse")).toBe(bars);
  });
  it("copies from catalog, moves, swaps and removes without mutation", () => {
    const bars = [newBar("one")];
    // The shared kit, then Break Free, every playable class's (ADR 0104).
    expect(bars[0].slots.slice(0, 5).map((s) => s.ability)).toEqual([
      "pulse",
      "rift_bolt",
      "quell",
      "mend",
      "break_free",
    ]);
    const copied = place(bars, "one-s6", { ability: "pulse" });
    expect(copied[0].slots[5].ability).toBe("pulse");
    const moved = place(bars, "one-s6", { ability: "pulse", source: "one-s1" });
    expect(moved[0].slots[0].ability).toBeNull();
    expect(moved[0].slots[5].ability).toBe("pulse");
    const swapped = place(copied, "one-s6", { ability: "pulse", source: "one-s1" });
    expect(swapped[0].slots[0].ability).toBe("pulse");
    const explicitCopy = place(bars, "one-s7", { ability: "pulse", source: "one-s1", copy: true });
    expect(explicitCopy[0].slots[0].ability).toBe("pulse");
    expect(bars[0].slots[5].ability).toBeNull();
  });

  it("treats stale, invalid and self drops as no-ops", () => {
    const bars = [newBar("one")];
    expect(place(bars, "missing", { ability: "pulse" })).toBe(bars);
    expect(place(bars, "one-s5", { ability: "pulse", source: "one-s6" })).toBe(bars);
    expect(place(bars, "one-s1", { ability: "pulse", source: "one-s1" })).toBe(bars);
  });

  it("migrates legacy single-spell profiles by filling slots 2-4 and Digit2-Digit4 when free", () => {
    // A profile from before the kit had more than Pulse, or a list of
    // offered spells: one bar with Pulse alone.
    const legacy = initial().profiles[0].config;
    legacy.bars = legacy.bars.slice(0, 1);
    legacy.bars[0].slots = legacy.bars[0].slots.map((slot, index) =>
      index === 0 ? slot : { ...slot, ability: null },
    );
    Reflect.deleteProperty(legacy, "offeredSpells");
    legacy.bindings["slot:bar-1-s2"] = [null, null];
    legacy.bindings["slot:bar-1-s3"] = [null, null];
    legacy.bindings["slot:bar-1-s4"] = [null, null];
    const migrated = validateConfig(legacy);
    expect(migrated.bars[0].slots.slice(0, 4).map((s) => s.ability)).toEqual([
      "pulse",
      "rift_bolt",
      "quell",
      "mend",
    ]);
    expect(migrated.bindings["slot:bar-1-s2"][0]?.code).toBe("Digit2");
    expect(migrated.bindings["slot:bar-1-s3"][0]?.code).toBe("Digit3");
    expect(migrated.bindings["slot:bar-1-s4"][0]?.code).toBe("Digit4");
  });

  it("never overwrites a legacy profile's slot 5, nor fails on a bar shorter than the kit", () => {
    const legacy = initial().profiles[0].config;
    legacy.bars = legacy.bars.slice(0, 1);
    legacy.bars[0].slots = legacy.bars[0].slots.map((slot, index) => ({
      ...slot,
      ability: index === 0 || index === 4 ? ("pulse" as const) : null,
    }));
    Reflect.deleteProperty(legacy, "offeredSpells");
    const migrated = validateConfig(JSON.parse(JSON.stringify(legacy)));
    expect(migrated.bars[0].slots.slice(0, 6).map((s) => s.ability)).toEqual([
      "pulse",
      "rift_bolt",
      "quell",
      "mend",
      "pulse",
      "break_free",
    ]);
    const short = initial().profiles[0].config;
    short.bars = short.bars.slice(0, 1);
    short.bars[0].slots = short.bars[0].slots.slice(0, 4).map((slot, index) => ({
      ...slot,
      ability: index === 0 ? ("pulse" as const) : null,
    }));
    Reflect.deleteProperty(short, "offeredSpells");
    const kept = validateConfig(JSON.parse(JSON.stringify(short)));
    expect(kept.bars[0].slots.map((s) => s.ability)).toEqual([
      "pulse",
      "rift_bolt",
      "quell",
      "mend",
    ]);
  });
});

describe("layout and identity", () => {
  it("clamps movement and oversized viewport placement", () => {
    expect(move(layout(), -10000, 10000, 800, 600)).toMatchObject({
      x: 0,
      y: 1,
    });
    expect(
      position(layout(1, 1), { width: 200, height: 100 }, { width: 300, height: 200 }),
    ).toEqual({ left: 0, top: 0 });
    expect(
      position(layout(0.5, 0.5), { width: 800, height: 600 }, { width: 200, height: 100 }),
    ).toEqual({ left: 300, top: 250 });
  });

  it("cycles deterministic identities without changing the input list", () => {
    const ids = ["z", "a"];
    expect(nextTarget(ids, null)).toBe("a");
    expect(nextTarget(ids, "a")).toBe("z");
    expect(nextTarget(ids, "z")).toBe("a");
    expect(nextTarget([], null)).toBeNull();
    expect(ids).toEqual(["z", "a"]);
  });

  it("keeps focus by identity, clears on disappearance and reset", () => {
    const units = [{ id: "enemy", name: "Enemy", health: 50, maxHealth: 100 }];
    expect(reconcileFocus("enemy", units)).toBe("enemy");
    expect(reconcileFocus("enemy", [{ ...units[0], health: 25 }])).toBe("enemy");
    expect(reconcileFocus("enemy", [])).toBeNull();
    expect(reconcileFocus("enemy", units, true)).toBeNull();
  });
});

describe("preferences and profiles", () => {
  it("starts unlocked and migrates the old clear-target Escape without overriding custom locks", () => {
    expect(initial().profiles[0].config.assignmentsLocked).toBe(false);
    const old = initial().profiles[0].config;
    delete old.bindings.menu;
    old.bindings.clearTarget = [chord({ code: "Escape" }), null];
    old.assignmentsLocked = true;
    const migrated = validateConfig(old);
    expect(migrated.bindings.menu[0]?.code).toBe("Escape");
    expect(migrated.bindings.clearTarget[0]).toEqual(chord({ code: "Escape", shiftKey: true }));
    expect(migrated.assignmentsLocked).toBe(true);
  });

  it("defaults the cast buffer to 400 ms and keeps saved values within 0-400", () => {
    expect(initial().profiles[0].config.castBufferMs).toBe(400);
    const config = initial().profiles[0].config as Record<string, unknown>;
    for (const [saved, kept] of [
      [undefined, 400],
      ["fast", 400],
      [-50, 0],
      [9999, 400],
      [125.4, 125],
      [0, 0],
    ] as const) {
      expect(validateConfig({ ...config, castBufferMs: saved }).castBufferMs).toBe(kept);
    }
  });

  it("gives unit frames and bars a background opacity, none by default", () => {
    const fresh = initial().profiles[0].config;
    expect(fresh.frames.player.background).toBe(0);
    expect(fresh.frames.opponents.background).toBe(0);
    expect(fresh.bars[0].layout.background).toBe(0);
    // Frames that draw no background carry no setting.
    expect(fresh.frames.chat.background).toBeUndefined();
    expect(fresh.frames.castBar.background).toBeUndefined();
    // Profiles from before the setting take the new defaults.
    const old = JSON.parse(JSON.stringify(fresh));
    delete old.frames.player.background;
    delete old.bars[0].layout.background;
    const migrated = validateConfig(old);
    expect(migrated.frames.player.background).toBe(0);
    expect(migrated.bars[0].layout.background).toBe(0);
    // Saved values stay, within 0-1.
    old.frames.target.background = 0.8;
    old.frames.focus.background = 7;
    old.bars[0].layout.background = 0.3;
    old.frames.chat.background = 0.4;
    const saved = validateConfig(old);
    expect(saved.frames.target.background).toBe(0.8);
    expect(saved.frames.focus.background).toBe(1);
    expect(saved.bars[0].layout.background).toBe(0.3);
    expect(saved.frames.chat.background).toBeUndefined();
  });
  it("moves a target frame still at an old default beside the wider player frame", () => {
    const target = initial().profiles[0].config.frames.target;
    const old = { frames: { target } };
    for (const x of [0.19, 0.55]) {
      old.frames.target = { ...target, x, y: 0.04 };
      // Where it went before ADR 0202: the rest of its layout is as old.
      expect(validateConfig(old).frames.target).toEqual({ ...target, x: 0.32, y: 0.17 });
    }
    // One the player placed stays.
    old.frames.target = { ...old.frames.target, x: 0.2 };
    expect(validateConfig(old).frames.target.x).toBe(0.2);
  });
  it("shows unit frame portraits unless the profile hid them, per frame", () => {
    const config = initial().profiles[0].config;
    for (const role of ["player", "target", "focus", "team", "opponents"] as const)
      expect(config.frames[role].portrait).toBe(true);
    expect(config.frames.chat.portrait).toBeUndefined();
    const old = JSON.parse(JSON.stringify(config));
    delete old.frames.player.portrait;
    old.frames.target.portrait = false;
    old.frames.chat.portrait = false;
    const loaded = validateConfig(old);
    expect(loaded.frames.player.portrait).toBe(true);
    expect(loaded.frames.target.portrait).toBe(false);
    expect(loaded.frames.chat.portrait).toBeUndefined();
  });
  it("keeps a known font, the first pair by default", () => {
    const config = initial().profiles[0].config;
    expect(config.font).toBe("marcellus");
    expect(validateConfig({ ...config, font: undefined }).font).toBe("marcellus");
    expect(validateConfig({ ...config, font: "inter" }).font).toBe("inter");
    expect(validateConfig({ ...config, font: "papyrus" }).font).toBe("marcellus");
  });
  it("keeps the interface scale within 60-160%, 100% by default", () => {
    const config = initial().profiles[0].config;
    expect(config.uiScale).toBe(1);
    expect(validateConfig({ ...config, uiScale: undefined }).uiScale).toBe(1);
    expect(validateConfig({ ...config, uiScale: 1.25 }).uiScale).toBe(1.25);
    expect(validateConfig({ ...config, uiScale: 9 }).uiScale).toBe(1.6);
    expect(validateConfig({ ...config, uiScale: "big" }).uiScale).toBe(1);
  });
  it("colours auras by dispel type only when the profile turned it on (ADR 0105)", () => {
    const config = initial().profiles[0].config;
    expect(config.auraDispelColours).toBe(false);
    // Profiles saved before the option keep the old edges.
    expect(validateConfig({ ...config, auraDispelColours: undefined }).auraDispelColours).toBe(
      false,
    );
    expect(validateConfig({ ...config, auraDispelColours: "yes" }).auraDispelColours).toBe(false);
    const on = validateConfig({ ...config, auraDispelColours: true });
    expect(on.auraDispelColours).toBe(true);
    // It persists: saved through the store and read back, it holds.
    const saved: string[] = [];
    const persistence = new Persistence(
      {
        getItem: () => null,
        setItem: (_, v) => {
          saved.push(v);
        },
      },
      () => {},
    );
    const prefs = initial();
    persistence.schedule({
      ...prefs,
      profiles: [{ ...prefs.profiles[0], config: on }],
    });
    persistence.flush();
    expect(parsePreferences(saved[0]).profiles[0].config.auraDispelColours).toBe(true);
  });
  it("shows empty action bar slots unless the profile turned them off", () => {
    const config = initial().profiles[0].config;
    expect(config.showEmptySlots).toBe(true);
    expect(validateConfig({ ...config, showEmptySlots: undefined }).showEmptySlots).toBe(true);
    expect(validateConfig({ ...config, showEmptySlots: false }).showEmptySlots).toBe(false);
  });
  it("does not steal a custom Escape binding while adding the menu action", () => {
    const old = initial().profiles[0].config;
    delete old.bindings.menu;
    old.bindings.clearFocus = [chord({ code: "Escape" }), null];
    const migrated = validateConfig(old);
    expect(migrated.bindings.menu).toEqual([null, null]);
    expect(migrated.bindings.clearFocus[0]?.code).toBe("Escape");
  });
  it("round trips defaults and migrates the known pre-profile schema", () => {
    expect(parsePreferences(JSON.stringify(initial()))).toEqual(initial());
    expect(
      parsePreferences(JSON.stringify({ version: 0, config: initial().profiles[0].config }))
        .profiles[0].name,
    ).toBe("Migrated");
  });

  it("bounds corrupt layouts, removes stale abilities/actions, deduplicates slots", () => {
    const c = initial().profiles[0].config;
    const config = validateConfig({
      ...c,
      bars: [
        {
          ...c.bars[0],
          rows: 100,
          slots: [
            { id: "a", ability: "imaginary" },
            { id: "a", ability: "pulse" },
          ],
        },
      ],
      frames: { player: { x: -5, y: 100, scale: Infinity } },
      bindings: { fake: [] },
    });
    expect(config.bars[0].slots).toEqual([{ id: "a", ability: null }]);
    expect(config.bars[0].rows).toBe(1);
    expect(config.frames.player).toMatchObject({ x: 0, y: 1, scale: 1 });
    expect(config.bindings.fake).toBeUndefined();
  });

  it("rejects malformed, future, oversized and duplicate profile payloads", () => {
    expect(() => parsePreferences("{")).toThrow();
    expect(() => parsePreferences('{"version":99}')).toThrow("another version");
    expect(() => parsePreferences("x".repeat(200001))).toThrow("large");
    const p = initial();
    p.profiles.push(p.profiles[0]);
    expect(() => parsePreferences(JSON.stringify(p))).toThrow("not a profile file");
  });

  it("creates, switches, renames, duplicates, restores and deletes profiles", () => {
    let p = profileTransition(initial(), {
      type: "create",
      id: "two",
      name: "Second",
    });
    expect(p.active).toBe("two");
    p = profileTransition(p, { type: "rename", name: "Practice" });
    p = profileTransition(p, { type: "duplicate", id: "three", name: "Copy" });
    expect(p.profiles[2].config).toEqual(p.profiles[1].config);
    expect(p.profiles[2].config).not.toBe(p.profiles[1].config);
    p = profileTransition(p, { type: "select", id: "two" });
    p = profileTransition(p, { type: "restore" });
    p = profileTransition(p, { type: "delete", id: "two" });
    expect(p.active).toBe("default");
    expect(() => profileTransition(initial(), { type: "delete", id: "default" })).toThrow();
    expect(() =>
      profileTransition(initial(), {
        type: "create",
        id: "default",
        name: "Other",
      }),
    ).toThrow();
  });

  it("imports without overwriting profiles or duplicate names", () => {
    const p = importProfiles(initial(), initial(), () => "fresh");
    expect(p.profiles.map((v) => v.name)).toEqual(["Default", "Default (2)"]);
    expect(p.profiles.map((v) => v.id)).toEqual(["default", "fresh"]);
  });

  it("preserves invalid and unknown storage until explicit recovery", () => {
    let raw = '{"version":200}';
    const messages: string[] = [];
    const storage = {
      getItem: () => raw,
      setItem: (_: string, value: string) => {
        raw = value;
      },
    };
    const persistence = new Persistence(storage, (m) => messages.push(m));
    expect(persistence.load()).toEqual(initial());
    persistence.schedule(initial());
    persistence.flush();
    expect(raw).toBe('{"version":200}');
    persistence.enableWrites();
    expect(JSON.parse(raw).version).toBe(1);
    expect(messages[0]).toContain("the saved copy is kept");
  });

  it("coalesces pending changes and reports quota/storage failures", () => {
    const saved: string[] = [],
      messages: string[] = [];
    const persistence = new Persistence(
      {
        getItem: () => null,
        setItem: (_, v) => {
          saved.push(v);
        },
      },
      (m) => messages.push(m),
    );
    persistence.schedule(initial());
    const latest = profileTransition(initial(), {
      type: "rename",
      name: "Latest",
    });
    persistence.schedule(latest);
    persistence.flush();
    expect(saved).toHaveLength(1);
    expect(JSON.parse(saved[0]).profiles[0].name).toBe("Latest");
    const unavailable = new Persistence(
      {
        getItem: () => {
          throw Error("denied");
        },
        setItem: () => {},
      },
      (m) => messages.push(m),
    );
    unavailable.load();
    expect(unavailable.blocked).toBe(true);
    const quota = new Persistence(
      {
        getItem: () => null,
        setItem: () => {
          throw Error("quota");
        },
      },
      (m) => messages.push(m),
    );
    quota.schedule(initial());
    quota.flush();
    expect(messages.at(-1)).toContain("could not be saved");
  });
});
