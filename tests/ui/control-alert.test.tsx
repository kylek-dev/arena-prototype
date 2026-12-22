import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it } from "vitest";
import { SPELLS } from "../../web/src/domain/abilities/catalog";
import { defaultConfig, initial, validateConfig } from "../../web/src/domain/preferences/schema";
import { alertControl, type Aura } from "../../web/src/domain/units/auras";
import { ControlAlert } from "../../web/src/features/auras/ControlAlert";
import { InterfaceSettings } from "../../web/src/features/settings/InterfaceSettings";
import { preferences, updateConfig } from "../../web/src/state/config";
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
const root: Aura = {
  ...stun,
  spell: "thornbind",
  control: "root",
  remainingTicks: 89,
  durationTicks: 120,
};

function hold(
  auras: Aura[],
  over: Partial<ReturnType<typeof snapshot>["player"]> = {},
  spectating = false,
) {
  const base = snapshot();
  act(() =>
    engine.set({ ...base, tickRate: 30, spectating, player: { ...base.player, auras, ...over } }),
  );
}
const alert = () => document.querySelector(".control-alert") as HTMLElement | null;
const liveRegion = () => document.querySelector('[aria-live="assertive"]') as HTMLElement;

beforeEach(() => {
  preferences.set(initial());
  interaction.set({ panel: null, quick: false, layout: false, hovered: null, capture: null });
  engine.set(snapshot());
  render(<ControlAlert />);
});
afterEach(cleanup);

it("names the crowd control holding the player, the most severe first, with its time", () => {
  expect(alert()).toBeNull();
  // One live region, mounted before anything holds the player, whose text
  // changes only with the crowd control (not as the time runs down).
  const region = liveRegion();
  expect(region.textContent).toBe("");
  hold([root]);
  expect(alert()?.textContent).toContain("Rooted");
  expect(alert()?.textContent).toContain("3");
  expect(alert()?.dataset.lost).toBeUndefined();
  expect(liveRegion().textContent).toBe("Rooted by Thornbind");
  hold([root, stun]);
  expect(alert()?.dataset.control).toBe("stun");
  expect(alert()?.dataset.lost).toBe("true");
  expect(alert()?.textContent).toContain("1.4");
  expect(liveRegion()).toBe(region);
  expect(region.textContent).toBe("Stunned by Clout");
  hold([root, { ...stun, remainingTicks: 20 }]);
  expect(region.textContent).toBe("Stunned by Clout");
  hold([]);
  expect(alert()).toBeNull();
  expect(region.textContent).toBe("");
});

it("stays away while the player is down, spectating, or has turned it off or limited it", () => {
  hold([stun], { health: 0 });
  expect(alert()).toBeNull();
  hold([stun], {}, true);
  expect(alert()).toBeNull();
  act(() =>
    updateConfig((c) => ({ ...c, controlAlert: { enabled: true, scope: "lossOfControl" } })),
  );
  hold([root]);
  expect(alert()).toBeNull();
  hold([root, stun]);
  expect(alert()?.dataset.control).toBe("stun");
  act(() => updateConfig((c) => ({ ...c, controlAlert: { ...c.controlAlert, enabled: false } })));
  expect(alert()).toBeNull();
  expect(alertControl([stun], { enabled: false, scope: "all" })).toBeNull();
});

it("shows the controlling spell's own painted icon, in the icon box", () => {
  // A stun and a root from spells that both have painted icons: the
  // alert's one image is the stun's (the control it names).
  hold([
    { ...root, spell: "pinned_shadows" },
    { ...stun, spell: "skull_ringer" },
  ]);
  const images = alert()!.querySelectorAll("img");
  expect(images).toHaveLength(1);
  const icon = alert()!.querySelector(".control-alert-icon > img.spell-icon");
  expect(icon).not.toBeNull();
  expect(icon!.getAttribute("src")).toBe(SPELLS.skull_ringer.icon!.x1);
  expect(SPELLS.skull_ringer.icon!.x1).toContain("skull-ringer-128");
  // auras.css sizes it as the 44 px box's own child (`.control-alert-icon
  // .spell-icon`, square, object-fit cover); vitest loads no CSS, so the
  // drawn size is checked in the browser.
});

it("shows a sample while the layout is edited", () => {
  act(() => interaction.set({ ...interaction.get(), layout: true }));
  expect(screen.getByRole("button", { name: "Edit controlAlert" })).toBeTruthy();
  expect(alert()?.textContent).toContain("Stunned");
});

it("is set in Interface settings and saved with the profile", async () => {
  cleanup();
  const user = userEvent.setup();
  render(<InterfaceSettings />);
  const toggle = screen.getByLabelText("Crowd control alert") as HTMLInputElement;
  expect(toggle.checked).toBe(true);
  await user.selectOptions(screen.getByLabelText("Alert for"), "lossOfControl");
  expect(preferences.get().profiles[0].config.controlAlert.scope).toBe("lossOfControl");
  await user.click(toggle);
  expect(preferences.get().profiles[0].config.controlAlert.enabled).toBe(false);
  const legacy = JSON.parse(JSON.stringify(defaultConfig()));
  delete legacy.controlAlert;
  delete legacy.frames.controlAlert;
  const cleaned = validateConfig(legacy);
  expect(cleaned.controlAlert).toEqual({ enabled: true, scope: "all" });
  expect(cleaned.frames.controlAlert).toEqual(defaultConfig().frames.controlAlert);
  expect(
    validateConfig({ ...legacy, controlAlert: { enabled: "x", scope: "some" } }).controlAlert,
  ).toEqual({
    enabled: true,
    scope: "all",
  });
});
