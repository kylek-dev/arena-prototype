import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";
import type { SpellSnapshot } from "../../web/src/bridge/snapshot";
import { SpellDetails } from "../../web/src/features/abilities/SpellDetails";
import { ActionSlot } from "../../web/src/features/action-bars/ActionSlot";
import { SPELL_KEY_LIST, spellRow } from "../../web/src/domain/casting";
import { formatTime } from "../../web/src/domain/abilities/tooltip-template";
import { initial } from "../../web/src/domain/preferences/schema";
import { preferences } from "../../web/src/state/config";
import { engine, interaction } from "../../web/src/state/session";
import { TooltipProvider } from "../../web/src/ui/Tooltip";
import { snapshot } from "./fixtures";

afterEach(cleanup);

// A locked school greys its spells with the time left (ADR 0107).

function spells(locked: Partial<Record<string, number>>) {
  return Object.fromEntries(
    SPELL_KEY_LIST.map((key) => [
      key,
      {
        cooldown: 0,
        maxCooldown: 0,
        lockout: locked[key] ?? 0,
        status: "Ready",
        cost: 0,
        range: 0,
        castTime: 0,
        power: 0,
      } satisfies SpellSnapshot,
    ]),
  ) as NonNullable<ReturnType<typeof snapshot>["spells"]>;
}

it("greys a locked school's spell with its school and time, and leaves others", () => {
  preferences.set(initial());
  interaction.set({
    panel: null,
    quick: false,
    layout: false,
    hovered: null,
    capture: null,
  });
  engine.set(snapshot({ spells: spells({ rift_bolt: 1.46 }) }));
  const { container } = render(
    <TooltipProvider>
      <ActionSlot slot={{ id: "bar-1-s2", ability: "rift_bolt" }} number={2} />
      <ActionSlot slot={{ id: "bar-1-s3", ability: "mend" }} number={3} />
    </TooltipProvider>,
  );
  const slots = container.querySelectorAll(".action-slot");
  expect(slots[0].getAttribute("data-locked")).toBe("true");
  expect(slots[0].querySelector(".school-lockout-school")?.textContent).toBe("Alchemy");
  expect(slots[0].querySelector(".school-lockout-time")?.textContent).toBe("1.5");
  expect(slots[1].getAttribute("data-locked")).toBeNull();
  expect(slots[1].querySelector(".school-lockout")).toBeNull();
});

it("names the school in the tooltip and Quell's lockout from the data", () => {
  render(
    <SpellDetails
      state={snapshot({ spells: spells({}) })}
      ability="quell"
      instruction="Drag to place."
    />,
  );
  const quell = spellRow("quell");
  const interrupt = quell.effects.find((effect) => effect.type === "Interrupt");
  if (interrupt?.type !== "Interrupt" || !quell.school) throw new Error("quell's data");
  expect(screen.getByText("School")).toBeTruthy();
  expect(screen.getByText(quell.school)).toBeTruthy();
  // The lockout is in its text, from the data (ADR 0121).
  expect(document.body.textContent).toContain(`for ${formatTime(interrupt.lockoutMs)}`);
});
