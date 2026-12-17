import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it } from "vitest";
import { initial } from "../../web/src/domain/preferences/schema";
import { InterfaceSettings } from "../../web/src/features/settings/InterfaceSettings";
import { UnitFrame } from "../../web/src/features/unit-frames/UnitFrame";
import { config, persistence, preferences } from "../../web/src/state/config";

const unit = {
  id: "u",
  name: "Unit",
  health: 1616,
  maxHealth: 3232,
  resource: 25,
  maxResource: 100,
};

beforeEach(() => preferences.set(initial()));
afterEach(() => {
  cleanup();
  clearTimeout(persistence.timer);
});

it("every frame writes its bars in the chosen style, and can hide them until hovered", () => {
  render(
    <>
      <InterfaceSettings />
      <UnitFrame role="player" unit={unit} />
      <UnitFrame role="target" unit={unit} />
    </>,
  );
  const values = () => [...document.querySelectorAll(".bar-value")].map((v) => v.textContent);
  expect(values()).toEqual(["1,616/3,232", "25/100", "1,616/3,232", "25/100"]);
  fireEvent.change(screen.getByLabelText("Health and resource text"), {
    target: { value: "percent" },
  });
  expect(config().barText.style).toBe("percent");
  expect(values()).toEqual(["50%", "25%", "50%", "25%"]);
  // Assistive technology reads the same text.
  expect(screen.getByRole("meter", { name: "player health" }).getAttribute("aria-valuetext")).toBe(
    "50%",
  );
  expect(
    screen.getByRole("meter", { name: "player resource" }).getAttribute("aria-valuetext"),
  ).toBe("25%");
  const frames = document.querySelectorAll(".unit-frame");
  expect([...frames].some((f) => f.classList.contains("bar-text-hover"))).toBe(false);
  fireEvent.click(screen.getByRole("checkbox", { name: "Show the text only on mouseover" }));
  expect(config().barText.show).toBe("hover");
  for (const frame of frames) expect(frame.classList.contains("bar-text-hover")).toBe(true);
  act(() =>
    fireEvent.click(screen.getByRole("checkbox", { name: "Show the text only on mouseover" })),
  );
  for (const frame of frames) expect(frame.classList.contains("bar-text-hover")).toBe(false);
});
