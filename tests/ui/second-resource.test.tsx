import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it } from "vitest";
import { CLASSES, SPELLS, type ClassRow, type SpellRow } from "../../web/src/generated/spells.js";
import { initial } from "../../web/src/domain/preferences/schema";
import {
  classUses,
  costMark,
  finisherMark,
  secondResource,
  spendMark,
  thresholdMark,
} from "../../web/src/domain/units/second-resource";
import { UnitFrame } from "../../web/src/features/unit-frames/UnitFrame";
import { persistence, preferences, updateConfig } from "../../web/src/state/config";

beforeEach(() => preferences.set(initial()));
afterEach(() => {
  cleanup();
  clearTimeout(persistence.timer);
});

const classRow = (id: string) => CLASSES.find((row) => row.id === id) as ClassRow;
const nightblade = classRow("nightblade");
const gladiator = classRow("gladiator");

/** A Nightblade at 80 Energy and `dread` Dread, maxima from the data. */
function nightbladeUnit(dread: number, classId: string | undefined = "nightblade") {
  const [energy, dreadKind] = nightblade.resources;
  return {
    id: "nb",
    name: "Nightblade",
    health: 20_000,
    maxHealth: nightblade.healthPool,
    resource: 80,
    maxResource: energy.max,
    resources: [
      { id: energy.id, value: 80, max: energy.max },
      { id: dreadKind.id, value: dread, max: dreadKind.max },
    ],
    ...(classId ? { classId } : {}),
  };
}

it("the data gives the Nightblade Energy then Dread, and its finishers open at 40 Dread", () => {
  expect(nightblade.resources.map((r) => r.id)).toEqual(["Energy", "Dread"]);
  const least = Math.min(
    ...SPELLS.filter(
      (spell) => nightblade.kit.includes(spell.index) && spell.spendAll?.resource === "Dread",
    ).map((spell) => spell.spendAll!.min),
  );
  expect(least).toBe(40);
  expect(finisherMark("nightblade", "Dread", 100)).toEqual({ min: 40, percent: 40 });
  // The mark is a share of the pool.
  expect(finisherMark("nightblade", "Dread", 200)).toEqual({ min: 40, percent: 20 });
});

it("a frame shows a second bar for a two-resource unit, with its values and a mark from the data", () => {
  const { container } = render(<UnitFrame role="target" unit={nightbladeUnit(25)} />);
  // The frame painted with a third trough (unit-frame-art.css, `.two-resources`).
  expect(container.querySelector(".unit-frame")!.classList.contains("two-resources")).toBe(true);
  expect(
    container.querySelector(
      ".unit-frame.two-resources > .second-resource > .second-resource-track",
    ),
  ).not.toBeNull();
  const second = screen.getByRole("meter", { name: "target Dread" });
  expect(second.classList.contains("second-resource-track")).toBe(true);
  expect(second.getAttribute("data-resource")).toBe("Dread");
  expect(second.getAttribute("aria-valuemin")).toBe("0");
  expect(second.getAttribute("aria-valuemax")).toBe("100");
  expect(second.getAttribute("aria-valuenow")).toBe("25");
  expect(second.getAttribute("aria-valuetext")).toBe("25/100");
  expect(second.querySelector(".bar-value")?.textContent).toBe("25/100");
  expect((second.querySelector(".second-resource-fill") as HTMLElement).style.width).toBe("25%");
  const mark = second.querySelector(".resource-mark") as HTMLElement;
  expect(mark.style.left).toBe("40%");
  // Below the finishers' least, the mark is not lit.
  expect(second.classList.contains("ready")).toBe(false);
  // The primary bar is unchanged: Energy.
  const primary = screen.getByRole("meter", { name: "target resource" });
  expect(primary.getAttribute("aria-valuenow")).toBe("80");
  expect(primary.querySelector(".resource-mark")).toBeNull();
});

it("the mark lights once the bar reaches it, and an unnamed class finds it by the resource", () => {
  render(<UnitFrame role="player" unit={nightbladeUnit(40, undefined)} />);
  const second = screen.getByRole("meter", { name: "player Dread" });
  expect(second.classList.contains("ready")).toBe(true);
  expect((second.querySelector(".resource-mark") as HTMLElement).style.left).toBe("40%");
});

it("the second bar's text follows the bar text setting", () => {
  updateConfig((c) => ({ ...c, barText: { ...c.barText, style: "percent" } }));
  render(<UnitFrame role="focus" unit={nightbladeUnit(50)} />);
  const second = screen.getByRole("meter", { name: "focus Dread" });
  expect(second.getAttribute("aria-valuetext")).toBe("50%");
  expect(second.querySelector(".bar-value")?.textContent).toBe("50%");
});

it("one-resource units and units without resources show no second bar", () => {
  const [momentum] = gladiator.resources;
  expect(gladiator.resources).toHaveLength(1);
  const glad = {
    id: "gl",
    name: "Gladiator",
    health: 20_000,
    maxHealth: gladiator.healthPool,
    resource: 30,
    maxResource: momentum.max,
    resources: [{ id: momentum.id, value: 30, max: momentum.max }],
    classId: "gladiator",
  };
  const { container } = render(
    <>
      <UnitFrame role="player" unit={glad} />
      <UnitFrame role="target" unit={{ id: "old", name: "Old", health: 5, maxHealth: 10 }} />
      <UnitFrame role="focus" unit={null} />
    </>,
  );
  expect(container.querySelector(".second-resource-track")).toBeNull();
  expect(container.querySelector(".second-resource")).toBeNull();
  for (const frame of container.querySelectorAll(".unit-frame"))
    expect(frame.classList.contains("two-resources")).toBe(false);
  expect(container.querySelector(".resource-mark")).toBeNull();
  expect(secondResource(glad)).toBeNull();
  expect(secondResource(null)).toBeNull();
});

it("a resource the class never uses shows no second bar: the Test kit's Toxicity on the training dummies", () => {
  const test = classRow("test");
  expect(test.resources.map((r) => r.id)).toEqual(["Mana", "Toxicity"]);
  expect(classUses("test", "Toxicity")).toBe(false);
  const dummy = {
    id: "dummy",
    name: "Training Dummy",
    health: 30_000,
    maxHealth: test.healthPool,
    resource: 100,
    maxResource: 100,
    resources: [
      { id: "Mana", value: 100, max: 100 },
      { id: "Toxicity", value: 0, max: 100 },
    ],
    classId: "test",
  };
  expect(secondResource(dummy)).toBeNull();
  const { container } = render(<UnitFrame role="opponent" unit={dummy} />);
  expect(container.querySelector(".second-resource")).toBeNull();
  expect(container.querySelector(".unit-frame")?.classList.contains("two-resources")).toBe(false);
  // A unit of no known class (a layout sample) keeps it.
  const { classId: _, ...sample } = dummy;
  expect(secondResource(sample)?.id).toBe("Toxicity");
});

it("every shipped class with a second resource uses it, so its frame shows the bar", () => {
  const shown = CLASSES.filter((row) => row.resources.length >= 2 && row.id !== "test");
  expect(shown.map((row) => row.id)).toEqual(
    expect.arrayContaining(["nightblade", "necromancer", "plaguedoctor"]),
  );
  for (const row of shown)
    expect([row.id, classUses(row.id, row.resources[1].id)]).toEqual([row.id, true]);
});

it("a class uses a resource its passive keys on or an aura builds, and not one nothing names", () => {
  const base = classRow("nightblade");
  const row = (resources: ClassRow["resources"], passives: ClassRow["passives"] = []) =>
    ({ ...base, id: "x", kit: [], resources, passives }) as ClassRow;
  const kinds = (extra: object) =>
    [
      { id: "Mana", max: 100, start: 100 },
      { id: "Ire", max: 100, start: 0, ...extra },
    ] as ClassRow["resources"];
  expect(classUses("x", "Ire", [row(kinds({}))], SPELLS)).toBe(false);
  expect(
    classUses("x", "Ire", [row(kinds({ auraGains: [{ ability: "grit", amount: 5 }] }))], SPELLS),
  ).toBe(true);
  const keyed = [
    { ...base.passives[0], threshold: { resource: "Ire", atLeast: 50, ability: "grit" } },
  ] as ClassRow["passives"];
  expect(classUses("x", "Ire", [row(kinds({}), keyed)], SPELLS)).toBe(true);
  // A resource the class does not list, and a class the tables do not know.
  expect(classUses("x", "Rage", [row(kinds({}))], SPELLS)).toBe(false);
  expect(classUses("unknown", "Ire", [row(kinds({}))], SPELLS)).toBe(true);
});

it("low resource stays on the primary bar only", () => {
  const { container } = render(<UnitFrame role="player" unit={nightbladeUnit(0)} />);
  // Energy at 80% is not low, though Dread is empty.
  expect(container.querySelector(".unit-frame")!.classList.contains("low-resource")).toBe(false);
});

it("no mark when no finisher spends the resource, when classes share it, or at 0 or the whole pool", () => {
  const row = (id: string, resources: string[], kit: number[]) =>
    ({
      id,
      resources: resources.map((r) => ({ id: r, max: 100, start: 0 })),
      kit,
    }) as unknown as ClassRow;
  const spell = (index: number, spendAll?: { resource: string; min: number }) =>
    ({ index, ...(spendAll ? { spendAll } : {}) }) as SpellRow;
  const classes = [row("a", ["Mana", "Ire"], [1, 2]), row("b", ["Mana", "Toxicity"], [3])];
  const spells = [
    spell(1, { resource: "Ire", min: 30 }),
    spell(2, { resource: "Ire", min: 60 }),
    spell(3),
  ] as unknown as typeof SPELLS;
  expect(finisherMark("a", "Ire", 100, classes, spells)).toEqual({ min: 30, percent: 30 });
  expect(finisherMark(undefined, "Ire", 100, classes, spells)).toEqual({ min: 30, percent: 30 });
  expect(finisherMark("b", "Toxicity", 100, classes, spells)).toBeNull();
  // Mana is in both classes: without the unit's class, no class's mark.
  const shared = [...spells, spell(4, { resource: "Mana", min: 10 })] as unknown as typeof SPELLS;
  classes[1] = row("b", ["Mana", "Toxicity"], [3, 4]);
  expect(finisherMark(undefined, "Mana", 100, classes, shared)).toBeNull();
  expect(finisherMark("b", "Mana", 100, classes, shared)).toEqual({ min: 10, percent: 10 });
  expect(finisherMark("a", "Ire", 30, classes, spells)).toBeNull();
  expect(
    finisherMark("a", "Ire", 100, classes, [spell(1, { resource: "Ire", min: 0 })] as never),
  ).toBeNull();
  expect(finisherMark("missing", "Ire", 100, classes, spells)).toBeNull();
});

/** A Riftcaller at `flux` Flux, its only resource, from the data. */
function riftcallerUnit(flux: number) {
  const [fluxKind] = classRow("riftcaller").resources;
  return {
    id: "rc",
    name: "Riftcaller",
    health: 20_000,
    maxHealth: classRow("riftcaller").healthPool,
    resource: flux,
    maxResource: fluxKind.max,
    resources: [{ id: fluxKind.id, value: flux, max: fluxKind.max }],
    classId: "riftcaller",
  };
}

it("the Riftcaller's Flux bar marks where Brimming turns on, from its passive", () => {
  const riftcaller = classRow("riftcaller");
  expect(riftcaller.resources.map((r) => r.id)).toEqual(["Flux"]);
  const brimming = riftcaller.passives.find((p) => p.threshold)?.threshold;
  expect(brimming).toEqual({ resource: "Flux", atLeast: 80, ability: "brimming" });
  expect(thresholdMark("riftcaller", "Flux", 100)).toEqual({ min: 80, percent: 80 });
  const { container } = render(<UnitFrame role="target" unit={riftcallerUnit(60)} />);
  // One resource: no second bar; the mark sits on the first.
  expect(container.querySelector(".second-resource")).toBeNull();
  const primary = screen.getByRole("meter", { name: "target resource" });
  expect((primary.querySelector(".resource-mark") as HTMLElement).style.left).toBe("80%");
  expect(primary.classList.contains("ready")).toBe(false);
  cleanup();
  // Brimming: lit once Flux reaches 80.
  render(<UnitFrame role="player" unit={riftcallerUnit(80)} />);
  expect(screen.getByRole("meter", { name: "player resource" }).classList.contains("ready")).toBe(
    true,
  );
});

it("the Sunwarden's Zeal bar marks where White Heat turns on, from its passive", () => {
  const sunwarden = classRow("sunwarden");
  const [zeal] = sunwarden.resources;
  expect(zeal.id).toBe("Zeal");
  const whiteHeat = sunwarden.passives.find((p) => p.threshold)?.threshold;
  expect(whiteHeat).toEqual({ resource: "Zeal", atLeast: 60, ability: "white_heat" });
  expect(thresholdMark("sunwarden", "Zeal", zeal.max)).toEqual({ min: 60, percent: 60 });
  const unit = (value: number) => ({
    id: "sw",
    name: "Sunwarden",
    health: 20_000,
    maxHealth: sunwarden.healthPool,
    resource: value,
    maxResource: zeal.max,
    resources: [{ id: zeal.id, value, max: zeal.max }],
    classId: "sunwarden",
  });
  render(<UnitFrame role="target" unit={unit(59)} />);
  const primary = screen.getByRole("meter", { name: "target resource" });
  expect((primary.querySelector(".resource-mark") as HTMLElement).style.left).toBe("60%");
  expect(primary.classList.contains("ready")).toBe(false);
  cleanup();
  // White Heat: lit once Zeal reaches 60.
  render(<UnitFrame role="player" unit={unit(60)} />);
  expect(screen.getByRole("meter", { name: "player resource" }).classList.contains("ready")).toBe(
    true,
  );
});

it("a threshold mark needs a passive keyed on the resource and a threshold inside the pool", () => {
  const row = (id: string, passives: unknown[]) =>
    ({
      id,
      resources: [{ id: "Ire", max: 100, start: 0 }],
      kit: [],
      passives,
    }) as unknown as ClassRow;
  const keyed = (atLeast: number) => ({
    id: "p",
    name: "P",
    icon: null,
    threshold: { resource: "Ire", atLeast, ability: "x" },
  });
  const classes = [row("a", [keyed(70)]), row("b", [{ id: "q", name: "Q", icon: null }])];
  expect(thresholdMark("a", "Ire", 100, classes)).toEqual({ min: 70, percent: 70 });
  expect(thresholdMark("a", "Ire", 200, classes)).toEqual({ min: 70, percent: 35 });
  expect(thresholdMark("a", "Mana", 100, classes)).toBeNull();
  expect(thresholdMark("b", "Ire", 100, classes)).toBeNull();
  expect(thresholdMark("a", "Ire", 50, classes)).toBeNull();
  expect(thresholdMark("a", "Ire", 0, classes)).toBeNull();
  expect(thresholdMark("c", "Ire", 100, [row("c", [keyed(0)])])).toBeNull();
  // The Nightblade and the Gladiator have none: their first bars stay bare.
  expect(thresholdMark("nightblade", "Energy", 100)).toBeNull();
  expect(thresholdMark("gladiator", "Momentum", 100)).toBeNull();
});

it("a crowd control icon sits in the socket under its seconds (auras.css clips it round)", () => {
  const stunned = {
    ...nightbladeUnit(10),
    auras: [
      {
        spell: "hiltfall" as const,
        kind: "control" as const,
        control: "stun" as const,
        debuff: true,
        remainingTicks: 60,
        durationTicks: 90,
        caster: "Player",
      },
    ],
  };
  const { container } = render(<UnitFrame role="target" unit={stunned} />);
  const status = container.querySelector(".unit-socket > .unit-status.crowd-control")!;
  // The selectors auras.css sizes: the icon and the seconds are the
  // status's own children; the control's name is on the health bar.
  expect(status.querySelector(":scope > img.spell-icon")).not.toBeNull();
  expect(status.querySelector(":scope > span")?.textContent).toBe("2.1");
  expect(container.querySelector(".health-track .bar-value")?.textContent).toBe("Stunned 2.1");
});

it("the PlagueDoctor's frame shows Toxicity on its second bar, with no mark (no spend-all finisher)", () => {
  const plaguedoctor = classRow("plaguedoctor");
  expect(plaguedoctor.resources.map((r) => r.id)).toEqual(["Mana", "Toxicity"]);
  expect(finisherMark("plaguedoctor", "Toxicity", 100)).toBeNull();
  const [mana, toxicity] = plaguedoctor.resources;
  render(
    <UnitFrame
      role="target"
      unit={{
        id: "pd",
        name: "Plague Doctor",
        health: 20_000,
        maxHealth: plaguedoctor.healthPool,
        resource: 90,
        maxResource: mana.max,
        resources: [
          { id: mana.id, value: 90, max: mana.max },
          { id: toxicity.id, value: 35, max: toxicity.max },
        ],
        classId: "plaguedoctor",
      }}
    />,
  );
  const second = screen.getByRole("meter", { name: "target Toxicity" });
  expect(second.getAttribute("aria-valuenow")).toBe("35");
  expect(second.querySelector(".resource-mark")).toBeNull();
});

it("the Bloodbinder's Blood bar is its own (garnet) and marks where its Blood spells open, from its kit", () => {
  const bloodbinder = classRow("bloodbinder");
  const [blood] = bloodbinder.resources;
  expect(bloodbinder.resources.map((r) => r.id)).toEqual(["Blood"]);
  // No finisher and no threshold passive: the least any ability of its
  // kit costs in Blood (Leaden Veins' 4 since 2026-12-21, crowd control
  // paid in Blood), since it pays its other spells in health.
  expect(thresholdMark("bloodbinder", "Blood", blood.max)).toBeNull();
  const kit = new Set(bloodbinder.kit);
  const least = Math.min(
    ...SPELLS.filter((s) => kit.has(s.index) && s.resource === "Blood" && s.cost > 0).map(
      (s) => s.cost,
    ),
  );
  expect(least).toBe(4);
  expect(costMark("bloodbinder", "Blood", blood.max)).toEqual({ min: least, percent: least });
  const unit = (value: number) => ({
    id: "bb",
    name: "Bloodbinder",
    health: 20_000,
    maxHealth: bloodbinder.healthPool,
    resource: value,
    maxResource: blood.max,
    resources: [{ id: blood.id, value, max: blood.max }],
    classId: "bloodbinder",
  });
  const { container } = render(<UnitFrame role="target" unit={unit(least - 1)} />);
  expect(container.querySelector(".second-resource")).toBeNull();
  const primary = screen.getByRole("meter", { name: "target resource" });
  expect(primary.getAttribute("data-resource")).toBe("Blood");
  expect((primary.querySelector(".resource-mark") as HTMLElement).style.left).toBe(`${least}%`);
  expect(primary.classList.contains("ready")).toBe(false);
  cleanup();
  render(<UnitFrame role="player" unit={unit(least)} />);
  expect(screen.getByRole("meter", { name: "player resource" }).classList.contains("ready")).toBe(
    true,
  );
});

it("a cost mark needs a class paying some spells in health and a cost inside the pool", () => {
  const row = (id: string, kit: number[]) =>
    ({
      id,
      resources: [{ id: "Ire", max: 100, start: 0 }],
      kit,
      passives: [],
    }) as unknown as ClassRow;
  const spell = (index: number, extra: Partial<SpellRow>) =>
    ({ index, resource: "None", cost: 0, ...extra }) as SpellRow;
  const spells = [
    spell(0, { healthCost: 900 }),
    spell(1, { resource: "Ire", cost: 25 }),
    spell(2, { resource: "Ire", cost: 15 }),
    spell(3, { resource: "Ire", cost: 100 }),
  ];
  const classes = [row("a", [0, 1, 2]), row("b", [1, 2]), row("c", [0, 3]), row("d", [0])];
  expect(costMark("a", "Ire", 100, classes, spells)).toEqual({ min: 15, percent: 15 });
  expect(costMark("a", "Ire", 50, classes, spells)).toEqual({ min: 15, percent: 30 });
  // No health cost in its kit: no mark (the Gladiator's Momentum, the
  // PlagueDoctor's Toxicity stay bare).
  expect(costMark("b", "Ire", 100, classes, spells)).toBeNull();
  expect(costMark("gladiator", "Momentum", 100)).toBeNull();
  expect(costMark("plaguedoctor", "Toxicity", 100)).toBeNull();
  // The whole pool, nothing costing it, or no pool: none.
  expect(costMark("c", "Ire", 100, classes, spells)).toBeNull();
  expect(costMark("d", "Ire", 100, classes, spells)).toBeNull();
  expect(costMark("a", "Ire", 0, classes, spells)).toBeNull();
  expect(costMark("a", "Mana", 100, classes, spells)).toBeNull();
});

it("the Tidesinger's Cadence bar is its own (cerulean) and marks where its spenders open, from its kit", () => {
  const tidesinger = classRow("tidesinger");
  const [cadence] = tidesinger.resources;
  expect(tidesinger.resources.map((r) => r.id)).toEqual(["Cadence"]);
  // Its beat (Call and Response) keeps the rhythm on Cadence; no finisher,
  // threshold or health cost: the least any ability of its kit costs
  // (Saltmouth's 10).
  expect(tidesinger.passives.some((p) => p.beat?.resource === "Cadence")).toBe(true);
  expect(thresholdMark("tidesinger", "Cadence", cadence.max)).toBeNull();
  expect(costMark("tidesinger", "Cadence", cadence.max)).toBeNull();
  const kit = new Set(tidesinger.kit);
  const least = Math.min(
    ...SPELLS.filter((s) => kit.has(s.index) && s.resource === "Cadence" && s.cost > 0).map(
      (s) => s.cost,
    ),
  );
  expect(least).toBe(10);
  expect(spendMark("tidesinger", "Cadence", cadence.max)).toEqual({ min: least, percent: least });
  const unit = (value: number) => ({
    id: "ts",
    name: "Tidesinger",
    health: 20_000,
    maxHealth: tidesinger.healthPool,
    resource: value,
    maxResource: cadence.max,
    resources: [{ id: cadence.id, value, max: cadence.max }],
    classId: "tidesinger",
  });
  const { container } = render(<UnitFrame role="target" unit={unit(5)} />);
  expect(container.querySelector(".second-resource")).toBeNull();
  const primary = screen.getByRole("meter", { name: "target resource" });
  expect(primary.getAttribute("data-resource")).toBe("Cadence");
  expect((primary.querySelector(".resource-mark") as HTMLElement).style.left).toBe(`${least}%`);
  expect(primary.classList.contains("ready")).toBe(false);
  cleanup();
  render(<UnitFrame role="player" unit={unit(least)} />);
  expect(screen.getByRole("meter", { name: "player resource" }).classList.contains("ready")).toBe(
    true,
  );
});

it("a spend mark needs a beat on the resource and a cost inside the pool", () => {
  const row = (id: string, kit: number[], beat: boolean) =>
    ({
      id,
      resources: [{ id: "Lilt", max: 100, start: 30 }],
      kit,
      passives: beat
        ? [
            {
              id: "p",
              name: "P",
              icon: null,
              beat: { resource: "Lilt", amount: 8, windowMs: 3000 },
            },
          ]
        : [],
    }) as unknown as ClassRow;
  const spell = (index: number, extra: Partial<SpellRow>) =>
    ({ index, resource: "None", cost: 0, ...extra }) as SpellRow;
  const spells = [
    spell(0, { resource: "Lilt", cost: 25 }),
    spell(1, { resource: "Lilt", cost: 15 }),
    spell(2, { resource: "Lilt", cost: 100 }),
  ];
  const classes = [row("a", [0, 1], true), row("b", [0, 1], false), row("c", [2], true)];
  expect(spendMark("a", "Lilt", 100, classes, spells)).toEqual({ min: 15, percent: 15 });
  expect(spendMark("a", "Lilt", 50, classes, spells)).toEqual({ min: 15, percent: 30 });
  // No beat: no mark (the Gladiator's Momentum, the Necromancer's
  // Suffering stay bare).
  expect(spendMark("b", "Lilt", 100, classes, spells)).toBeNull();
  expect(spendMark("gladiator", "Momentum", 100)).toBeNull();
  expect(spendMark("necromancer", "Suffering", 100)).toBeNull();
  // The whole pool, no pool, or another resource: none.
  expect(spendMark("c", "Lilt", 100, classes, spells)).toBeNull();
  expect(spendMark("a", "Lilt", 0, classes, spells)).toBeNull();
  expect(spendMark("a", "Mana", 100, classes, spells)).toBeNull();
});

it("the Wildkeeper's Life Essence bar is its own (pale lichen) and bare: no finisher, threshold, health cost or beat", () => {
  const wildkeeper = classRow("wildkeeper");
  const [essence] = wildkeeper.resources;
  expect(wildkeeper.resources.map((r) => r.id)).toEqual(["LifeEssence"]);
  // It regenerates and spends as it goes; none of the marks' patterns
  // applies, so the bar stays bare (proposed, docs/classes/wildkeeper.md).
  expect(finisherMark("wildkeeper", "LifeEssence", essence.max)).toBeNull();
  expect(thresholdMark("wildkeeper", "LifeEssence", essence.max)).toBeNull();
  expect(costMark("wildkeeper", "LifeEssence", essence.max)).toBeNull();
  expect(spendMark("wildkeeper", "LifeEssence", essence.max)).toBeNull();
  const unit = {
    id: "wk",
    name: "Wildkeeper",
    health: 20_000,
    maxHealth: wildkeeper.healthPool,
    resource: essence.start,
    maxResource: essence.max,
    resources: [{ id: essence.id, value: essence.start, max: essence.max }],
    classId: "wildkeeper",
  };
  const { container } = render(<UnitFrame role="target" unit={unit} />);
  expect(container.querySelector(".second-resource")).toBeNull();
  const primary = screen.getByRole("meter", { name: "target resource" });
  expect(primary.getAttribute("data-resource")).toBe("LifeEssence");
  expect(primary.querySelector(".resource-mark")).toBeNull();
});
