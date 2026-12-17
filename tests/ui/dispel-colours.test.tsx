import * as Tooltip from "@radix-ui/react-tooltip";
import { act, cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it } from "vitest";
import { initial } from "../../web/src/domain/preferences/schema";
import type { Aura } from "../../web/src/domain/units/auras";
import { AuraIcon } from "../../web/src/features/auras/AuraIcons";
import { Frames } from "../../web/src/features/unit-frames/Frames";
import { preferences, updateConfig } from "../../web/src/state/config";
import { engine, focus, interaction } from "../../web/src/state/session";
import { snapshot } from "./fixtures";

// Dispel types on unit frames (ADR 0105): edges by type with the option,
// the type in each aura's name and tooltip, enemy buffs marked when the
// player can purge them.

const debuff = (spell: Aura["spell"], dispel: Aura["dispel"]): Aura => ({
  spell,
  kind: "damageOverTime",
  control: null,
  debuff: true,
  remainingTicks: 90,
  durationTicks: 120,
  caster: "Player",
  dispel,
});
const DEBUFFS = [
  debuff("test_hex", "Magic"),
  debuff("blight", "Poison"),
  { ...debuff("mark_of_ruin", "Curse"), kind: "modifier" as const },
  debuff("test_gash", "Bleed"),
  {
    ...debuff("clout", "None"),
    kind: "control" as const,
    control: "stun" as const,
  },
];
const ward: Aura = {
  ...debuff("test_ward", "Magic"),
  kind: "shield",
  debuff: false,
  amount: 500,
  caster: "Opponent1",
};
const guard: Aura = {
  ...debuff("test_guard", "None"),
  kind: "parry",
  debuff: false,
};

function show(target: Aura[], player: Aura[] = [], playerClass?: string) {
  const base = snapshot();
  act(() =>
    engine.set({
      ...base,
      tickRate: 30,
      ...(playerClass ? { playerClass } : {}),
      player: { ...base.player, auras: player },
      target: { ...base.target, auras: target },
    }),
  );
}
const colours = (on: boolean) => act(() => updateConfig((c) => ({ ...c, auraDispelColours: on })));
const target = () => document.querySelector(".unit-frame.target")?.parentElement as HTMLElement;
const icons = (name: RegExp) =>
  within(within(target()).getByRole("group", { name })).getAllByRole("img");

beforeEach(() => {
  preferences.set(initial());
  focus.set(null);
  interaction.set({
    panel: null,
    quick: false,
    layout: false,
    hovered: null,
    capture: null,
  });
  engine.set(snapshot());
  render(
    <Tooltip.Provider>
      <Frames />
    </Tooltip.Provider>,
  );
});
afterEach(cleanup);

it("edges debuffs by dispel type only with the option, and always names the type", () => {
  show(DEBUFFS);
  const off = icons(/debuffs/);
  expect(off.map((icon) => icon.getAttribute("data-dispel"))).toEqual([
    null,
    null,
    null,
    null,
    null,
  ]);
  // Crowd control first; each label names the type, a non-colour cue.
  expect(off.map((icon) => icon.getAttribute("aria-label"))).toEqual([
    "Clout, debuff: Stunned, Cannot be dispelled, 4 s left",
    "Test Hex, debuff: Damage over time, Magic, 4 s left",
    "Blight, debuff: Damage over time, Poison, 4 s left",
    "Mark of Ruin, debuff: Modifier, Curse, 4 s left",
    "Test Gash, debuff: Damage over time, Bleed, 4 s left",
  ]);
  colours(true);
  expect(icons(/debuffs/).map((icon) => icon.getAttribute("data-dispel"))).toEqual([
    "none",
    "magic",
    "poison",
    "curse",
    "bleed",
  ]);
});

it("marks an enemy's buff the player's kit can purge, and never its own", () => {
  colours(true);
  // The test class has no purge: the buff is named, never edged.
  show([ward, guard], [ward]);
  let buffs = icons(/buffs/);
  expect(buffs.map((icon) => icon.getAttribute("data-dispel"))).toEqual([null, null]);
  expect(buffs[0].getAttribute("aria-label")).toContain("Absorbs 500, Magic, ");
  expect(buffs[1].getAttribute("aria-label")).toContain("Cannot be purged");
  // The melee fixture purges Magic.
  show([ward, guard], [ward], "test_melee");
  buffs = icons(/buffs/);
  expect(buffs.map((icon) => icon.getAttribute("data-dispel"))).toEqual(["magic", null]);
  expect(buffs[0].getAttribute("aria-label")).toContain("Magic: you can purge this");
  // The option off: the words stay, the edge goes.
  colours(false);
  expect(icons(/buffs/)[0].getAttribute("data-dispel")).toBeNull();
  expect(icons(/buffs/)[0].getAttribute("aria-label")).toContain("you can purge this");
});

it("names the type in its colour in the tooltip", async () => {
  const user = userEvent.setup();
  cleanup();
  render(
    <Tooltip.Provider delayDuration={0}>
      <AuraIcon
        aura={DEBUFFS[3]}
        tickRate={30}
        dispel={{ label: "Bleed", type: "Bleed", edge: "bleed" }}
      />
    </Tooltip.Provider>,
  );
  await user.hover(screen.getByRole("img"));
  const tooltip = await screen.findByRole("tooltip");
  expect(tooltip.textContent).toContain("Dispel");
  const type = document.querySelector("[role=tooltip] .dispel-type, .tooltip-facts .dispel-type");
  expect(type?.textContent).toBe("Bleed");
  expect(type?.getAttribute("data-dispel")).toBe("bleed");
});
