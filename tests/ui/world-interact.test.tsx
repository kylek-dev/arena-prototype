import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { initial } from "../../web/src/domain/preferences/schema";
import { preferences } from "../../web/src/state/config";
import { draggingSpell, engine, error, focus, interaction } from "../../web/src/state/session";
import { input } from "../../web/src/runtime/commands";
import { startRuntime } from "../../web/src/runtime/start";
import { beforeMatch } from "../../web/src/state/appearance";
import { snapshot } from "./fixtures";

vi.mock("../../web/src/bridge/loader", () => ({
  loadEngine: vi.fn().mockResolvedValue(undefined),
}));
vi.mock("../../web/src/runtime/diagnostics", async (original) => ({
  ...(await original<typeof import("../../web/src/runtime/diagnostics")>()),
  measureFrames: vi.fn(() => () => {}),
}));

let stop: () => void;
beforeEach(() => {
  document.body.innerHTML = '<canvas tabindex="0"></canvas>';
  preferences.set(initial());
  engine.set(snapshot());
  focus.set(null);
  error.set("");
  draggingSpell.set(false);
  interaction.set({ panel: null, quick: false, layout: false, hovered: null, capture: null });
  input.cancel();
  stop = startRuntime(document.querySelector("canvas")!);
  // The launcher page comes first; these tests play after entering.
  expect(beforeMatch.get()).toBe(true);
  beforeMatch.set(false);
});
afterEach(() => stop());

it("routes a right-click on a unit's body to interact: an enemy is targeted and attacked, the player targeted, and focus never changes", () => {
  window.arenaShell.onInteractUnit?.("Opponent1");
  // Field 2 is the attack input, 3 selects the opponent (practice).
  expect(input.readInput().slice(2, 4)).toEqual([1, 1]);
  expect(focus.get()).toBeNull();
  window.arenaShell.onInteractUnit?.("Player");
  const sample = input.readInput();
  expect(sample[2]).toBe(0);
  expect(sample[13]).toBe(1);
  expect(focus.get()).toBeNull();
});

it("guards a delayed world interact while gameplay is suspended or unavailable", () => {
  const idle = () => {
    const sample = input.readInput();
    expect(sample.slice(2, 4)).toEqual([0, 0]);
    expect(sample[13]).toBe(0);
  };
  for (const change of [
    { layout: true },
    { quick: true },
    { panel: "menu" as const },
    { panel: "settings" as const },
    { capture: { action: "menu", entry: 0 as const } },
  ]) {
    interaction.set({
      panel: null,
      quick: false,
      layout: false,
      hovered: null,
      capture: null,
      ...change,
    });
    window.arenaShell.onInteractUnit?.("Opponent1");
    idle();
  }
  interaction.set({ ...interaction.get(), capture: null });
  draggingSpell.set(true);
  window.arenaShell.onInteractUnit?.("Opponent1");
  idle();
  draggingSpell.set(false);
  engine.set(snapshot({ character: { status: "loading" } }));
  window.arenaShell.onInteractUnit?.("Opponent1");
  idle();
  expect(focus.get()).toBeNull();
});
