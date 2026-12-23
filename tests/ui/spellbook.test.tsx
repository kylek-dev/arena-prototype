// The Spellbook as an open book in pages (ADR 0185).
import * as Tooltip from "@radix-ui/react-tooltip";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it } from "vitest";
import { initial } from "../../web/src/domain/preferences/schema";
import { Spellbook } from "../../web/src/features/spellbook/Spellbook";
import { persistence, preferences } from "../../web/src/state/config";
import { engine, pressingSpell } from "../../web/src/state/session";
import { snapshot } from "./fixtures";

const playing = (playerClass: string) => ({ ...snapshot(), playerClass });
const button = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name });
const page = () => screen.getByRole("status").textContent;
const shown = () =>
  within(screen.getByRole("group", { name: "Known spells" }))
    .getAllByRole("button")
    .map((spell) => spell.getAttribute("aria-label"));
const wheel = (deltaY: number, at: number) => {
  const event = new WheelEvent("wheel", { deltaY, bubbles: true });
  Object.defineProperty(event, "timeStamp", { value: at });
  fireEvent(screen.getByRole("group", { name: "Known spells" }), event);
};

beforeEach(() => {
  preferences.set(initial());
  engine.set(playing("nightblade"));
  render(
    <Tooltip.Provider>
      <Spellbook />
    </Tooltip.Provider>,
  );
});
afterEach(() => {
  pressingSpell.set(false);
  cleanup();
  clearTimeout(persistence.timer);
});

it("turns with its buttons, which stop at the ends", () => {
  expect(page()).toBe("Page 1 of 2");
  expect(button("Previous page").disabled).toBe(true);
  const first = shown();
  fireEvent.click(button("Next page"));
  expect(page()).toBe("Page 2 of 2");
  expect(button("Next page").disabled).toBe(true);
  expect(shown().some((spell) => first.includes(spell))).toBe(false);
  fireEvent.click(button("Previous page"));
  expect(shown()).toEqual(first);
});

it("turns with the keys while it has the focus, and keeps it", () => {
  const spell = within(screen.getByRole("group", { name: "Known spells" })).getAllByRole(
    "button",
  )[0];
  for (const [next, previous] of [
    ["ArrowRight", "ArrowLeft"],
    ["PageDown", "PageUp"],
  ]) {
    act(() => spell.focus());
    fireEvent.keyDown(document.activeElement!, { key: next });
    expect(page()).toBe("Page 2 of 2");
    expect(document.activeElement?.contains(button("Next page"))).toBe(true);
    fireEvent.keyDown(document.activeElement!, { key: previous });
    expect(page()).toBe("Page 1 of 2");
  }
  fireEvent.keyDown(document.activeElement!, { key: "ArrowRight", ctrlKey: true });
  expect(page()).toBe("Page 1 of 2");
});

it("turns one page for each turn of the wheel", () => {
  engine.set(playing("nightblade"));
  wheel(100, 1000);
  expect(page()).toBe("Page 2 of 2");
  // The rest of a touchpad's swipe.
  wheel(-4, 1100);
  expect(page()).toBe("Page 2 of 2");
  wheel(-100, 1400);
  expect(page()).toBe("Page 1 of 2");
});

it("stays at its page while a spell is held, and opens another class's at the first", () => {
  pressingSpell.set(true);
  fireEvent.click(button("Next page"));
  expect(page()).toBe("Page 1 of 2");
  pressingSpell.set(false);
  fireEvent.click(button("Next page"));
  // The engine's next snapshot does not turn it back.
  act(() => engine.set(playing("nightblade")));
  expect(page()).toBe("Page 2 of 2");
  act(() => engine.set(playing("sunwarden")));
  expect(page()).toBe("Page 1 of 2");
});

it("searches names and descriptions from the first page, and Escape empties the field", () => {
  fireEvent.click(button("Next page"));
  const field = screen.getByRole<HTMLInputElement>("searchbox", { name: "Search spells" });
  fireEvent.change(field, { target: { value: "TWINFANG" } });
  // The spell itself, and those whose descriptions name it.
  expect(shown()).toContain("Twinfang Cut spell");
  expect(shown().length).toBeLessThan(6);
  expect(page()).toBe("Page 1 of 1");
  // The arrows move in the field, not through the book.
  fireEvent.change(field, { target: { value: "" } });
  fireEvent.keyDown(field, { key: "ArrowRight" });
  expect(page()).toBe("Page 1 of 2");
  fireEvent.change(field, { target: { value: "zzz" } });
  expect(screen.getByText("No spell matches “zzz”.")).toBeTruthy();
  // The first Escape is the field's, the next one the window's.
  expect(fireEvent.keyDown(field, { key: "Escape" })).toBe(false);
  expect(field.value).toBe("");
  expect(fireEvent.keyDown(field, { key: "Escape" })).toBe(true);
});
