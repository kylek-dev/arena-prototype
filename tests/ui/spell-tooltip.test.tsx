// Spell tooltips rendered from synthetic data (ADR 0121): the same layout
// for every spell, its text and facts from the row alone.
import { cleanup, render } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";
import type { SpellRow } from "../../web/src/domain/casting";
import { SpellTooltip } from "../../web/src/features/abilities/SpellDetails";

afterEach(cleanup);

function spell(overrides: Partial<SpellRow>): SpellRow {
  return {
    id: "pulse",
    index: 0,
    name: "Fixture",
    icon: null,
    class: "test",
    target: "Enemy",
    resource: "Mana",
    cost: 7,
    castMs: 0,
    cooldownMs: 6000,
    gcd: "Normal",
    gcdMs: null,
    rangeMm: 30_000,
    minRangeMm: 0,
    castWhileMoving: true,
    school: "Alchemy",
    weapon: false,
    usableWhile: [],
    effects: [],
    conditions: [],
    groundRadiusMm: null,
    dispel: null,
    ...overrides,
  };
}

/** The card as text: its title, description and each fact as `label: value`. */
function card(row: SpellRow, pool = 30_000) {
  const { container } = render(
    <SpellTooltip spell={row} context={{ pool }} status="Ready" footer="Drag to place." />,
  );
  const root = container.querySelector(".tooltip-card");
  return {
    classes: root?.className,
    title: root?.querySelector(".tooltip-heading strong")?.textContent,
    description: root?.querySelector(".tooltip-description")?.textContent,
    facts: [...(root?.querySelectorAll(".tooltip-facts > div") ?? [])].map(
      (row) => `${row.querySelector("dt")?.textContent}: ${row.querySelector("dd")?.textContent}`,
    ),
    status: root?.querySelector(".tooltip-status")?.textContent,
  };
}

it("renders a ground blast's template, area and facts", () => {
  expect(
    card(
      spell({
        name: "Fixture Blast",
        target: "Ground",
        groundRadiusMm: 5000,
        resource: "Energy",
        cost: 25,
        tooltip: "Blast {area} for {damage} {category} damage.",
        effects: [{ type: "Damage", amount: 1500, categories: ["Shadow"] }],
        area: {
          shape: { type: "AtPoint", radiusMm: 5000 },
          affects: "Enemies",
          maxTargets: 3,
        },
      }),
    ),
  ).toEqual({
    classes: "tooltip-card spell-tooltip",
    title: "Fixture Blast",
    description:
      "Ground target, radius 5 m. Blast up to 3 enemies within 5 m of the point for 1,500 Shadow damage.",
    facts: [
      "Cost: 25 Energy",
      "Cast: Instant",
      "Cooldown: 6 s",
      "Range: 30 m",
      "School: Alchemy",
      "Area: Up to 3 enemies within 5 m of the point",
    ],
    status: "Ready",
  });
});

it("renders a control with its kind, diminishing returns, break rule and dispel type", () => {
  expect(
    card(
      spell({
        name: "Fixture Fear",
        castMs: 1500,
        dispel: "Magic",
        tooltip: "Test spell · {control}. Flee for {duration}; {breaks}.",
        effects: [
          {
            type: "ApplyCC",
            category: "Fear",
            durationMs: 4000,
            breaks: { type: "Threshold", percent: 15, graceMs: 500 },
            dr: "Incapacitate",
          },
        ],
      }),
    ),
  ).toEqual({
    classes: "tooltip-card spell-tooltip",
    title: "Fixture Fear",
    description:
      "Test spell · fear. Flee for 4 seconds; it breaks after 0.5 s once damage reaches 15% of their maximum health.",
    facts: [
      "Cost: 7 Mana",
      "Cast: 1.5 s",
      "Cooldown: 6 s",
      "Range: 30 m",
      "School: Alchemy",
      "Dispel: Magic",
      "Diminishing returns: Incapacitate",
    ],
    status: "Ready",
  });
});

it("renders a shield sized by the caster's health at the reader's pool, without a template", () => {
  const ward = spell({
    name: "Fixture Ward",
    target: "Self",
    rangeMm: 0,
    resource: "None",
    cost: 0,
    school: null,
    dispel: "None",
    charges: 2,
    effects: [
      {
        type: "Shield",
        amount: 0,
        durationMs: 8000,
        scale: { type: "CasterMaxHealth", percent: 20 },
      },
    ],
  });
  const at = card(ward, 40_000);
  expect(at.description).toBe("Absorbs 8,000 damage for 8 seconds. 2 charges.");
  expect(at.facts).toEqual([
    "Cost: None",
    "Cast: Instant",
    "Cooldown: 6 s · 2 charges",
    "Range: Self",
    "School: None",
    "Dispel: Cannot be dispelled",
  ]);
});
