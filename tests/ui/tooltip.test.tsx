import { act, cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, onTestFinished } from "vitest";
import { Hint, TooltipCard, TooltipProvider } from "../../web/src/ui/Tooltip";
import { SpellDetails } from "../../web/src/features/abilities/SpellDetails";
import { ActionSlot } from "../../web/src/features/action-bars/ActionSlot";
import { Spellbook } from "../../web/src/features/spellbook/Spellbook";
import { initial } from "../../web/src/domain/preferences/schema";
import { preferences } from "../../web/src/state/config";
import { engine, interaction } from "../../web/src/state/session";
import { snapshot } from "./fixtures";
import type { Snapshot } from "../../web/src/bridge/snapshot";
import { spellFacts } from "../../web/src/domain/abilities/tooltip-template";
import { type SpellRow, spellRow } from "../../web/src/domain/casting";
import { SPELLS as SPELL_ROWS } from "../../web/src/generated/spells.js";

afterEach(cleanup);

it("supports generic content on focus, describes the trigger and dismisses with Escape", async () => {
  const user = userEvent.setup();
  render(
    <TooltipProvider>
      <Hint text={<TooltipCard title="Health" description="Remaining health." />}>
        <button>Inspect</button>
      </Hint>
    </TooltipProvider>,
  );
  await user.tab();
  const tooltip = await screen.findByRole("tooltip");
  expect(tooltip.textContent).toContain("Remaining health.");
  expect(screen.getByRole("button").getAttribute("aria-describedby")).toBe(tooltip.id);
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("tooltip")).toBeNull();
  expect(document.activeElement).toBe(screen.getByRole("button"));
});

it("opens at once on hover and closes when tooltips are suppressed", async () => {
  const user = userEvent.setup();
  function Example({ disabled = false }) {
    return (
      <TooltipProvider disabled={disabled}>
        <Hint text="Shared help">
          <button>Inspect</button>
        </Hint>
      </TooltipProvider>
    );
  }
  const { rerender } = render(<Example />);
  await user.hover(screen.getByRole("button"));
  // At once: nothing is waited for (the user, 2027-01-01).
  expect(screen.getByRole("tooltip")).toBeTruthy();
  rerender(<Example disabled />);
  expect(screen.queryByRole("tooltip")).toBeNull();
  await user.unhover(screen.getByRole("button"));
  await user.hover(screen.getByRole("button"));
  expect(screen.queryByRole("tooltip")).toBeNull();
  rerender(<Example />);
  expect(screen.queryByRole("tooltip")).toBeNull();
});

it("always tells what the mouse is over, never the one before", async () => {
  const user = userEvent.setup();
  render(
    <TooltipProvider>
      {["First", "Second", "Third"].map((name) => (
        <Hint key={name} text={`About ${name}`}>
          <button>{name}</button>
        </Hint>
      ))}
    </TooltipProvider>,
  );
  for (const name of ["First", "Second", "Third", "First"]) {
    await user.hover(screen.getByRole("button", { name }));
    expect(screen.getAllByRole("tooltip").map((tip) => tip.textContent)).toEqual([`About ${name}`]);
  }
  await user.unhover(screen.getByRole("button", { name: "First" }));
  expect(screen.queryByRole("tooltip")).toBeNull();
});

it("shows the data's facts, live while a buff changes the spell, and no status while loading", () => {
  const pulse = spellRow("pulse");
  const facts = spellFacts(pulse);
  const state = snapshot();
  const { rerender } = render(<SpellDetails state={state} instruction="Drag to place." />);
  for (const fact of facts) expect(screen.getAllByText(fact.value).length).toBeGreaterThan(0);
  expect(screen.getByText("Cooldown")).toBeTruthy();
  // A buff that changes it (ADR 0114): the engine's cost and cast time.
  const live = {
    cooldown: 0,
    maxCooldown: 4.5,
    lockout: 0,
    status: "Ready",
    cost: 3,
    range: 6,
    castTime: 0.5,
    power: 0,
    modified: true as const,
  };
  rerender(
    <SpellDetails
      state={snapshot({ spells: { pulse: live } as Snapshot["spells"] })}
      instruction="Drag to place."
    />,
  );
  expect(screen.getByText(`3 ${pulse.resource}`)).toBeTruthy();
  expect(screen.getByText("0.5 s")).toBeTruthy();
  expect(screen.getByText("4.5 s")).toBeTruthy();
  // No buff: the cast time is still the player's own, with their stat points
  // (ADR 0168); cost and cooldown are the data's.
  const { modified: _, ...plain } = live;
  rerender(
    <SpellDetails
      state={snapshot({ spells: { pulse: { ...plain, castTime: 1.43 } } as Snapshot["spells"] })}
      instruction="Drag to place."
    />,
  );
  expect(screen.getByText("1.43 s")).toBeTruthy();
  expect(screen.queryByText("4.5 s")).toBeNull();
  rerender(<SpellDetails state={null} instruction="Drag to place." />);
  expect(screen.getByText("Loading")).toBeTruthy();
  // The data's facts need no engine.
  expect(screen.getByText("Cost")).toBeTruthy();
});

it("writes the player's own cast time in the description too (ADR 0168)", () => {
  // No shipped tooltip repeats the Cast fact, so one is lent for the test.
  const spell = SPELL_ROWS.find((row) => row.castMs > 0 && !row.channel) as {
    -readonly [K in keyof SpellRow]: SpellRow[K];
  };
  const shipped = spell.tooltip;
  onTestFinished(() => {
    spell.tooltip = shipped;
  });
  spell.tooltip = "It takes {cast} to cast.";
  const live = {
    cooldown: 0,
    maxCooldown: 0,
    lockout: 0,
    status: "Ready",
    cost: 0,
    range: 0,
    castTime: 1.27,
    power: 0,
  };
  const { container } = render(
    <SpellDetails
      ability={spell.id}
      state={snapshot({ spells: { [spell.id]: live } as Snapshot["spells"] })}
      instruction=""
    />,
  );
  expect(container.textContent).toContain("It takes 1.27 seconds to cast");
  expect(screen.getByText("1.27 s")).toBeTruthy();
});

it("shares spell details across slots and the spellbook, with live status and empty-slot help", async () => {
  const user = userEvent.setup();
  preferences.set(initial());
  engine.set(snapshot());
  interaction.set({ panel: null, quick: false, layout: false, hovered: null, capture: null });
  render(
    <TooltipProvider>
      <ActionSlot slot={{ id: "bar-1-s1", ability: "pulse" }} number={1} />
      <ActionSlot slot={{ id: "bar-1-s5", ability: null }} number={5} />
      <Spellbook />
    </TooltipProvider>,
  );
  await user.tab();
  let tooltip = await screen.findByRole("tooltip");
  expect(within(tooltip).getByText("Cost")).toBeTruthy();
  expect(within(tooltip).getByText(spellFacts(spellRow("pulse"))[0].value)).toBeTruthy();
  act(() => engine.set(snapshot({ cooldown: 0.6 })));
  expect(within(tooltip).getByText("Cooldown · 0.6 s")).toBeTruthy();
  await user.tab();
  tooltip = await screen.findByRole("tooltip");
  expect(within(tooltip).getByText("Empty slot")).toBeTruthy();
  expect(within(tooltip).queryByText("Cost")).toBeNull();
  expect(within(tooltip).getByText("Unbound")).toBeTruthy();
  // The Spellbook's search comes before its spells.
  await user.tab();
  expect(document.activeElement).toBe(screen.getByRole("searchbox", { name: "Search spells" }));
  await user.tab();
  tooltip = await screen.findByRole("tooltip");
  expect(within(tooltip).getByText("Cost")).toBeTruthy();
  expect(within(tooltip).getByText(/Drag to an action slot/)).toBeTruthy();
});
