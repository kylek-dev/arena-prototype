// The Spellbook marks the spells no action bar slot holds, directly or in a
// rite, so the player sees what is left to place.
import * as Tooltip from "@radix-ui/react-tooltip";
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it } from "vitest";
import { initial } from "../../web/src/domain/preferences/schema";
import { Spellbook, UNPLACED_HINT } from "../../web/src/features/spellbook/Spellbook";
import { persistence, preferences, updateConfig } from "../../web/src/state/config";
import { engine } from "../../web/src/state/session";
import { snapshot } from "./fixtures";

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

const icon = (name: string) => screen.getByRole("button", { name: `${name} spell` });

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
