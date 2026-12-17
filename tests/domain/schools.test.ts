import { describe, expect, it } from "vitest";
import {
  adaptSnapshot,
  needsImmediateDelivery,
  type SpellSnapshot,
} from "../../web/src/bridge/snapshot";
import { availability, spellLockout, spellSchool } from "../../web/src/domain/abilities/catalog";
import { SPELL_KEY_LIST } from "../../web/src/domain/casting";
import { SCHOOLS, SPELLS } from "../../web/src/generated/spells.js";
import { snapshot } from "../ui/fixtures";

// Spell schools and per-school lockouts on the HUD (ADR 0107).

const spec = (over: Partial<SpellSnapshot> = {}): SpellSnapshot => ({
  cooldown: 0,
  maxCooldown: 0,
  lockout: 0,
  status: "Ready",
  cost: 0,
  range: 0,
  castTime: 0,
  power: 0,
  ...over,
});

function spells(locked: Partial<Record<string, number>> = {}) {
  return Object.fromEntries(
    SPELL_KEY_LIST.map((key) => [key, spec({ lockout: locked[key] ?? 0 })]),
  ) as Record<(typeof SPELL_KEY_LIST)[number], SpellSnapshot>;
}

describe("spell schools (ADR 0107)", () => {
  it("names every spell's school from the data, None for Break Free", () => {
    const ids = SCHOOLS.map((school) => school.id);
    expect(ids).toContain("Alchemy");
    expect(SCHOOLS.find((school) => school.id === "Martial")?.physical).toBe(true);
    for (const spell of SPELLS) {
      if (spell.school !== null) expect(ids).toContain(spell.school);
    }
    expect(spellSchool("rift_bolt")).toBe("Alchemy");
    expect(spellSchool("mend")).toBe("Nature");
    expect(spellSchool("break_free")).toBe("None");
  });

  it("reads each spell's lockout and refuses a snapshot without one", () => {
    const raw = {
      ...snapshot(),
      maxHealth: 100,
      spells: spells({ rift_bolt: 1.5, pulse: 1.5 }),
    };
    const state = adaptSnapshot(raw);
    expect(spellLockout(state, "rift_bolt")).toBe(1.5);
    expect(spellLockout(state, "mend")).toBe(0);
    const missing = spells();
    delete (missing.pulse as Partial<SpellSnapshot>).lockout;
    expect(() => adaptSnapshot({ ...snapshot(), maxHealth: 100, spells: missing })).toThrow(
      "Invalid spell metadata",
    );
    const negative = spells({ pulse: -1 });
    expect(() => adaptSnapshot({ ...snapshot(), maxHealth: 100, spells: negative })).toThrow(
      "Invalid spell metadata",
    );
  });

  it("says which school is locked and for how long, before any cooldown", () => {
    const all = spells({ rift_bolt: 1.46 });
    all.rift_bolt = { ...all.rift_bolt, cooldown: 3 };
    const state = snapshot({ spells: all });
    expect(availability(state, "rift_bolt")).toBe("Alchemy locked out · 1.5 s");
    expect(availability(state, "mend")).toBe("Ready");
  });

  it("reads the longest lock's school of each unit, a school of the data or null", () => {
    const raw = { ...snapshot(), maxHealth: 100 } as unknown as Record<string, unknown>;
    const player = raw.player as Record<string, unknown>;
    const state = adaptSnapshot({ ...raw, player: { ...player, lockoutSchool: "Nature" } });
    expect(state.player.lockoutSchool).toBe("Nature");
    expect(
      adaptSnapshot({ ...raw, player: { ...player, lockoutSchool: null } }).player.lockoutSchool,
    ).toBeNull();
    expect(() => adaptSnapshot({ ...raw, player: { ...player, lockoutSchool: "Frost" } })).toThrow(
      "Invalid unit lockout school",
    );
  });

  it("delivers a lock, a longer lock, a new school and an end at once, not a countdown", () => {
    const free = snapshot({ spells: spells() });
    const locked = snapshot({ tick: 31, spells: spells({ rift_bolt: 2 }) });
    const later = snapshot({ tick: 32, spells: spells({ rift_bolt: 1.9 }) });
    expect(needsImmediateDelivery(free, locked)).toBe(true);
    expect(needsImmediateDelivery(locked, later)).toBe(false);
    // Locked again for longer (a second interrupt): at once, as cooldowns.
    const relocked = snapshot({ tick: 33, spells: spells({ rift_bolt: 3 }) });
    expect(needsImmediateDelivery(later, relocked)).toBe(true);
    // A unit's longest lock moving to another school relabels its frame.
    const named = (school: string, tick: number) =>
      snapshot({
        tick,
        spells: spells(),
        target: { ...free.target, lockoutRemaining: 30, lockoutSchool: school },
      });
    expect(needsImmediateDelivery(named("Alchemy", 34), named("Nature", 35))).toBe(true);
    expect(needsImmediateDelivery(named("Alchemy", 34), named("Alchemy", 35))).toBe(false);
    expect(needsImmediateDelivery(later, { ...free, tick: 33 })).toBe(true);
  });
});
