// The player's own effects on nameplates and the target frame.
import * as Tooltip from "@radix-ui/react-tooltip";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it } from "vitest";
import type { Snapshot } from "../../web/src/bridge/snapshot";
import { initial } from "../../web/src/domain/preferences/schema";
import type { Aura } from "../../web/src/domain/units/auras";
import { AuraIcon } from "../../web/src/features/auras/AuraIcons";
import { UnitAuras } from "../../web/src/features/auras/UnitAuras";
import { Nameplates } from "../../web/src/features/nameplates/Nameplates";
import { NameplateSettings } from "../../web/src/features/settings/NameplateSettings";
import { config, persistence, preferences } from "../../web/src/state/config";
import {
  draggingSpell,
  engine,
  error,
  interaction,
  nameplateScene,
} from "../../web/src/state/session";
import { teamSnapshot } from "./fixtures";

const aura = (over: Partial<Aura> = {}): Aura => ({
  spell: "blight",
  kind: "damageOverTime",
  control: null,
  debuff: true,
  remainingTicks: 60,
  durationTicks: 360,
  caster: "Player",
  ...over,
});
const theirs = aura({ spell: "slagburn", caster: "Team1" });
function scene(auras: Aura[], more: Partial<Snapshot> = {}): Snapshot {
  const base = teamSnapshot(3, 1);
  return {
    ...base,
    nameplates: [{ tag: "Opponent1", x: 0.5, y: 0.5 }],
    roster: base.roster?.map((unit) => (unit.actor === 1 ? { ...unit, auras } : unit)),
    ...more,
  } as Snapshot;
}
const icons = (root: ParentNode) => [...root.querySelectorAll(".aura-icon")];
const lit = (root: ParentNode) => icons(root).map((icon) => icon.hasAttribute("data-renew"));

beforeEach(() => {
  preferences.set(initial());
  error.set("");
  draggingSpell.set(false);
  interaction.set({ panel: null, quick: false, layout: false, hovered: null, capture: null });
  engine.set(null);
  nameplateScene.set(null);
});
afterEach(() => {
  cleanup();
  clearTimeout(persistence.timer);
});

it("shows the player's own effects on a plate and lights the last seconds", () => {
  const { container } = render(<Nameplates />);
  const show = (remainingTicks: number) =>
    act(() => nameplateScene.set(scene([aura({ spell: "test_wither", remainingTicks }), theirs])));
  show(200);
  expect(lit(container)).toEqual([false]);
  show(89);
  expect(lit(container)).toEqual([true]);
  show(359);
  expect(lit(container), "renewed").toEqual([false]);
  act(() => nameplateScene.set(scene([])));
  expect(container.querySelector(".nameplate-auras")).toBeNull();
});

it("shows a spectator none: nothing there is theirs", () => {
  nameplateScene.set(scene([aura()], { spectating: true, spectatorFollow: 1 }));
  const { container } = render(<Nameplates />);
  expect(container.querySelector(".nameplate")).toBeTruthy();
  expect(icons(container)).toEqual([]);
});

it("turns them off and on in the nameplate settings", () => {
  nameplateScene.set(scene([aura()]));
  const { container } = render(
    <>
      <Nameplates />
      <NameplateSettings />
    </>,
  );
  expect(icons(container)).toHaveLength(1);
  fireEvent.click(screen.getByRole("checkbox", { name: /Show my effects/ }));
  expect(config().nameplateStyle.ownAuras).toBe(false);
  expect(icons(container)).toEqual([]);
  fireEvent.click(screen.getByRole("checkbox", { name: /Show my effects/ }));
  expect(icons(container)).toHaveLength(1);
});

it("lights only the player's own effects, and only on the target and focus frames", () => {
  const own = aura({ spell: "test_wither" });
  const fear = aura({ spell: "dread", kind: "control", control: "fear" });
  const state = scene([own, fear, { ...own, caster: "Team1" }]);
  const unit = state.roster![1];
  engine.set(state);
  const frame = (role: "target" | "focus" | "opponent") =>
    render(
      <Tooltip.Provider>
        <UnitAuras role={role} unit={unit} editing={false} />
      </Tooltip.Provider>,
    ).container;
  for (const role of ["target", "focus"] as const)
    expect(lit(frame(role)), role).toEqual([false, true, false]);
  expect(lit(frame("opponent"))).toEqual([false, false, false]);
});

it("writes an aura's number in the corner and says it", () => {
  const { container, rerender } = render(
    <AuraIcon aura={aura({ level: 2, count: 4 })} tickRate={30} tooltip={false} />,
  );
  expect(container.querySelector(".aura-count")?.textContent).toBe("4");
  expect(screen.getByRole("img", { name: /level 2, count 4, 2\.1 s left/ })).toBeTruthy();
  rerender(<AuraIcon aura={aura()} tickRate={30} tooltip={false} />);
  expect(container.querySelector(".aura-count")).toBeNull();
});
