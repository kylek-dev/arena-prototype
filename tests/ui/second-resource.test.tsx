import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it } from "vitest";
import { CLASSES, SPELLS, type ClassRow, type SpellRow } from "../../web/src/generated/spells.js";
import { initial } from "../../web/src/domain/preferences/schema";
import { finisherMark, secondResource } from "../../web/src/domain/units/second-resource";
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
  // Its own stone trough, and the frame grows by it (unit-frames.css).
  expect(container.querySelector(".unit-frame")!.classList.contains("two-resources")).toBe(true);
  expect(container.querySelector(".second-resource > .second-resource-stone")).not.toBeNull();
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

it("a crowd control icon sits in the socket under its label (auras.css clips it round)", () => {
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
  // The selectors auras.css sizes: the icon and the label are the status's
  // own children.
  expect(status.querySelector(":scope > img.spell-icon")).not.toBeNull();
  expect(status.querySelector(":scope > span")?.textContent).toMatch(/^Stunned /);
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
        name: "PlagueDoctor",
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
