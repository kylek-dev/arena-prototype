import { act, cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it } from "vitest";
import { adaptSnapshot } from "../../web/src/bridge/snapshot";
import { initial } from "../../web/src/domain/preferences/schema";
import { Frames } from "../../web/src/features/unit-frames/Frames";
import { preferences } from "../../web/src/state/config";
import { engine, focus, interaction } from "../../web/src/state/session";
import { teamSnapshot } from "./fixtures";

/** A 2v2 whose units (player, enemy 1, teammate, enemy 2) carry `patches`. */
function match(patches: object[]) {
  const base = { ...teamSnapshot(2), maxHealth: 100 };
  return adaptSnapshot({
    ...base,
    player: { ...base.player, ...(patches[0] ?? {}) },
    roster: base.roster?.map((unit, i) => ({ ...unit, ...(patches[i] ?? {}) })),
  });
}
const FIGHTING = { inCombat: true };
const marks = (name: string) =>
  screen
    .getAllByRole("region", { name: `${name} status` })
    .map((frame) => within(frame).queryByRole("img", { name: "In combat" }) !== null);

beforeEach(() => {
  preferences.set(initial());
  focus.set(null);
  interaction.set({ panel: null, quick: false, layout: false, hovered: null, capture: null });
});
afterEach(cleanup);

it("marks every frame whose unit is in combat, and only those (ADR 0202)", () => {
  engine.set(match([FIGHTING, FIGHTING, { inCombat: false }, { inCombat: false }]));
  act(() => focus.set("practice-actor-3"));
  render(<Frames />);
  expect(marks("player")).toEqual([true]);
  expect(marks("target")).toEqual([true]);
  expect(marks("focus")).toEqual([false]);
  expect(marks("teammate")).toEqual([false]);
  expect(marks("opponent")).toEqual([true, false]);
  // What is inside a frame's button is not read out: the button says it.
  expect(screen.getAllByRole("button", { name: /, in combat$/ })).toHaveLength(3);
  act(() => engine.set(match([{ inCombat: false }, { inCombat: false }, FIGHTING, FIGHTING])));
  expect(marks("player")).toEqual([false]);
  expect(marks("focus")).toEqual([true]);
  expect(marks("teammate")).toEqual([true]);
  expect(marks("opponent")).toEqual([false, true]);
});

it("says nothing of an unseen enemy, a dead or a disconnected unit", () => {
  engine.set(
    match([
      { connected: true },
      { ...FIGHTING, connected: true, health: 0 },
      { ...FIGHTING, connected: false },
      { ...FIGHTING, connected: true, hidden: true },
    ]),
  );
  act(() => focus.set("practice-actor-3"));
  render(<Frames />);
  for (const frame of ["opponent", "teammate", "target", "focus"])
    expect(marks(frame)).not.toContain(true);
});
