import * as Tooltip from "@radix-ui/react-tooltip";
import { act, cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it } from "vitest";
import { defaultConfig, initial, validateConfig } from "../../web/src/domain/preferences/schema";
import type { Aura } from "../../web/src/domain/units/auras";
import { PlayerAuras } from "../../web/src/features/auras/PlayerAuras";
import { preferences } from "../../web/src/state/config";
import { engine, interaction } from "../../web/src/state/session";
import { snapshot } from "./fixtures";

const stun: Aura = {
  spell: "clout",
  kind: "control",
  control: "stun",
  debuff: true,
  remainingTicks: 41,
  durationTicks: 60,
  caster: "Opponent1",
};
const blight: Aura = {
  ...stun,
  spell: "blight",
  kind: "damageOverTime",
  control: null,
  remainingTicks: 179,
  durationTicks: 180,
};
const quicken: Aura = {
  ...blight,
  spell: "quicken",
  kind: "movement",
  debuff: false,
  caster: "Player",
};

function show(auras: Aura[]) {
  const base = snapshot();
  act(() => engine.set({ ...base, tickRate: 30, player: { ...base.player, auras } }));
}

beforeEach(() => {
  preferences.set(initial());
  interaction.set({ panel: null, quick: false, layout: false, hovered: null, capture: null });
  engine.set(snapshot());
  render(
    <Tooltip.Provider>
      <PlayerAuras />
    </Tooltip.Provider>,
  );
});
afterEach(cleanup);

it("shows the player's buffs and debuffs in their own sections only while there are some", () => {
  expect(screen.queryByRole("group", { name: "Your buffs" })).toBeNull();
  expect(screen.queryByRole("group", { name: "Your debuffs" })).toBeNull();
  show([blight, quicken, stun]);
  const buffs = screen.getByRole("group", { name: "Your buffs" });
  expect(
    within(buffs)
      .getAllByRole("img")
      .map((icon) => icon.getAttribute("aria-label")),
  ).toEqual(["Quicken, buff: Faster, 6 s left"]);
  const debuffs = screen.getByRole("group", { name: "Your debuffs" });
  const labels = within(debuffs)
    .getAllByRole("img")
    .map((icon) => icon.getAttribute("aria-label"));
  // Crowd control first; 42 ticks are 1.4 s.
  expect(labels).toEqual([
    "Clout, debuff: Stunned, 1.4 s left",
    "Blight, debuff: Damage over time, 6 s left",
  ]);
  const [clout] = within(debuffs).getAllByRole("img");
  expect(clout.dataset.control).toBe("stun");
  expect(clout.textContent).toContain("1.4");
  // 42 of 61 tick windows left: about 31% spent, drawn in steps of 2 (ADR 0204).
  expect(Number.parseFloat(clout.style.getPropertyValue("--aura-spent"))).toBe(32);
  show([quicken]);
  expect(screen.queryByRole("group", { name: "Your debuffs" })).toBeNull();
  // Spectating: none of the player's sections.
  act(() =>
    engine.set({
      ...snapshot(),
      spectating: true,
      player: { ...snapshot().player, auras: [quicken] },
    }),
  );
  expect(screen.queryByRole("group", { name: "Your buffs" })).toBeNull();
});

it("shows samples while the layout is edited, and keeps each section's place in the profile", () => {
  act(() =>
    interaction.set({ panel: null, quick: false, layout: true, hovered: null, capture: null }),
  );
  expect(screen.getByRole("button", { name: "Edit playerBuffs" })).toBeTruthy();
  expect(screen.getByRole("button", { name: "Edit playerDebuffs" })).toBeTruthy();
  const config = defaultConfig();
  expect(config.frames.playerBuffs.x).toBeGreaterThan(0.9);
  const moved = {
    ...config,
    frames: { ...config.frames, playerDebuffs: { ...config.frames.playerDebuffs, x: 0.4, y: 0.5 } },
  };
  const saved = validateConfig(JSON.parse(JSON.stringify(moved)));
  expect(saved.frames.playerDebuffs).toMatchObject({ x: 0.4, y: 0.5 });
  const legacy = JSON.parse(JSON.stringify(config));
  delete legacy.frames.playerBuffs;
  expect(validateConfig(legacy).frames.playerBuffs).toEqual(config.frames.playerBuffs);
});
