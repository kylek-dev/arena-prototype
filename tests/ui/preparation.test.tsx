import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it } from "vitest";
import type { LinkState } from "../../web/src/domain/network";
import { PreparationCountdown } from "../../web/src/features/round-clock/PreparationCountdown";
import { networkLink } from "../../web/src/state/network";
import { engine, interaction } from "../../web/src/state/session";
import { createStore } from "../../web/src/state/store";
import { snapshot } from "./fixtures";

const linkState = (phase: LinkState["phase"]) =>
  ({ phase, attempt: 0, ended: null, status: null }) as LinkState;
let link = createStore<LinkState>(linkState("open"));

beforeEach(() => {
  link = createStore<LinkState>(linkState("open"));
  networkLink.set({ state: link } as unknown as ReturnType<typeof networkLink.get>);
});
afterEach(() => {
  cleanup();
  networkLink.set(null);
  engine.set(null);
  interaction.set({ panel: null, quick: false, layout: false, hovered: null, capture: null });
});

const shown = () => screen.queryByRole("timer", { name: "The gates open in" });

it("counts the seconds until the gates open, then shows nothing (ADR 0119)", () => {
  engine.set(snapshot({ tick: 0, tickRate: 30, preparationTicks: 450 }));
  render(<PreparationCountdown />);
  expect(shown()?.textContent).toContain("Preparation");
  expect(shown()?.textContent).toContain("15");
  expect(shown()?.textContent).toContain("Friendly spells only");
  act(() => engine.set(snapshot({ tick: 440, tickRate: 30, preparationTicks: 450 })));
  expect(shown()?.querySelector(".preparation-countdown-seconds")?.textContent).toBe("1");
  act(() => engine.set(snapshot({ tick: 450, tickRate: 30, preparationTicks: 450 })));
  expect(shown()).toBeNull();
});

it("never shows without a phase or while editing the layout", () => {
  engine.set(snapshot({ tick: 0, tickRate: 30 }));
  render(<PreparationCountdown />);
  expect(shown()).toBeNull();
  act(() => engine.set(snapshot({ tick: 0, tickRate: 30, preparationTicks: 450 })));
  expect(shown()).not.toBeNull();
  act(() => interaction.set({ ...interaction.get(), layout: true }));
  expect(shown()).toBeNull();
});

it("shows nothing unless the match link is open (no stale seconds while reconnecting)", () => {
  engine.set(snapshot({ tick: 100, tickRate: 30, preparationTicks: 450 }));
  render(<PreparationCountdown />);
  expect(shown()).not.toBeNull();
  act(() => link.set(linkState("reconnecting")));
  expect(shown()).toBeNull();
  act(() => link.set(linkState("open")));
  expect(shown()).not.toBeNull();
  act(() => networkLink.set(null));
  expect(shown()).toBeNull();
});
