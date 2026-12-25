import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it } from "vitest";
import { Settings } from "../../web/src/features/settings/Settings";
import { activateSlot, dispatch, input } from "../../web/src/runtime/commands";
import { engine, error, interaction } from "../../web/src/state/session";
import { sheathed } from "../../web/src/state/sheath";
import { snapshot } from "./fixtures";

beforeEach(() => sheathed.set(true)); // fighters start with the weapon on the back
afterEach(cleanup);

it("the keybind toggles the sheath and using an ability draws the weapon", () => {
  input.cancel();
  engine.set(snapshot());
  error.set("");
  interaction.set({ panel: null, quick: false, layout: false, hovered: null, capture: null });
  dispatch("toggleSheath");
  expect(sheathed.get()).toBe(false);
  dispatch("toggleSheath");
  expect(sheathed.get()).toBe(true);
  activateSlot("bar-1-s1");
  expect(sheathed.get()).toBe(false);
});

it("has no weapon section, and leaves an old back weapon choice alone (ADR 0192)", () => {
  const old = '{"version":1,"weapon":"staff","color":"cyan"}';
  localStorage.setItem("arena.weapons.v1", old);
  render(<Settings />);
  expect(screen.queryByRole("button", { name: "Weapons" })).toBeNull();
  expect(screen.getByRole("button", { name: "Sound" })).toBeTruthy();
  expect(localStorage.getItem("arena.weapons.v1")).toBe(old);
  localStorage.removeItem("arena.weapons.v1");
});
