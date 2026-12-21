import * as Tooltip from "@radix-ui/react-tooltip";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it } from "vitest";
import type { Snapshot } from "../../web/src/bridge/snapshot";
import { initial } from "../../web/src/domain/preferences/schema";
import type { Aura } from "../../web/src/domain/units/auras";
import { ActionSlot } from "../../web/src/features/action-bars/ActionSlot";
import { PlayerAuras } from "../../web/src/features/auras/PlayerAuras";
import { UnitAuras } from "../../web/src/features/auras/UnitAuras";
import { SPELLS } from "../../web/src/generated/spells.js";
import { input } from "../../web/src/runtime/commands";
import { preferences } from "../../web/src/state/config";
import { draggingSpell, engine, error, interaction } from "../../web/src/state/session";
import { snapshot } from "./fixtures";

/** ABI field 25 (ADR 0146): the cast code of a buff to cancel, 0 for none. */
const CANCEL = 25;
const code = (id: string) => (SPELLS.find((spell) => spell.id === id)?.index ?? -2) + 1;

const renew: Aura = {
  spell: "test_renew",
  kind: "healOverTime",
  control: null,
  debuff: false,
  remainingTicks: 120,
  durationTicks: 180,
  caster: "Team1",
};
const venom: Aura = {
  ...renew,
  spell: "test_venom",
  kind: "damageOverTime",
  debuff: true,
  caster: "Opponent1",
};
const hide: Aura = { ...renew, spell: "test_hide", kind: "shield", amount: 900, caster: "Player" };

function show(player: Aura[]) {
  const base = snapshot();
  act(() => engine.set({ ...base, tickRate: 30, player: { ...base.player, auras: player } }));
}

beforeEach(() => {
  preferences.set(initial());
  interaction.set({ panel: null, quick: false, layout: false, hovered: null, capture: null });
  error.set("");
  draggingSpell.set(false);
  engine.set(snapshot());
  input.cancel();
});
afterEach(cleanup);

it("right-clicking one of the player's own buffs cancels it; a debuff, a kept buff and another unit's buff send nothing", () => {
  render(
    <Tooltip.Provider>
      <PlayerAuras />
      <UnitAuras role="target" unit={{ ...snapshot().target, auras: [renew] }} editing={false} />
    </Tooltip.Provider>,
  );
  show([renew, venom, hide]);
  const buffs = screen.getByRole("group", { name: "Your buffs" });
  const debuffs = screen.getByRole("group", { name: "Your debuffs" });
  // The player's buff: the cancel goes out once, and the browser's menu
  // never opens.
  expect(fireEvent.contextMenu(within(buffs).getByRole("img", { name: /^Test Renew/ }))).toBe(
    false,
  );
  expect(input.readInput()[CANCEL]).toBe(code("test_renew"));
  expect(input.readInput()[CANCEL]).toBe(0);
  // A debuff of the player's: nothing.
  fireEvent.contextMenu(within(debuffs).getByRole("img", { name: /^Test Venom/ }));
  expect(input.readInput()[CANCEL]).toBe(0);
  // A buff its data keeps (`no_cancel`): nothing.
  fireEvent.contextMenu(within(buffs).getByRole("img", { name: /^Test Hide/ }));
  expect(input.readInput()[CANCEL]).toBe(0);
  // The same buff on the target: nothing.
  fireEvent.contextMenu(
    within(screen.getByRole("group", { name: "Enemy Bot buffs" })).getByRole("img", {
      name: /^Test Renew/,
    }),
  );
  expect(input.readInput()[CANCEL]).toBe(0);
});

it("sends no cancel while the layout is edited", () => {
  render(
    <Tooltip.Provider>
      <PlayerAuras />
    </Tooltip.Provider>,
  );
  show([renew]);
  act(() => interaction.set({ ...interaction.get(), layout: true }));
  for (const icon of within(screen.getByRole("group", { name: "Your buffs" })).getAllByRole("img"))
    fireEvent.contextMenu(icon);
  expect(input.readInput()[CANCEL]).toBe(0);
});

it("marks Draw the Veil's slot as leaving while the player bears its Veil (ADR 0146)", () => {
  const veil: Aura = {
    spell: "draw_the_veil",
    kind: "stealth",
    control: null,
    debuff: false,
    remainingTicks: 300,
    durationTicks: 330,
    caster: "Player",
  };
  const base = snapshot({ playerClass: "nightblade" } as Partial<Snapshot>);
  act(() => engine.set(base));
  render(
    <Tooltip.Provider>
      <ActionSlot slot={{ id: "bar-1-s3", ability: "draw_the_veil" }} number={3} />
    </Tooltip.Provider>,
  );
  const slot = () => screen.getByRole("button", { name: /^Slot 3 Draw the Veil/ });
  expect(slot().getAttribute("data-toggled")).toBeNull();
  expect(slot().querySelector(".toggle-leave")).toBeNull();
  // In its own Veil: the "leave" look, from the snapshot's auras.
  act(() => engine.set({ ...base, player: { ...base.player, auras: [veil] } }));
  expect(slot().getAttribute("data-toggled")).toBe("true");
  expect(slot().getAttribute("aria-label")).toBe("Slot 3 Draw the Veil (active: press to leave)");
  expect(slot().querySelector(".toggle-leave")).not.toBeNull();
  // A Veil someone else's spell put on the player is not its own.
  act(() =>
    engine.set({ ...base, player: { ...base.player, auras: [{ ...veil, caster: "Team1" }] } }),
  );
  expect(slot().getAttribute("data-toggled")).toBeNull();
});
