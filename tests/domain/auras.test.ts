import { describe, expect, it } from "vitest";
import { adaptSnapshot, needsImmediateDelivery } from "../../web/src/bridge/snapshot";
import {
  type Aura,
  auraFraction,
  aurasDiffer,
  auraSeconds,
  buffsAndDebuffs,
  controlLabel,
  formatAuraTime,
  losesControl,
  MAX_AURAS,
  priorityControl,
  validateAuras,
} from "../../web/src/domain/units/auras";
import { snapshot, teamSnapshot } from "../ui/fixtures";

const aura = (over: Partial<Aura>): Aura => ({
  spell: "blight",
  kind: "damageOverTime",
  control: null,
  debuff: true,
  remainingTicks: 90,
  durationTicks: 180,
  caster: "Opponent1",
  ...over,
});
const stun = aura({
  spell: "clout",
  kind: "control",
  control: "stun",
  remainingTicks: 40,
  durationTicks: 60,
});
const root = aura({ spell: "thornbind", kind: "control", control: "root", remainingTicks: 100 });
const silence = aura({ spell: "hush", kind: "control", control: "silence", durationTicks: 90 });
const quicken = aura({ spell: "quicken", kind: "movement", debuff: false, caster: "Player" });

describe("auras (ADR 0064)", () => {
  it("validate the engine's shape and bounds", () => {
    expect(validateAuras([stun, quicken])).toEqual([stun, quicken]);
    expect(validateAuras([])).toEqual([]);
    const expiring = { ...stun, remainingTicks: 0, caster: null };
    expect(validateAuras([expiring])).toEqual([expiring]);
    const { control: _, ...withoutControl } = stun;
    expect(() => validateAuras([withoutControl])).toThrow();
    for (const bad of [
      null,
      {},
      [{ ...stun, control: null }],
      [{ ...quicken, control: "stun" }],
      [{ ...stun, control: "sleep" }],
      [{ ...stun, spell: "fireball" }],
      [{ ...stun, kind: "dot" }],
      [{ ...stun, remainingTicks: 61 }],
      [{ ...stun, remainingTicks: -1 }],
      [{ ...stun, remainingTicks: 1.5 }],
      [{ ...stun, durationTicks: 0 }],
      [{ ...stun, debuff: "yes" }],
      [{ ...stun, caster: 3 }],
      Array.from({ length: MAX_AURAS + 1 }, () => stun),
    ]) {
      expect(() => validateAuras(bad)).toThrow("Invalid unit auras");
    }
  });

  it("carry a link as a buff on its bearer's frame (ADR 0113)", () => {
    const bond = aura({ spell: "test_kinbond", kind: "link", debuff: false, caster: "Party1" });
    expect(validateAuras([bond])).toEqual([bond]);
    expect(buffsAndDebuffs([bond, stun]).buffs).toEqual([bond]);
    // A bond lasting until broken is untimed; only a link may be.
    const untimed = { ...bond, untimed: true as const };
    expect(validateAuras([untimed])).toEqual([untimed]);
    expect(() => validateAuras([{ ...stun, untimed: true }])).toThrow("Invalid unit auras");
    expect(() => validateAuras([{ ...bond, untimed: false }])).toThrow("Invalid unit auras");
  });

  it("split buffs from debuffs, crowd control first by severity", () => {
    const { buffs, debuffs } = buffsAndDebuffs([aura({}), root, quicken, silence, stun]);
    expect(buffs).toEqual([quicken]);
    expect(debuffs.map((a) => a.spell)).toEqual(["clout", "hush", "thornbind", "blight"]);
    expect(buffsAndDebuffs(undefined)).toEqual({ buffs: [], debuffs: [] });
  });

  it("pick the most severe crowd control, then the longest", () => {
    expect(priorityControl([root, silence])).toBe(silence);
    expect(priorityControl([root, stun, silence])).toBe(stun);
    const longer = { ...root, remainingTicks: 119 };
    expect(priorityControl([root, longer])).toBe(longer);
    expect(priorityControl([quicken, aura({})])).toBeNull();
    expect(controlLabel("incapacitate")).toBe("Incapacitated");
    expect(losesControl("fear")).toBe(true);
    expect(losesControl("root")).toBe(false);
  });

  it("time and sweep count the current tick", () => {
    expect(auraSeconds({ remainingTicks: 59 }, 30)).toBe(2);
    expect(auraSeconds({ remainingTicks: 29 }, 0)).toBe(1);
    expect(formatAuraTime(125)).toBe("3m");
    expect(formatAuraTime(59.2)).toBe("60");
    expect(formatAuraTime(3)).toBe("3");
    expect(formatAuraTime(2.94)).toBe("3.0");
    expect(formatAuraTime(0.42)).toBe("0.5");
    expect(formatAuraTime(0)).toBe("0");
    expect(auraFraction({ remainingTicks: 60, durationTicks: 60 })).toBe(1);
    expect(auraFraction({ remainingTicks: 0, durationTicks: 59 })).toBeCloseTo(1 / 60);
  });

  it("reach the page on every unit and show at once when they change", () => {
    const base = { ...snapshot(), maxHealth: 100 };
    const raw = {
      ...base,
      player: { ...base.player, auras: [quicken] },
      target: { ...base.target, auras: [stun] },
    };
    const adapted = adaptSnapshot(raw);
    expect(adapted.player.auras).toEqual([quicken]);
    expect(adapted.target.auras).toEqual([stun]);
    expect(() =>
      adaptSnapshot({ ...base, target: { ...base.target, auras: [{ ...stun, control: null }] } }),
    ).toThrow();
    const team = { ...teamSnapshot(3), maxHealth: 100 };
    const roster = team.roster?.map((unit, index) =>
      index === 1 ? { ...unit, auras: [root] } : unit,
    );
    expect(adaptSnapshot({ ...team, roster }).roster?.[1].auras).toEqual([root]);

    const later = { ...adapted, tick: adapted.tick + 1 };
    expect(needsImmediateDelivery(adapted, later)).toBe(false);
    const ticked = {
      ...later,
      target: { ...later.target, auras: [{ ...stun, remainingTicks: 10 }] },
    };
    expect(needsImmediateDelivery(adapted, ticked), "time alone waits").toBe(false);
    const gone = { ...later, target: { ...later.target, auras: [] } };
    expect(needsImmediateDelivery(adapted, gone)).toBe(true);
    expect(aurasDiffer([stun], [{ ...stun, caster: "Player" }])).toBe(true);
    expect(aurasDiffer([stun], [{ ...stun, remainingTicks: 59 }]), "a refresh").toBe(true);
    expect(aurasDiffer([stun], [{ ...stun, remainingTicks: 39 }])).toBe(false);
  });
});
