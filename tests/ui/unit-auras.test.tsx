import * as Tooltip from "@radix-ui/react-tooltip";
import { act, cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it } from "vitest";
import { initial } from "../../web/src/domain/preferences/schema";
import type { Aura } from "../../web/src/domain/units/auras";
import { Frames } from "../../web/src/features/unit-frames/Frames";
import { preferences, updateConfig } from "../../web/src/state/config";
import { engine, focus, interaction } from "../../web/src/state/session";
import { snapshot } from "./fixtures";

const stun: Aura = {
  spell: "clout",
  kind: "control",
  control: "stun",
  debuff: true,
  remainingTicks: 41,
  durationTicks: 60,
  caster: "Player",
};
const root: Aura = {
  ...stun,
  spell: "thornbind",
  control: "root",
  remainingTicks: 89,
  durationTicks: 120,
};
const blight: Aura = {
  ...stun,
  spell: "blight",
  kind: "damageOverTime",
  control: null,
  remainingTicks: 179,
  durationTicks: 180,
};
const bulwark: Aura = {
  ...blight,
  spell: "bulwark",
  kind: "modifier",
  debuff: false,
  caster: "Opponent1",
};

function show(player: Aura[], target: Aura[]) {
  const base = snapshot();
  act(() =>
    engine.set({
      ...base,
      tickRate: 30,
      player: { ...base.player, auras: player },
      target: { ...base.target, auras: target },
    }),
  );
}

beforeEach(() => {
  preferences.set(initial());
  focus.set(null);
  interaction.set({ panel: null, quick: false, layout: false, hovered: null, capture: null });
  engine.set(snapshot());
  render(
    <Tooltip.Provider>
      <Frames />
    </Tooltip.Provider>,
  );
});
afterEach(cleanup);

it("puts a unit's debuffs, then buffs, under the target and enemy frames, never the player's", () => {
  show([root], [blight, bulwark, stun]);
  const target = document.querySelector(".unit-frame.target")?.parentElement as HTMLElement;
  const debuffs = within(target).getByRole("group", { name: "Enemy Bot debuffs" });
  expect(
    within(debuffs)
      .getAllByRole("img")
      .map((icon) => icon.getAttribute("aria-label")),
  ).toEqual(["Clout, debuff: Stunned, 1.4 s left", "Blight, debuff: Damage over time, 6 s left"]);
  expect(within(target).getByRole("group", { name: "Enemy Bot buffs" })).toBeTruthy();
  // Target frames write the time; the enemy list's smaller icons do not.
  expect(within(debuffs).getAllByRole("img")[0].textContent).toContain("1.4");
  const enemies = screen.getByRole("group", { name: "Opponents" });
  const small = within(enemies).getByRole("group", { name: "Enemy Bot debuffs" });
  expect(within(small).getAllByRole("img")[0].querySelector(".aura-time")).toBeNull();
  const player = document.querySelector(".unit-frame.player")?.parentElement as HTMLElement;
  expect(within(player).queryByRole("group", { name: /debuffs/ })).toBeNull();
});

it("shows no clock on a bond that lasts until broken (ADR 0113)", () => {
  const bond: Aura = {
    ...bulwark,
    spell: "test_kinbond",
    kind: "link",
    remainingTicks: 36_000,
    durationTicks: 36_000,
    untimed: true,
  };
  show([], [bond]);
  const target = document.querySelector(".unit-frame.target")?.parentElement as HTMLElement;
  const buffs = within(target).getByRole("group", { name: "Enemy Bot buffs" });
  const icon = within(buffs).getAllByRole("img")[0];
  expect(icon.getAttribute("aria-label")).toBe("Test Kinbond, buff: Linked, until broken");
  expect(icon.querySelector(".aura-time")).toBeNull();
});

it("shows a spell's effects as one icon, never the same icon twice", () => {
  const slow: Aura = { ...blight, kind: "movement", remainingTicks: 89, dispel: "None" };
  const weaker: Aura = { ...blight, kind: "modifier", dispel: "None" };
  const bleed: Aura = { ...blight, dispel: "Bleed" };
  const theirs: Aura = { ...bleed, caster: "Team1" };
  show([], [slow, weaker, { ...weaker }, bleed, theirs, { ...stun, spell: "blight" }]);
  const target = document.querySelector(".unit-frame.target")?.parentElement as HTMLElement;
  const debuffs = within(target).getByRole("group", { name: "Enemy Bot debuffs" });
  // The stun leads, with its time; what lasts longer says so. Another
  // caster's is another icon.
  expect(
    within(debuffs)
      .getAllByRole("img")
      .map((icon) => icon.getAttribute("aria-label")),
  ).toEqual([
    "Blight, debuff: Stunned, Slowed (3 s), Damage over time (6 s), Bleed, 1.4 s left",
    "Blight, debuff: Damage over time, Bleed, 6 s left",
  ]);
  // When the stun and the slow are over, the rest is still one icon.
  show([], [weaker, bleed]);
  expect(
    within(target)
      .getAllByRole("img", { name: /Blight, debuff/ })
      .map((icon) => icon.getAttribute("aria-label")),
  ).toEqual(["Blight, debuff: Damage over time, Bleed, 6 s left"]);
});

it("shows the most severe crowd control in each portrait, over a lockout", () => {
  show([root], [blight, stun]);
  const target = document.querySelector(".unit-frame.target") as HTMLElement;
  expect(target.classList).toContain("crowd-controlled");
  const socket = target.querySelector(".unit-socket") as HTMLElement;
  expect(socket.querySelector("[data-control]")?.getAttribute("data-control")).toBe("stun");
  expect(socket.textContent).toBe("1.4");
  expect(target.querySelector(".health-track .bar-value")?.textContent).toBe("Stunned 1.4");
  const player = document.querySelector(".unit-frame.player") as HTMLElement;
  expect(player.querySelector(".unit-socket .status-time")?.textContent).toBe("3");
  expect(player.querySelector(".health-track .bar-value")?.textContent).toBe("Rooted 3");
  // Without crowd control, no highlight.
  show([], [blight]);
  expect(document.querySelector(".unit-frame.target")?.classList).not.toContain("crowd-controlled");
  // A frame without its portrait shows the badge in the name plaque and
  // the words on the health bar.
  act(() =>
    updateConfig((c) => ({
      ...c,
      frames: { ...c.frames, target: { ...c.frames.target, portrait: false } },
    })),
  );
  show([], [stun]);
  const bare = document.querySelector(".unit-frame.target") as HTMLElement;
  expect(bare.querySelector(".unit-heading .unit-status")?.textContent).toBe("1.4");
  expect(bare.querySelector(".health-track .bar-value")?.textContent).toBe("Stunned 1.4");
});

it("shows sample rows without tooltips while the layout is edited", () => {
  act(() => interaction.set({ ...interaction.get(), layout: true }));
  expect(screen.getAllByRole("group", { name: /debuffs$/ }).length).toBeGreaterThanOrEqual(3);
});

it("names the crowd control on the frame's button, except for a disconnected unit", () => {
  show([], [stun]);
  expect(
    screen.getAllByRole("button", { name: "Target Enemy Bot (Stunned)" }).length,
  ).toBeGreaterThan(0);
  const base = snapshot();
  act(() =>
    engine.set({
      ...base,
      target: { ...base.target, auras: [stun], disconnected: true },
    }),
  );
  expect(document.querySelector(".unit-frame.target")?.classList).not.toContain("crowd-controlled");
  expect(screen.queryAllByRole("button", { name: /Stunned/ })).toHaveLength(0);
});
