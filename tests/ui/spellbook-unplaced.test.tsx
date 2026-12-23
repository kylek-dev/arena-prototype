// The Spellbook marks the spells no action bar slot holds, directly or in a
// rite, so the player sees what is left to place.
import * as Tooltip from "@radix-ui/react-tooltip";
import { act, cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, beforeEach, expect, it } from "vitest";
import { initial } from "../../web/src/domain/preferences/schema";
import { ActionSlot } from "../../web/src/features/action-bars/ActionSlot";
import { Spellbook, UNPLACED_HINT } from "../../web/src/features/spellbook/Spellbook";
import { persistence, preferences, updateConfig } from "../../web/src/state/config";
import { engine } from "../../web/src/state/session";
import { snapshot } from "./fixtures";
import { findSpell } from "./spellbook-pages";

/** The default profile with Pulse, Rift Bolt, Quell and Mend on one bar. */
function kitOnly() {
  const prefs = initial();
  const config = prefs.profiles[0].config;
  config.bars = config.bars.slice(0, 1);
  config.bars[0].slots = config.bars[0].slots.map((slot, index) =>
    index < 4 ? slot : { ...slot, ability: null },
  );
  return prefs;
}

const icon = findSpell;

beforeEach(() => {
  preferences.set(kitOnly());
  engine.set(snapshot());
  render(
    <Tooltip.Provider>
      <Spellbook />
    </Tooltip.Provider>,
  );
});

afterEach(() => {
  cleanup();
  clearTimeout(persistence.timer);
});

it("marks a spell on no action bar and not one that is placed", () => {
  expect(icon("Pulse").dataset.unplaced).toBeUndefined();
  expect(icon("Pulse").getAttribute("aria-description")).toBeNull();
  expect(icon("Clout").dataset.unplaced).toBe("true");
  expect(icon("Clout").getAttribute("aria-description")).toBe(UNPLACED_HINT);
});

it("counts a spell a rite on a slot names as placed", () => {
  act(() =>
    updateConfig((c) => ({
      ...c,
      rites: [{ id: "rite-a", name: "Opener", text: "sequence Clout, Slumber at focus" }],
      bars: c.bars.map((bar) => ({
        ...bar,
        slots: bar.slots.map((slot, index) => (index === 5 ? { ...slot, rite: "rite-a" } : slot)),
      })),
    })),
  );
  expect(icon("Clout").dataset.unplaced).toBeUndefined();
  expect(icon("Slumber").dataset.unplaced).toBeUndefined();
  expect(icon("Dread").dataset.unplaced).toBe("true");
});

it("lights the action slots of the spell pointed at, and shows its key without a word for it", () => {
  const slots = render(
    <Tooltip.Provider>
      <ActionSlot slot={{ id: "book-a", ability: "pulse" }} number={1} />
      <ActionSlot slot={{ id: "book-b", ability: "clout" }} number={2} />
    </Tooltip.Provider>,
  );
  const lit = () =>
    [...slots.container.querySelectorAll<HTMLElement>(".action-slot")].map(
      (slot) => slot.dataset.inBook ?? "",
    );
  expect(icon("Pulse").textContent).not.toContain("Key");
  fireEvent.pointerEnter(icon("Pulse"));
  expect(lit()).toEqual(["true", ""]);
  fireEvent.pointerLeave(icon("Pulse"));
  expect(lit()).toEqual(["", ""]);
  // Found first: a page does not turn inside `act`.
  const clout = icon("Clout");
  act(() => clout.focus());
  expect(lit()).toEqual(["", "true"]);
});
